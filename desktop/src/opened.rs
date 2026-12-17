//! The kinds of file Broidy opens, which each system is told it opens,
//! for it to be among the programs offered for one (Open With, in the
//! Finder; Open with, in Windows' Explorer; a desktop's file manager on
//! Linux): offered, not made the one a kind opens with, which stays as
//! it was. What the system is told is in the files the app is packed
//! with: desktop/macos/Bundle.plist, desktop/windows/installer.iss and
//! desktop/windows/store/AppxManifest.xml, desktop/linux/broidy.desktop
//! and desktop/linux/broidy-mime.xml.
//!
//! A file opened so reaches the app as it starts, named on its command
//! line (see main.rs), on Windows and Linux. A Mac says it otherwise,
//! as it starts or once it's running, to a handler of its own that's
//! put in place here: its files are kept for the window, which opens
//! them next time it's drawn, and is woken to.

use broidy_engine::{io, raster};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// What a file Broidy opens ends in: a design (an SVG), a machine's file,
/// or a picture, which is sewn as a photo or made shapes.
pub fn kinds() -> Vec<&'static str> {
    (io::machine_file_extensions().into_iter())
        .chain([crate::document::DESIGN_EXTENSION])
        .chain(raster::FILE_EXTENSIONS)
        .collect()
}

/// The files the system asked to have opened, until the window takes
/// them; and the window, to be woken to them.
static ASKED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WINDOW: OnceLock<egui::Context> = OnceLock::new();

/// Files to open, asked for by the system: the window opens them the
/// next time it's drawn, which is now.
pub fn ask(files: impl IntoIterator<Item = PathBuf>) {
    if let Ok(mut asked) = ASKED.lock() {
        asked.extend(files);
    }
    if let Some(window) = WINDOW.get() {
        window.request_repaint();
    }
}

/// The files asked for since this was last asked, in the order they
/// were.
pub fn take() -> Vec<PathBuf> {
    (ASKED.lock())
        .map(|mut asked| std::mem::take(&mut *asked))
        .unwrap_or_default()
}

/// The window that opens them: woken whenever there are some.
pub fn wakes(window: &egui::Context) {
    let _ = WINDOW.set(window.clone());
}

/// Has the system's word that a file is to be opened heard, from now
/// on: on a Mac, before the app is started, for a file it's started to
/// open to be heard too. (Elsewhere they're on the command line.)
pub fn listen() {
    #[cfg(target_os = "macos")]
    mac::listen();
}

/// What a Mac says: an Apple event, to open documents. Its handler is put
/// in place as the app is about to have finished starting, when the
/// system has put its own there and before it says which files it was
/// started to open (Apple's word on where an app's own goes); the window
/// isn't told by the library that draws it.
#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol};
    use objc2::{AnyThread, define_class, msg_send, sel};
    use objc2_app_kit::NSApplicationWillFinishLaunchingNotification;
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter};

    /// The event's class and kind ('aevt', 'odoc'), and the word its
    /// files are under ('----').
    const CORE: u32 = u32::from_be_bytes(*b"aevt");
    const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        // SAFETY: NSObject asks nothing of what's made from it, and this
        // has nothing to drop.
        #[unsafe(super(NSObject))]
        #[name = "BroidyOpened"]
        struct Listener;

        unsafe impl NSObjectProtocol for Listener {}

        impl Listener {
            /// The app is about to have finished starting: the handler
            /// is put in place.
            #[unsafe(method(launching:))]
            fn launching(&self, _said: &NSNotification) {
                let events = NSAppleEventManager::sharedAppleEventManager();
                // SAFETY: the handler is this, which has the method the
                // selector names and stays as long as the app runs; the
                // class and the kind are the event's four letters.
                unsafe {
                    let _: () = msg_send![
                        &events,
                        setEventHandler: self,
                        andSelector: sel!(open:withReply:),
                        forEventClass: super::mac::CORE,
                        andEventID: super::mac::OPEN_DOCUMENTS,
                    ];
                }
            }

            /// Documents to open: the files among them are asked for.
            #[unsafe(method(open:withReply:))]
            fn open(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                // SAFETY: the word is the four letters its list is under.
                let list: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: super::mac::DIRECT_OBJECT] };
                let Some(list) = list else {
                    return;
                };
                let files = (1..=list.numberOfItems())
                    .filter_map(|at| list.descriptorAtIndex(at))
                    .filter_map(|item| item.fileURLValue())
                    .filter_map(|url| url.to_file_path());
                super::ask(files.collect::<Vec<_>>());
            }
        }
    );

    impl Listener {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            // SAFETY: NSObject's own init.
            unsafe { msg_send![super(this), init] }
        }
    }

    pub fn listen() {
        let listener = Listener::new();
        let center = NSNotificationCenter::defaultCenter();
        // SAFETY: the listener has the method the selector names, and
        // stays as long as the app runs (neither the center nor the
        // events keep it, so it's never let go of).
        unsafe {
            center.addObserver_selector_name_object(
                &listener,
                sel!(launching:),
                Some(NSApplicationWillFinishLaunchingNotification),
                None,
            );
        }
        std::mem::forget(listener);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the files the app is packed with say.
    const MAC: &str = include_str!("../macos/Bundle.plist");
    const INSTALLER: &str = include_str!("../windows/installer.iss");
    const STORE: &str = include_str!("../windows/store/AppxManifest.xml");
    const LINUX: &str = include_str!("../linux/broidy.desktop");
    const LINUX_KINDS: &str = include_str!("../linux/broidy-mime.xml");

    #[test]
    fn its_every_kind_of_file_and_only_those() {
        let kinds = kinds();
        for kind in [
            "svg", "pes", "pec", "dst", "exp", "jef", "vp3", "pen", "cse", "zhs", "png", "jpg", "gif",
        ] {
            assert!(kinds.contains(&kind), "{kind}");
        }
        let mut once = kinds.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), kinds.len());
    }

    #[test]
    fn a_mac_is_told_of_every_kind_and_offers_broidy_for_it_alone() {
        // Each among the document types' extensions.
        let listed: Vec<&str> = (MAC.split("<key>CFBundleTypeExtensions</key>").skip(1))
            .flat_map(|types| types.split("</array>").next().unwrap_or("").split("<string>").skip(1))
            .filter_map(|kind| kind.split("</string>").next())
            .collect();
        let mut kinds = kinds();
        kinds.sort_unstable();
        let mut said = listed.clone();
        said.sort_unstable();
        assert_eq!(said, kinds);
        // Each kind among the others that open it, never their own.
        let types = MAC.matches("<key>CFBundleTypeExtensions</key>").count();
        assert!(types > 0);
        assert_eq!(MAC.matches("<key>LSHandlerRank</key>").count(), types);
        assert_eq!(MAC.matches("<string>Alternate</string>").count(), types);
    }

    #[test]
    fn windows_is_told_of_every_kind_by_the_installer_and_the_store() {
        for kind in kinds() {
            // Among the programs a kind is opened with, not in place of
            // the one it opens with.
            let among = format!(
                r#"Subkey: "Software\Classes\.{kind}\OpenWithProgids"; ValueType: string; ValueName: "Broidy.File""#
            );
            assert!(INSTALLER.contains(&among), "{kind}");
            let supported = format!(
                r#"Subkey: "Software\Classes\Applications\Broidy.exe\SupportedTypes"; ValueType: string; ValueName: ".{kind}""#
            );
            assert!(INSTALLER.contains(&supported), "{kind}");
            assert!(
                STORE.contains(&format!("<uap:FileType>.{kind}</uap:FileType>")),
                "{kind}"
            );
        }
        assert!(INSTALLER.contains("ChangesAssociations=yes"));
        // (Nothing's made the program a kind opens with.)
        assert!(!INSTALLER.contains(r#"ValueName: ""; ValueData: "Broidy.File""#));
        // What's opened is named to it on its command line.
        assert!(INSTALLER.contains(r#"ValueData: """{app}\Broidy.exe"" ""%1""""#));
        assert_eq!(STORE.matches("<uap:FileType>").count(), kinds().len());
    }

    #[test]
    fn linux_is_told_of_every_kind_by_its_desktop_entry() {
        // The kinds of file the entry is for, and the patterns each is
        // known by: the system's, or (a machine's) those Broidy says.
        let types: Vec<&str> = (LINUX.lines())
            .find_map(|line| line.strip_prefix("MimeType="))
            .expect("the kinds it opens")
            .split(';')
            .filter(|kind| !kind.is_empty())
            .collect();
        let known = [
            ("svg", "image/svg+xml"),
            ("png", "image/png"),
            ("jpg", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("bmp", "image/bmp"),
            ("gif", "image/gif"),
        ];
        for kind in kinds() {
            let named = match known.iter().find(|(known, _)| *known == kind) {
                Some((_, named)) => named.to_string(),
                None => {
                    let named = format!("application/x-embroidery-{kind}");
                    let said = format!(r#"<mime-type type="{named}">"#);
                    let at = LINUX_KINDS
                        .find(&said)
                        .unwrap_or_else(|| panic!("{kind} in the kinds Broidy says"));
                    let its = &LINUX_KINDS[at..LINUX_KINDS[at..]
                        .find("</mime-type>")
                        .map_or(LINUX_KINDS.len(), |end| at + end)];
                    assert!(its.contains(&format!(r#"<glob pattern="*.{kind}"/>"#)), "{kind}");
                    named
                }
            };
            assert!(types.contains(&named.as_str()), "{kind}: {named}");
        }
        assert!(LINUX.contains("Exec=broidy %F"));
    }

    #[test]
    fn files_asked_for_are_kept_for_the_window_in_the_order_they_were() {
        let (one, two) = (PathBuf::from("/a/rose.pes"), PathBuf::from("/a/daisy.svg"));
        ask([one.clone()]);
        ask([two.clone()]);
        let taken = take();
        // (Another test may have asked at the same time: these are
        // among them, in their order.)
        let (a, b) = (
            taken.iter().position(|file| *file == one),
            taken.iter().position(|file| *file == two),
        );
        assert!(a.zip(b).is_some_and(|(a, b)| a < b), "{taken:?}");
        assert!(!take().contains(&one));
    }
}
