//! egui components shared by the OpenECraft applications (editor and parts manager).
//!
//! - [`bug_report`] – the form of a bug report that opens a filled-in GitHub issue
//! - [`faces`] – projected faces of the 3D views without spikes at sharp corners
//! - [`part_editor`] – part tree, tabbed part editor, 2D / 3D model previews
//! - [`client`] – client of the parts server (`openecraft-parts-server`)
//! - [`portal`] – data portal browser (faceted search, files, favorites, update check)
//! - [`io`] – file dialogs on desktop, file picker and downloads in the browser
//! - [`language`] – language menu (UI texts are translated with `openecraft-i18n`)
//! - [`nav`] – zoom and pan of the views by mouse wheel, trackpad and touch screen
//! - [`pictures`] – bitmaps as textures, shrunk to what the graphics card takes
//! - [`theme`] – light or dark theme of the desktop where the window system does not report it
//! - [`tabs`] – Ctrl+Tab and Ctrl+Shift+Tab switch the tabs of the dialog in front
//! - [`style`] – state colours, tones and density of the surfaces (the one token set of the look)
//! - [`ui_kit`] – cards, chips, toolbars and segmented tabs drawn with them
//! - [`tree`] – keys of the trees: the numeric keypad and the arrow keys open and close nodes

pub mod bug_report;
pub mod client;
pub mod faces;
pub mod fonts;
pub mod icons;
pub mod io;
pub mod language;
pub mod legal;
pub mod logos;
pub mod nav;
pub mod part_editor;
pub mod pictures;
pub mod portal;
pub mod style;
pub mod tabs;
pub mod theme;
pub mod tree;
pub mod ui_kit;
pub mod view_cube;
