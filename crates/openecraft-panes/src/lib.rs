//! The panes, dialogs and tools of the editor outside its `App`: their state, their
//! drawing and their helpers; the editor composes them
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

use openecraft_canvas::{editor, handles, jobs, panel_ui};
use openecraft_session::session;
use openecraft_shell::{commands, dock, gestures, monitors, page_views, pane_windows, ribbon, style, workspaces};
use openecraft_remote::{remote, server_save, startup};

pub mod app;
pub mod io;
pub mod mounting_ui;
pub mod wiring_ui;
pub mod parts_ui;
pub mod insert_center;
pub mod plugin_commands;
pub mod frame_stats;
pub mod recent;
pub mod stored;
pub mod vault;
pub mod assistant;
pub mod updater;
pub mod autosave;
pub mod browser_projects;
pub mod shutdown;
