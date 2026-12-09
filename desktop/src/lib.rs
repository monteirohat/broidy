//! Broidy for Mac, Windows and Linux: the window round the engine.
//!
//! How it looks and what it says is set down in `docs/ui-direction.md`.
//! The parts, each standing on the ones before it:
//!
//! | module          | what it is                                               |
//! |-----------------|----------------------------------------------------------|
//! | [`words`]       | everything the app says, in English and Portuguese        |
//! | [`theme`]       | its colors, fonts and corners                             |
//! | [`icons`]       | its icons, drawn from SVG                                 |
//! | [`widgets`]     | the buttons and small parts of its bars                   |
//! | [`unit`]        | the unit sizes are shown in                               |
//! | [`settings`]    | what's remembered between runs                            |
//! | [`document`]    | the design in the work area, and its file                 |
//! | [`canvas`]      | the work area: table, hoop, cloth, thread, rulers         |
//! | [`gallery`]     | folders, and their embroidery files as pictures           |
//! | [`threads`]     | the threads to choose from: the app's, one's own, charts  |
//! | `thread_picker` | where a thread is chosen, and a color of one's own asked  |
//! | [`shapes`]      | the shapes to add: ready, one's own, downloaded, catalog  |
//! | `shape_picker`  | where a shape is chosen: the popover, gallery and catalog |
//! | [`tools`]       | the tools, in their bar down the left of the work area    |
//! | `work`          | what the tool in hand does on the cloth                   |
//! | `settings_bar`  | the bar under the cloth, where the tool in hand is set    |
//! | [`app`]         | the window, its menu and bars, and what each command does |
//! | `system_menu`   | the Mac's own menu bar                                    |

pub mod app;
pub mod canvas;
pub mod document;
pub mod gallery;
pub mod icons;
pub mod settings;
mod settings_bar;
mod shape_picker;
pub mod shapes;
#[cfg(target_os = "macos")]
pub mod system_menu;
pub mod theme;
mod thread_picker;
pub mod threads;
pub mod tools;
pub mod unit;
pub mod widgets;
pub mod words;
mod work;
