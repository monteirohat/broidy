//! The system's dialogs for files, every one made here: Open, Save As,
//! Import…, Export's folder and archive, Send to Machine's files, a
//! template's PDF, a lesson's video, a reference image, a picture for
//! the Agent panel, a shape of one's own, a color table, an extension
//! and an SVG to begin a pattern from.
//!
//! On Windows and Linux each is given the window the app is drawn in as
//! its own: it opens in front of it and goes with it, and the window
//! waits until it's closed. Not given one, a dialog on Windows is a
//! window of its own, which can open behind the app's or on another
//! screen, has a button of its own in the taskbar, and leaves the app's
//! window to be used while it's open. On Linux the window is handed to
//! the system's portal for files, by its X11 number, or on Wayland as
//! the compositor lets one program name another's window (where it
//! doesn't, or the portal isn't there, the dialog is as it was). On a
//! Mac the panel is in front of the app and keeps it waiting as it is:
//! given the window, it would be a sheet on it, so it's given none.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::cell::RefCell;
use std::sync::{Arc, Weak};

/// What a dialog can be given as its window.
pub trait Window: HasWindowHandle + HasDisplayHandle {}

impl<W: HasWindowHandle + HasDisplayHandle + ?Sized> Window for W {}

thread_local! {
    /// The window the app was last drawn in (the dialogs are asked for
    /// as it's drawn, on its thread). Not kept alive by being kept here.
    static DRAWN_IN: RefCell<Option<Weak<dyn Window>>> = const { RefCell::new(None) };
}

/// The window the app is drawn in, told each drawing: none in a test's
/// frame, which is in no window.
pub fn drawn_in(frame: &eframe::Frame) {
    keep(frame.winit_window().map(|window| {
        let window: Arc<dyn Window> = window.clone();
        Arc::downgrade(&window)
    }));
}

/// The window kept for the dialogs.
fn keep(window: Option<Weak<dyn Window>>) {
    DRAWN_IN.with(|kept| *kept.borrow_mut() = window);
}

/// The window kept for the dialogs, while it's there.
fn window() -> Option<Arc<dyn Window>> {
    DRAWN_IN.with(|kept| kept.borrow().as_ref().and_then(Weak::upgrade))
}

/// A dialog for files, the system's: the window's own where the system
/// ties one to it. What it offers, where it starts and what it's called
/// are set on it as ever.
pub fn new() -> rfd::FileDialog {
    made(window().as_deref(), std::env::consts::OS)
}

/// A dialog for files on the system named (as `std::env::consts::OS`
/// names it), given `window` as its own on Windows and Linux.
fn made(window: Option<&dyn Window>, system: &str) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    match window {
        Some(window) if matches!(system, "windows" | "linux") => dialog.set_parent(window),
        _ => dialog,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raw_window_handle::{DisplayHandle, HandleError, RawWindowHandle, Win32WindowHandle, WindowHandle};
    use std::num::NonZeroIsize;
    use std::path::{Path, PathBuf};

    /// A window that isn't one: a handle for a dialog to be told, never
    /// shown (no dialog is asked of anything here).
    struct Stand;

    impl HasWindowHandle for Stand {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let raw = RawWindowHandle::Win32(Win32WindowHandle::new(NonZeroIsize::new(0x2468).unwrap()));
            // SAFETY: the handle is only read back from the dialog it's
            // given to, which is never shown.
            Ok(unsafe { WindowHandle::borrow_raw(raw) })
        }
    }

    impl HasDisplayHandle for Stand {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            Ok(DisplayHandle::windows())
        }
    }

    /// A dialog as it's set to be shown (rfd keeps what it's told to
    /// itself, and says it so).
    fn set(dialog: &rfd::FileDialog) -> String {
        format!("{dialog:?}")
    }

    #[test]
    fn a_dialog_is_the_windows_own_on_windows_and_linux_and_not_on_a_mac() {
        let plain = set(&rfd::FileDialog::new());
        let owned = set(&rfd::FileDialog::new().set_parent(&Stand));
        assert_ne!(plain, owned, "a dialog told its window says so");
        for system in ["windows", "linux"] {
            assert_eq!(set(&made(Some(&Stand), system)), owned, "on {system}");
            // (None to give: drawn in no window yet, or in a test's.)
            assert_eq!(set(&made(None, system)), plain, "on {system}, with no window");
        }
        // The Mac's panel is in front of the app and keeps it waiting
        // as it is: given the window, it would be a sheet on it.
        assert_eq!(set(&made(Some(&Stand), "macos")), plain);
    }

    #[test]
    fn a_dialog_is_given_the_window_the_app_was_last_drawn_in_while_its_there() {
        let drawn: Arc<dyn Window> = Arc::new(Stand);
        keep(Some(Arc::downgrade(&drawn)));
        let kept = window().expect("the window drawn in is kept");
        assert_eq!(
            kept.window_handle().unwrap().as_raw(),
            Stand.window_handle().unwrap().as_raw()
        );
        assert_eq!(set(&new()), set(&made(Some(&Stand), std::env::consts::OS)));
        drop(kept);
        // Kept, it isn't kept alive: gone, there's none to give.
        drop(drawn);
        assert!(window().is_none());
        assert_eq!(set(&new()), set(&rfd::FileDialog::new()));
    }

    /// Every file of the app's code, under `folder`.
    fn code_in(folder: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                code_in(&path, files);
            } else if path.extension().is_some_and(|ending| ending == "rs") {
                files.push(path);
            }
        }
    }

    #[test]
    fn every_dialog_for_files_is_made_here() {
        let code = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let here = code.join("dialog.rs");
        let mut files = Vec::new();
        code_in(&code, &mut files);
        files.sort();
        assert!(files.len() > 100, "the app's code is read: {} files", files.len());
        let mut elsewhere = Vec::new();
        for file in files.iter().filter(|file| **file != here) {
            let text = std::fs::read_to_string(file).unwrap();
            for (at, line) in text.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("//") {
                    continue;
                }
                if line.contains("rfd::") || line.contains("use rfd") || line.contains("rfd as") {
                    let name = file.strip_prefix(&code).unwrap().display();
                    elsewhere.push(format!("{name}:{}", at + 1));
                }
            }
        }
        assert!(
            elsewhere.is_empty(),
            "{} dialogs made elsewhere, with no window given: {elsewhere:?}",
            elsewhere.len()
        );
    }
}
