//! A newer version put in this one's place: its file fetched from the
//! release, checked against what the release says of it, and put where
//! this copy of the app is, the way this copy came to be there.

use sha2::{Digest as _, Sha256};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// Where a release's files are downloaded from: nothing is fetched
/// from anywhere else, whatever a list of releases says.
pub const DOWNLOADS: &str = "https://github.com/monteirohat/broidy/releases/download/";

/// One of a release's files, as GitHub lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    /// "Broidy-1.0.1-macos.zip".
    pub name: String,
    /// Where it's downloaded from.
    pub url: String,
    /// How many bytes it is.
    pub size: u64,
    /// Its check sum (SHA-256, in hex), where the list gives one.
    pub sha256: Option<String>,
}

/// A system the app runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

impl System {
    /// The one this is.
    pub fn this() -> System {
        if cfg!(target_os = "macos") {
            System::Mac
        } else if cfg!(target_os = "windows") {
            System::Windows
        } else {
            System::Linux
        }
    }
}

/// How this copy of the app is where it is, which is how a newer
/// version takes its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copy {
    /// A Mac's app (`Broidy.app`), in a folder that can be written in:
    /// the release's zip is unpacked, and the app in it takes its place.
    MacApp(PathBuf),
    /// Put on Windows by the installer (its uninstaller is beside the
    /// program): the newer installer is run, without its questions.
    Installed(PathBuf),
    /// The program from the Windows zip, in a folder that can be
    /// written in: the program in the newer zip takes its place.
    WindowsFile(PathBuf),
    /// The program from the Linux file, likewise.
    LinuxFile(PathBuf),
    /// The Microsoft Store's, which the store itself updates.
    Store,
    /// Anywhere else: run as it's built, from a disk image, or where
    /// nothing can be written. The release's page is shown, as before.
    Elsewhere,
}

/// Whether a file can be made in a folder.
fn can_write_in(folder: &Path) -> bool {
    let trial = folder.join(format!(".broidy-{}.trial", std::process::id()));
    let made = std::fs::File::create(&trial).is_ok();
    let _ = std::fs::remove_file(&trial);
    made
}

impl Copy {
    /// This copy of the app.
    pub fn of_this() -> Copy {
        match std::env::current_exe() {
            Ok(program) => Copy::at(&program, System::this()),
            Err(_) => Copy::Elsewhere,
        }
    }

    /// The copy whose program is the file `program`, on a system.
    pub fn at(program: &Path, system: System) -> Copy {
        let named = |part: &Path, name: &str| part.file_name().is_some_and(|part| part == name);
        // (As it's built, in the repository's own folder: not one a
        // release is to be put over.)
        if program.ancestors().skip(1).any(|folder| named(folder, "target")) {
            return Copy::Elsewhere;
        }
        let Some(folder) = program.parent() else {
            return Copy::Elsewhere;
        };
        match system {
            System::Mac => {
                // Broidy.app/Contents/MacOS/Broidy; not one the system
                // runs from a place of its own, apart from where it's
                // kept (an app opened straight from what was downloaded).
                let app = (folder.parent())
                    .filter(|contents| named(folder, "MacOS") && named(contents, "Contents"))
                    .and_then(Path::parent)
                    .filter(|app| app.extension().is_some_and(|ending| ending == "app"));
                let moved = program.components().any(|part| part.as_os_str() == "AppTranslocation");
                match app.and_then(|app| Some((app, app.parent()?))) {
                    Some((app, around)) if !moved && can_write_in(around) => Copy::MacApp(app.to_path_buf()),
                    _ => Copy::Elsewhere,
                }
            }
            System::Windows => {
                if program.components().any(|part| part.as_os_str() == "WindowsApps") {
                    Copy::Store
                } else if folder.join("unins000.exe").is_file() {
                    Copy::Installed(program.to_path_buf())
                } else if can_write_in(folder) {
                    Copy::WindowsFile(program.to_path_buf())
                } else {
                    Copy::Elsewhere
                }
            }
            System::Linux => match can_write_in(folder) {
                true => Copy::LinuxFile(program.to_path_buf()),
                false => Copy::Elsewhere,
            },
        }
    }

    /// The file of a release that takes this copy's place: the one of
    /// that name among the release's files. None, where this copy isn't
    /// one a file is put over, or the release hasn't the file.
    pub fn file<'a>(&self, version: &str, files: &'a [Asset]) -> Option<&'a Asset> {
        let name = match self {
            Copy::MacApp(_) => format!("Broidy-{version}-macos.zip"),
            Copy::Installed(_) => format!("Broidy-{version}-windows-x64-setup.exe"),
            Copy::WindowsFile(_) => format!("Broidy-{version}-windows-x64.zip"),
            Copy::LinuxFile(_) => format!("broidy-{version}-linux-{}.tar.gz", std::env::consts::ARCH),
            Copy::Store | Copy::Elsewhere => return None,
        };
        files.iter().find(|file| file.name == name)
    }
}

/// Why a newer version wasn't put in this one's place. Whatever it is,
/// this copy is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It was given up while it was fetched.
    Stopped,
    /// The file couldn't be downloaded.
    Unreached,
    /// What came isn't the file the release has: another size, or
    /// another check sum; or what's in it isn't what a release's file has.
    Damaged,
    /// The app that came isn't signed, or not by who signed this one.
    NotSigned,
    /// It couldn't be put where this copy is, with why.
    NotPlaced(String),
}

/// How far a download is, and whether it's to be given up: shared with
/// what shows it.
#[derive(Debug, Default)]
pub struct Progress {
    /// The bytes that have come.
    pub come: AtomicU64,
    /// Set to give it up.
    pub stop: AtomicBool,
}

/// What fetches a release's file into a file on the disk: the app's own
/// ([`fetch`]), or the tests'. What it answers with is the check sum of
/// what it wrote (SHA-256, in hex).
pub type Fetch = fn(&Asset, &Path, &Progress) -> Result<String, Failure>;

/// Bytes as hex, lower case.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Writes what's read into a file a piece at a time, counting the bytes
/// as they come and stopping where it's asked to: the check sum of what
/// was written.
pub fn pour(from: &mut dyn std::io::Read, into: &Path, progress: &Progress) -> Result<String, Failure> {
    let placed = |why: std::io::Error| Failure::NotPlaced(why.to_string());
    let mut file = std::fs::File::create(into).map_err(placed)?;
    let mut sum = Sha256::new();
    let mut piece = vec![0u8; 64 << 10];
    loop {
        if progress.stop.load(Ordering::Relaxed) {
            return Err(Failure::Stopped);
        }
        let came = from.read(&mut piece).map_err(|_| Failure::Unreached)?;
        if came == 0 {
            break;
        }
        file.write_all(&piece[..came]).map_err(placed)?;
        sum.update(&piece[..came]);
        progress.come.fetch_add(came as u64, Ordering::Relaxed);
    }
    file.sync_all().map_err(placed)?;
    Ok(hex(&sum.finalize()))
}

/// Downloads a release's file. Only from the repository's releases.
pub fn fetch(file: &Asset, into: &Path, progress: &Progress) -> Result<String, Failure> {
    if !file.url.starts_with(DOWNLOADS) {
        return Err(Failure::Unreached);
    }
    // (No limit on the whole of it: a file of some tens of megabytes
    // takes what the connection takes. Each wait has one.)
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut answer = agent.get(&file.url).call().map_err(|_| Failure::Unreached)?;
    pour(&mut answer.body_mut().as_reader(), into, progress)
}

/// Whether what was fetched is the file the release has: its size, and
/// its check sum where the release gives one.
pub fn check(file: &Asset, fetched: &Path, sum: &str) -> Result<(), Failure> {
    let size = std::fs::metadata(fetched).map(|fetched| fetched.len());
    let same_size = size.is_ok_and(|size| size == file.size);
    let same_sum = (file.sha256.as_deref()).is_none_or(|theirs| theirs.eq_ignore_ascii_case(sum));
    match same_size && same_sum {
        true => Ok(()),
        false => Err(Failure::Damaged),
    }
}

/// How the newer version is started, once it's where this one was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restart {
    /// A Mac's app, opened.
    Open(PathBuf),
    /// A program, run.
    Run(PathBuf),
    /// The Windows installer, run without its questions: it puts the
    /// newer version over this one once this one is closed, and starts it.
    Setup(PathBuf),
}

/// What the Windows installer is run with to update: its progress
/// alone shown, nothing asked, the computer not restarted, and the app
/// started again once it's done (`desktop/windows/installer.iss` reads
/// the last).
pub const SETUP_ASKS: [&str; 4] = ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"];

/// What starts the newer version: the app's own ([`restart`]), or the
/// tests'.
pub type Restarts = fn(&Restart) -> Result<(), String>;

/// Starts the newer version, for the app to close itself after. Where
/// it's another copy of the app that's started, it's once this one is
/// gone: the two aren't to be open at once, each keeping the settings
/// and answering agents at the same place.
pub fn restart(how: &Restart) -> Result<(), String> {
    let this = std::process::id().to_string();
    let mut asked = match how {
        Restart::Setup(installer) => {
            let mut asked = Command::new(installer);
            asked.args(SETUP_ASKS);
            asked
        }
        Restart::Open(app) => {
            let mut asked = Command::new("/bin/sh");
            asked.args([
                "-c",
                "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec open -n \"$2\"",
            ]);
            asked.args(["sh", &this]).arg(app);
            asked
        }
        Restart::Run(program) if cfg!(target_os = "windows") => {
            // (Named to PowerShell in single quotes, one in the name doubled.)
            let named = program.to_string_lossy().replace('\'', "''");
            let mut asked = Command::new("powershell");
            asked.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command"]);
            asked.arg(format!(
                "Wait-Process -Id {this} -ErrorAction SilentlyContinue; Start-Process -FilePath '{named}'"
            ));
            unseen(&mut asked);
            asked
        }
        Restart::Run(program) => {
            let mut asked = Command::new("/bin/sh");
            asked.args([
                "-c",
                "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$2\"",
            ]);
            asked.args(["sh", &this]).arg(program);
            asked
        }
    };
    asked
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    asked.spawn().map(|_| ()).map_err(|why| why.to_string())
}

/// Has a program run on Windows with no console window of its own.
#[cfg(target_os = "windows")]
pub fn unseen(asked: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    // CREATE_NO_WINDOW.
    asked.creation_flags(0x0800_0000);
}

#[cfg(not(target_os = "windows"))]
pub fn unseen(_: &mut Command) {}

/// A program run to its end: whether it went well, and what it said
/// (both of its outputs).
fn run(program: &str, with: &[&std::ffi::OsStr]) -> Option<(bool, String)> {
    let done = Command::new(program).args(with).output().ok()?;
    let said = [done.stdout, done.stderr].concat();
    Some((done.status.success(), String::from_utf8_lossy(&said).into_owned()))
}

/// Who signed a Mac's app: the team its signature names. None, where
/// it's signed by no one, or not signed.
fn signed_by(app: &Path) -> Option<String> {
    let (_, said) = run(
        "/usr/bin/codesign",
        &["-dv".as_ref(), "--verbose=2".as_ref(), app.as_os_str()],
    )?;
    team(&said)
}

/// The team in what `codesign` says of an app.
fn team(said: &str) -> Option<String> {
    let team = said
        .lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier="))?
        .trim();
    (!team.is_empty() && team != "not set").then(|| team.to_string())
}

/// A folder beside something, of this run's own, emptied.
fn room_beside(beside: &Path, what: &str) -> Result<PathBuf, Failure> {
    let room = beside.join(format!(".broidy-{what}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&room);
    std::fs::create_dir_all(&room).map_err(placed)?;
    Ok(room)
}

fn placed(why: std::io::Error) -> Failure {
    Failure::NotPlaced(why.to_string())
}

/// Puts a file where another is, the other kept aside until it's
/// there: put back where the new one can't be. (A program that's
/// running can be moved aside, on every system, where it can't be
/// written over.)
fn swap(new: &Path, over: &Path, aside: &Path) -> Result<(), Failure> {
    let _ = std::fs::remove_file(aside);
    let _ = std::fs::remove_dir_all(aside);
    std::fs::rename(over, aside).map_err(placed)?;
    std::fs::rename(new, over).map_err(|why| {
        let _ = std::fs::rename(aside, over);
        placed(why)
    })
}

/// Where a program moved aside for a newer one is kept until it can be
/// taken away: beside it, by its name.
fn aside_of(program: &Path) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_owned();
    name.push(".old");
    program.with_file_name(name)
}

/// Takes away what an update left beside this copy: the program it
/// replaced, which Windows keeps while it's still running. As the app
/// starts.
pub fn tidy() {
    if let Ok(program) = std::env::current_exe() {
        let _ = std::fs::remove_file(aside_of(&program));
    }
}

/// Puts a release's file, fetched and checked, where this copy is:
/// how the newer version is to be started. This copy is as it was
/// wherever that fails.
pub fn place(copy: &Copy, fetched: &Path) -> Result<Restart, Failure> {
    match copy {
        Copy::MacApp(app) => {
            let around = app.parent().ok_or(Failure::Damaged)?;
            let room = room_beside(around, "update")?;
            let put = mac_app(app, fetched, &room);
            let _ = std::fs::remove_dir_all(&room);
            put.map(|()| Restart::Open(app.clone()))
        }
        Copy::WindowsFile(program) => {
            let zipped = std::fs::read(fetched).map_err(placed)?;
            let files = broidy_engine::io::zip::unzip(&zipped).map_err(|_| Failure::Damaged)?;
            let theirs = (files.iter())
                .find(|file| file.name == "Broidy.exe" || file.name.ends_with("/Broidy.exe"))
                .ok_or(Failure::Damaged)?;
            let new = program.with_file_name(format!(".broidy-update-{}", std::process::id()));
            std::fs::write(&new, &theirs.bytes).map_err(placed)?;
            swap(&new, program, &aside_of(program)).inspect_err(|_| {
                let _ = std::fs::remove_file(&new);
            })?;
            Ok(Restart::Run(program.clone()))
        }
        Copy::LinuxFile(program) => {
            let around = program.parent().ok_or(Failure::Damaged)?;
            let room = room_beside(around, "update")?;
            let put = linux_file(program, fetched, &room);
            let _ = std::fs::remove_dir_all(&room);
            put.map(|()| Restart::Run(program.clone()))
        }
        // (The installer does the rest, once this copy is closed.)
        Copy::Installed(_) => Ok(Restart::Setup(fetched.to_path_buf())),
        Copy::Store | Copy::Elsewhere => Err(Failure::Damaged),
    }
}

/// The app in a release's zip, unpacked in `room` (beside the app, so
/// it's moved, not copied), checked to be signed as this one is, and
/// put where this one is.
fn mac_app(app: &Path, zipped: &Path, room: &Path) -> Result<(), Failure> {
    let unpacked = run(
        "/usr/bin/ditto",
        &["-x".as_ref(), "-k".as_ref(), zipped.as_os_str(), room.as_os_str()],
    );
    let new = room.join("Broidy.app");
    if !unpacked.is_some_and(|(went, _)| went) || !new.join("Contents/MacOS/Broidy").is_file() {
        return Err(Failure::Damaged);
    }
    // Signed, with nothing in it changed since; and by who signed this
    // one, where someone did.
    let whole = run(
        "/usr/bin/codesign",
        &[
            "--verify".as_ref(),
            "--deep".as_ref(),
            "--strict".as_ref(),
            new.as_os_str(),
        ],
    );
    if !whole.is_some_and(|(went, _)| went) {
        return Err(Failure::NotSigned);
    }
    if let Some(ours) = signed_by(app)
        && signed_by(&new).as_deref() != Some(ours.as_str())
    {
        return Err(Failure::NotSigned);
    }
    let aside = room.join("Broidy-before.app");
    swap(&new, app, &aside)
}

/// The program in a release's Linux file, unpacked in `room` (beside
/// the program) and put where this one is.
fn linux_file(program: &Path, packed: &Path, room: &Path) -> Result<(), Failure> {
    let unpacked = run(
        "tar",
        &["-xzf".as_ref(), packed.as_os_str(), "-C".as_ref(), room.as_os_str()],
    );
    if !unpacked.is_some_and(|(went, _)| went) {
        return Err(Failure::Damaged);
    }
    // (In the one folder the file holds.)
    let new = (std::fs::read_dir(room).map_err(placed)?)
        .filter_map(|inside| Some(inside.ok()?.path().join("broidy")))
        .find(|program| program.is_file())
        .ok_or(Failure::Damaged)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(placed)?;
    }
    swap(&new, program, &room.join("broidy-before"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A file with something in it, its folders made.
    fn file(at: &Path, holds: &str) -> PathBuf {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, holds).unwrap();
        at.to_path_buf()
    }

    fn listed(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            url: format!("{DOWNLOADS}v9.9.9/{name}"),
            size: 0,
            sha256: None,
        }
    }

    #[test]
    fn a_copy_is_told_by_where_its_program_is() {
        let folder = folder("copies");
        // A Mac's app, where its folder can be written in.
        let app = folder.join("Applications/Broidy.app");
        let program = file(&app.join("Contents/MacOS/Broidy"), "program");
        assert_eq!(Copy::at(&program, System::Mac), Copy::MacApp(app));
        // Not a program outside an app, nor an app the system runs from
        // a place of its own.
        let bare = file(&folder.join("bin/Broidy"), "program");
        assert_eq!(Copy::at(&bare, System::Mac), Copy::Elsewhere);
        let moved = file(
            &folder.join("AppTranslocation/1234/d/Broidy.app/Contents/MacOS/Broidy"),
            "program",
        );
        assert_eq!(Copy::at(&moved, System::Mac), Copy::Elsewhere);

        // On Windows: the installer's, by its uninstaller; the zip's;
        // and the store's, by the folder the store keeps its apps in.
        let installed = file(&folder.join("Programs/Broidy/Broidy.exe"), "program");
        assert_eq!(
            Copy::at(&installed, System::Windows),
            Copy::WindowsFile(installed.clone())
        );
        file(&folder.join("Programs/Broidy/unins000.exe"), "uninstaller");
        assert_eq!(Copy::at(&installed, System::Windows), Copy::Installed(installed));
        let stores = file(
            &folder.join("WindowsApps/AndrMonteiro.Broidy_1.2.0.0_x64/Broidy.exe"),
            "p",
        );
        assert_eq!(Copy::at(&stores, System::Windows), Copy::Store);

        // On Linux, the program where it is.
        let linux = file(&folder.join("local/bin/broidy"), "program");
        assert_eq!(Copy::at(&linux, System::Linux), Copy::LinuxFile(linux));

        // As it's built, nothing's put over it on any system; nor where
        // there's no such folder to write in.
        let built = file(&folder.join("broidy/target/release/Broidy"), "program");
        for system in [System::Mac, System::Windows, System::Linux] {
            assert_eq!(Copy::at(&built, system), Copy::Elsewhere, "{system:?}");
        }
        let nowhere = folder.join("none-such/broidy");
        assert_eq!(Copy::at(&nowhere, System::Linux), Copy::Elsewhere);
        assert_eq!(Copy::at(&nowhere, System::Windows), Copy::Elsewhere);
        // (The tests are run as they're built.)
        assert_eq!(Copy::of_this(), Copy::Elsewhere);
        // Nothing's left of the trials.
        assert_eq!(std::fs::read_dir(folder.join("local/bin")).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn each_copy_takes_its_own_file_of_a_release() {
        let files: Vec<Asset> = [
            "broidy-9.9.9-linux-x86_64.tar.gz",
            "broidy-9.9.9-linux-aarch64.tar.gz",
            "Broidy-9.9.9-macos.dmg",
            "Broidy-9.9.9-macos.zip",
            "Broidy-9.9.9-windows-x64-setup.exe",
            "Broidy-9.9.9-windows-x64.zip",
        ]
        .map(listed)
        .to_vec();
        let at = PathBuf::from("Broidy");
        let named = |copy: Copy| copy.file("9.9.9", &files).map(|file| file.name.clone());
        assert_eq!(
            named(Copy::MacApp(at.clone())).as_deref(),
            Some("Broidy-9.9.9-macos.zip")
        );
        assert_eq!(
            named(Copy::Installed(at.clone())).as_deref(),
            Some("Broidy-9.9.9-windows-x64-setup.exe")
        );
        assert_eq!(
            named(Copy::WindowsFile(at.clone())).as_deref(),
            Some("Broidy-9.9.9-windows-x64.zip")
        );
        let linux = format!("broidy-9.9.9-linux-{}.tar.gz", std::env::consts::ARCH);
        assert_eq!(named(Copy::LinuxFile(at.clone())), Some(linux));
        assert_eq!((named(Copy::Store), named(Copy::Elsewhere)), (None, None));
        // None of a release that hasn't the file, nor of another version's.
        assert_eq!(Copy::MacApp(at.clone()).file("9.9.9", &files[..3]), None);
        assert_eq!(Copy::MacApp(at).file("9.9.8", &files), None);
    }

    #[test]
    fn whats_fetched_is_counted_summed_and_checked_against_the_release() {
        let folder = folder("fetched");
        let into = folder.join("fetched");
        let progress = Progress::default();
        // (The check sum is the one every SHA-256 gives of "abc".)
        let sum = pour(&mut &b"abc"[..], &into, &progress).unwrap();
        assert_eq!(sum, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(std::fs::read(&into).unwrap(), b"abc");
        assert_eq!(progress.come.load(Ordering::Relaxed), 3);
        let mut theirs = listed("Broidy-9.9.9-macos.zip");
        (theirs.size, theirs.sha256) = (3, Some(sum.to_uppercase()));
        assert_eq!(check(&theirs, &into, &sum), Ok(()));
        // Without a check sum to go by, its size is.
        theirs.sha256 = None;
        assert_eq!(check(&theirs, &into, &sum), Ok(()));
        theirs.size = 4;
        assert_eq!(check(&theirs, &into, &sum), Err(Failure::Damaged));
        (theirs.size, theirs.sha256) = (3, Some("00".repeat(32)));
        assert_eq!(check(&theirs, &into, &sum), Err(Failure::Damaged));
        // Given up, it stops; and nothing's fetched from anywhere but
        // the repository's releases.
        progress.stop.store(true, Ordering::Relaxed);
        assert_eq!(pour(&mut &b"abc"[..], &into, &progress), Err(Failure::Stopped));
        let mut elsewhere = listed("Broidy-9.9.9-macos.zip");
        elsewhere.url = "https://example.com/Broidy-9.9.9-macos.zip".to_string();
        assert_eq!(fetch(&elsewhere, &into, &Progress::default()), Err(Failure::Unreached));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_program_in_the_windows_zip_takes_the_place_of_the_one_there() {
        use broidy_engine::io::zip::{Filed, zip};
        let folder = folder("windows-file");
        let program = file(&folder.join("Broidy/Broidy.exe"), "the one before");
        let license = file(&folder.join("Broidy/licenses/LICENSE"), "theirs");
        let filed = |name: &str, holds: &str| Filed {
            name: name.to_string(),
            bytes: holds.as_bytes().to_vec(),
        };
        let fetched = folder.join("Broidy-9.9.9-windows-x64.zip");
        let newer = [
            filed("Broidy-9.9.9-windows-x64/licenses/LICENSE", "theirs, newer"),
            filed("Broidy-9.9.9-windows-x64/Broidy.exe", "the newer one"),
        ];
        std::fs::write(&fetched, zip(&newer)).unwrap();
        let copy = Copy::WindowsFile(program.clone());
        assert_eq!(place(&copy, &fetched), Ok(Restart::Run(program.clone())));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        // The one before is beside it until the newer one starts
        // (Windows won't have a running program taken away), and
        // nothing else is touched.
        let aside = folder.join("Broidy/Broidy.exe.old");
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "the one before");
        assert_eq!(std::fs::read_to_string(&license).unwrap(), "theirs");
        assert_eq!(std::fs::read_dir(folder.join("Broidy")).unwrap().count(), 3);

        // A zip without the program, or what's no zip, changes nothing.
        std::fs::write(&fetched, zip(&newer[..1])).unwrap();
        assert_eq!(place(&copy, &fetched), Err(Failure::Damaged));
        std::fs::write(&fetched, "<html>not found</html>").unwrap();
        assert_eq!(place(&copy, &fetched), Err(Failure::Damaged));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        assert_eq!(std::fs::read_dir(folder.join("Broidy")).unwrap().count(), 3);
        // And the installer's copy is left to the installer, which is
        // run as it was fetched.
        let installer = folder.join("Broidy-9.9.9-windows-x64-setup.exe");
        assert_eq!(
            place(&Copy::Installed(program.clone()), &installer),
            Ok(Restart::Setup(installer))
        );
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_program_in_the_linux_file_takes_the_place_of_the_one_there() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = folder("linux-file");
        let program = file(&folder.join("bin/broidy"), "the one before");
        let packed = |holds: Option<&str>| {
            let inside = folder.join("made/broidy-9.9.9-linux-x86_64");
            let _ = std::fs::remove_dir_all(folder.join("made"));
            file(&inside.join("README.txt"), "Broidy for Linux");
            if let Some(holds) = holds {
                file(&inside.join("broidy"), holds);
            }
            let fetched = folder.join("broidy-9.9.9-linux-x86_64.tar.gz");
            let made = Command::new("tar")
                .args(["-czf".as_ref(), fetched.as_os_str(), "-C".as_ref()])
                .arg(folder.join("made"))
                .arg("broidy-9.9.9-linux-x86_64")
                .status();
            assert!(made.unwrap().success());
            fetched
        };
        let copy = Copy::LinuxFile(program.clone());
        assert_eq!(
            place(&copy, &packed(Some("the newer one"))),
            Ok(Restart::Run(program.clone()))
        );
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        // It can be run, and nothing's left beside it.
        assert_eq!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o777, 0o755);
        assert_eq!(std::fs::read_dir(folder.join("bin")).unwrap().count(), 1);
        // A file without the program, or what's no such file, changes nothing.
        assert_eq!(place(&copy, &packed(None)), Err(Failure::Damaged));
        let junk = file(&folder.join("junk.tar.gz"), "<html>not found</html>");
        assert_eq!(place(&copy, &junk), Err(Failure::Damaged));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        assert_eq!(std::fs::read_dir(folder.join("bin")).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// An app like Broidy's in a folder, signed by no one, saying it's
    /// some version: a program of the system's stands in for the app's.
    #[cfg(target_os = "macos")]
    fn app_made(around: &Path, version: &str) -> PathBuf {
        let app = around.join("Broidy.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/Broidy")).unwrap();
        let about = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>CFBundleExecutable</key><string>Broidy</string>\
             <key>CFBundleIdentifier</key><string>app.broidy.test</string>\
             <key>CFBundleShortVersionString</key><string>{version}</string>\
             </dict></plist>\n"
        );
        std::fs::write(app.join("Contents/Info.plist"), about).unwrap();
        let signed = Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&app)
            .output()
            .unwrap();
        assert!(signed.status.success(), "{}", String::from_utf8_lossy(&signed.stderr));
        app
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_app_in_the_macs_zip_takes_the_place_of_the_one_there_if_its_signed() {
        let folder = folder("mac-app");
        let app = app_made(&folder.join("Applications"), "1.0.0");
        let says = |app: &Path, version: &str| {
            let about = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
            about.contains(&format!("<string>{version}</string>"))
        };
        let zipped = |app: &Path, name: &str| {
            let fetched = folder.join(name);
            let made = Command::new("/usr/bin/ditto")
                .args(["-c", "-k", "--keepParent"])
                .args([app, fetched.as_path()])
                .status();
            assert!(made.unwrap().success());
            fetched
        };
        let newer = app_made(&folder.join("made"), "9.9.9");
        let copy = Copy::MacApp(app.clone());
        assert_eq!(
            place(&copy, &zipped(&newer, "newer.zip")),
            Ok(Restart::Open(app.clone()))
        );
        assert!(says(&app, "9.9.9"));
        // Nothing's left beside it: not the one before, nor the room
        // the newer one was unpacked in.
        assert_eq!(std::fs::read_dir(folder.join("Applications")).unwrap().count(), 1);

        // One with something in it changed since it was signed isn't
        // put there, nor one that isn't signed at all, nor what's no
        // app: the one there stays.
        let changed = app_made(&folder.join("changed"), "9.9.10");
        std::fs::write(changed.join("Contents/Info.plist"), "<plist/>").unwrap();
        assert_eq!(place(&copy, &zipped(&changed, "changed.zip")), Err(Failure::NotSigned));
        let unsigned = app_made(&folder.join("unsigned"), "9.9.11");
        std::fs::remove_dir_all(unsigned.join("Contents/_CodeSignature")).unwrap();
        std::fs::copy("/bin/echo", unsigned.join("Contents/MacOS/Broidy")).unwrap();
        assert_eq!(
            place(&copy, &zipped(&unsigned, "unsigned.zip")),
            Err(Failure::NotSigned)
        );
        let junk = file(&folder.join("junk.zip"), "<html>not found</html>");
        assert_eq!(place(&copy, &junk), Err(Failure::Damaged));
        assert!(says(&app, "9.9.9"));
        assert_eq!(std::fs::read_dir(folder.join("Applications")).unwrap().count(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_team_that_signed_an_app_is_read_from_what_codesign_says() {
        let said = "Executable=/Applications/Broidy.app/Contents/MacOS/Broidy\nIdentifier=app.broidy.desktop\n\
                    Authority=Developer ID Application: Someone (ABCDE12345)\nTeamIdentifier=ABCDE12345\nSealed Resources version=2";
        assert_eq!(team(said).as_deref(), Some("ABCDE12345"));
        // Signed by no one, or not at all.
        assert_eq!(
            team("Identifier=Broidy\nSignature=adhoc\nTeamIdentifier=not set\n"),
            None
        );
        assert_eq!(team("Broidy.app: code object is not signed at all"), None);
    }

    #[test]
    fn a_program_moved_aside_is_put_back_where_the_new_one_cant_be_placed() {
        let folder = folder("swap");
        let program = file(&folder.join("broidy"), "the one before");
        let aside = folder.join("broidy.old");
        assert_eq!(aside_of(&program), aside);
        // (Nothing to put there.)
        assert!(matches!(
            swap(&folder.join("none-such"), &program, &aside),
            Err(Failure::NotPlaced(_))
        ));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the one before");
        assert!(!aside.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_installer_is_run_without_its_questions_and_starts_the_app_again() {
        assert_eq!(
            SETUP_ASKS,
            ["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/RELAUNCH=1"]
        );
        // (The installer's script is what reads the last of them.)
        let script = include_str!("../windows/installer.iss");
        assert!(
            script.contains("{param:RELAUNCH"),
            "the installer starts the app again when asked"
        );
        // (And the Release workflow runs it so, over what it installed,
        // on a Windows of its own.)
        let tried = SETUP_ASKS.map(|ask| format!("'{ask}'")).join(", ");
        assert!(
            include_str!("../../.github/workflows/release.yml").contains(&tried),
            "the workflow tries the installer as the app runs it"
        );
    }
}
