//! The Mac's own menu bar, along the top of the screen.

use crate::app::Command;
use crate::panels::Panel;
use crate::settings::Look;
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
    /// The File menu's Print: its Worksheet and its Template, each to be
    /// chosen while there's a design showing with something sewn.
    print_worksheet: MenuItem,
    print_template: MenuItem,
    /// Cut, Copy and Paste in the Edit menu, each to be chosen while
    /// its key is the design's: a field that's being typed in has the
    /// key otherwise.
    cut: MenuItem,
    copy: MenuItem,
    paste: MenuItem,
    /// Group and Ungroup in the Edit menu, each to be chosen while
    /// there's a group to make of what's picked, or one to let go.
    group: MenuItem,
    ungroup: MenuItem,
    /// Create Outlines and Restore Lettering in the Edit menu, each to
    /// be chosen while there's lettering picked to make shapes of, or a
    /// shape picked that was made of lettering.
    create_outlines: MenuItem,
    restore_lettering: MenuItem,
    /// What the eye in the foot turns on and off, in the View menu:
    /// each with a check while it's shown. The grid is the design's
    /// own, and waits where none is showing.
    grid: CheckMenuItem,
    rulers: CheckMenuItem,
    /// Takes the guides off the cloth: it waits where the design that's
    /// showing has none.
    clear_guides: MenuItem,
    needle_points: CheckMenuItem,
    jump_stitches: CheckMenuItem,
    realistic_thread: CheckMenuItem,
    sewing_order: CheckMenuItem,
    sewing_area: CheckMenuItem,
    density: CheckMenuItem,
    /// The Gantt chart under the cloth, with a check while it's shown.
    gantt: CheckMenuItem,
    /// The panels in the View menu, each with a check while it's shown.
    panels: Vec<(Panel, CheckMenuItem)>,
    /// Under them, the Agent panel to write in: it waits while the AI
    /// features are off.
    ask_agent: MenuItem,
    /// The Extensions menu: the extensions it lists now (what each goes
    /// by, what it's called, whether it can be gone by), the item of
    /// each, and the one that shows their folder.
    extensions: Submenu,
    extended: Vec<(String, String, bool)>,
    extension_items: Vec<MenuItem>,
    extensions_get: MenuItem,
    extensions_add: MenuItem,
    extensions_manage: MenuItem,
    extensions_folder: MenuItem,
    chosen: Receiver<String>,
}

impl SystemMenu {
    /// Puts the menu up. To be called once the app is running.
    pub fn new(ctx: &egui::Context) -> Option<SystemMenu> {
        let said = words();
        let key = |with: Modifiers, code: Code| Some(Accelerator::new(with, code));
        let item = |id: &str, name: &str, keys: Option<Accelerator>| MenuItem::with_id(id, name, true, keys);
        let line = PredefinedMenuItem::separator;

        // (Quit is the app's own, with the system's name and key: the
        // system's would end the app there and then. It asks the window
        // to close, as its close button does, for the designs whose
        // changes aren't saved to be asked about first.)
        let own = Submenu::with_items(
            "Broidy",
            true,
            &[
                &item("about", said.about, None),
                &item("check-for-updates", said.check_for_updates, None),
                &line(),
                &item(
                    "settings",
                    &format!("{}…", said.settings.title),
                    key(CMD_OR_CTRL, Code::Comma),
                ),
                &line(),
                &PredefinedMenuItem::hide(Some(said.hide)),
                &PredefinedMenuItem::hide_others(Some(said.hide_others)),
                &PredefinedMenuItem::show_all(Some(said.show_all)),
                &line(),
                &item("quit", said.quit, key(CMD_OR_CTRL, Code::KeyQ)),
            ],
        )
        .ok()?;
        let recent = Submenu::new(said.open_recent, true);
        // Print, which opens as Open Recent does: the design's
        // production worksheet, with the key programs have for Print,
        // and its placement template.
        let print_worksheet = item(
            "print-worksheet",
            &format!("{}…", said.template.worksheet_item),
            key(CMD_OR_CTRL, Code::KeyP),
        );
        let print_template = item("print-template", &format!("{}…", said.template.template_item), None);
        let print = Submenu::with_items(said.template.print_it, true, &[&print_worksheet, &print_template]).ok()?;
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
                &item("send", &format!("{}…", said.send.title), None),
                &print,
            ],
        )
        .ok()?;
        // A drawing copied in another program pasted into the design;
        // and, under a line, what's done to what's picked: made one
        // group, or let out of its groups.
        let cut = item("cut", said.cut, key(CMD_OR_CTRL, Code::KeyX));
        let copy = item("copy", said.copy, key(CMD_OR_CTRL, Code::KeyC));
        let paste = item("paste", said.paste, key(CMD_OR_CTRL, Code::KeyV));
        let group = item("group", said.group, key(CMD_OR_CTRL, Code::KeyG));
        let ungroup = item("ungroup", said.ungroup, key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyG));
        // And, under another, the lettering picked made shapes like
        // any other, and shapes made so made lettering again.
        let create_outlines = item(
            "create-outlines",
            said.create_outlines,
            key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyO),
        );
        let restore_lettering = item("restore-lettering", said.restore_lettering, None);
        let edit = Submenu::with_items(
            said.edit,
            true,
            &[
                &cut,
                &copy,
                &paste,
                &line(),
                &group,
                &ungroup,
                &line(),
                &create_outlines,
                &restore_lettering,
            ],
        )
        .ok()?;
        // What the cloth is seen at; between two lines, what the eye in
        // the foot turns on and off, in its order, each with a check
        // while it's shown; and the panels, each with a check while
        // it's shown.
        let check = |id: &str, name: &str, checked: bool| CheckMenuItem::with_id(id, name, true, checked, None);
        let grid = check("grid", said.grid, true);
        let rulers = check("rulers", said.rulers, true);
        let needle_points = check("needle-points", said.view_needle_points, false);
        let jump_stitches = check("jump-stitches", said.view_jump_stitches, false);
        let realistic_thread = check("realistic-thread", said.view_realistic_thread, false);
        let sewing_order = check("sewing-order", said.view_sewing_order, false);
        let sewing_area = check("sewing-area", said.view_sewing_area, false);
        let density = check("density-heatmap", said.view_density_heatmap, false);
        let gantt = check("gantt", said.gantt_chart, false);
        let clear_guides = MenuItem::with_id("clear-guides", said.clear_ruled, false, None);
        let view = Submenu::with_items(
            said.view,
            true,
            &[
                &item("zoom-in", said.view_zoom_in, key(CMD_OR_CTRL, Code::Equal)),
                &item("zoom-out", said.view_zoom_out, key(CMD_OR_CTRL, Code::Minus)),
                &item("zoom-to-fit", said.zoom_to_fit, key(CMD_OR_CTRL, Code::Digit0)),
                &item("actual-size", said.actual_size, key(CMD_OR_CTRL, Code::Digit1)),
                &line(),
                &grid,
                &rulers,
                &needle_points,
                &jump_stitches,
                &realistic_thread,
                &sewing_order,
                &sewing_area,
                &density,
                &clear_guides,
                &line(),
                &gantt,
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
        let ask_agent = item("ask-agent", said.assistant.ask_agent, key(CMD_OR_CTRL, Code::KeyK));
        view.append_items(&[&line(), &ask_agent]).ok()?;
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
        // The extensions there are, listed as they're found; and, under
        // a line, the folder they're kept in.
        let extensions = Submenu::new(said.extensions.menu, true);
        let extensions_get = item("extensions-get", said.extensions.get, None);
        let extensions_add = item("extensions-add", said.extensions.add, None);
        let extensions_manage = item("extensions-manage", said.extensions.manage, None);
        let extensions_folder = item("extensions-folder", said.extensions.open_folder, None);
        let menu = Menu::with_items(&[&own, &file, &edit, &view, &extensions, &window, &help]).ok()?;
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
            print_worksheet,
            print_template,
            cut,
            copy,
            paste,
            group,
            ungroup,
            create_outlines,
            restore_lettering,
            grid,
            rulers,
            clear_guides,
            needle_points,
            jump_stitches,
            realistic_thread,
            sewing_order,
            sewing_area,
            density,
            gantt,
            panels,
            ask_agent,
            extensions,
            extended: Vec::new(),
            extension_items: Vec::new(),
            extensions_get,
            extensions_add,
            extensions_manage,
            extensions_folder,
            chosen,
        };
        menu.list(&[]);
        menu.list_extensions(&[]);
        Some(menu)
    }

    /// Has the Extensions menu list these.
    fn list_extensions(&mut self, listed: &[(String, String, bool)]) {
        while self.extensions.remove_at(0).is_some() {}
        self.extension_items.clear();
        for (i, (_, name, _)) in listed.iter().enumerate() {
            let item = MenuItem::with_id(format!("extension-{i}"), name, false, None);
            let _ = self.extensions.append(&item);
            self.extension_items.push(item);
        }
        if listed.is_empty() {
            let _ = self
                .extensions
                .append(&MenuItem::new(words().extensions.none, false, None));
        }
        let _ = self.extensions.append(&PredefinedMenuItem::separator());
        let _ = self.extensions.append(&self.extensions_get);
        let _ = self.extensions.append(&self.extensions_add);
        let _ = self.extensions.append(&self.extensions_manage);
        let _ = self.extensions.append(&self.extensions_folder);
        self.extended = listed.to_vec();
    }

    /// Has the Extensions menu list these extensions (what each goes
    /// by, what it's called, and whether it can be gone by), each to be
    /// chosen while one `can` be run; and offer their folder where
    /// there's one to keep them in.
    pub fn extends(&mut self, listed: &[(String, String, bool)], can: bool, kept: bool) {
        if self.extended != listed {
            self.list_extensions(listed);
        }
        for (item, (_, _, sound)) in self.extension_items.iter().zip(listed) {
            if item.is_enabled() != (can && *sound) {
                item.set_enabled(can && *sound);
            }
        }
        for item in [&self.extensions_add, &self.extensions_folder] {
            if item.is_enabled() != kept {
                item.set_enabled(kept);
            }
        }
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
                "send" => Some(Command::Send),
                "print-worksheet" => Some(Command::PrintWorksheet),
                "print-template" => Some(Command::PrintTemplate),
                "cut" => Some(Command::Cut),
                "copy" => Some(Command::Copy),
                "paste" => Some(Command::Paste),
                "group" => Some(Command::Group),
                "ungroup" => Some(Command::Ungroup),
                "create-outlines" => Some(Command::CreateOutlines),
                "restore-lettering" => Some(Command::RestoreLettering),
                "zoom-in" => Some(Command::ZoomIn),
                "zoom-out" => Some(Command::ZoomOut),
                "zoom-to-fit" => Some(Command::ZoomToFit),
                "actual-size" => Some(Command::ActualSize),
                "grid" => Some(Command::Grid),
                "rulers" => Some(Command::Rulers),
                "clear-guides" => Some(Command::ClearGuides),
                "needle-points" => Some(Command::NeedlePoints),
                "jump-stitches" => Some(Command::JumpStitches),
                "realistic-thread" => Some(Command::RealisticThread),
                "sewing-order" => Some(Command::SewingOrder),
                "sewing-area" => Some(Command::SewingArea),
                "density-heatmap" => Some(Command::DensityHeatmap),
                "gantt" => Some(Command::Gantt),
                "ask-agent" => Some(Command::AskAgent),
                "about" | "about-in-help" => Some(Command::About),
                "settings" => Some(Command::Settings),
                "check-for-updates" => Some(Command::CheckForUpdates),
                "whats-new" => Some(Command::WhatsNew),
                "contact-support" => Some(Command::ContactSupport),
                "quit" => Some(Command::Quit),
                "extensions-folder" => Some(Command::ExtensionsFolder),
                "extensions-get" => Some(Command::GetExtensions),
                "extensions-add" => Some(Command::AddExtension),
                "extensions-manage" => Some(Command::ManageExtensions),
                extension if extension.starts_with("extension-") => (extension.strip_prefix("extension-"))
                    .and_then(|i| self.extended.get(i.parse::<usize>().ok()?))
                    .map(|(id, _, _)| Command::Extension(id.clone())),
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

    /// Has the File menu's Print offer its Worksheet and its Template
    /// while there's a worksheet and a template to print: a design
    /// showing, with something sewn. (Worksheet's key does nothing while
    /// it waits.)
    pub fn prints(&self, can: bool) {
        for item in [&self.print_worksheet, &self.print_template] {
            if item.is_enabled() != can {
                item.set_enabled(can);
            }
        }
    }

    /// Has the Edit menu offer Cut and Copy while there's something
    /// picked to copy and their keys are the design's, and Paste while
    /// its key is (one that isn't offered leaves its key to the window,
    /// for the field that's being typed in); Group and Ungroup while
    /// there's a group to make, or one to let go; and Create Outlines
    /// and Restore Lettering (`words`: the one, then the other) while
    /// there's lettering picked, or a shape that was made of it.
    pub fn offers(&self, copy: bool, paste: bool, group: bool, ungroup: bool, words: (bool, bool)) {
        for (item, can) in [
            (&self.cut, copy),
            (&self.copy, copy),
            (&self.paste, paste),
            (&self.group, group),
            (&self.ungroup, ungroup),
            (&self.create_outlines, words.0),
            (&self.restore_lettering, words.1),
        ] {
            if item.is_enabled() != can {
                item.set_enabled(can);
            }
        }
    }

    /// Has the View menu check what the eye in the foot has on (the
    /// grid, of the design that's showing: it waits where there's
    /// none), the Gantt chart while it's shown, and the panels that
    /// are shown, in their order, and no others.
    pub fn shows(&self, shown: &[bool], grid: Option<bool>, rulers: bool, guides: bool, look: Look, gantt: bool) {
        if self.grid.is_enabled() != grid.is_some() {
            self.grid.set_enabled(grid.is_some());
        }
        if self.clear_guides.is_enabled() != guides {
            self.clear_guides.set_enabled(guides);
        }
        for (item, on) in [
            (&self.grid, grid.unwrap_or(false)),
            (&self.rulers, rulers),
            (&self.needle_points, look.needle_points),
            (&self.jump_stitches, look.jumps),
            (&self.realistic_thread, look.realistic_thread),
            (&self.sewing_order, look.sewing_order),
            (&self.sewing_area, look.sewing_area),
            (&self.density, look.density),
            (&self.gantt, gantt),
        ] {
            if item.is_checked() != on {
                item.set_checked(on);
            }
        }
        for ((_, item), shown) in self.panels.iter().zip(shown) {
            if item.is_checked() != *shown {
                item.set_checked(*shown);
            }
        }
    }

    /// Has the View menu offer Ask Agent… while the Agent panel can be
    /// brought: in the work area, the AI features on. (Its key does
    /// nothing while it waits.)
    pub fn asks(&self, can: bool) {
        if self.ask_agent.is_enabled() != can {
            self.ask_agent.set_enabled(can);
        }
    }
}
