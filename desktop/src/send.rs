//! Send to Machine: designs sent to an embroidery machine from the app,
//! over the network (see [`crate::wifi`]) or onto a USB drive, a stick
//! or a machine that shows as a drive on its cable (see
//! [`crate::drives`]). Several at once: the window lists the designs to
//! send, each written as the file the machine reads, and each says what
//! came of it.

use crate::document::{DESIGN_EXTENSION, Document};
use crate::document_panel::MachinePicker;
use crate::drives::{self, Drive, Drives};
use crate::export;
use crate::icons::{self, Icon};
use crate::machines::OwnMachine;
use crate::settings::Settings;
use crate::settings_window::field;
use crate::theme::{self, MEDIUM, SEMIBOLD, TILE};
use crate::unit::Unit;
use crate::widgets;
use crate::wifi::{self, Found, Memory, Network, NotSent};
use crate::words::words;
use broidy_engine::formats::{self, Format};
use broidy_engine::io;
use broidy_engine::machines::Machine;
use broidy_engine::model::Lock;
use broidy_engine::plan::StitchPlan;
use eframe::egui::{
    self, Align, CornerRadius, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// How wide the window's contents are; how tall a place to send to and
/// a design are in their lists; and how many designs show before the
/// list scrolls.
const WIDE: f32 = 560.0;
const PLACE: f32 = 44.0;
const ROW: f32 = 44.0;
const ROWS: f32 = 4.0;
/// The room the kind of file has beside the machine; and Eject, beside
/// a drive.
const KIND: f32 = 110.0;
/// How often it's seen whether a drive was plugged in or pulled out.
const WATCH: std::time::Duration = std::time::Duration::from_secs(1);

/// What designs are sent with: the computer's network, its drives and
/// the system's own dialog for files; or the tests'.
#[derive(Clone)]
pub struct Means {
    pub network: Arc<dyn Network>,
    pub drives: Arc<dyn Drives>,
    /// What asks for the files to add, starting in the folder given.
    pub files: fn(Option<&Path>) -> Vec<PathBuf>,
}

impl Default for Means {
    fn default() -> Means {
        Means {
            network: Arc::new(wifi::System),
            drives: Arc::new(drives::Plugged),
            files: choose_files,
        }
    }
}

/// Asks for designs and machines' files, as many as are picked.
fn choose_files(folder: Option<&Path>) -> Vec<PathBuf> {
    // (Never by a rehearsing copy of the app: see the rehearsal.)
    if crate::rehearsal::bars("a dialog") {
        return Vec::new();
    }
    let said = words();
    let machine = io::machine_file_extensions();
    let every: Vec<&str> = machine.iter().copied().chain([DESIGN_EXTENSION]).collect();
    let mut dialog = rfd::FileDialog::new()
        .add_filter(said.embroidery_files, &every)
        .add_filter(said.designs, &[DESIGN_EXTENSION])
        .add_filter(said.machine_files, &machine);
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    dialog.pick_files().unwrap_or_default()
}

/// A design as it's sewn, to be written as a machine's file.
#[derive(Clone, Debug)]
pub struct Sewn {
    plan: StitchPlan,
    lock: Lock,
    /// How large what it sews is, across and down, mm; and how many
    /// stitches that is.
    size: (f64, f64),
    stitches: usize,
    /// The machine's file it was read from, where it was one: that's
    /// what's sent, where it's the kind of file asked for.
    as_read: Option<(Format, Vec<u8>)>,
    /// The file it was read from ends before it should: stitches may
    /// be missing.
    ends_early: bool,
}

impl Sewn {
    /// A design that's open, as it is now.
    pub fn of(document: &Document) -> Sewn {
        let sewn = document.stats.bounds;
        let stitches = document.stats.stitches;
        Sewn {
            plan: document.plan.clone(),
            lock: document.design.settings.lock,
            size: match stitches {
                0 => (0.0, 0.0),
                _ => (sewn.width(), sewn.height()),
            },
            stitches,
            as_read: None,
            ends_early: false,
        }
    }

    /// A design read from its file, as the app opens it.
    fn read(file: &Path) -> Result<Sewn, String> {
        let bytes = std::fs::read(file).map_err(|why| why.to_string())?;
        let ending = file.extension().map(|ending| ending.to_string_lossy().into_owned());
        let as_read = (ending.as_deref().and_then(Format::from_extension)).map(|format| (format, bytes.clone()));
        let (document, notes) = Document::open_as(file, Ok(bytes))?;
        let ends_early = notes.iter().any(|note| note == words().file_ends_early);
        Ok(Sewn {
            // One that ends early is written anew from what was read, to
            // end as a machine's file does; not sent cut short.
            as_read: as_read.filter(|_| !ends_early),
            ends_early,
            ..Sewn::of(&document)
        })
    }

    /// It as a machine's file of a kind, named `file` where it's said
    /// why it can't be one.
    fn written(&self, format: Format, file: &str) -> Result<Vec<u8>, String> {
        if self.stitches == 0 {
            return Err(words().nothing_drawn.to_string());
        }
        match &self.as_read {
            Some((read, bytes)) if *read == format => Ok(bytes.clone()),
            _ => formats::write(&self.plan, format, self.lock).map_err(|why| export::why_not(file, why)),
        }
    }
}

/// A design to send: one that's open, by its name; or a file, to be
/// read.
pub enum Design {
    Open(String, Box<Sewn>),
    File(PathBuf),
}

impl Design {
    /// The design in a tab, as it is there.
    pub fn of(document: &Document) -> Design {
        Design::Open(export::name_of(document), Box::new(Sewn::of(document)))
    }
}

/// What a design in the list is: still being read, read, or why not.
enum What {
    Reading,
    Ready(Box<Sewn>),
    Unread(String),
}

/// What came of a design in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Not sent yet.
    Waiting,
    Sending,
    /// Sent: the name its file has where it went.
    Sent(String),
    NotSent(Why),
}

/// Why a design wasn't sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// What the machine said, or that it didn't answer.
    Machine(NotSent),
    /// The drive couldn't be written to: what the system said.
    Drive(String),
    /// The drive isn't there any more.
    Unplugged,
    /// It can't be written as the kind of file asked for: why, as it's
    /// said.
    Said(String),
}

impl Why {
    /// As it's said.
    pub fn said(&self) -> String {
        let said = &words().send;
        match self {
            Why::Machine(NotSent::Off) => said.off.to_string(),
            Why::Machine(NotSent::TooLarge { size, most }) => said.too_large(&amount(*size), &amount(*most)),
            Why::Machine(NotSent::NoRoom { size, free }) => said.no_room(&amount(*size), &amount(*free)),
            Why::Machine(NotSent::NotRead(ending)) => said.not_read(ending),
            // (With what the system said of it, where it said anything:
            // that's what tells a network's trouble from a machine's.)
            Why::Machine(NotSent::Unreached(why)) => match why.trim() {
                "" => said.unreached.to_string(),
                why => format!("{} ({why})", said.unreached),
            },
            Why::Machine(NotSent::Refused(number)) => said.refused(*number),
            Why::Drive(why) => said.not_written(why),
            Why::Unplugged => said.unplugged.to_string(),
            Why::Said(why) => why.clone(),
        }
    }
}

/// So many bytes, as they're said: "412 KB", "3.2 MB", "1.9 GB".
pub fn amount(bytes: u64) -> String {
    let said = words();
    let [thousand, million, thousand_million] = said.send.units;
    let (figure, places, unit) = match bytes {
        1_000_000_000.. => (bytes as f64 / 1e9, 1, thousand_million),
        1_000_000.. => (bytes as f64 / 1e6, 1, million),
        _ => ((bytes as f64 / 1e3).ceil(), 0, thousand),
    };
    format!("{} {unit}", said.figure(figure, places))
}

/// A design in the list.
struct Row {
    /// What tells it from the others, however the list changes.
    id: u64,
    name: String,
    /// The file it's read from, where it's one.
    file: Option<PathBuf>,
    what: What,
    state: State,
}

/// Where designs are sent: a machine on the network, by its address;
/// or a drive, by where its files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Machine(String),
    Drive(PathBuf),
}

/// What comes back from the work done off to the side.
enum News {
    /// A machine that answered: at an address of the network, or at one
    /// that was typed.
    Machine(Found),
    /// No machine answered at the address typed: what the network
    /// said of it, where it said anything.
    NoneAt(String, String),
    /// A machine's memory, by its address.
    Memory(String, Memory),
    Drives(Vec<Drive>),
    /// One of the lookings is over.
    Looked,
    Read(u64, Result<Box<Sewn>, String>),
    State(u64, State),
    Ejected(Drive, Result<(), String>),
    /// The designs were sent, as many as could be.
    Done,
}

/// Send to Machine's window: the machine the designs are for, where
/// they're sent, the designs, and the button that sends them.
pub struct Window {
    means: Means,
    /// The machine the designs are for: it says the kind of file, and
    /// what's too large to sew. None: any machine.
    machine: Option<Machine>,
    machines: MachinePicker,
    /// The kind of file they're sent as.
    format: Format,
    rows: Vec<Row>,
    made: u64,
    /// The machines found on the network, each with its memory once
    /// that's known; and the drives plugged in.
    found: Vec<(Found, Option<Memory>)>,
    drives: Vec<Drive>,
    /// The addresses machines were asked at by hand: asked again when
    /// it's looked again.
    asked: Vec<String>,
    to: Option<Place>,
    /// How many lookings are still under way.
    looking: usize,
    /// The address being typed.
    address: String,
    /// What there is to say of the places: no machine at an address, a
    /// drive let go.
    told: Option<String>,
    sending: bool,
    /// A drive being ejected, till the system says it's let go of or
    /// why not.
    ejecting: bool,
    /// Where the designs last sent went, to say what's next.
    sent_to: Option<Place>,
    /// A machine designs were just sent to, still to be remembered.
    remember: Option<String>,
    /// Told to stop: everything, once the window is put away; and the
    /// sending, when it's cancelled.
    stop: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    news: Receiver<News>,
    tell: Sender<News>,
    ctx: egui::Context,
    /// The folder Add Files… starts in.
    folder: Option<PathBuf>,
}

impl Drop for Window {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Whether a file is one the list takes, by its ending: a design, or a
/// machine's file.
fn is_design(file: &Path) -> bool {
    let ending = file
        .extension()
        .map(|ending| ending.to_string_lossy().to_ascii_lowercase());
    ending.is_some_and(|ending| ending == DESIGN_EXTENSION || io::machine_file_extensions().contains(&&*ending))
}

impl Window {
    /// The window, for the machine new designs are made for, with
    /// `first` in its list: it looks at once for where to send.
    /// `folder`: where Add Files… starts.
    pub fn new(
        ctx: &egui::Context,
        means: Means,
        settings: &Settings,
        first: Option<Design>,
        folder: Option<PathBuf>,
    ) -> Window {
        let (tell, news) = channel();
        let machine = settings.new_designs_machine();
        let mut window = Window {
            means,
            format: machine
                .as_ref()
                .and_then(|machine| machine.format)
                .unwrap_or(Format::Pes),
            machine,
            machines: MachinePicker::default(),
            rows: Vec::new(),
            made: 0,
            found: Vec::new(),
            drives: Vec::new(),
            asked: settings.sent_to.clone().into_iter().collect(),
            to: None,
            looking: 0,
            address: String::new(),
            told: None,
            sending: false,
            ejecting: false,
            sent_to: None,
            remember: None,
            stop: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
            news,
            tell,
            ctx: ctx.clone(),
            folder,
        };
        if let Some(first) = first {
            window.add(first);
        }
        window.look();
        window.watch();
        window
    }

    /// Something done off to the side, which tells what came of it
    /// through `tell` and has the window drawn again.
    fn aside(&self, work: impl FnOnce(&Means, &dyn Fn(News), &AtomicBool) + Send + 'static) {
        // (Never by a rehearsing copy of the app: see the rehearsal.)
        if crate::rehearsal::bars("a machine") {
            return;
        }
        let (means, tell, ctx, stop) = (
            self.means.clone(),
            self.tell.clone(),
            self.ctx.clone(),
            self.stop.clone(),
        );
        std::thread::spawn(move || {
            let tell = |news: News| {
                let _ = tell.send(news);
                ctx.request_repaint();
            };
            work(&means, &tell, &stop);
        });
    }

    /// Adds a design to the list: a file that's there already isn't
    /// added again; one that isn't read yet is read off to the side.
    pub fn add(&mut self, design: Design) {
        self.made += 1;
        let id = self.made;
        let row = match design {
            Design::Open(name, sewn) => Row {
                id,
                name,
                file: None,
                what: What::Ready(sewn),
                state: State::Waiting,
            },
            Design::File(file) => {
                if self.rows.iter().any(|row| row.file.as_deref() == Some(file.as_path())) {
                    return;
                }
                let name = file.file_stem().map(|name| name.to_string_lossy().into_owned());
                let read = file.clone();
                self.aside(move |_, tell, _| tell(News::Read(id, Sewn::read(&read).map(Box::new))));
                Row {
                    id,
                    name: name.unwrap_or_else(|| words().untitled.to_string()),
                    file: Some(file),
                    what: What::Reading,
                    state: State::Waiting,
                }
            }
        };
        self.rows.push(row);
    }

    /// Looks for where to send: the drives plugged in; and the
    /// machines, at the addresses asked by hand and all over the
    /// computer's network, each asked for its memory once it answers.
    fn look(&mut self) {
        self.looking += 2;
        self.aside(|means, tell, _| {
            tell(News::Drives(means.drives.plugged()));
            tell(News::Looked);
        });
        let asked = self.asked.clone();
        self.aside(move |means, tell, stop| {
            let net = &*means.network;
            let answered = |machine: Found| {
                let host = machine.host.clone();
                tell(News::Machine(machine));
                if let Ok((memory, _)) = wifi::memory(net, &host) {
                    tell(News::Memory(host, memory));
                }
            };
            // (The ones known by their address first: they're there
            // before the whole network has been asked.)
            for address in &asked {
                if let Some(machine) = wifi::at(net, address) {
                    answered(machine);
                }
            }
            for machine in wifi::find(net, stop) {
                if !asked.contains(&machine.host) {
                    answered(machine);
                }
            }
            tell(News::Looked);
        });
    }

    /// Keeps watch on the drives while the window is up, off to the
    /// side: one plugged in or pulled out is seen within a second, and
    /// the drives are listed again, with no need of Refresh. (And once
    /// more a moment after: a drive just plugged in isn't always ready
    /// to say what it is.)
    fn watch(&self) {
        self.aside(|means, tell, stop| {
            let mut last = means.drives.mounted();
            let mut again = 0;
            loop {
                for _ in 0..4 {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(WATCH / 4);
                }
                let now = means.drives.mounted();
                if now != last {
                    (last, again) = (now, 2);
                }
                if again > 0 {
                    again -= 1;
                    tell(News::Drives(means.drives.plugged()));
                }
            }
        });
    }

    /// Asks the machine at the address typed, and sends there if one
    /// answers.
    fn connect(&mut self) {
        let typed = self.address.trim().to_string();
        if wifi::host_of(&typed).is_none() {
            return;
        }
        self.looking += 1;
        self.told = None;
        self.aside(move |means, tell, _| {
            let net = &*means.network;
            match wifi::asked_at(net, &typed) {
                Ok(machine) => {
                    let host = machine.host.clone();
                    tell(News::Machine(machine));
                    if let Ok((memory, _)) = wifi::memory(net, &host) {
                        tell(News::Memory(host, memory));
                    }
                }
                Err(why) => tell(News::NoneAt(typed, why)),
            }
            tell(News::Looked);
        });
    }

    /// Takes in what came back from the work off to the side.
    fn hear(&mut self) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::Machine(machine) => {
                    let typed = (wifi::host_of(&self.address)).is_some_and(|host| host == machine.host);
                    let remembered = self.asked.first() == Some(&machine.host);
                    // One asked for by hand is the one to send to; and
                    // so is the one sent to last, until another's chosen.
                    if typed || (remembered && self.to.is_none()) {
                        self.to = Some(Place::Machine(machine.host.clone()));
                    }
                    if typed {
                        if !self.asked.contains(&machine.host) {
                            self.asked.push(machine.host.clone());
                        }
                        self.address.clear();
                    }
                    match self.found.iter_mut().find(|(other, _)| other.host == machine.host) {
                        Some((other, _)) => *other = machine,
                        None => self.found.push((machine, None)),
                    }
                }
                // (With what the network said: that's what tells a
                // wrong address from a machine that won't be spoken to.)
                News::NoneAt(typed, why) => {
                    let none = words().send.none_at(&typed);
                    self.told = Some(match why.trim() {
                        "" => none,
                        why => format!("{none} ({why})"),
                    });
                }
                News::Memory(host, memory) => {
                    if let Some((_, known)) = self.found.iter_mut().find(|(machine, _)| machine.host == host) {
                        *known = Some(memory);
                    }
                }
                // (Seen by the watch, with nothing being looked for:
                // one that's gone isn't the place chosen, and one alone
                // is.)
                News::Drives(drives) => {
                    self.drives = drives;
                    if self.looking == 0 {
                        self.settle();
                    }
                }
                News::Looked => {
                    self.looking = self.looking.saturating_sub(1);
                    if self.looking == 0 {
                        self.settle();
                    }
                }
                News::Read(id, read) => {
                    if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
                        row.what = match read {
                            Ok(sewn) => What::Ready(sewn),
                            Err(why) => What::Unread(why),
                        };
                    }
                }
                News::State(id, state) => {
                    if matches!(state, State::Sent(_)) {
                        self.sent_to = self.to.clone();
                        if let Some(Place::Machine(host)) = &self.to {
                            self.remember = Some(host.clone());
                        }
                    }
                    if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
                        row.state = state;
                    }
                }
                News::Ejected(drive, Ok(())) => {
                    self.ejecting = false;
                    self.told = Some(words().send.ejected(&drive.name));
                    self.drives.retain(|other| other.at != drive.at);
                    if self.to == Some(Place::Drive(drive.at)) {
                        self.to = None;
                    }
                }
                News::Ejected(drive, Err(why)) => {
                    self.ejecting = false;
                    let couldnt = words().send.not_ejected(&drive.name);
                    self.told = Some(match why.trim() {
                        "" => couldnt,
                        why => format!("{couldnt}: {why}"),
                    });
                }
                News::Done => {
                    self.sending = false;
                    // (What's free of a drive is less now.)
                    if matches!(self.to, Some(Place::Drive(_))) {
                        self.looking += 1;
                        self.aside(|means, tell, _| {
                            tell(News::Drives(means.drives.plugged()));
                            tell(News::Looked);
                        });
                    }
                }
            }
        }
    }

    /// Once it's looked: a place that's gone isn't the one chosen; and
    /// where there's one place alone, that's the one.
    fn settle(&mut self) {
        let there = |place: &Place| match place {
            Place::Machine(host) => self.found.iter().any(|(machine, _)| machine.host == *host),
            Place::Drive(at) => self.drives.iter().any(|drive| drive.at == *at),
        };
        if self.to.as_ref().is_some_and(|place| !there(place)) {
            self.to = None;
        }
        if self.to.is_none() {
            self.to = match (self.found.as_slice(), self.drives.as_slice()) {
                ([(machine, _)], []) => Some(Place::Machine(machine.host.clone())),
                ([], [drive]) => Some(Place::Drive(drive.at.clone())),
                _ => None,
            };
        }
    }

    /// Another place is the one to send to: what was sent to the one
    /// before isn't sent there, and what couldn't go may.
    fn goes_to(&mut self, place: Option<Place>) {
        self.to = place;
        self.sent_to = None;
        for row in &mut self.rows {
            row.state = State::Waiting;
        }
    }

    /// The sizes a design may be for where it's sent: what the machine
    /// on the network says it sews, or else the hoops of the machine
    /// the designs are for. None, where neither says.
    fn fields(&self) -> Vec<(f64, f64)> {
        let said = match &self.to {
            Some(Place::Machine(host)) => (self.found.iter())
                .find(|(machine, _)| machine.host == *host)
                .and_then(|(machine, _)| machine.info.field),
            _ => None,
        };
        match (said, &self.machine) {
            (Some(field), _) => vec![field],
            (None, Some(machine)) => machine.hoops.iter().map(|hoop| (hoop.width, hoop.height)).collect(),
            (None, None) => Vec::new(),
        }
    }

    /// The designs that are to be sent: read, and not sent already.
    fn to_send(&self) -> usize {
        (self.rows.iter())
            .filter(|row| matches!(row.what, What::Ready(_)) && !matches!(row.state, State::Sent(_)))
            .count()
    }

    /// Sends the designs that are to be, one after the other, off to
    /// the side: each written as the kind of file chosen, under its
    /// own name. One that can't be written so says why, and the rest
    /// go.
    fn send(&mut self) {
        let Some(place) = self.to.clone() else {
            return;
        };
        let mut files = Vec::new();
        for row in &mut self.rows {
            let What::Ready(sewn) = &row.what else {
                continue;
            };
            if matches!(row.state, State::Sent(_)) {
                continue;
            }
            let file = format!("{}.{}", row.name, self.format.extension());
            match sewn.written(self.format, &file) {
                Ok(written) => {
                    row.state = State::Waiting;
                    files.push((row.id, file, written));
                }
                Err(why) => row.state = State::NotSent(Why::Said(why)),
            }
        }
        if files.is_empty() {
            return;
        }
        self.sending = true;
        self.told = None;
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        self.aside(move |means, tell, stop| {
            for (id, file, written) in files {
                if stop.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) {
                    break;
                }
                tell(News::State(id, State::Sending));
                let (state, goes_on) = match &place {
                    Place::Machine(host) => match wifi::send(&*means.network, host, &file, &written) {
                        Ok((named, memory)) => {
                            tell(News::Memory(host.clone(), memory));
                            (State::Sent(named.unwrap_or_else(|| wifi::plain_name(&file))), true)
                        }
                        // (A machine that isn't there, or isn't taking
                        // designs, isn't asked again for each of the rest.)
                        Err(why) => {
                            let goes_on = !matches!(why, NotSent::Unreached(_) | NotSent::Off);
                            (State::NotSent(Why::Machine(why)), goes_on)
                        }
                    },
                    Place::Drive(at) if !at.is_dir() => (State::NotSent(Why::Unplugged), false),
                    Place::Drive(at) => match drives::write(at, &file, &written) {
                        Ok(named) => (State::Sent(named), true),
                        Err(why) => (State::NotSent(Why::Drive(why)), true),
                    },
                };
                tell(News::State(id, state));
                if !goes_on {
                    break;
                }
            }
            tell(News::Done);
        });
    }

    /// The designs in the list, by name, and what came of each.
    pub fn designs(&self) -> Vec<(String, State)> {
        (self.rows.iter())
            .map(|row| (row.name.clone(), row.state.clone()))
            .collect()
    }

    /// Whether it's still looking for where to send, reading a design,
    /// sending, or ejecting a drive.
    pub fn is_busy(&self) -> bool {
        self.looking > 0
            || self.sending
            || self.ejecting
            || self.rows.iter().any(|row| matches!(row.what, What::Reading))
    }

    /// Where the designs are sent, as chosen.
    pub fn sends_to(&self) -> Option<&Place> {
        self.to.as_ref()
    }

    /// The machine the designs are for, and the kind of file they're
    /// sent as.
    pub fn is_for(&self) -> (Option<&Machine>, Format) {
        (self.machine.as_ref(), self.format)
    }

    /// Shows the window, until it's put away: by its close button,
    /// Escape or a click outside it; true once it is. Enter sends.
    /// `covered`: something else is being told over it, and the keys
    /// are that's.
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings, covered: bool) -> bool {
        self.hear();
        if let Some(host) = self.remember.take() {
            settings.sends_to(&host);
        }
        let colors = theme::palette(ctx);
        let said = words();
        let unit = settings.unit;
        let own: Vec<Machine> = (settings.own_machines.iter()).filter_map(OwnMachine::machine).collect();
        let fields = self.fields();
        let count = self.to_send();
        let can_send = count > 0 && self.to.is_some() && !self.sending;
        let typing = egui::Id::unique("send-address");
        let typed = ctx.memory(|memory| memory.has_focus(typing));
        let (mut close, mut send, mut connect, mut refresh) = (false, false, false, false);
        let (mut eject, mut remove, mut add) = (None, None, Vec::new());
        let shown = egui::Modal::new(egui::Id::unique("send"))
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .inner_margin(egui::Margin::same(20))
                    .corner_radius(TILE),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDE);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(said.send.title)
                            .font(theme::font(14.0, SEMIBOLD))
                            .color(colors.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::close_button(ui, said.close).clicked();
                    });
                });

                // The machine they're for, and the kind of file that
                // is: the machine's own, until another is chosen.
                ui.add_space(12.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.vertical(|ui| {
                        heading(ui, said.machine);
                        let now = (self.machine.as_ref()).map_or(said.any_machine, |machine| machine.name.as_str());
                        let button = widgets::choice_box(ui, said.machine, now, WIDE - KIND - 10.0);
                        if let Some(picked) = self.machines.show(&button, self.machine.as_ref(), &own, true) {
                            if let Some(format) = picked.as_ref().and_then(|machine| machine.format) {
                                self.format = format;
                            }
                            self.machine = picked;
                        }
                    });
                    ui.vertical(|ui| {
                        heading(ui, said.send.file_kind);
                        let now = format!(".{}", self.format.extension());
                        let button = widgets::choice_box(ui, said.send.file_kind, &now, KIND);
                        egui::Popup::menu(&button)
                            .align(egui::RectAlign::BOTTOM_END)
                            .gap(4.0)
                            .show(|ui| {
                                ui.set_min_width(KIND - 16.0);
                                for format in Format::ALL {
                                    let named = egui::Button::new(format!(".{}", format.extension()));
                                    if ui.add(named.selected(format == self.format)).clicked() {
                                        self.format = format;
                                    }
                                }
                            });
                    });
                });

                // Where they're sent: the machines on the network and
                // the drives, one of them chosen; and a machine's
                // address, to type where it isn't found by itself.
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    heading(ui, said.send.send_to);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let again =
                            widgets::icon_button_when(ui, Icon::Refresh, said.send.refresh, 22.0, !self.sending);
                        refresh = again.clicked();
                        if self.looking > 0 {
                            ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                        }
                    });
                });
                ui.add_space(2.0);
                let mut chosen = None;
                for (machine, memory) in &self.found {
                    let place = Place::Machine(machine.host.clone());
                    let mut about = vec![said.send.wireless.to_string(), machine.host.clone()];
                    if let Some((across, down)) = machine.info.field {
                        about.push(said.size(across, down, unit));
                    }
                    if let Some(memory) = memory {
                        about.push(said.send.free(&amount(memory.free)));
                    }
                    let name = match machine.info.name.as_str() {
                        "" => machine.host.as_str(),
                        name => name,
                    };
                    let on = self.to.as_ref() == Some(&place);
                    if place_row(ui, Icon::Wifi, name, &about.join(" · "), on, WIDE).clicked() {
                        chosen = Some(place);
                    }
                    ui.add_space(4.0);
                }
                if self.looking > 0 || self.found.is_empty() {
                    let machines = match self.looking {
                        0 => said.send.none_found,
                        _ => said.send.looking,
                    };
                    ui.add_space(2.0);
                    note(ui, machines, colors.text_secondary);
                    ui.add_space(6.0);
                }
                for drive in &self.drives {
                    let place = Place::Drive(drive.at.clone());
                    let kind = match drive.is_machine() {
                        true => said.send.on_cable,
                        false => said.send.usb_drive,
                    };
                    let mut about = vec![kind.to_string()];
                    if let Some(free) = drive.free {
                        about.push(said.send.free(&amount(free)));
                    }
                    let on = self.to.as_ref() == Some(&place);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let lets_go = format!("{} {}", said.send.eject, drive.name);
                        let room = WIDE - 8.0 - capsule_wide(ui, said.send.eject);
                        if place_row(ui, Icon::Usb, &drive.name, &about.join(" · "), on, room).clicked() {
                            chosen = Some(place);
                        }
                        if named_capsule(ui, said.send.eject, &lets_go, !self.sending).clicked() {
                            eject = Some(drive.clone());
                        }
                    });
                    ui.add_space(4.0);
                }
                // (With none plugged in, the way is still there to see.)
                if self.drives.is_empty() {
                    no_drive(ui, WIDE);
                    ui.add_space(4.0);
                }
                if chosen.is_some() && chosen != self.to && !self.sending {
                    self.goes_to(chosen);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let room = WIDE - 8.0 - capsule_wide(ui, said.send.connect);
                    let hint = format!("{}: 192.168.0.23", said.send.address);
                    let typed = field(ui, room, said.send.address, typing, &mut self.address, &hint);
                    let can = wifi::host_of(&self.address).is_some() && !self.sending;
                    let entered = typed.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                    connect = widgets::capsule(ui, said.send.connect, false, can).clicked() || (entered && can);
                });
                if let Some(told) = &self.told {
                    ui.add_space(4.0);
                    note(ui, told, colors.text_secondary);
                }

                // The designs: each with its size and what came of it;
                // and more of them, from the files opened lately or
                // from anywhere.
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    heading(ui, said.send.designs);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let more = widgets::capsule(ui, said.send.add, false, !self.sending);
                        egui::Popup::menu(&more)
                            .align(egui::RectAlign::BOTTOM_END)
                            .gap(4.0)
                            .show(|ui| {
                                ui.set_min_width(220.0);
                                let listed = |file: &&PathBuf| {
                                    is_design(file) && !self.rows.iter().any(|row| row.file.as_ref() == Some(*file))
                                };
                                let lately: Vec<&PathBuf> = settings.recent_listed().iter().filter(listed).collect();
                                for file in &lately {
                                    let name = file.file_name().map(|name| name.to_string_lossy().into_owned());
                                    let shown = ui
                                        .button(name.unwrap_or_default())
                                        .on_hover_text(file.to_string_lossy());
                                    if shown.clicked() {
                                        add.push(Design::File((*file).clone()));
                                    }
                                }
                                if !lately.is_empty() {
                                    ui.separator();
                                }
                                if ui.button(said.send.add_files).clicked() {
                                    let files = (self.means.files)(self.folder.as_deref());
                                    if let Some(folder) = files.first().and_then(|file| file.parent()) {
                                        self.folder = Some(folder.to_path_buf());
                                    }
                                    add.extend(files.into_iter().map(Design::File));
                                }
                            });
                    });
                });
                ui.add_space(2.0);
                let tall = ROW * ROWS;
                ui.allocate_ui(vec2(WIDE, tall), |ui| {
                    ui.set_min_size(vec2(WIDE, tall));
                    if self.rows.is_empty() {
                        ui.add_space(tall / 2.0 - 10.0);
                        ui.vertical_centered(|ui| widgets::quiet(ui, said.send.no_designs, 12.0));
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("send-designs")
                        .max_height(tall)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for row in &self.rows {
                                if design_row(ui, row, &fields, unit, !self.sending) {
                                    remove = Some(row.id);
                                }
                            }
                        });
                });

                // The button, and a word under it: what's missing, or
                // what to do with them where they went.
                ui.add_space(14.0);
                if self.sending {
                    ui.vertical_centered(|ui| {
                        if widgets::capsule(ui, said.cancel, false, true).clicked() {
                            self.cancel.store(true, Ordering::Relaxed);
                        }
                    });
                } else {
                    // (With how many, while there are any to send.)
                    let word = match count {
                        0 => said.send.send.to_string(),
                        count => said.send.send_count(&said.designs_found(count)),
                    };
                    send = export::go(ui, &word, can_send, WIDE).clicked();
                }
                ui.add_space(8.0);
                let under = match (&self.to, &self.sent_to) {
                    _ if self.rows.is_empty() => said.send.no_designs,
                    (None, _) => said.send.choose_where,
                    (_, Some(Place::Machine(_))) if count == 0 => said.send.on_machine,
                    (_, Some(Place::Drive(_))) if count == 0 => said.send.on_drive,
                    _ => "",
                };
                ui.vertical_centered(|ui| widgets::quiet(ui, under, 11.0));
            });
        for design in add {
            self.add(design);
        }
        if let Some(id) = remove {
            self.rows.retain(|row| row.id != id);
        }
        if let Some(drive) = eject {
            (self.told, self.ejecting) = (None, true);
            self.aside(move |means, tell, _| {
                let let_go = means.drives.eject(&drive);
                tell(News::Ejected(drive, let_go));
            });
        }
        if refresh {
            // (From nothing: what was there and has gone isn't kept.)
            self.found.clear();
            self.told = None;
            self.look();
        }
        if connect {
            self.connect();
        }
        if covered {
            return false;
        }
        let pressed = |key: Key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        // (Enter in the address' field asks that address.)
        if send || (!typed && !connect && can_send && widgets::enter_goes_ahead(ctx)) {
            self.send();
            return false;
        }
        close || pressed(Key::Escape) || shown.should_close()
    }
}

/// A part's name, over it: small, in capitals, quiet.
fn heading(ui: &mut Ui, name: &str) {
    let colors = theme::palette(ui.ctx());
    ui.add(
        egui::Label::new(
            egui::RichText::new(crate::words::capitals(name))
                .font(theme::font(11.0, SEMIBOLD))
                .color(colors.text_secondary),
        )
        .selectable(false),
    );
    ui.add_space(2.0);
}

/// Words about what's over them: small, on as many lines as they take.
fn note(ui: &mut Ui, text: &str, ink: egui::Color32) {
    let words = egui::RichText::new(text).font(theme::regular(12.0)).color(ink);
    ui.add(egui::Label::new(words).wrap().selectable(false));
}

/// How wide a capsule saying this is (see [`widgets::capsule`]).
fn capsule_wide(ui: &Ui, word: &str) -> f32 {
    let colors = theme::palette(ui.ctx());
    let words = (ui.painter()).layout_no_wrap(word.to_string(), theme::font(13.0, SEMIBOLD), colors.text);
    (words.size().x + 28.0).max(72.0)
}

/// A capsule that's told by more than it says: "Eject", of which drive.
fn named_capsule(ui: &mut Ui, word: &str, name: &str, enabled: bool) -> Response {
    let response = widgets::capsule(ui, word, false, enabled);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    response
}

/// A place to send to: how designs get there, as a picture; its name;
/// and under that how they get there in words, and what's known of it.
/// Chosen, it's on the accent's wash with the accent round it.
fn place_row(ui: &mut Ui, icon: Icon, name: &str, about: &str, chosen: bool, wide: f32) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(wide, PLACE), Sense::click());
    let told = format!("{name}, {about}");
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, &told));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(TILE as u8);
        let fill = match (chosen, response.hovered()) {
            (true, _) => colors.accent_wash_soft(),
            (false, true) => colors.pressed_fill(),
            (false, false) => colors.quiet_fill(),
        };
        ui.painter().rect_filled(rect, corners, fill);
        if chosen {
            ui.painter()
                .rect_stroke(rect, corners, Stroke::new(2.0, colors.accent), StrokeKind::Inside);
        } else if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, corners, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
        }
        let picture = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(18.0));
        let ink = if chosen { colors.accent } else { colors.icon() };
        icons::paint(ui.painter(), icon, picture, ink);
        let room = wide - 44.0 - 12.0;
        let title = widgets::fitted(ui, name, theme::font(13.0, SEMIBOLD), colors.text, room);
        ui.painter()
            .galley(pos2(rect.left() + 44.0, rect.center().y - 17.0), title, colors.text);
        let under = widgets::fitted(ui, about, theme::regular(11.5), colors.text_secondary, room);
        ui.painter().galley(
            pos2(rect.left() + 44.0, rect.center().y + 1.0),
            under,
            colors.text_secondary,
        );
    }
    response
}

/// Where a drive would be, with none plugged in: the way as a picture,
/// what it is, and what to do, all quiet. It isn't to be pressed.
fn no_drive(ui: &mut Ui, wide: f32) {
    let colors = theme::palette(ui.ctx());
    let said = &words().send;
    let (rect, response) = ui.allocate_exact_size(vec2(wide, PLACE), Sense::hover());
    let told = format!("{}, {}", said.usb_drive, said.no_drive);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &told));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(TILE as u8);
        ui.painter()
            .rect_stroke(rect, corners, Stroke::new(1.0, colors.divider), StrokeKind::Inside);
        let picture = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(18.0));
        icons::paint(ui.painter(), Icon::Usb, picture, colors.text_secondary);
        let room = wide - 44.0 - 12.0;
        let ink = colors.text_secondary;
        let title = widgets::fitted(ui, said.usb_drive, theme::font(13.0, SEMIBOLD), ink, room);
        ui.painter()
            .galley(pos2(rect.left() + 44.0, rect.center().y - 17.0), title, ink);
        let under = widgets::fitted(ui, said.no_drive, theme::regular(11.5), ink, room);
        ui.painter()
            .galley(pos2(rect.left() + 44.0, rect.center().y + 1.0), under, ink);
    }
}

/// A design in the list: its name; under it how large it is and how
/// many stitches (and that its file ends early, where it does), or why
/// it wasn't read or sent; at its right what
/// it's doing or where it went, and the cross that takes it off the
/// list (`can_remove`: while nothing's being sent). True when that's
/// pressed. `fields`: the sizes it may be for where it's sent, where
/// that's known.
fn design_row(ui: &mut Ui, row: &Row, fields: &[(f64, f64)], unit: Unit, can_remove: bool) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let wide = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(wide, ROW), Sense::hover());
    // What's under its name, and whether that's trouble.
    let (about, trouble) = match (&row.state, &row.what) {
        (State::NotSent(why), _) => (why.said(), true),
        (_, What::Reading) => (said.send.reading.to_string(), false),
        (_, What::Unread(why)) => (why.clone(), true),
        (_, What::Ready(sewn)) if sewn.stitches == 0 => (said.nothing_drawn.to_string(), true),
        (_, What::Ready(sewn)) => {
            let fits = |(across, down): &(f64, f64)| sewn.size.0 <= across + 0.05 && sewn.size.1 <= down + 0.05;
            // (Said of the largest it may be: the hoop that holds most.)
            let largest = (fields.iter().copied()).max_by(|one, other| (one.0 * one.1).total_cmp(&(other.0 * other.1)));
            match largest {
                Some((across, down)) if !fields.iter().any(fits) => (
                    format!(
                        "{} · {}",
                        said.size(sewn.size.0, sewn.size.1, unit),
                        said.send.larger_than_field(&said.size(across, down, unit))
                    ),
                    true,
                ),
                _ => (
                    format!(
                        "{} · {}",
                        said.size(sewn.size.0, sewn.size.1, unit),
                        said.stitches(sewn.stitches)
                    ),
                    false,
                ),
            }
        }
    };
    // A file that ends early says so after that, as a warning: it's sent
    // as far as it goes.
    let ends_early = !trouble && matches!(&row.what, What::Ready(sewn) if sewn.ends_early);
    let about = match ends_early {
        true => format!("{about} · {}", said.file_ends_early),
        false => about,
    };
    let state = match &row.state {
        State::Sending => said.send.sending.to_string(),
        State::Sent(named) if named.is_empty() => said.send.sent.to_string(),
        State::Sent(named) => said.send.sent_as(named),
        State::Waiting | State::NotSent(_) => String::new(),
    };
    let told = match state.as_str() {
        "" => format!("{}, {about}", row.name),
        state => format!("{}, {state}", row.name),
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &told));
    let cross = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(22.0));
    if ui.is_rect_visible(rect) {
        ui.painter()
            .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, colors.divider));
        let ink = match row.state {
            State::Sent(_) => colors.success,
            _ => colors.text_secondary,
        };
        let state = widgets::fitted(ui, &state, theme::font(12.0, MEDIUM), ink, 240.0);
        let taken = state.size().x;
        let at = pos2(cross.left() - 10.0 - taken, rect.center().y - 17.0);
        ui.painter().galley(at, state, ink);
        let room = wide - 4.0 - 32.0 - 10.0;
        let name = widgets::fitted(
            ui,
            &row.name,
            theme::font(13.0, MEDIUM),
            colors.text,
            room - taken - 12.0,
        );
        ui.painter()
            .galley(pos2(rect.left() + 4.0, rect.center().y - 17.0), name, colors.text);
        let ink = match (trouble, ends_early) {
            (true, _) => colors.error,
            (_, true) => colors.warning,
            _ => colors.text_secondary,
        };
        let under = widgets::fitted(ui, &about, theme::regular(11.5), ink, room);
        ui.painter()
            .galley(pos2(rect.left() + 4.0, rect.center().y + 1.0), under, ink);
    }
    // (All of what's under its name, where it's cut short.)
    if trouble || ends_early {
        response.on_hover_text(&about);
    }
    let within = egui::UiBuilder::new()
        .max_rect(cross)
        .layout(Layout::left_to_right(Align::Center));
    let mut inside = ui.new_child(within);
    let takes_off = format!("{} {}", said.send.remove, row.name);
    widgets::icon_button_when(&mut inside, Icon::Close, &takes_off, 22.0, can_remove).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::{Path as Outline, pt};
    use broidy_engine::model::{Color, Design as Drawn, Object, RunStitch, Stitch};

    /// A line of running stitch so long, mm, in a design of this name.
    fn line(name: &str, long: f64) -> Document {
        let mut design = Drawn::new(name);
        design.add(Object::new(
            Outline::line(pt(-long / 2.0, 0.0), pt(long / 2.0, 0.0)),
            Stitch::Run(RunStitch::default()),
            Color::rgb(200, 16, 46),
        ));
        Document::of(design)
    }

    #[test]
    fn a_design_is_written_as_the_kind_of_file_asked_for_and_a_machines_file_goes_as_it_is() {
        let document = line("Leaf", 40.0);
        let sewn = Sewn::of(&document);
        assert!((sewn.size.0 - 40.0).abs() < 0.5 && sewn.stitches > 2, "{:?}", sewn.size);
        let lock = document.design.settings.lock;
        let pes = formats::write(&document.plan, Format::Pes, lock).unwrap();
        assert_eq!(sewn.written(Format::Pes, "Leaf.pes").unwrap(), pes);
        // Read from a machine's file, it's sent as that file where
        // that's the kind asked for, and written anew as another.
        let folder = std::env::temp_dir().join(format!("broidy-send-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Leaf.pes");
        std::fs::write(&file, &pes).unwrap();
        let read = Sewn::read(&file).unwrap();
        assert_eq!(read.written(Format::Pes, "Leaf.pes").unwrap(), pes);
        let dst = read.written(Format::Dst, "Leaf.dst").unwrap();
        assert!(!dst.is_empty() && dst != pes);
        // What can't be read says why; and nothing drawn isn't sent.
        std::fs::write(folder.join("Torn.pes"), "#PES0001 and nothing more").unwrap();
        assert!(Sewn::read(&folder.join("Torn.pes")).is_err());
        assert!(Sewn::read(&folder.join("Gone.pes")).is_err());
        let empty = Sewn::of(&Document::new("Empty"));
        assert_eq!(
            empty.written(Format::Pes, "Empty.pes"),
            Err(words().nothing_drawn.to_string())
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_machines_file_cut_short_is_said_to_be_and_sent_written_anew() {
        let document = line("Leaf", 40.0);
        let lock = document.design.settings.lock;
        let dst = formats::write(&document.plan, Format::Dst, lock).unwrap();
        let folder = std::env::temp_dir().join(format!("broidy-send-cut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Leaf.dst");
        // Its stitches stop part way (its last ten records gone, of three
        // bytes each): no end, which a machine looks for.
        let cut = &dst[..dst.len() - 30];
        std::fs::write(&file, cut).unwrap();
        let read = Sewn::read(&file).unwrap();
        assert!(read.ends_early);
        assert!(read.stitches > 0);
        // What goes to the machine is what was read, written whole, not
        // the file cut short.
        let sent = read.written(Format::Dst, "Leaf.dst").unwrap();
        assert_ne!(sent, cut);
        let again = io::open_machine_file(&sent, "dst").unwrap();
        assert!(!again.cut_short);
        // Nothing's said of a whole one.
        std::fs::write(&file, &dst).unwrap();
        assert!(!Sewn::read(&file).unwrap().ends_early);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn bytes_are_said_by_the_thousand_the_million_and_the_thousand_million() {
        assert_eq!(amount(0), "0 KB");
        assert_eq!(amount(1), "1 KB");
        assert_eq!(amount(412_000), "412 KB");
        assert_eq!(amount(3_200_000), "3.2 MB");
        assert_eq!(amount(4_194_304), "4.2 MB");
        assert_eq!(amount(1_900_000_000), "1.9 GB");
    }

    #[test]
    fn why_a_design_wasnt_sent_is_said_with_the_sizes_and_what_the_system_said() {
        let said = |why: NotSent| Why::Machine(why).said();
        assert_eq!(
            said(NotSent::TooLarge {
                size: 3_400_000,
                most: 3_000_000
            }),
            "The file is 3.4 MB; the machine takes 3 MB at most."
        );
        assert!(
            said(NotSent::NoRoom {
                size: 3_400_000,
                free: 1_200_000
            })
            .contains("1.2 MB free")
        );
        assert_eq!(
            said(NotSent::NotRead("jef".into())),
            "The machine doesn't read .jef files over the network."
        );
        assert_eq!(said(NotSent::Unreached(String::new())), "The machine didn't answer.");
        assert_eq!(
            said(NotSent::Unreached("curl: (7) Failed to connect".into())),
            "The machine didn't answer. (curl: (7) Failed to connect)"
        );
        assert_eq!(said(NotSent::Refused(500)), "The machine refused the file (500).");
        assert_eq!(
            Why::Drive("no room".into()).said(),
            "Couldn't write to the drive: no room"
        );
        assert_eq!(Why::Said("as it's said".into()).said(), "as it's said");
    }
}
