//! The Mac's own menu bar, along the top of the screen.

use crate::app::Command;
use crate::panels::Panel;
use crate::settings::Look;
use crate::words::{Words, words};
use eframe::egui;
use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::path::{Path, PathBuf};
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
    /// The File menu's Import…, to be chosen while there's a design
    /// showing to add a file to, as Paste is.
    import: MenuItem,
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
    /// own, and waits where none is showing. After the rulers, the
    /// guides, shown or hidden apart from them.
    grid: CheckMenuItem,
    rulers: CheckMenuItem,
    guides: CheckMenuItem,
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
        // (Import…, kept to be offered while there's a design to add to.)
        let mut import = None;
        let file = Submenu::new(said.file, true);
        for (id, name, keys) in file_menu(said) {
            match id {
                "open-recent" => file.append(&recent),
                "print" => file.append(&print),
                "" => file.append(&line()),
                "import" => file.append(import.insert(item(id, &name, keys))),
                id => file.append(&item(id, &name, keys)),
            }
            .ok()?;
        }
        let import = import?;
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
        // the foot turns on and off, in its order, and the guides after
        // the rulers, each with a check while it's shown; and the
        // panels, each with a check while it's shown.
        let check = |id: &str, name: &str, checked: bool| CheckMenuItem::with_id(id, name, true, checked, None);
        // (The grid, the rulers and the guides are on to begin with.)
        let [
            grid,
            rulers,
            guides,
            needle_points,
            jump_stitches,
            realistic_thread,
            sewing_order,
            sewing_area,
            density,
        ] = view_checks(said).map(|(id, name, keys)| {
            CheckMenuItem::with_id(id, name, true, matches!(id, "grid" | "rulers" | "guides"), keys)
        });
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
                &guides,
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
            import,
            cut,
            copy,
            paste,
            group,
            ungroup,
            create_outlines,
            restore_lettering,
            grid,
            rulers,
            guides,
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
            let item = MenuItem::with_id(format!("extension-{i}"), handed(name), false, None);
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
            let _ = self
                .recent
                .append(&MenuItem::with_id(format!("recent-{i}"), recent_name(file), true, None));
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
            commands.extend(chosen(&id).or_else(|| {
                match id.as_str() {
                    extension if extension.starts_with("extension-") => (extension.strip_prefix("extension-"))
                        .and_then(|i| self.extended.get(i.parse::<usize>().ok()?))
                        .map(|(id, _, _)| Command::Extension(id.clone())),
                    panel if panel.starts_with("panel-") => (self.panels.iter())
                        .find(|(_, shown)| shown.id().0 == panel)
                        .map(|(panel, _)| Command::Panel(*panel)),
                    other => (other.strip_prefix("recent-"))
                        .and_then(|i| self.listed.get(i.parse::<usize>().ok()?))
                        .map(|file| Command::OpenFile(file.clone())),
                }
            }));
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

    /// Has the File menu's Import… offer itself while there's a design
    /// showing to add a file to (its key does nothing while it waits).
    pub fn imports(&self, can: bool) {
        if self.import.is_enabled() != can {
            self.import.set_enabled(can);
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
    /// none), the guides while they're shown, the Gantt chart while
    /// it's shown, and the panels that are shown, in their order, and
    /// no others; and offer Clear Guides where the design that's
    /// showing has guides (`guides`: shown, and there are some).
    pub fn shows(
        &self,
        shown: &[bool],
        grid: Option<bool>,
        rulers: bool,
        guides: (bool, bool),
        look: Look,
        gantt: bool,
    ) {
        if self.grid.is_enabled() != grid.is_some() {
            self.grid.set_enabled(grid.is_some());
        }
        if self.clear_guides.is_enabled() != guides.1 {
            self.clear_guides.set_enabled(guides.1);
        }
        for (item, on) in [
            (&self.grid, grid.unwrap_or(false)),
            (&self.rulers, rulers),
            (&self.guides, guides.0),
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

/// What a file is handed to Open Recent as: its name, without the
/// folders it's in.
fn recent_name(file: &Path) -> String {
    file.file_name()
        .map(|n| handed(&n.to_string_lossy()))
        .unwrap_or_default()
}

/// A name that isn't the app's own word (a file's, an extension's) as
/// the system's menu is handed it, to be shown as it is: the menu takes
/// an "&" for the mark of the letter that chooses the item from the
/// keys and doesn't show it, and shows one for two.
fn handed(name: &str) -> String {
    name.replace('&', "&&")
}

/// What's in the File menu, in its order: each item by what it goes by,
/// its name and its keys; Open Recent and Print, which open as menus of
/// their own, by theirs ("open-recent", "print"); and a line as "".
fn file_menu(said: &Words) -> Vec<(&'static str, String, Option<Accelerator>)> {
    let key = |with: Modifiers, code: Code| Some(Accelerator::new(with, code));
    let named = |name: &str| name.to_string();
    let asks = |name: &str| format!("{name}…");
    vec![
        ("new", named(said.new), key(CMD_OR_CTRL, Code::KeyN)),
        ("open", asks(said.open), key(CMD_OR_CTRL, Code::KeyO)),
        ("open-recent", named(said.open_recent), None),
        (
            "import",
            asks(said.import),
            key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyI),
        ),
        ("gallery", named(said.gallery), None),
        ("", String::new(), None),
        ("save", named(said.save), key(CMD_OR_CTRL, Code::KeyS)),
        (
            "save-as",
            asks(said.save_as),
            key(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyS),
        ),
        ("", String::new(), None),
        ("export", asks(said.export), key(CMD_OR_CTRL, Code::KeyE)),
        ("send", asks(said.send.title), None),
        ("print", named(said.template.print_it), None),
    ]
}

/// What the View menu turns on and off between two lines, in its order:
/// all that the eye in the foot does, in its order, and after the
/// rulers the guides (the View menu's alone), with the key drawing
/// programs have for them. Each item by what it goes by, its name and
/// its keys.
fn view_checks(said: &Words) -> [(&'static str, &'static str, Option<Accelerator>); 9] {
    [
        ("grid", said.grid, None),
        ("rulers", said.rulers, None),
        (
            "guides",
            said.guides,
            Some(Accelerator::new(CMD_OR_CTRL, Code::Semicolon)),
        ),
        ("needle-points", said.view_needle_points, None),
        ("jump-stitches", said.view_jump_stitches, None),
        ("realistic-thread", said.view_realistic_thread, None),
        ("sewing-order", said.view_sewing_order, None),
        ("sewing-area", said.view_sewing_area, None),
        ("density-heatmap", said.view_density_heatmap, None),
    ]
}

/// What's asked for by an item that's always in the menu bar, by what
/// it goes by. None, of one that isn't such an item: a file Open Recent
/// lists, an extension or a panel, which are the menu's own to tell.
fn chosen(id: &str) -> Option<Command> {
    Some(match id {
        "new" => Command::New,
        "open" => Command::Open,
        "import" => Command::Import,
        "gallery" => Command::Gallery,
        "save" => Command::Save,
        "save-as" => Command::SaveAs,
        "export" => Command::Export,
        "send" => Command::Send,
        "print-worksheet" => Command::PrintWorksheet,
        "print-template" => Command::PrintTemplate,
        "cut" => Command::Cut,
        "copy" => Command::Copy,
        "paste" => Command::Paste,
        "group" => Command::Group,
        "ungroup" => Command::Ungroup,
        "create-outlines" => Command::CreateOutlines,
        "restore-lettering" => Command::RestoreLettering,
        "zoom-in" => Command::ZoomIn,
        "zoom-out" => Command::ZoomOut,
        "zoom-to-fit" => Command::ZoomToFit,
        "actual-size" => Command::ActualSize,
        "grid" => Command::Grid,
        "rulers" => Command::Rulers,
        "guides" => Command::Guides,
        "clear-guides" => Command::ClearGuides,
        "needle-points" => Command::NeedlePoints,
        "jump-stitches" => Command::JumpStitches,
        "realistic-thread" => Command::RealisticThread,
        "sewing-order" => Command::SewingOrder,
        "sewing-area" => Command::SewingArea,
        "density-heatmap" => Command::DensityHeatmap,
        "gantt" => Command::Gantt,
        "ask-agent" => Command::AskAgent,
        "about" | "about-in-help" => Command::About,
        "settings" => Command::Settings,
        "check-for-updates" => Command::CheckForUpdates,
        "whats-new" => Command::WhatsNew,
        "contact-support" => Command::ContactSupport,
        "quit" => Command::Quit,
        "extensions-folder" => Command::ExtensionsFolder,
        "extensions-get" => Command::GetExtensions,
        "extensions-add" => Command::AddExtension,
        "extensions-manage" => Command::ManageExtensions,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the system's menu shows of a name handed to it: an "&"
    /// alone marks the letter that chooses the item from the keys, and
    /// isn't shown (a Mac has no such letters, and drops it); two are
    /// one "&" that's shown.
    fn shown(handed: &str) -> String {
        let mut shown = String::new();
        let mut letters = handed.chars().peekable();
        while let Some(letter) = letters.next() {
            if letter == '&' && letters.next_if_eq(&'&').is_none() {
                continue;
            }
            shown.push(letter);
        }
        shown
    }

    #[test]
    fn a_name_with_an_ampersand_is_shown_whole_in_the_systems_menu() {
        assert_eq!(
            [shown("Sa&ve"), shown("A && B"), shown("A &&& B")],
            ["Save", "A & B", "A & B"]
        );
        for name in ["Tom & Jerry.svg", "R&B.pes", "A && B.dst", "&.svg", "Rose.svg"] {
            let file = Path::new("/designs/Cats & dogs").join(name);
            assert_eq!(shown(&recent_name(&file)), name);
        }
        // An extension's name, the other name in the menus that isn't
        // the app's own word.
        for name in ["Cut & Sew", "Monograms", "&&"] {
            assert_eq!(shown(&handed(name)), name);
        }
    }

    #[test]
    fn the_file_menu_has_import_under_open_recent_with_its_keys() {
        let menu = file_menu(words());
        let ids: Vec<&str> = menu.iter().map(|(id, _, _)| *id).collect();
        assert_eq!(
            ids,
            [
                "new",
                "open",
                "open-recent",
                "import",
                "gallery",
                "",
                "save",
                "save-as",
                "",
                "export",
                "send",
                "print"
            ]
        );
        let (_, name, keys) = &menu[3];
        assert_eq!(name, "Import…");
        assert_eq!(
            keys,
            &Some(Accelerator::new(CMD_OR_CTRL | Modifiers::SHIFT, Code::KeyI))
        );
        // Keys no other item has, here or in the Edit menu (Create
        // Outlines' are ⇧⌘O).
        assert_eq!(menu.iter().filter(|(_, _, other)| other == keys).count(), 1);
        // The others named and keyed as they were.
        let (_, name, keys) = &menu[1];
        assert_eq!(
            (name.as_str(), keys),
            ("Open…", &Some(Accelerator::new(CMD_OR_CTRL, Code::KeyO)))
        );
        assert_eq!(chosen("import"), Some(Command::Import));
        assert_eq!(chosen("open"), Some(Command::Open));
        assert_eq!(chosen("recent-0"), None);
    }

    #[test]
    fn the_view_menu_has_guides_right_after_rulers_with_its_keys() {
        let checks = view_checks(words());
        let ids: Vec<&str> = checks.iter().map(|(id, _, _)| *id).collect();
        assert_eq!(
            ids,
            [
                "grid",
                "rulers",
                "guides",
                "needle-points",
                "jump-stitches",
                "realistic-thread",
                "sewing-order",
                "sewing-area",
                "density-heatmap"
            ]
        );
        let (_, name, keys) = &checks[2];
        assert_eq!(*name, "Guides");
        assert_eq!(keys, &Some(Accelerator::new(CMD_OR_CTRL, Code::Semicolon)));
        // Keys no other item has, here or in the File menu.
        assert_eq!(checks.iter().filter(|(_, _, other)| other == keys).count(), 1);
        assert!(file_menu(words()).iter().all(|(_, _, other)| other != keys));
        // The others named as they were, with no keys.
        assert_eq!(checks[1].1, "Rulers");
        assert!(
            checks
                .iter()
                .filter(|(id, _, _)| *id != "guides")
                .all(|(_, _, keys)| keys.is_none())
        );
        assert_eq!(chosen("guides"), Some(Command::Guides));
        assert_eq!(chosen("rulers"), Some(Command::Rulers));
    }
}
