//! A newer version put in this one's place: its file fetched from the
//! release, checked against what the release says of it, and put where
//! this copy of the app is, the way this copy came to be there. The one
//! before is kept beside it until the newer one has started, and put
//! back where it doesn't ([`watching`]).

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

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

    /// Where this copy is: a Mac's app, or the program. None, for the
    /// store's and one nothing's put over.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Copy::MacApp(at) | Copy::Installed(at) | Copy::WindowsFile(at) | Copy::LinuxFile(at) => Some(at),
            Copy::Store | Copy::Elsewhere => None,
        }
    }

    /// Whether a newer version's file is fetched for this copy, to be
    /// put in its place: not the store's, which the store updates, nor
    /// one that's shown the release's page.
    pub fn updates_itself(&self) -> bool {
        !matches!(self, Copy::Store | Copy::Elsewhere)
    }

    /// Where the version before is kept once a newer one is put in this
    /// copy's place, until the newer one has started ([`settle`]), to be
    /// put back where it doesn't ([`watching`]): beside it, a Mac's app
    /// in a folder of its own (`.broidy-before`), a program by its name
    /// (`Broidy.exe.old`). None, where nothing's kept: the installer's
    /// copy, which its installer puts the newer one over and keeps
    /// nothing of, the store's, and one nothing's put over.
    pub fn kept_before(&self) -> Option<PathBuf> {
        match self {
            Copy::MacApp(app) => Some(app.parent()?.join(BEFORE).join(app.file_name()?)),
            Copy::WindowsFile(program) | Copy::LinuxFile(program) => Some(aside_of(program)),
            Copy::Installed(_) | Copy::Store | Copy::Elsewhere => None,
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
    /// The designs open couldn't be kept for the newer version to open
    /// again, with why: the version before was put back.
    Unkept(String),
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

/// The check sum of a file on the disk (SHA-256, in hex). None, where it
/// can't be read.
pub fn summed(file: &Path) -> Option<String> {
    let mut read = std::fs::File::open(file).ok()?;
    let mut sum = Sha256::new();
    std::io::copy(&mut read, &mut sum).ok()?;
    Some(hex(&sum.finalize()))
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
    /// A Mac's app or a program, watched as it starts by the version
    /// before (run from where it's kept): put back and started where
    /// the newer one doesn't say it started in time ([`watching`]).
    Watched(Watch),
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
        Restart::Watched(watch) => return watched(watch).map_err(|why| why.to_string()),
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

/// Starts what watches the newer version start: the version before,
/// run from where it's kept with [`WATCHES`] and the marks' folder,
/// what it's to watch written beside them and the newer version waited
/// for. It waits for this one to close first: what it reads is given
/// it by this one, whose end of it is shut as it closes (on every
/// system, whatever way it closes).
fn watched(watch: &Watch) -> std::io::Result<()> {
    let marks = Marks(watch.marks.clone());
    marks.tell(watch)?;
    marks.wait_for(&watch.version)?;
    let program = match watch.app {
        true => watch.before.join(MAC_PROGRAM),
        false => watch.before.clone(),
    };
    let mut asked = Command::new(program);
    asked.arg(WATCHES).arg(&watch.marks);
    asked
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    unseen(&mut asked);
    match asked.spawn() {
        Ok(mut watching) => {
            // (Held until this one closes, and shut then.)
            std::mem::forget(watching.stdin.take());
            Ok(())
        }
        Err(why) => {
            marks.claim();
            Err(why)
        }
    }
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

/// Takes a file away, or a folder (a Mac's app) and all that's in it.
fn remove(at: &Path) {
    match std::fs::symlink_metadata(at) {
        Ok(there) if there.is_dir() => {
            let _ = std::fs::remove_dir_all(at);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(at);
        }
        Err(_) => {}
    }
}

/// The folder a Mac's app before is kept in, beside it.
const BEFORE: &str = ".broidy-before";

/// The program inside a Mac's app.
const MAC_PROGRAM: &str = "Contents/MacOS/Broidy";

/// Takes away the folder a Mac's app before was kept in, once there's
/// nothing in it ([`Copy::kept_before`]).
fn empty_before(kept: &Path) {
    if let Some(folder) = kept
        .parent()
        .filter(|folder| folder.file_name().is_some_and(|name| name == BEFORE))
    {
        let _ = std::fs::remove_dir(folder);
    }
}

/// Puts a file (or a Mac's app) where another is, the other kept aside:
/// put back where the new one can't be. (A program that's running can
/// be moved aside, on every system, where it can't be written over.)
fn swap(new: &Path, over: &Path, aside: &Path) -> Result<(), Failure> {
    remove(aside);
    if let Some(folder) = aside.parent() {
        std::fs::create_dir_all(folder).map_err(placed)?;
    }
    let moved = std::fs::rename(over, aside).map_err(placed);
    let put = moved.and_then(|()| {
        std::fs::rename(new, over).map_err(|why| {
            let _ = std::fs::rename(aside, over);
            placed(why)
        })
    });
    if put.is_err() {
        empty_before(aside);
    }
    put
}

/// Where a program moved aside for a newer one is kept: beside it, by
/// its name.
fn aside_of(program: &Path) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_owned();
    name.push(".old");
    program.with_file_name(name)
}

/// Where a newer version is moved as the one before is put back in its
/// place, to be taken away: beside it, by its name.
fn newer_of(at: &Path) -> PathBuf {
    let mut name = at.file_name().unwrap_or_default().to_owned();
    name.push(".newer");
    at.with_file_name(name)
}

/// Takes away what an update left beside this copy, once this version
/// has started ([`settle`]): the version before, kept since this one
/// was put in its place ([`Copy::kept_before`]), and a newer one taken
/// away as the one before was put back where Windows wouldn't have it
/// taken away then (it was still running).
pub fn tidy(copy: &Copy) {
    let Some(kept) = copy.kept_before() else {
        return;
    };
    remove(&kept);
    empty_before(&kept);
    if let Some(at) = copy.path() {
        remove(&newer_of(at));
    }
}

/// Puts the version before back where a newer one was put in its place
/// (`before`, where it was kept: [`Copy::kept_before`]), the newer one
/// at `at` taken away: where the newer one couldn't be started, or
/// didn't start. Where nothing's kept, or it can't be put back, the
/// newer one stays, and why is said.
pub fn put_back(at: &Path, before: &Path) -> Result<(), Failure> {
    if std::fs::symlink_metadata(before).is_err() {
        return Err(Failure::NotPlaced(format!("{} isn't there", before.display())));
    }
    let newer = newer_of(at);
    remove(&newer);
    let moved = std::fs::rename(at, &newer).is_ok();
    if let Err(why) = std::fs::rename(before, at) {
        if moved {
            let _ = std::fs::rename(&newer, at);
        }
        return Err(placed(why));
    }
    remove(&newer);
    empty_before(before);
    Ok(())
}

/// Puts a release's file, fetched and checked, where this copy is:
/// how the newer version is to be started. The one before is kept
/// beside it ([`Copy::kept_before`]) until the newer one has started.
/// This copy is as it was wherever that fails.
pub fn place(copy: &Copy, fetched: &Path) -> Result<Restart, Failure> {
    let kept = || copy.kept_before().ok_or(Failure::Damaged);
    match copy {
        Copy::MacApp(app) => {
            let around = app.parent().ok_or(Failure::Damaged)?;
            let room = room_beside(around, "update")?;
            let put = unpacked_app(app, fetched, &room).and_then(|new| swap(&new, app, &kept()?));
            let _ = std::fs::remove_dir_all(&room);
            put.map(|()| Restart::Open(app.clone()))
        }
        Copy::WindowsFile(program) => {
            let theirs = windows_program(fetched)?;
            let new = program.with_file_name(format!(".broidy-update-{}", std::process::id()));
            std::fs::write(&new, theirs).map_err(placed)?;
            swap(&new, program, &kept()?).inspect_err(|_| {
                let _ = std::fs::remove_file(&new);
            })?;
            Ok(Restart::Run(program.clone()))
        }
        Copy::LinuxFile(program) => {
            let around = program.parent().ok_or(Failure::Damaged)?;
            let room = room_beside(around, "update")?;
            let put = unpacked_program(fetched, &room).and_then(|new| swap(&new, program, &kept()?));
            let _ = std::fs::remove_dir_all(&room);
            put.map(|()| Restart::Run(program.clone()))
        }
        // (The installer does the rest, once this copy is closed.)
        Copy::Installed(_) => Ok(Restart::Setup(fetched.to_path_buf())),
        Copy::Store | Copy::Elsewhere => Err(Failure::Damaged),
    }
}

/// Whether a release's file, fetched and checked by its size and sum,
/// holds what takes this copy's place as [`place`] would find it, with
/// nothing put anywhere: a Mac's app signed as this one is, the program
/// in the Windows zip or in the Linux file. What's unpacked to look
/// into it is unpacked in `room`, which is taken away after. The
/// installer is run as it came: nothing in it is looked into.
pub fn verify(copy: &Copy, fetched: &Path, room: &Path) -> Result<(), Failure> {
    let looked = |into: &dyn Fn(&Path) -> Result<(), Failure>| {
        let _ = std::fs::remove_dir_all(room);
        let found = std::fs::create_dir_all(room).map_err(placed).and_then(|()| into(room));
        let _ = std::fs::remove_dir_all(room);
        found
    };
    match copy {
        Copy::MacApp(app) => looked(&|room| unpacked_app(app, fetched, room).map(|_| ())),
        Copy::WindowsFile(_) => windows_program(fetched).map(|_| ()),
        Copy::LinuxFile(_) => looked(&|room| unpacked_program(fetched, room).map(|_| ())),
        Copy::Installed(_) => Ok(()),
        Copy::Store | Copy::Elsewhere => Err(Failure::Damaged),
    }
}

/// The program in a release's Windows zip.
fn windows_program(zipped: &Path) -> Result<Vec<u8>, Failure> {
    let zipped = std::fs::read(zipped).map_err(placed)?;
    let files = broidy_engine::io::zip::unzip(&zipped).map_err(|_| Failure::Damaged)?;
    (files.into_iter())
        .find(|file| file.name == "Broidy.exe" || file.name.ends_with("/Broidy.exe"))
        .map(|file| file.bytes)
        .ok_or(Failure::Damaged)
}

/// The app in a release's zip, unpacked in `room` (beside the app where
/// it's to be put there, so it's moved, not copied) and checked to be
/// signed as this one is: where it is.
fn unpacked_app(app: &Path, zipped: &Path, room: &Path) -> Result<PathBuf, Failure> {
    let unpacked = run(
        "/usr/bin/ditto",
        &["-x".as_ref(), "-k".as_ref(), zipped.as_os_str(), room.as_os_str()],
    );
    let new = room.join("Broidy.app");
    if !unpacked.is_some_and(|(went, _)| went) || !new.join(MAC_PROGRAM).is_file() {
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
    Ok(new)
}

/// The program in a release's Linux file, unpacked in `room` (beside
/// the program where it's to be put there): where it is, ready to run.
fn unpacked_program(packed: &Path, room: &Path) -> Result<PathBuf, Failure> {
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
    Ok(new)
}

/// The folder of the app's own (beside its settings, `update`) where an
/// update keeps what's to outlast the app closing for the newer version:
/// the designs that were open ([`crate::relaunch`]), and the marks the
/// version before and the newer one tell each other by, each a file of
/// a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marks(pub PathBuf);

impl Marks {
    /// The mark the version before leaves for the newer one, with its
    /// number: taken away by the newer one as it says it started
    /// ([`Marks::claim`]), or given up on by what watches it
    /// ([`Marks::give_up`]). Whichever is first has it; the other can't.
    fn waiting(&self) -> PathBuf {
        self.0.join("waiting")
    }

    /// The newer version given up on, by its number: for the one before,
    /// put back, to say.
    fn given_up_mark(&self) -> PathBuf {
        self.0.join("given-up")
    }

    /// A version that didn't start, once that's been said: it isn't
    /// downloaded by itself again.
    fn failed_mark(&self) -> PathBuf {
        self.0.join("failed")
    }

    /// What's to be watched as the newer version starts ([`Watch`]).
    fn told_mark(&self) -> PathBuf {
        self.0.join("watch.json")
    }

    /// Where the designs that were open are kept for the newer version.
    pub fn designs(&self) -> PathBuf {
        self.0.join("designs")
    }

    /// The newer version, of this number, is to say it started.
    pub fn wait_for(&self, version: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.0)?;
        let _ = std::fs::remove_file(self.given_up_mark());
        crate::files::write_whole(&self.waiting(), version.as_bytes())
    }

    /// Whether a newer version is waited for, to say it started.
    pub fn waited_for(&self) -> bool {
        self.waiting().is_file()
    }

    /// The newer version says it started, taking the mark away: whether
    /// it was waited for, and not given up on.
    pub fn claim(&self) -> bool {
        std::fs::remove_file(self.waiting()).is_ok()
    }

    /// The newer version is given up on: whether it hadn't said it
    /// started. Which it was is left for the one before to say.
    pub fn give_up(&self) -> bool {
        std::fs::rename(self.waiting(), self.given_up_mark()).is_ok()
    }

    /// The newer version that was given up on, until it's been said.
    pub fn given_up(&self) -> Option<String> {
        word_in(&self.given_up_mark())
    }

    /// The version that didn't start, once that was said.
    pub fn failed(&self) -> Option<String> {
        word_in(&self.failed_mark())
    }

    /// Writes down what's to be watched as the newer version starts.
    pub fn tell(&self, watch: &Watch) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.0)?;
        let told = serde_json::to_string_pretty(watch).map_err(std::io::Error::other)?;
        crate::files::write_whole(&self.told_mark(), told.as_bytes())
    }

    /// What's to be watched as the newer version starts, as it was
    /// written down.
    pub fn told(&self) -> Option<Watch> {
        serde_json::from_str(&std::fs::read_to_string(self.told_mark()).ok()?).ok()
    }
}

/// What a file of a word says.
fn word_in(file: &Path) -> Option<String> {
    let said = std::fs::read_to_string(file).ok()?;
    Some(said.trim().to_string()).filter(|said| !said.is_empty())
}

/// What became of an update, as a version starts ([`settle`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settled {
    /// No newer version was waited for: started as ever.
    AsEver,
    /// This is the newer version waited for: it said it started, and the
    /// one before is taken away.
    Started,
    /// This is the version before, put back where the newer one, of this
    /// number, didn't start: to be said, once.
    PutBack(String),
    /// This is the newer version, given up on before it said it started:
    /// the one before is back, and this one is to close at once.
    GivenUp,
}

/// Says that this version started, as its window is first drawn, where
/// it's the newer one waited for; and sees to what an update left: the
/// version before is taken away once the newer one has started, or at
/// a start as ever (where it couldn't be then); a newer version put back
/// is remembered as one that didn't start. `marks`: none, where the app
/// has no folder of its own (its settings are kept nowhere).
pub fn settle(marks: Option<&Marks>, copy: &Copy, version: &str) -> Settled {
    let settled = match marks {
        Some(marks) if marks.claim() => Settled::Started,
        Some(marks) => match marks.given_up() {
            Some(newer) if newer == version => Settled::GivenUp,
            Some(newer) => {
                let _ = std::fs::rename(marks.given_up_mark(), marks.failed_mark());
                Settled::PutBack(newer)
            }
            None => Settled::AsEver,
        },
        None => Settled::AsEver,
    };
    if let (Some(marks), Settled::Started | Settled::PutBack(_)) = (marks, &settled) {
        let _ = std::fs::remove_file(marks.told_mark());
    }
    match &settled {
        Settled::Started => {
            if let Some(marks) = marks {
                let _ = std::fs::remove_file(marks.failed_mark());
            }
            tidy_soon(copy);
        }
        Settled::AsEver => tidy(copy),
        Settled::PutBack(_) | Settled::GivenUp => {}
    }
    settled
}

/// Takes away what an update left ([`tidy`]); and where the version
/// before is still there (on Windows, what watched this one start runs
/// from it, until it sees it has), tries again off to the side for a
/// while. Whatever's left then goes at the next start.
fn tidy_soon(copy: &Copy) {
    tidy(copy);
    let Some(kept) = copy
        .kept_before()
        .filter(|kept| std::fs::symlink_metadata(kept).is_ok())
    else {
        return;
    };
    let copy = copy.clone();
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(500));
            tidy(&copy);
            if std::fs::symlink_metadata(&kept).is_err() {
                return;
            }
        }
    });
}

/// How long a newer version has to say it started (its window drawn,
/// with the designs that were open in it), before the one before is
/// put back.
pub const WITHIN: Duration = Duration::from_secs(60);

/// What's watched as a newer version starts ([`watching`]): written
/// beside the marks, for the version before, run to watch, to read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watch {
    /// Where the newer version was put.
    pub at: PathBuf,
    /// It's a Mac's app: opened, not run.
    pub app: bool,
    /// Where the version before is kept ([`Copy::kept_before`]).
    pub before: PathBuf,
    /// The folder of the marks ([`Marks`]).
    pub marks: PathBuf,
    /// The newer version's number.
    pub version: String,
    /// How long it has to say it started.
    pub within: Duration,
}

/// What watching a newer version start came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Watched {
    /// It said it started.
    Started,
    /// It didn't, and the one before was put back and started.
    PutBack,
    /// It didn't, and the one before couldn't be put back: why.
    NotPutBack(String),
}

/// What the version before is run with to watch the newer one start
/// ([`watch`]): the folder of the marks follows it.
pub const WATCHES: &str = "--broidy-watch-update";

/// The folder of the marks, where the app is run to watch a newer
/// version start (with [`WATCHES`] and the folder); none, where it's run
/// as ever.
pub fn watched_from(args: impl IntoIterator<Item = std::ffi::OsString>) -> Option<PathBuf> {
    let mut args = args.into_iter().skip(1);
    if args.next()? != WATCHES {
        return None;
    }
    args.next().map(PathBuf::from)
}

/// Watches a newer version start, as the version before is run to (with
/// [`WATCHES`]): once the version that ran it has closed (what it gave
/// this one to read is shut then, however it closed), as the marks'
/// folder says ([`Marks::told`]), the system's own way ([`start`]).
pub fn watch(marks: &Path) {
    let Some(watch) = Marks(marks.to_path_buf()).told() else {
        return;
    };
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    watching(&watch, Duration::from_millis(200), &mut start);
}

/// Watches a newer version start, put where the version before was
/// (which is kept): it's started, and has [`Watch::within`] to say it
/// did, which it does by taking away the mark the one before left
/// ([`settle`]). Where it doesn't, ends before it does, or can't be
/// started at all, it's given up on: stopped, taken away, and the one
/// before put back where it was and started, the mark saying which was
/// given up on for the one before to tell. `starts` starts a version
/// where it is (whether it's a Mac's app): the system's way ([`start`]),
/// or the tests'. It answers with the program it ran, where that's the
/// app itself, to be seen to end and to be stopped. What there is to
/// see is looked at every `tick`.
pub fn watching(
    watch: &Watch,
    tick: Duration,
    starts: &mut dyn FnMut(&Path, bool) -> std::io::Result<Option<std::process::Child>>,
) -> Watched {
    let marks = Marks(watch.marks.clone());
    let until = Instant::now() + watch.within;
    let mut started = starts(&watch.at, watch.app);
    loop {
        if !marks.waited_for() {
            return Watched::Started;
        }
        let ended = match &mut started {
            Ok(Some(program)) => program.try_wait().is_ok_and(|ended| ended.is_some()),
            Ok(None) => false,
            Err(_) => true,
        };
        if ended || Instant::now() >= until {
            break;
        }
        std::thread::sleep(tick);
    }
    // (It said it started after all, just now.)
    if !marks.give_up() {
        return Watched::Started;
    }
    match started {
        Ok(Some(mut program)) => {
            let _ = program.kill();
            let _ = program.wait();
        }
        Ok(None) if watch.app => stop_app(&watch.at),
        _ => {}
    }
    match put_back(&watch.at, &watch.before) {
        Ok(()) => {
            let _ = starts(&watch.at, watch.app);
            Watched::PutBack
        }
        Err(why) => Watched::NotPutBack(format!("{why:?}")),
    }
}

/// Starts a version where it is: a Mac's app opened as the system opens
/// one (another of it, where one is open still); a program run.
pub fn start(at: &Path, app: bool) -> std::io::Result<Option<std::process::Child>> {
    if app {
        let opened = Command::new("/usr/bin/open").arg("-n").arg(at).status()?;
        return match opened.success() {
            true => Ok(None),
            false => Err(std::io::Error::other("the app couldn't be opened")),
        };
    }
    let mut asked = Command::new(at);
    asked
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    asked.spawn().map(Some)
}

/// Stops a Mac's app opened where it is, by its program's path, which
/// `open` started and nothing here can stop otherwise. (Not what
/// watches it, run from where the one before is kept.)
fn stop_app(app: &Path) {
    let program = app.join(MAC_PROGRAM).to_string_lossy().into_owned();
    // (Exactly that, every sign a pattern has taken as itself.)
    let exactly: String = (program.chars())
        .flat_map(|letter| {
            let sign = "\\^$.|?*+()[]{}".contains(letter);
            sign.then_some('\\').into_iter().chain([letter])
        })
        .collect();
    let _ = Command::new("/usr/bin/pkill").args(["-x", "-f", &exactly]).output();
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
        // What's in it is looked into first, with nothing put anywhere.
        let room = folder.join("looked-into");
        assert_eq!(verify(&copy, &fetched, &room), Ok(()));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the one before");
        assert_eq!(copy.kept_before(), Some(folder.join("Broidy/Broidy.exe.old")));
        assert_eq!(place(&copy, &fetched), Ok(Restart::Run(program.clone())));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        // The one before is beside it until the newer one starts
        // (Windows won't have a running program taken away), and
        // nothing else is touched.
        let aside = folder.join("Broidy/Broidy.exe.old");
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "the one before");
        assert_eq!(std::fs::read_to_string(&license).unwrap(), "theirs");
        assert_eq!(std::fs::read_dir(folder.join("Broidy")).unwrap().count(), 3);

        // A zip without the program, or what's no zip, changes nothing,
        // and is found out by looking into it.
        std::fs::write(&fetched, zip(&newer[..1])).unwrap();
        assert_eq!(verify(&copy, &fetched, &room), Err(Failure::Damaged));
        assert_eq!(place(&copy, &fetched), Err(Failure::Damaged));
        std::fs::write(&fetched, "<html>not found</html>").unwrap();
        assert_eq!(verify(&copy, &fetched, &room), Err(Failure::Damaged));
        assert_eq!(place(&copy, &fetched), Err(Failure::Damaged));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        assert_eq!(std::fs::read_dir(folder.join("Broidy")).unwrap().count(), 3);
        // And the installer's copy is left to the installer, which is
        // run as it was fetched.
        let installer = folder.join("Broidy-9.9.9-windows-x64-setup.exe");
        // (Nothing in it is looked into: it's run as it came, checked
        // by its size and sum alone; and nothing's kept of the one
        // before, which the installer puts the newer one over.)
        let installed = Copy::Installed(program.clone());
        assert_eq!(verify(&installed, &installer, &room), Ok(()));
        assert_eq!(installed.kept_before(), None);
        assert_eq!(place(&installed, &installer), Ok(Restart::Setup(installer)));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        // Nor is anything in place of the store's copy, or one that
        // isn't put over.
        for copy in [Copy::Store, Copy::Elsewhere] {
            assert_eq!(verify(&copy, &fetched, &room), Err(Failure::Damaged));
            assert_eq!(copy.kept_before(), None);
        }
        assert!(!room.exists());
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
        // What's in it is looked into first, with nothing put anywhere.
        let room = folder.join("looked-into");
        assert_eq!(verify(&copy, &packed(Some("the newer one")), &room), Ok(()));
        assert!(!room.exists());
        assert_eq!(std::fs::read_dir(folder.join("bin")).unwrap().count(), 1);
        assert_eq!(
            place(&copy, &packed(Some("the newer one"))),
            Ok(Restart::Run(program.clone()))
        );
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        // It can be run; and the one before is kept beside it, to be
        // put back where the newer one doesn't start, until it has.
        assert_eq!(std::fs::metadata(&program).unwrap().permissions().mode() & 0o777, 0o755);
        let kept = folder.join("bin/broidy.old");
        assert_eq!(copy.kept_before(), Some(kept.clone()));
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "the one before");
        assert_eq!(std::fs::read_dir(folder.join("bin")).unwrap().count(), 2);
        // A file without the program, or what's no such file, changes
        // nothing, and is found out by looking into it.
        assert_eq!(verify(&copy, &packed(None), &room), Err(Failure::Damaged));
        assert_eq!(place(&copy, &packed(None)), Err(Failure::Damaged));
        let junk = file(&folder.join("junk.tar.gz"), "<html>not found</html>");
        assert_eq!(verify(&copy, &junk, &room), Err(Failure::Damaged));
        assert_eq!(place(&copy, &junk), Err(Failure::Damaged));
        assert!(!room.exists());
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the newer one");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "the one before");
        assert_eq!(std::fs::read_dir(folder.join("bin")).unwrap().count(), 2);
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
        // What's in it is looked into first, unpacked in a room of its
        // own that's taken away after, with nothing put anywhere.
        let room = folder.join("looked-into");
        assert_eq!(verify(&copy, &zipped(&newer, "newer.zip"), &room), Ok(()));
        assert!(!room.exists() && says(&app, "1.0.0"));
        assert_eq!(std::fs::read_dir(folder.join("Applications")).unwrap().count(), 1);
        assert_eq!(
            place(&copy, &zipped(&newer, "newer.zip")),
            Ok(Restart::Open(app.clone()))
        );
        assert!(says(&app, "9.9.9"));
        // The one before is kept beside it, in a folder of its own, to
        // be put back where the newer one doesn't start, until it has;
        // nothing else is left there, not the room the newer one was
        // unpacked in.
        let kept = folder.join("Applications/.broidy-before/Broidy.app");
        assert_eq!(copy.kept_before(), Some(kept.clone()));
        assert!(says(&kept, "1.0.0"));
        assert_eq!(std::fs::read_dir(folder.join("Applications")).unwrap().count(), 2);

        // One with something in it changed since it was signed isn't
        // put there, nor one that isn't signed at all, nor what's no
        // app: the one there stays. Each is found out by looking into
        // it as well.
        let changed = app_made(&folder.join("changed"), "9.9.10");
        std::fs::write(changed.join("Contents/Info.plist"), "<plist/>").unwrap();
        assert_eq!(
            verify(&copy, &zipped(&changed, "changed.zip"), &room),
            Err(Failure::NotSigned)
        );
        assert_eq!(place(&copy, &zipped(&changed, "changed.zip")), Err(Failure::NotSigned));
        let unsigned = app_made(&folder.join("unsigned"), "9.9.11");
        std::fs::remove_dir_all(unsigned.join("Contents/_CodeSignature")).unwrap();
        std::fs::copy("/bin/echo", unsigned.join("Contents/MacOS/Broidy")).unwrap();
        assert_eq!(
            verify(&copy, &zipped(&unsigned, "unsigned.zip"), &room),
            Err(Failure::NotSigned)
        );
        assert_eq!(
            place(&copy, &zipped(&unsigned, "unsigned.zip")),
            Err(Failure::NotSigned)
        );
        let junk = file(&folder.join("junk.zip"), "<html>not found</html>");
        assert_eq!(verify(&copy, &junk, &room), Err(Failure::Damaged));
        assert_eq!(place(&copy, &junk), Err(Failure::Damaged));
        assert!(!room.exists());
        assert!(says(&app, "9.9.9") && says(&kept, "1.0.0"));
        assert_eq!(std::fs::read_dir(folder.join("Applications")).unwrap().count(), 2);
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

    /// A copy of each kind that keeps the one before, as it's left
    /// once a newer version is put in its place: the newer one where
    /// the copy is, saying "the newer one", and the one before where
    /// it's kept, saying "the one before". (A Mac's app is a folder,
    /// its program inside.)
    fn placed_in(folder: &Path) -> Vec<Copy> {
        let copies = [
            Copy::MacApp(folder.join("Applications/Broidy.app")),
            Copy::WindowsFile(folder.join("Broidy/Broidy.exe")),
            Copy::LinuxFile(folder.join("bin/broidy")),
        ];
        for copy in &copies {
            let (at, kept) = (copy.path().unwrap().to_path_buf(), copy.kept_before().unwrap());
            let _ = std::fs::remove_dir_all(at.parent().unwrap());
            match copy {
                Copy::MacApp(_) => {
                    file(&at.join("Contents/MacOS/Broidy"), "the newer one");
                    file(&kept.join("Contents/MacOS/Broidy"), "the one before");
                }
                _ => {
                    file(&at, "the newer one");
                    file(&kept, "the one before");
                }
            }
        }
        copies.to_vec()
    }

    /// What a copy's program says: a Mac's app's, inside it.
    fn says(copy: &Copy, at: &Path) -> Option<String> {
        let program = match copy {
            Copy::MacApp(_) => at.join("Contents/MacOS/Broidy"),
            _ => at.to_path_buf(),
        };
        std::fs::read_to_string(program).ok()
    }

    #[test]
    fn the_one_kept_before_is_taken_away_once_the_newer_one_has_started() {
        let folder = folder("tidy");
        for copy in placed_in(&folder) {
            let (at, kept) = (copy.path().unwrap().to_path_buf(), copy.kept_before().unwrap());
            tidy(&copy);
            assert!(!kept.exists(), "{copy:?}");
            assert_eq!(says(&copy, &at).as_deref(), Some("the newer one"), "{copy:?}");
            // Nothing's left beside it: not the Mac's folder it was kept in.
            assert_eq!(std::fs::read_dir(at.parent().unwrap()).unwrap().count(), 1, "{copy:?}");
            // (Nothing kept: nothing to do.)
            tidy(&copy);
        }
        // None's kept for the installer's copy, the store's, nor one
        // nothing's put over.
        let installed = file(&folder.join("Programs/Broidy/Broidy.exe"), "program");
        for copy in [Copy::Installed(installed.clone()), Copy::Store, Copy::Elsewhere] {
            assert_eq!(copy.kept_before(), None);
            tidy(&copy);
        }
        assert!(installed.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_one_before_is_put_back_and_the_newer_one_taken_away() {
        let folder = folder("put-back");
        for copy in placed_in(&folder) {
            let (at, kept) = (copy.path().unwrap().to_path_buf(), copy.kept_before().unwrap());
            assert_eq!(put_back(&at, &kept), Ok(()), "{copy:?}");
            assert_eq!(says(&copy, &at).as_deref(), Some("the one before"), "{copy:?}");
            // Nothing's left beside it, of the newer one or of where the
            // one before was kept.
            assert!(!kept.exists());
            assert_eq!(std::fs::read_dir(at.parent().unwrap()).unwrap().count(), 1, "{copy:?}");
            // With nothing kept, it can't be, and the one there stays.
            assert!(matches!(put_back(&at, &kept), Err(Failure::NotPlaced(_))), "{copy:?}");
            assert_eq!(says(&copy, &at).as_deref(), Some("the one before"), "{copy:?}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_newer_version_and_what_watches_it_cant_both_have_the_mark() {
        let marks = Marks(folder("marks").join("update"));
        // Nothing waited for: neither has it.
        assert!(!marks.waited_for() && !marks.claim() && !marks.give_up());
        marks.wait_for("9.9.9").unwrap();
        assert!(marks.waited_for());
        // The newer one says it started first: it's not given up on.
        assert!(marks.claim());
        assert!(!marks.waited_for() && !marks.give_up() && !marks.claim());
        assert_eq!(marks.given_up(), None);
        // Given up on first: the newer one can't say it started, and
        // which it was is kept.
        marks.wait_for("9.9.9").unwrap();
        assert!(marks.give_up());
        assert!(!marks.claim() && !marks.waited_for());
        assert_eq!(marks.given_up().as_deref(), Some("9.9.9"));
        // Waited for again, what was given up before is no more.
        marks.wait_for("9.9.10").unwrap();
        assert_eq!(marks.given_up(), None);
        std::fs::remove_dir_all(marks.0.parent().unwrap()).unwrap();
    }

    #[test]
    fn as_a_version_starts_it_says_it_started_and_sees_to_what_an_update_left() {
        let folder = folder("settle");
        let program = file(&folder.join("bin/broidy"), "this one");
        let kept = folder.join("bin/broidy.old");
        let copy = Copy::LinuxFile(program.clone());
        let marks = Marks(folder.join("update"));
        // Started as ever, nothing waited for: what an update left is
        // taken away; and so where there's no folder for the marks.
        file(&kept, "the one before");
        assert_eq!(settle(Some(&marks), &copy, "9.9.9"), Settled::AsEver);
        assert!(!kept.exists());
        file(&kept, "the one before");
        assert_eq!(settle(None, &copy, "9.9.9"), Settled::AsEver);
        assert!(!kept.exists());

        // The newer version, waited for: it says it started, the one
        // before is taken away, and a version that didn't start before
        // is forgotten.
        file(&kept, "the one before");
        file(&folder.join("update/failed"), "9.9.8");
        marks.wait_for("9.9.9").unwrap();
        assert_eq!(settle(Some(&marks), &copy, "9.9.9"), Settled::Started);
        assert!(!kept.exists() && !marks.waited_for());
        assert_eq!(marks.failed(), None);

        // The newer version given up on, starting too late: it's to
        // close, with nothing taken away or said.
        file(&kept, "the newer one, moved aside");
        marks.wait_for("9.9.9").unwrap();
        assert!(marks.give_up());
        assert_eq!(settle(Some(&marks), &copy, "9.9.9"), Settled::GivenUp);
        assert!(kept.exists());
        assert_eq!(marks.given_up().as_deref(), Some("9.9.9"));
        std::fs::remove_file(&kept).unwrap();

        // The one before, put back where the newer one didn't start:
        // it's told once, and the newer one is remembered as one that
        // didn't start, not to be downloaded by itself again.
        assert_eq!(
            settle(Some(&marks), &copy, "9.9.8"),
            Settled::PutBack("9.9.9".to_string())
        );
        assert_eq!(marks.given_up(), None);
        assert_eq!(marks.failed().as_deref(), Some("9.9.9"));
        assert_eq!(settle(Some(&marks), &copy, "9.9.8"), Settled::AsEver);
        assert_eq!(marks.failed().as_deref(), Some("9.9.9"));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "this one");
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// What watching each kind of copy is told: where the newer version
    /// is and where the one before is kept, the marks beside them.
    fn watching_over(copy: &Copy, folder: &Path, within: Duration) -> Watch {
        Watch {
            at: copy.path().unwrap().to_path_buf(),
            app: matches!(copy, Copy::MacApp(_)),
            before: copy.kept_before().unwrap(),
            marks: folder.join("update"),
            version: "9.9.9".to_string(),
            within,
        }
    }

    #[test]
    fn a_newer_version_that_says_it_started_is_left_where_it_is() {
        let folder = folder("watch-started");
        for copy in placed_in(&folder) {
            let watch = watching_over(&copy, &folder, Duration::from_secs(20));
            let marks = Marks(watch.marks.clone());
            marks.wait_for(&watch.version).unwrap();
            let mut started = Vec::new();
            // (Started, it says so: as the newer version does once its
            // window is drawn.)
            let watched = watching(&watch, Duration::from_millis(10), &mut |at, app| {
                started.push((at.to_path_buf(), app));
                assert!(marks.claim());
                Ok(None)
            });
            assert_eq!(watched, Watched::Started, "{copy:?}");
            assert_eq!(started, [(watch.at.clone(), watch.app)]);
            assert_eq!(says(&copy, &watch.at).as_deref(), Some("the newer one"));
            // The one before is still there: the newer one takes it away
            // ([`settle`]).
            assert_eq!(says(&copy, &watch.before).as_deref(), Some("the one before"));
            assert_eq!(marks.given_up(), None);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_one_before_is_put_back_and_started_where_the_newer_one_doesnt_say_it_started_in_time() {
        let folder = folder("watch-silent");
        for copy in placed_in(&folder) {
            let watch = watching_over(&copy, &folder, Duration::from_millis(200));
            let marks = Marks(watch.marks.clone());
            marks.wait_for(&watch.version).unwrap();
            let mut started = Vec::new();
            let watched = watching(&watch, Duration::from_millis(10), &mut |at, app| {
                started.push((at.to_path_buf(), app, says(&copy, at)));
                Ok(None)
            });
            assert_eq!(watched, Watched::PutBack, "{copy:?}");
            // The newer one started, then, put back, the one before, where
            // the newer one was.
            let (at, app) = (watch.at.clone(), watch.app);
            let newer = Some("the newer one".to_string());
            let before = Some("the one before".to_string());
            assert_eq!(started, [(at.clone(), app, newer), (at.clone(), app, before.clone())]);
            assert_eq!(says(&copy, &at), before);
            assert!(!watch.before.exists());
            assert_eq!(std::fs::read_dir(at.parent().unwrap()).unwrap().count(), 1, "{copy:?}");
            // Which was given up on is left for the one before to say.
            assert_eq!(marks.given_up().as_deref(), Some("9.9.9"));
            assert!(!marks.waited_for());
        }

        // Where the newer one couldn't even be started, it's given up on
        // at once; and where the one before isn't there to put back,
        // that's said, and the newer one stays.
        let copy = &placed_in(&folder)[2];
        let watch = watching_over(copy, &folder, Duration::from_secs(20));
        let marks = Marks(watch.marks.clone());
        marks.wait_for(&watch.version).unwrap();
        let begun = std::time::Instant::now();
        let watched = watching(&watch, Duration::from_millis(10), &mut |_, _| {
            Err(std::io::Error::other("not there"))
        });
        assert_eq!(watched, Watched::PutBack);
        assert!(begun.elapsed() < Duration::from_secs(5));
        marks.wait_for(&watch.version).unwrap();
        let watch = Watch {
            within: Duration::ZERO,
            ..watch
        };
        assert!(matches!(
            watching(&watch, Duration::from_millis(10), &mut |_, _| Ok(None)),
            Watched::NotPutBack(_)
        ));
        assert_eq!(says(copy, &watch.at).as_deref(), Some("the one before"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_newer_version_that_ends_without_saying_it_started_is_given_up_on_at_once() {
        let folder = folder("watch-ended");
        let copy = &placed_in(&folder)[2];
        let watch = watching_over(copy, &folder, Duration::from_secs(30));
        let marks = Marks(watch.marks.clone());
        marks.wait_for(&watch.version).unwrap();
        let begun = std::time::Instant::now();
        // (A program that ends at once, as one that can't start does.)
        let watched = watching(&watch, Duration::from_millis(10), &mut |_, _| {
            Command::new("/usr/bin/false").spawn().map(Some)
        });
        assert_eq!(watched, Watched::PutBack);
        assert!(begun.elapsed() < Duration::from_secs(10), "{:?}", begun.elapsed());
        assert_eq!(says(copy, &watch.at).as_deref(), Some("the one before"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_watches_the_newer_version_is_told_by_its_arguments_and_the_marks() {
        let asked = |args: &[&str]| watched_from(args.iter().map(std::ffi::OsString::from));
        assert_eq!(
            asked(&["Broidy", WATCHES, "/somewhere/update"]),
            Some(PathBuf::from("/somewhere/update"))
        );
        // Not the app started as ever, or with a file to open.
        assert_eq!(asked(&["Broidy"]), None);
        assert_eq!(asked(&["Broidy", "/designs/Rose.pes"]), None);
        assert_eq!(asked(&["Broidy", WATCHES]), None);
        // What it's to watch is written beside the marks, and read back
        // as it was.
        let folder = folder("watch-told");
        let watch = watching_over(&Copy::LinuxFile(folder.join("bin/broidy")), &folder, WITHIN);
        let marks = Marks(watch.marks.clone());
        assert_eq!(marks.told(), None);
        marks.tell(&watch).unwrap();
        assert_eq!(marks.told(), Some(watch));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
