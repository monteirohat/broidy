//! The extensions there are to download: the catalog of them, read from
//! where it's kept, and the list of them in the Extensions window. One
//! downloaded is a folder among the others, as one added from where it
//! is on the computer is, and is asked about the first time it's run as
//! any is.

use crate::designs::{in_the_middle, told};
use crate::extensions::{self, Extension};
use crate::shapes::Failure;
use crate::theme;
use crate::widgets;
use crate::words::words;
use broidy_engine::extensions::{Catalog, CatalogExtension, MANIFEST, MOST_BYTES, Manifest};
use eframe::egui::{self, Align, Layout, Ui, vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// Where the catalog of extensions is: the `extensions` folder of the
/// engine's repository, read as it is on `main`, each extension's
/// folder beside the index. Any extension added there since the app was
/// built is there to download.
pub const CATALOG: &str = "https://raw.githubusercontent.com/monteirohat/broidy/main/extensions/index.json";
/// The most the index may be.
const MOST_INDEX: u64 = 1024 * 1024;

/// An extension's files as they came: each by where it goes in the
/// extension's folder, and what's in it.
pub type Files = Vec<(String, Vec<u8>)>;

/// Where the catalog is read from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// The address of its index, each extension's folder beside it:
    /// the repository's, at [`CATALOG`], unless another is given.
    At(String),
    /// A folder on this computer that holds the catalog as the
    /// repository does, for what can't reach it: the tests.
    Folder(PathBuf),
}

impl Default for Source {
    fn default() -> Source {
        Source::At(CATALOG.to_string())
    }
}

impl Source {
    /// The catalog as it is now. (It waits for the answer: not to be
    /// asked for where the window is drawn, of the repository.)
    pub fn catalog(&self) -> Result<Catalog, Failure> {
        let json = self.file("index.json", MOST_INDEX)?;
        Catalog::read(&json).map_err(|_| Failure::Unreadable)
    }

    /// One of the catalog's files, by where it is from the index: not
    /// one of more than `most` bytes.
    fn file(&self, file: &str, most: u64) -> Result<Vec<u8>, Failure> {
        match self {
            Source::Folder(folder) => {
                let bytes = std::fs::read(folder.join(file)).map_err(|_| Failure::Unreachable)?;
                if bytes.len() as u64 > most {
                    return Err(Failure::Unreachable);
                }
                Ok(bytes)
            }
            Source::At(index) => {
                let folder = index.rsplit_once('/').map_or(index.as_str(), |(folder, _)| folder);
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(20)))
                    .build()
                    .into();
                let mut answer = (agent.get(format!("{folder}/{file}")).call()).map_err(|_| Failure::Unreachable)?;
                (answer.body_mut().with_config().limit(most).read_to_vec()).map_err(|_| Failure::Unreachable)
            }
        }
    }

    /// An extension's files, each from its folder beside the index: no
    /// more of them in all than an extension of the catalog may be, and
    /// its `extension.json` one that can be gone by.
    pub fn files(&self, extension: &CatalogExtension) -> Result<Files, Failure> {
        let mut room = MOST_BYTES;
        let mut files = Files::new();
        for file in &extension.files {
            let bytes = self.file(&format!("{}/{file}", extension.id), room)?;
            room = room.saturating_sub(bytes.len() as u64);
            files.push((file.clone(), bytes));
        }
        let says = (files.iter().find(|(file, _)| file == MANIFEST)).ok_or(Failure::Unreadable)?;
        Manifest::read(&String::from_utf8_lossy(&says.1)).map_err(|_| Failure::Unreadable)?;
        Ok(files)
    }

    /// Whether what's asked of it takes a while to come.
    fn waits(&self) -> bool {
        matches!(self, Source::At(_))
    }
}

/// How tall a row's button is: what stands in a button's place stands
/// level with where it would be.
const BUTTON: f32 = 28.0;

/// Something at a row's right that isn't a button, level with one.
fn level(ui: &mut Ui, shown: impl FnOnce(&mut Ui)) {
    let room = vec2(ui.available_width(), BUTTON);
    ui.allocate_ui_with_layout(room, Layout::right_to_left(Align::Center), shown);
}

/// The catalog, as far as it's got.
enum Read {
    Asked,
    Failed,
    Loaded(Catalog),
}

/// An extension's files, once they're asked for and until they've come.
enum Getting {
    Asked,
    Failed,
}

/// What's come of what was asked for.
enum Arrived {
    Catalog(Result<Catalog, Failure>),
    /// An extension's files, by what the extension goes by.
    Files(String, Result<Files, Failure>),
}

/// The extensions there are to download, while the window lists them.
pub struct Available {
    catalog: Read,
    /// The extensions being downloaded, by what each goes by.
    getting: HashMap<String, Getting>,
    /// Which asking of the catalog this is: what comes of an earlier
    /// one is passed over.
    round: u64,
    give: Sender<(u64, Arrived)>,
    arrived: Receiver<(u64, Arrived)>,
}

impl Available {
    /// The list, with the catalog asked for.
    pub fn asking(source: &Source, ctx: &egui::Context) -> Available {
        let (give, arrived) = mpsc::channel();
        let mut available = Available {
            catalog: Read::Asked,
            getting: HashMap::new(),
            round: 0,
            give,
            arrived,
        };
        available.ask_catalog(source, ctx);
        available
    }

    /// Asks `source` for something, off to one side where it takes a
    /// while, and has what comes of it arrive here.
    fn fetch(&self, source: &Source, ctx: &egui::Context, what: impl FnOnce(&Source) -> Arrived + Send + 'static) {
        // (A rehearsing copy of the app reaches nothing on the network:
        // quietly, what would come from there isn't there.)
        if crate::rehearsal::on() {
            return;
        }
        let (give, round) = (self.give.clone(), self.round);
        if source.waits() {
            let (source, ctx) = (source.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = give.send((round, what(&source)));
                ctx.request_repaint();
            });
        } else {
            // (Nothing to wait for.)
            let _ = give.send((round, what(source)));
        }
    }

    /// Asks for the catalog, from where it's kept.
    fn ask_catalog(&mut self, source: &Source, ctx: &egui::Context) {
        self.round += 1;
        self.catalog = Read::Asked;
        self.getting.clear();
        self.fetch(source, ctx, |source| Arrived::Catalog(source.catalog()));
    }

    /// Asks for an extension's files, to put it among the others.
    fn ask_files(&mut self, source: &Source, ctx: &egui::Context, extension: &CatalogExtension) {
        self.getting.insert(extension.id.clone(), Getting::Asked);
        let extension = extension.clone();
        self.fetch(source, ctx, move |source| {
            let files = source.files(&extension);
            Arrived::Files(extension.id, files)
        });
    }

    /// Takes in what's arrived since the last frame: gives the
    /// extensions whose files have come, each by what it goes by, to be
    /// put among the others.
    pub fn take_in(&mut self) -> Vec<(String, Files)> {
        let mut came = Vec::new();
        while let Ok((round, arrived)) = self.arrived.try_recv() {
            if round != self.round {
                continue;
            }
            match arrived {
                Arrived::Catalog(Ok(catalog)) => self.catalog = Read::Loaded(catalog),
                Arrived::Catalog(Err(_)) => self.catalog = Read::Failed,
                Arrived::Files(id, Ok(files)) => {
                    self.getting.remove(&id);
                    came.push((id, files));
                }
                Arrived::Files(id, Err(_)) => {
                    self.getting.insert(id, Getting::Failed);
                }
            }
        }
        came
    }

    /// The list of them, `tall`: a row each, with what the catalog says
    /// of it, as an extension that's there says it of itself, and at
    /// its right Download; Update, of one that's there in another
    /// version; or that it's installed. One being downloaded turns;
    /// one that couldn't be says so, with Try Again. `listed` are the
    /// extensions there are on the computer, and they're `kept` where
    /// there's a folder to keep them in. Until the catalog has come, or
    /// where it couldn't, that's said in the list's place.
    pub fn show(&mut self, ui: &mut Ui, source: &Source, listed: &[Extension], kept: bool, tall: f32) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let mut again = false;
        let mut wanted: Vec<CatalogExtension> = Vec::new();
        match &self.catalog {
            Read::Loaded(catalog) if !catalog.extensions.is_empty() => {
                egui::ScrollArea::vertical()
                    .id_salt("extensions-to-get")
                    .max_height(tall)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (place, extension) in catalog.extensions.iter().enumerate() {
                            if place > 0 {
                                extensions::rule(ui);
                            }
                            ui.add_space(10.0);
                            let getting = self.getting.get(&extension.id);
                            let there = listed.iter().find(|one| one.id == extension.id);
                            ui.horizontal_top(|ui| {
                                let wide = ui.available_width() - 156.0;
                                let mut lines = vec![
                                    (extension.description.clone(), 12.5, colors.text_secondary),
                                    (
                                        extensions::may(extension.changes, &extension.author),
                                        11.5,
                                        colors.text_secondary,
                                    ),
                                ];
                                if matches!(getting, Some(Getting::Failed)) {
                                    lines.push((said.couldnt_download.to_string(), 12.0, colors.error));
                                }
                                extensions::about(ui, wide, &extension.name, &extension.version, &lines);
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| match (getting, there) {
                                    (Some(Getting::Asked), _) => level(ui, |ui| {
                                        ui.add_space(10.0);
                                        ui.add(egui::Spinner::new().size(18.0));
                                    }),
                                    (Some(Getting::Failed), _) => {
                                        if widgets::capsule(ui, said.try_again, false, kept).clicked() {
                                            wanted.push(extension.clone());
                                        }
                                    }
                                    (None, Some(there)) if there.version() == Some(extension.version.as_str()) => {
                                        level(ui, |ui| {
                                            ui.add_space(4.0);
                                            let word = said.extensions.is_installed;
                                            extensions::quiet(ui, word, 12.0, colors.text_secondary);
                                        });
                                    }
                                    (None, Some(_)) => {
                                        if widgets::capsule(ui, said.update, true, kept).clicked() {
                                            wanted.push(extension.clone());
                                        }
                                    }
                                    (None, None) => {
                                        if widgets::capsule(ui, said.download, true, kept).clicked() {
                                            wanted.push(extension.clone());
                                        }
                                    }
                                });
                            });
                            ui.add_space(10.0);
                        }
                    });
            }
            // (As tall as the list is, whatever's said in its place.)
            other => {
                let room = vec2(ui.available_width(), tall);
                ui.allocate_ui(room, |ui| {
                    in_the_middle(ui, |ui| match other {
                        Read::Asked => {
                            ui.add(egui::Spinner::new().size(22.0));
                            ui.add_space(10.0);
                            widgets::quiet(ui, said.extensions.loading, 13.0);
                        }
                        Read::Failed => {
                            told(ui, said.extensions.couldnt_load, said.check_the_connection);
                            ui.add_space(14.0);
                            again = widgets::capsule(ui, said.try_again, true, true).clicked();
                        }
                        Read::Loaded(_) => told(ui, said.extensions.none_to_get, said.designs_come_later),
                    });
                });
            }
        }
        if again {
            self.ask_catalog(source, ui.ctx());
        }
        for extension in &wanted {
            self.ask_files(source, ui.ctx(), extension);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::path::Path;

    /// The catalog as the repository keeps it.
    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../extensions")
    }

    /// Serves a folder's files to whoever asks this computer for them,
    /// under `/kept`, as a site does: the address of its `index.json`.
    fn served(folder: PathBuf) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut asked = String::new();
                let mut lines = BufReader::new(&stream);
                if lines.read_line(&mut asked).is_err() {
                    continue;
                }
                let mut rest = String::new();
                while lines.read_line(&mut rest).is_ok_and(|read| read > 2) {
                    rest.clear();
                }
                let path = asked.split(' ').nth(1).unwrap_or_default();
                let file = (path.strip_prefix("/kept/"))
                    .filter(|file| !file.contains(".."))
                    .and_then(|file| std::fs::read(folder.join(file)).ok());
                let mut stream = &stream;
                let _ = match file {
                    Some(bytes) => {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            bytes.len()
                        );
                        stream
                            .write_all(head.as_bytes())
                            .and_then(|()| stream.write_all(&bytes))
                    }
                    None => {
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    }
                };
            }
        });
        format!("http://127.0.0.1:{port}/kept/index.json")
    }

    #[test]
    fn the_catalog_and_its_extensions_are_read_from_where_theyre_kept() {
        let source = Source::Folder(repository());
        let catalog = source.catalog().unwrap();
        assert!(!catalog.extensions.is_empty());
        // Every extension in it comes whole, as its folder has it.
        for extension in &catalog.extensions {
            let files = source.files(extension).unwrap_or_else(|_| panic!("{}", extension.id));
            let names: Vec<&String> = files.iter().map(|(file, _)| file).collect();
            assert_eq!(names, extension.files.iter().collect::<Vec<_>>());
            for (file, bytes) in &files {
                let kept = std::fs::read(repository().join(&extension.id).join(file)).unwrap();
                assert_eq!(*bytes, kept, "{file}");
            }
        }
        let stars = catalog.extension("scatter-stars").unwrap();
        assert!(stars.changes && !stars.version.is_empty() && stars.files.contains(&"star.svg".to_string()));
        // What isn't there couldn't be reached.
        let nowhere = Source::Folder(std::env::temp_dir().join("broidy-no-such-extensions"));
        assert_eq!(nowhere.catalog().err(), Some(Failure::Unreachable));
        let mut missing = stars.clone();
        missing.files.push("nothing.py".into());
        assert_eq!(source.files(&missing), Err(Failure::Unreachable));
        // By default, it's the repository's.
        assert_eq!(Source::default(), Source::At(CATALOG.to_string()));
    }

    #[test]
    fn the_catalog_is_read_from_an_address_as_from_a_folder() {
        let source = Source::At(served(repository()));
        let kept = Source::Folder(repository());
        let catalog = source.catalog().unwrap();
        assert_eq!(catalog, kept.catalog().unwrap());
        let stars = catalog.extension("scatter-stars").unwrap();
        assert_eq!(source.files(stars), kept.files(stars));
        // A file that isn't there, and an address nothing answers at.
        let mut missing = stars.clone();
        missing.files.push("nothing.py".into());
        assert_eq!(source.files(&missing), Err(Failure::Unreachable));
        let Source::At(address) = &source else { unreachable!() };
        let elsewhere = Source::At(address.replace("/kept/", "/lost/"));
        assert_eq!(elsewhere.catalog().err(), Some(Failure::Unreachable));
    }

    #[test]
    fn an_extension_too_large_or_that_cant_be_gone_by_isnt_downloaded() {
        let folder = std::env::temp_dir().join(format!("broidy-extension-catalog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let put = |file: &str, bytes: &[u8]| {
            let file = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        };
        let says = br#"{"name": "Count", "version": "1", "run": ["sh", "run.sh"]}"#;
        put("count/extension.json", says);
        put("count/run.sh", b"echo 3");
        put("large/extension.json", says);
        put("large/half.bin", &vec![0; MOST_BYTES as usize / 2]);
        put("large/more.bin", &vec![0; MOST_BYTES as usize / 2]);
        put("torn/extension.json", b"{");
        let extension = |id: &str, files: &[&str]| CatalogExtension {
            id: id.into(),
            name: "Count".into(),
            files: files.iter().map(|file| (*file).to_string()).collect(),
            ..CatalogExtension::default()
        };
        for source in [Source::Folder(folder.clone()), Source::At(served(folder.clone()))] {
            let count = source
                .files(&extension("count", &["extension.json", "run.sh"]))
                .unwrap();
            assert_eq!(count[1], ("run.sh".to_string(), b"echo 3".to_vec()));
            // More in all than one of the catalog may be; a file that
            // says nothing that can be gone by; and none that says.
            let large = extension("large", &["extension.json", "half.bin", "more.bin"]);
            assert_eq!(source.files(&large), Err(Failure::Unreachable));
            assert_eq!(
                source.files(&extension("torn", &["extension.json"])),
                Err(Failure::Unreadable)
            );
            assert_eq!(source.files(&extension("count", &["run.sh"])), Err(Failure::Unreadable));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
