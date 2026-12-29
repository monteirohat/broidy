//! Broidy for Mac, Windows and Linux: the window round the engine.
//!
//! How it looks and what it says is set down in `docs/ui-direction.md`.
//! The parts, each standing on the ones before it:
//!
//! | module          | what it is                                               |
//! |-----------------|----------------------------------------------------------|
//! | [`words`]       | everything the app says, in English and Portuguese        |
//! | [`theme`]       | its colors, fonts and corners                             |
//! | [`script_fonts`] | the computer's fonts, for the letters Inter hasn't       |
//! | [`icons`]       | its icons, drawn from SVG                                 |
//! | [`widgets`]     | the buttons and small parts of its bars                   |
//! | [`unit`]        | the unit sizes are shown in                               |
//! | [`settings`]    | what's remembered between runs                            |
//! | [`files`]       | a file written whole, or left as it was                   |
//! | `dialog`        | the system's dialogs for files, given the app's window    |
//! | [`document`]    | the design in the work area, and its file                 |
//! | [`clipboard`]   | a drawing copied in another program, for Paste to take    |
//! | [`canvas`]      | the work area: table, hoop, cloth, thread, rulers         |
//! | [`fabric`]      | the weaves a design is previewed on, as pictures          |
//! | `yarn`          | thread drawn as yarn, by a shader of the app's own        |
//! | `look`          | how the cloth is looked at: what the foot's eye brings up |
//! | [`gallery`]     | folders, and their embroidery files as pictures           |
//! | [`gantt`]       | the Gantt chart: the sequence against the time to sew it  |
//! | [`heat`]        | the density heatmap: where a design is heavy with thread  |
//! | [`threads`]     | the threads to choose from: the app's, one's own, charts  |
//! | `thread_picker` | where a thread is chosen, and a color of one's own asked  |
//! | [`shapes`]      | the shapes to add: ready, one's own, downloaded, catalog  |
//! | `shape_picker`  | where a shape is chosen: the popover, gallery and catalog |
//! | `smart_picker`  | Smart Objects: the generators' list, in the tools' bar    |
//! | `smart_panel`   | a smart object's sections and part threads in its panel   |
//! | `smart_pictures` | each eye and flower style and preset drawn, for their bars |
//! | [`tools`]       | the tools, in their bar down the left of the work area    |
//! | `work`          | what the tool in hand does on the cloth                   |
//! | `settings_bar`  | the bar under the cloth, where the tool in hand is set    |
//! | `selection_bar` | the bar under the cloth, for what the arrow has picked    |
//! | [`issues`]      | what's likely to go wrong when it's sewn, and how it's said |
//! | `references`    | the pictures laid on the cloth to draw over, as pictures  |
//! | [`layers`]      | the panel of what's in the design, down the side          |
//! | [`path`]        | the Path panel: objects made from the ones picked         |
//! | [`player`]      | the design sewn a stitch at a time, and the bar it's in   |
//! | [`update`]      | whether there's a newer version, and a version's notes    |
//! | [`install`]     | a newer version put in place, and the one before kept     |
//! | [`relaunch`]    | the designs open kept across a restart for a newer version |
//! | [`wifi`]        | a design sent to a machine over the network               |
//! | [`drives`]      | the USB drives plugged in, and a design put on one        |
//! | [`send`]        | the Send to Machine window: where to, and which designs   |
//! | `send_words`    | what that window says                                     |
//! | [`template`]    | the Print Template window: a sheet to place the hoop by   |
//! | `template_words` | what that window says                                    |
//! | [`subject`]     | a picture's subject found: Vision, or a model downloaded  |
//! | `subject_words` | what the Picture window says of it                        |
//! | `lines_words`   | what the Picture window says of a picture made lines      |
//! | `eye_panel`     | an eye picked, set in the Stitch panel; made with its tool |
//! | `eye_words`     | what the Eye Generator says                               |
//! | `flower_panel`  | a flower picked, set in the Stitch panel; made with its tool |
//! | `flower_words`  | what the Flower Generator says                            |
//! | [`help`]        | the Help menu's windows: about, what's new, support       |
//! | [`agents`]      | the MCP server inside the app, its plug and its window    |
//! | [`assistant`]   | the Agent panel: an AI agent asked from inside the app   |
//! | `assistant_words` | what that panel says                                   |
//! | [`annotate`]    | comments pinned on the cloth, for the agent to be told    |
//! | [`app`]         | the window, its menu and bars, and what each command does |
//! | `system_menu`   | the Mac's own menu bar                                    |

pub mod agents;
pub mod annotate;
pub mod app;
pub mod assistant;
pub mod assistant_words;
mod by_hand;
pub mod canvas;
pub mod clipboard;
mod cloth_menu;
mod couching_words;
pub mod designs;
mod dialog;
pub mod document;
pub mod document_panel;
pub mod drawing;
pub mod drives;
pub mod ends;
pub mod export;
pub mod extension_catalog;
mod extension_words;
pub mod extensions;
mod eye_panel;
mod eye_words;
pub mod fabric;
pub mod files;
pub mod film;
mod flower_panel;
mod flower_words;
mod font_browser;
pub mod font_samples;
pub mod gallery;
pub mod gantt;
pub mod guide;
mod guides;
pub mod heat;
pub mod help;
pub mod home;
pub mod icons;
pub mod install;
pub mod issues;
pub mod layers;
pub mod lesson;
pub mod lessons;
pub mod lettering;
mod lines_words;
mod look;
pub mod machines;
pub mod opened;
mod order;
pub mod panels;
pub mod path;
mod pattern_editor;
mod patterns;
pub mod photo;
mod pictures;
pub mod player;
pub mod printing;
mod references;
pub mod rehearsal;
pub mod relaunch;
mod rows;
mod ruled;
pub mod script_fonts;
mod selection_bar;
pub mod send;
mod send_words;
mod sequence;
pub mod settings;
mod settings_bar;
pub mod settings_window;
mod settings_words;
mod shape_picker;
pub mod shapes;
mod sides;
mod smart_panel;
mod smart_picker;
mod smart_pictures;
pub mod stitch;
pub mod subject;
mod subject_words;
#[cfg(target_os = "macos")]
pub mod system_menu;
pub mod teach_words;
pub mod teacher;
pub mod template;
mod template_words;
pub mod theme;
mod thread_picker;
pub mod threads;
pub mod tools;
pub mod transform;
mod turn;
pub mod tutor;
pub mod unit;
pub mod update;
pub mod video_words;
pub mod widgets;
pub mod wifi;
pub mod words;
mod work;
pub mod worksheet;
mod yarn;
