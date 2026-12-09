//! The Mac's own menu bar, along the top of the screen.

use crate::app::Command;
use crate::words::words;
use eframe::egui;
use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// The menu bar, and what's been chosen in it.
pub struct SystemMenu {
    /// Kept for as long as the menu is up.
    _menu: Menu,
    recent: Submenu,
    /// The files Open Recent lists now.
    listed: Vec<PathBuf>,
    chosen: Receiver<String>,
}

impl SystemMenu {
    /// Puts the menu up. To be called once the app is running.
    pub fn new(ctx: &egui::Context) -> Option<SystemMenu> {
        let said = words();
        let key = |with: Modifiers, code: Code| Some(Accelerator::new(with, code));
        let item = |id: &str, name: &str, keys: Option<Accelerator>| MenuItem::with_id(id, name, true, keys);
        let line = PredefinedMenuItem::separator;

        let own = Submenu::with_items(
            "Broidy",
            true,
            &[
                &PredefinedMenuItem::about(Some(said.about), None),
                &line(),
                &PredefinedMenuItem::hide(Some(said.hide)),
                &PredefinedMenuItem::hide_others(Some(said.hide_others)),
                &PredefinedMenuItem::show_all(Some(said.show_all)),
                &line(),
                &PredefinedMenuItem::quit(Some(said.quit)),
            ],
        )
        .ok()?;
        let recent = Submenu::new(said.open_recent, true);
        let file = Submenu::with_items(
            said.file,
            true,
            &[
                &item("new", said.new, key(CMD_OR_CTRL, Code::KeyN)),
                &item("open", &format!("{}…", said.open), key(CMD_OR_CTRL, Code::KeyO)),
                &recent,
                &item("gallery", said.gallery, None),
                &line(),
                &item("save", said.save, key(CMD_OR_CTRL, Code::KeyS)),
                &item(
                    "save-as",
                    &format!("{}…", said.save_as),
                    key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyS),
                ),
            ],
        )
        .ok()?;
        let menu = Menu::with_items(&[&own, &file]).ok()?;
        menu.init_for_nsapp();

        // What's chosen wakes the window, which then asks what it was.
        let (choose, chosen) = channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let _ = choose.send(event.id.0);
            ctx.request_repaint();
        }));
        let mut menu = SystemMenu {
            _menu: menu,
            recent,
            listed: Vec::new(),
            chosen,
        };
        menu.list(&[]);
        Some(menu)
    }

    /// Has Open Recent list these files.
    fn list(&mut self, files: &[PathBuf]) {
        while self.recent.remove_at(0).is_some() {}
        for (i, file) in files.iter().enumerate() {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let _ = self
                .recent
                .append(&MenuItem::with_id(format!("recent-{i}"), name, true, None));
        }
        if files.is_empty() {
            let _ = self
                .recent
                .append(&MenuItem::new(words().nothing_opened_lately, false, None));
        }
        self.listed = files.to_vec();
    }

    /// The commands chosen since it was last asked. `recent` is what
    /// Open Recent is to list from now on.
    pub fn commands(&mut self, recent: &[PathBuf]) -> Vec<Command> {
        let mut commands = Vec::new();
        while let Ok(id) = self.chosen.try_recv() {
            commands.extend(match id.as_str() {
                "new" => Some(Command::New),
                "open" => Some(Command::Open),
                "gallery" => Some(Command::Gallery),
                "save" => Some(Command::Save),
                "save-as" => Some(Command::SaveAs),
                other => (other.strip_prefix("recent-"))
                    .and_then(|i| self.listed.get(i.parse::<usize>().ok()?))
                    .map(|file| Command::OpenFile(file.clone())),
            });
        }
        if self.listed != recent {
            self.list(recent);
        }
        commands
    }
}
