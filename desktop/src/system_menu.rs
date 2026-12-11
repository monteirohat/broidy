//! The Mac's own menu bar, along the top of the screen.

use crate::app::Command;
use crate::panels::Panel;
use crate::words::words;
use eframe::egui;
use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// The menu bar, and what's been chosen in it.
pub struct SystemMenu {
    /// Kept for as long as the menu is up.
    _menu: Menu,
    recent: Submenu,
    /// The files Open Recent lists now.
    listed: Vec<PathBuf>,
    /// Group and Ungroup in the Edit menu, each to be chosen while
    /// there's a group to make of what's picked, or one to let go.
    group: MenuItem,
    ungroup: MenuItem,
    /// The rulers in the View menu, with a check while they're shown;
    /// and the objects' numbers in the sewing order, the same way.
    rulers: CheckMenuItem,
    sewing_order: CheckMenuItem,
    /// The panels in the View menu, each with a check while it's shown.
    panels: Vec<(Panel, CheckMenuItem)>,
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
                &item("about", said.about, None),
                &item("check-for-updates", said.check_for_updates, None),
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
                &line(),
                &item("export", &format!("{}…", said.export), key(CMD_OR_CTRL, Code::KeyE)),
            ],
        )
        .ok()?;
        // What's done to what's picked: made one group, or let out of
        // its groups.
        let group = item("group", said.group, key(CMD_OR_CTRL, Code::KeyG));
        let ungroup = item("ungroup", said.ungroup, key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyG));
        let edit = Submenu::with_items(said.edit, true, &[&group, &ungroup]).ok()?;
        // What the cloth is seen at; between two lines, the rulers and
        // the sewing order's numbers, each with a check while it's
        // shown; and the panels, each with a check while it's shown.
        let rulers = CheckMenuItem::with_id("rulers", said.rulers, true, true, None);
        let sewing_order = CheckMenuItem::with_id("sewing-order", said.view_sewing_order, true, false, None);
        let view = Submenu::with_items(
            said.view,
            true,
            &[
                &item("zoom-in", said.view_zoom_in, key(CMD_OR_CTRL, Code::Equal)),
                &item("zoom-out", said.view_zoom_out, key(CMD_OR_CTRL, Code::Minus)),
                &item("zoom-to-fit", said.zoom_to_fit, key(CMD_OR_CTRL, Code::Digit0)),
                &item("actual-size", said.actual_size, key(CMD_OR_CTRL, Code::Digit1)),
                &line(),
                &rulers,
                &sewing_order,
                &line(),
            ],
        )
        .ok()?;
        // What the window itself does: fill the screen, or come back
        // out of that. (The system's own item: it names itself as the
        // window is, and has the system's keys.)
        let window = Submenu::with_items(
            said.window,
            true,
            &[&PredefinedMenuItem::fullscreen(Some(said.enter_full_screen))],
        )
        .ok()?;
        let mut panels = Vec::new();
        for panel in Panel::ALL {
            let shown = CheckMenuItem::with_id(format!("panel-{}", panel.name()), panel.title(), true, true, None);
            view.append(&shown).ok()?;
            panels.push((panel, shown));
        }
        // About the app: what it is (as the app's own menu has it),
        // what's new in this version and, under a line, a message to
        // the people who make it.
        let help = Submenu::with_items(
            said.help,
            true,
            &[
                &item("about-in-help", said.about, None),
                &item("whats-new", said.whats_new, None),
                &line(),
                &item("contact-support", said.contact_support, None),
            ],
        )
        .ok()?;
        let menu = Menu::with_items(&[&own, &file, &edit, &view, &window, &help]).ok()?;
        menu.init_for_nsapp();
        #[cfg(target_os = "macos")]
        help.set_as_help_menu_for_nsapp();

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
            group,
            ungroup,
            rulers,
            sewing_order,
            panels,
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
                "export" => Some(Command::Export),
                "group" => Some(Command::Group),
                "ungroup" => Some(Command::Ungroup),
                "zoom-in" => Some(Command::ZoomIn),
                "zoom-out" => Some(Command::ZoomOut),
                "zoom-to-fit" => Some(Command::ZoomToFit),
                "actual-size" => Some(Command::ActualSize),
                "rulers" => Some(Command::Rulers),
                "sewing-order" => Some(Command::SewingOrder),
                "about" | "about-in-help" => Some(Command::About),
                "check-for-updates" => Some(Command::CheckForUpdates),
                "whats-new" => Some(Command::WhatsNew),
                "contact-support" => Some(Command::ContactSupport),
                panel if panel.starts_with("panel-") => (self.panels.iter())
                    .find(|(_, shown)| shown.id().0 == panel)
                    .map(|(panel, _)| Command::Panel(*panel)),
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

    /// Has the Edit menu offer Group and Ungroup while there's a group
    /// to make, or one to let go.
    pub fn offers(&self, group: bool, ungroup: bool) {
        for (item, can) in [(&self.group, group), (&self.ungroup, ungroup)] {
            if item.is_enabled() != can {
                item.set_enabled(can);
            }
        }
    }

    /// Has the View menu check the rulers while they're shown, the
    /// sewing order while the objects are numbered, and the panels that
    /// are shown, in their order, and no others.
    pub fn shows(&self, shown: &[bool], rulers: bool, sewing_order: bool) {
        if self.rulers.is_checked() != rulers {
            self.rulers.set_checked(rulers);
        }
        if self.sewing_order.is_checked() != sewing_order {
            self.sewing_order.set_checked(sewing_order);
        }
        for ((_, item), shown) in self.panels.iter().zip(shown) {
            if item.is_checked() != *shown {
                item.set_checked(*shown);
            }
        }
    }
}
