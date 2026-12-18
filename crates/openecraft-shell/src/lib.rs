//! The shell of the OpenECraft editor, described by tables without UI code: every
//! command ([`commands`]), its place in the ribbon and the backstage ([`ribbon`]), the
//! panes, their default arrangement and their windows ([`dock`], [`workspaces`],
//! [`pane_windows`], [`monitors`], the second pages [`page_views`]), the keys
//! ([`shortcuts`]), the mouse gestures of the views ([`gestures`]) and the state
//! colours ([`style`]). The editor draws the shell from them; the views of
//! `openecraft-canvas` read the keys, gestures and colours, so that they behave the
//! same wherever they are shown (the editor, the website).

pub mod command_line;
pub mod commands;
pub mod dock;
pub mod gestures;
pub mod monitors;
pub mod page_views;
pub mod pane_windows;
pub mod projects;
pub mod ribbon;
pub mod shortcuts;
pub use openecraft_ui::style;
pub mod workspaces;
