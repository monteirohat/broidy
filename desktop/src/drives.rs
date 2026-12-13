//! Designs put on a drive plugged into the computer by USB: a stick,
//! to carry to the machine, or a machine itself on its USB cable, which
//! Brother's and Baby Lock's show as a drive.
//!
//! The drives are found with each system's own tools: on a Mac,
//! `diskutil` says of each volume whether it's on USB or a memory card
//! (not the Mac's own disks, nor a disk image); on Windows, PowerShell
//! lists the removable drives; on Linux, they're what's mounted under
//! `/media` and `/run/media`, where desktops mount them. A drive whose
//! device names a maker whose machines show as drives is told as a
//! machine, not a stick. (That's by the name alone, and hasn't been
//! tried with a machine plugged in.)
//!
//! A design is written at the top of the drive, where machines look,
//! under a name they read, never over a file that's there, and whole
//! before it's said to be there. The drive is to be ejected before
//! it's pulled out: [`Drives::eject`].

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// A drive to put designs on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Where its files are.
    pub at: PathBuf,
    /// What it's called: its volume's name.
    pub name: String,
    /// What the device says it is (its maker and model), where the
    /// system tells.
    pub device: String,
    /// How much of it is free, bytes, where the system tells.
    pub free: Option<u64>,
}

/// The makers whose machines show as a drive on their USB cable, as
/// their devices name them, in small letters.
const MAKERS: [&str; 3] = ["brother", "baby lock", "babylock"];

impl Drive {
    /// Whether it's a machine on its cable, not a stick: by what the
    /// device says it is.
    pub fn is_machine(&self) -> bool {
        let said = self.device.to_lowercase();
        MAKERS.iter().any(|maker| said.contains(maker))
    }
}

/// The drives there are: the computer's ([`Plugged`]), or folders that
/// stand for them, for the tests ([`Folders`]).
pub trait Drives: Send + Sync {
    /// The drives plugged in now, by name.
    fn plugged(&self) -> Vec<Drive>;
    /// What the system has mounted, as words that are others once a
    /// drive is plugged in or pulled out: quick to ask, to tell when
    /// the drives are to be listed again.
    fn mounted(&self) -> String;
    /// Has the system let go of a drive, for it to be pulled out.
    fn eject(&self, drive: &Drive) -> Result<(), String>;
}

/// The computer's own drives.
pub struct Plugged;

/// A program run to its end without a window of its own: whether it
/// went well, and what it said.
fn run(program: &str, with: &[&str]) -> Option<(bool, String)> {
    let mut asked = Command::new(program);
    asked.args(with).stdin(std::process::Stdio::null());
    crate::install::unseen(&mut asked);
    let done = asked.output().ok()?;
    let said = match done.status.success() {
        true => done.stdout,
        false => [done.stdout, done.stderr].concat(),
    };
    Some((done.status.success(), String::from_utf8_lossy(&said).into_owned()))
}

/// What a property list says under a key: the words of a string, the
/// digits of a number, or `true` and `false`. (As `diskutil` writes
/// one: the value on the line after its key.)
fn listed<'a>(plist: &'a str, key: &str) -> Option<&'a str> {
    let after = &plist[plist.find(&format!("<key>{key}</key>"))? + key.len() + 11..];
    let value = after.trim_start();
    if value.starts_with("<true/>") {
        return Some("true");
    }
    if value.starts_with("<false/>") {
        return Some("false");
    }
    let inside = value
        .strip_prefix("<string>")
        .or_else(|| value.strip_prefix("<integer>"))?;
    Some(&inside[..inside.find("</")?])
}

/// A Mac's volume as a drive to put designs on, by what `diskutil`
/// says of it and of the disk it's on: one on USB or a memory card
/// that isn't the Mac's own and can be written on. None, of any other.
fn mac_drive(at: &Path, volume: &str, disk: Option<&str>) -> Option<Drive> {
    let on = listed(volume, "BusProtocol")?;
    let ours = listed(volume, "Internal") == Some("true");
    let writable = listed(volume, "WritableVolume") == Some("true");
    if ours || !writable || !(on == "USB" || on == "Secure Digital") {
        return None;
    }
    let number = |key: &str| listed(volume, key)?.parse::<u64>().ok();
    let name = listed(volume, "VolumeName").filter(|name| !name.is_empty());
    let fallback = at.file_name().map(|name| name.to_string_lossy().into_owned());
    let device = [disk, Some(volume)]
        .into_iter()
        .flatten()
        .filter_map(|said| listed(said, "MediaName"))
        .find(|name| !name.is_empty());
    Some(Drive {
        at: at.to_path_buf(),
        name: name.map(str::to_string).or(fallback)?,
        device: device.unwrap_or_default().to_string(),
        free: number("FreeSpace")
            .max(number("APFSContainerFree"))
            .filter(|free| *free > 0),
    })
}

fn mac_drives() -> Vec<Drive> {
    let Ok(volumes) = std::fs::read_dir("/Volumes") else {
        return Vec::new();
    };
    (volumes.flatten())
        .filter_map(|volume| {
            let at = volume.path();
            let (_, said) = run("/usr/sbin/diskutil", &["info", "-plist", at.to_str()?])?;
            // (Left there, where it isn't one: the disk isn't asked of.)
            mac_drive(&at, &said, None)?;
            let disk = listed(&said, "ParentWholeDisk")
                .and_then(|disk| run("/usr/sbin/diskutil", &["info", "-plist", disk]))
                .map(|(_, said)| said);
            mac_drive(&at, &said, disk.as_deref())
        })
        .collect()
}

/// Windows' removable drives, as PowerShell is asked to write them: a
/// line each, its letter, its name and what's free of it, with a bar
/// between.
fn windows_drives_read(written: &str) -> Vec<Drive> {
    (written.lines())
        .filter_map(|line| {
            let mut said = line.trim().splitn(3, '|');
            let letter = said
                .next()
                .filter(|letter| letter.len() == 2 && letter.ends_with(':'))?;
            let name = said.next().unwrap_or_default().trim();
            let free = said.next().and_then(|free| free.trim().parse::<u64>().ok());
            Some(Drive {
                at: PathBuf::from(format!("{letter}\\")),
                name: match name.is_empty() {
                    true => letter.to_string(),
                    false => format!("{name} ({letter})"),
                },
                device: name.to_string(),
                free,
            })
        })
        .collect()
}

const POWERSHELL: [&str; 3] = ["-NoProfile", "-NonInteractive", "-Command"];

fn windows_drives() -> Vec<Drive> {
    let asked = "Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=2' | \
                 ForEach-Object { '{0}|{1}|{2}' -f $_.DeviceID, $_.VolumeName, $_.FreeSpace }";
    let with = [POWERSHELL.as_slice(), &[asked]].concat();
    run("powershell", &with).map_or(Vec::new(), |(_, written)| windows_drives_read(&written))
}

/// What Linux has mounted where desktops mount drives that are
/// plugged in (`/media`, `/run/media`), to be written on: each one's
/// device, and where it is. As `/proc/mounts` lists them.
fn linux_mounts(mounts: &str) -> Vec<(String, PathBuf)> {
    (mounts.lines())
        .filter_map(|line| {
            let mut said = line.split(' ');
            let (device, at, _, how) = (said.next()?, said.next()?, said.next()?, said.next()?);
            // (A space in a name is written as its number, and so on.)
            let at = at.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
            let plugged = at.starts_with("/media/") || at.starts_with("/run/media/");
            let written_on = how.split(',').any(|how| how == "rw");
            (plugged && written_on && device.starts_with("/dev/")).then(|| (device.to_string(), PathBuf::from(at)))
        })
        .collect()
}

/// The disk a part of it is on, by their names in `/dev`: `sdb1` is on
/// `sdb`, `mmcblk0p1` on `mmcblk0` (after a name that ends in a digit,
/// the parts are numbered after a `p`).
fn linux_disk(part: &str) -> &str {
    let name = part.trim_start_matches("/dev/");
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    match stem.strip_suffix('p') {
        Some(disk) if stem.len() < name.len() && disk.ends_with(|c: char| c.is_ascii_digit()) => disk,
        _ => stem,
    }
}

fn linux_drives() -> Vec<Drive> {
    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    (linux_mounts(&mounts).into_iter())
        .map(|(device, at)| {
            let disk = linux_disk(&device);
            let said = |what: &str| {
                std::fs::read_to_string(format!("/sys/block/{disk}/device/{what}"))
                    .map(|said| said.trim().to_string())
                    .unwrap_or_default()
            };
            // (What's free, as `df` has it: the fourth of its second
            // line's numbers, in kilobytes.)
            let free = at
                .to_str()
                .and_then(|at| run("df", &["-Pk", at]))
                .and_then(|(_, said)| {
                    let free = said.lines().nth(1)?.split_whitespace().nth(3)?;
                    Some(free.parse::<u64>().ok()? * 1024)
                });
            Drive {
                name: (at.file_name()).map_or_else(|| device.clone(), |name| name.to_string_lossy().into_owned()),
                device: format!("{} {}", said("vendor"), said("model")).trim().to_string(),
                at,
                free,
            }
        })
        .collect()
}

impl Drives for Plugged {
    fn mounted(&self) -> String {
        if cfg!(target_os = "macos") {
            let mut names: Vec<String> = (std::fs::read_dir("/Volumes").into_iter().flatten().flatten())
                .map(|volume| volume.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names.join("\n")
        } else if cfg!(target_os = "windows") {
            // (The letters there's a drive at, after the first disk's.)
            ('D'..='Z')
                .filter(|letter| Path::new(&format!("{letter}:\\")).exists())
                .collect()
        } else {
            let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
            (linux_mounts(&mounts).into_iter())
                .map(|(device, at)| format!("{device} {}\n", at.display()))
                .collect()
        }
    }

    fn plugged(&self) -> Vec<Drive> {
        let mut drives = if cfg!(target_os = "macos") {
            mac_drives()
        } else if cfg!(target_os = "windows") {
            windows_drives()
        } else {
            linux_drives()
        };
        drives.sort_by(|one, other| one.name.cmp(&other.name));
        drives
    }

    fn eject(&self, drive: &Drive) -> Result<(), String> {
        let at = drive.at.to_string_lossy().into_owned();
        let done = if cfg!(target_os = "macos") {
            run("/usr/sbin/diskutil", &["eject", &at])
        } else if cfg!(target_os = "windows") {
            // (As the system's own Eject does, by the drive's letter.)
            let letter: String = at.chars().take(2).collect();
            let asked = format!(
                "$drive = (New-Object -ComObject Shell.Application).NameSpace(17).ParseName('{letter}'); \
                 if ($drive) {{ $drive.InvokeVerb('Eject') }} else {{ exit 1 }}"
            );
            run("powershell", &[POWERSHELL.as_slice(), &[asked.as_str()]].concat())
        } else {
            let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
            let device = (linux_mounts(&mounts).into_iter())
                .find(|(_, mounted)| *mounted == drive.at)
                .map(|(device, _)| device);
            match device {
                Some(device) => run("udisksctl", &["unmount", "-b", &device])
                    .filter(|(went, _)| *went)
                    .or_else(|| run("umount", &[&at])),
                None => run("umount", &[&at]),
            }
        };
        match done {
            Some((true, _)) => Ok(()),
            Some((false, said)) => Err(said.trim().to_string()),
            None => Err(String::new()),
        }
    }
}

/// Puts a design's file at the top of a drive: under a name machines
/// read (see [`crate::wifi::plain_name`]), and never over a file
/// that's there: `Rose.pes`, then `Rose-2.pes`. It's there whole
/// before this answers, with the name it has.
pub fn write(drive: &Path, name: &str, file: &[u8]) -> Result<String, String> {
    if !drive.is_dir() {
        return Err(String::new());
    }
    let plain = crate::wifi::plain_name(name);
    let (stem, ending) = match plain.rsplit_once('.') {
        Some((stem, ending)) => (stem.to_string(), format!(".{ending}")),
        None => (plain.clone(), String::new()),
    };
    let named = (1..1000)
        .map(|count| match count {
            1 => format!("{stem}{ending}"),
            count => format!("{stem}-{count}{ending}"),
        })
        .find(|named| !drive.join(named).exists())
        .ok_or_else(String::new)?;
    crate::files::write_whole(&drive.join(&named), file).map_err(|why| why.to_string())?;
    // (And the folder it's in, where the system lets it be asked: a
    // stick pulled out just after has the file's name too.)
    if let Ok(folder) = std::fs::File::open(drive) {
        let _ = folder.sync_all();
    }
    Ok(named)
}

/// Folders that stand for drives plugged in, for the tests and for
/// trying the app without one. Its copies are the same drives.
#[derive(Clone, Default)]
pub struct Folders(Arc<Mutex<Vec<Drive>>>);

impl Folders {
    /// A drive of this name, plugged in: the folder is where its files
    /// are.
    pub fn plug(&self, name: &str, device: &str, folder: &Path, free: Option<u64>) {
        let drive = Drive {
            at: folder.to_path_buf(),
            name: name.to_string(),
            device: device.to_string(),
            free,
        };
        let mut drives = self.0.lock().unwrap_or_else(|held| held.into_inner());
        drives.retain(|other| other.at != drive.at);
        drives.push(drive);
    }
}

impl Folders {
    /// Holds the drives as a system slow to answer does: till what's
    /// given back is let go of, nothing of them is told or done.
    pub fn hold(&self) -> std::sync::MutexGuard<'_, Vec<Drive>> {
        self.0.lock().unwrap_or_else(|held| held.into_inner())
    }

    /// Pulls a drive out, as it is without Eject first.
    pub fn pull(&self, folder: &Path) {
        let mut drives = self.0.lock().unwrap_or_else(|held| held.into_inner());
        drives.retain(|drive| drive.at != folder);
    }
}

impl Drives for Folders {
    fn mounted(&self) -> String {
        let drives = self.0.lock().unwrap_or_else(|held| held.into_inner());
        drives.iter().map(|drive| format!("{}\n", drive.at.display())).collect()
    }

    fn plugged(&self) -> Vec<Drive> {
        self.0.lock().unwrap_or_else(|held| held.into_inner()).clone()
    }

    fn eject(&self, drive: &Drive) -> Result<(), String> {
        let mut drives = self.0.lock().unwrap_or_else(|held| held.into_inner());
        let before = drives.len();
        drives.retain(|other| other.at != drive.at);
        match drives.len() < before {
            true => Ok(()),
            false => Err("It isn't plugged in.".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-drives-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// What `diskutil info -plist` writes of a volume, as far as it's
    /// read here.
    fn mac_said(on: &str, ours: bool, writable: bool, name: &str, media: &str, free: u64) -> String {
        let yes = |yes: bool| if yes { "<true/>" } else { "<false/>" };
        format!(
            "<dict>\n\t<key>BusProtocol</key>\n\t<string>{on}</string>\n\t<key>FreeSpace</key>\n\t\
             <integer>{free}</integer>\n\t<key>Internal</key>\n\t{}\n\t<key>MediaName</key>\n\t\
             <string>{media}</string>\n\t<key>ParentWholeDisk</key>\n\t<string>disk4</string>\n\t\
             <key>VolumeName</key>\n\t<string>{name}</string>\n\t<key>WritableVolume</key>\n\t{}\n</dict>",
            yes(ours),
            yes(writable)
        )
    }

    #[test]
    fn a_macs_usb_drives_are_the_ones_listed_and_its_own_disks_arent() {
        let at = Path::new("/Volumes/DESIGNS");
        let stick = mac_said("USB", false, true, "DESIGNS", "", 15_000_000_000);
        let whole = mac_said("USB", false, true, "", "Cruzer Blade", 0);
        let drive = mac_drive(at, &stick, Some(&whole)).unwrap();
        assert_eq!(
            (drive.name.as_str(), drive.device.as_str(), drive.free),
            ("DESIGNS", "Cruzer Blade", Some(15_000_000_000))
        );
        assert!(!drive.is_machine() && drive.at == at);
        // A memory card is one; with no name of its own, it's called by
        // where it is.
        let card = mac_drive(
            Path::new("/Volumes/Untitled"),
            &mac_said("Secure Digital", false, true, "", "", 5),
            None,
        );
        assert_eq!(card.unwrap().name, "Untitled");
        // The Mac's own disk, a disk image and one that can't be
        // written on aren't.
        for (on, ours, writable) in [
            ("Apple Fabric", true, true),
            ("Disk Image", false, true),
            ("USB", false, false),
            ("USB", true, true),
        ] {
            assert_eq!(
                mac_drive(at, &mac_said(on, ours, writable, "X", "", 1), None),
                None,
                "{on}"
            );
        }
        assert_eq!(mac_drive(at, "not a list", None), None);
        // A machine on its cable is told by what its device says it is.
        let machine = mac_said("USB", false, true, "BROTHER", "Brother Sewing Machine", 4_000_000);
        assert!(mac_drive(at, &machine, None).unwrap().is_machine());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_macs_own_disk_as_diskutil_tells_it_is_read_and_isnt_a_drive() {
        let (went, said) = run("/usr/sbin/diskutil", &["info", "-plist", "/"]).unwrap();
        assert!(went);
        assert_eq!(listed(&said, "Internal"), Some("true"));
        assert_eq!(listed(&said, "MountPoint"), Some("/"));
        assert!(listed(&said, "BusProtocol").is_some() && listed(&said, "ParentWholeDisk").is_some());
        assert_eq!(mac_drive(Path::new("/"), &said, None), None);
        // (And looking for the drives there are goes through.)
        assert!(Plugged.plugged().iter().all(|drive| drive.at.starts_with("/Volumes")));
    }

    #[test]
    fn windows_removable_drives_are_read_as_powershell_is_asked_to_write_them() {
        let drives = windows_drives_read("E:|KINGSTON|15728640000\r\nF:||\r\n\r\nnot one\r\n");
        assert_eq!(drives.len(), 2);
        assert_eq!(
            (drives[0].at.as_path(), drives[0].name.as_str(), drives[0].free),
            (Path::new("E:\\"), "KINGSTON (E:)", Some(15_728_640_000))
        );
        assert_eq!((drives[1].name.as_str(), drives[1].free), ("F:", None));
    }

    #[test]
    fn linux_drives_are_whats_mounted_where_desktops_mount_them() {
        let mounts = "/dev/nvme0n1p2 / ext4 rw,relatime 0 0\n\
                      /dev/sdb1 /media/ana/DESIGNS vfat rw,nosuid,nodev,relatime,uid=1000 0 0\n\
                      /dev/mmcblk0p1 /run/media/ana/My\\040Card vfat rw,nosuid 0 0\n\
                      /dev/sdc1 /media/ana/LOCKED vfat ro,nosuid 0 0\n\
                      tmpfs /media/ana/odd tmpfs rw 0 0\n";
        assert_eq!(
            linux_mounts(mounts),
            [
                ("/dev/sdb1".to_string(), PathBuf::from("/media/ana/DESIGNS")),
                ("/dev/mmcblk0p1".to_string(), PathBuf::from("/run/media/ana/My Card")),
            ]
        );
        for (part, disk) in [
            ("/dev/sdb1", "sdb"),
            ("/dev/sdb", "sdb"),
            ("/dev/mmcblk0p1", "mmcblk0"),
            ("/dev/nvme0n1p2", "nvme0n1"),
            ("/dev/sdp1", "sdp"),
        ] {
            assert_eq!(linux_disk(part), disk, "{part}");
        }
    }

    #[test]
    fn a_design_is_put_at_the_top_of_a_drive_and_never_over_one_there() {
        let drive = folder("write");
        assert_eq!(
            write(&drive, "Rosa de Maio.pes", b"one").as_deref(),
            Ok("Rosa-de-Maio.pes")
        );
        assert_eq!(
            write(&drive, "Rosa de Maio.pes", b"two").as_deref(),
            Ok("Rosa-de-Maio-2.pes")
        );
        assert_eq!(
            write(&drive, "Rosa de Maio.pes", b"three").as_deref(),
            Ok("Rosa-de-Maio-3.pes")
        );
        assert_eq!(std::fs::read(drive.join("Rosa-de-Maio.pes")).unwrap(), b"one");
        assert_eq!(std::fs::read(drive.join("Rosa-de-Maio-2.pes")).unwrap(), b"two");
        let mut there: Vec<String> = (std::fs::read_dir(&drive).unwrap().flatten())
            .map(|file| file.file_name().to_string_lossy().into_owned())
            .collect();
        there.sort();
        assert_eq!(there, ["Rosa-de-Maio-2.pes", "Rosa-de-Maio-3.pes", "Rosa-de-Maio.pes"]);
        // A drive that's gone: nothing's written, and that's said.
        assert!(write(&drive.join("pulled-out"), "Rose.pes", b"one").is_err());
    }

    #[test]
    fn folders_stand_for_drives_until_theyre_ejected() {
        let (stick, machine) = (folder("stick"), folder("machine"));
        let drives = Folders::default();
        drives.plug("DESIGNS", "Cruzer Blade", &stick, Some(1_000_000));
        drives.plug("BROTHER", "Brother PE800", &machine, None);
        let plugged = drives.plugged();
        assert_eq!(plugged.len(), 2);
        assert!(!plugged[0].is_machine() && plugged[1].is_machine());
        assert_eq!(drives.eject(&plugged[0]), Ok(()));
        assert_eq!(drives.plugged(), [plugged[1].clone()]);
        assert!(drives.eject(&plugged[0]).is_err());
    }
}
