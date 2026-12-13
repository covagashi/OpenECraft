//! Workspaces: the built-in ones (schematic, panel layout, wiring, mounting, review,
//! pre-planning), each with its own arrangement of the panes, and the user's saved ones
//! (View › Workspaces), which remember the workspace, the arrangement and the ribbon,
//! saved by the app and restored with one click. Copies, files and templates of the
//! saved ones: `openecraft_client::workspaces`.

use openecraft_i18n::tr_const;
use serde::{Deserialize, Serialize};

/// Storage key of the saved workspaces.
pub const STORAGE_KEY: &str = "workspaces";

/// A built-in workspace: which panes are open and where (see `crate::dock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Workspace {
    Schematic,
    Panel,
    /// Wiring assistant for the workshop.
    Wiring,
    /// Mounting assistant for the workshop.
    Mounting,
    Review,
    Preplanning,
    /// The circuits of the project at work: the page shows the running simulation.
    Simulation,
    /// The lighting calculation: the rooms of a level with the light as a map.
    Lighting,
}

impl Workspace {
    pub const ALL: [Workspace; 8] = [Workspace::Schematic, Workspace::Panel, Workspace::Wiring, Workspace::Mounting, Workspace::Review, Workspace::Preplanning, Workspace::Simulation, Workspace::Lighting];

    pub fn key(self) -> &'static str {
        match self {
            Workspace::Schematic => "schematic",
            Workspace::Panel => "panel",
            Workspace::Wiring => "wiring",
            Workspace::Mounting => "mounting",
            Workspace::Review => "review",
            Workspace::Preplanning => "preplanning",
            Workspace::Simulation => "simulation",
            Workspace::Lighting => "lighting",
        }
    }

    pub fn from_key(k: &str) -> Option<Workspace> {
        Workspace::ALL.into_iter().find(|w| w.key() == k)
    }

    pub fn title(self) -> &'static str {
        match self {
            Workspace::Schematic => tr_const!("Schematic"),
            Workspace::Panel => tr_const!("Panel layout"),
            Workspace::Wiring => tr_const!("Wiring"),
            Workspace::Mounting => tr_const!("Mounting"),
            Workspace::Review => tr_const!("Review"),
            Workspace::Preplanning => tr_const!("Pre-planning"),
            Workspace::Simulation => tr_const!("Simulation"),
            Workspace::Lighting => tr_const!("Lighting"),
        }
    }

    /// The wiring and mounting assistants share their panes.
    pub fn is_workshop(self) -> bool {
        matches!(self, Workspace::Wiring | Workspace::Mounting)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    /// What the workspace is for, shown with its name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Key of the workspace (`schematic`, `panel`, …).
    pub workspace: String,
    /// Key of the navigator tab.
    pub left_tab: String,
    /// Ids of the open windows (workspaces saved before the tools were panes).
    pub windows: Vec<String>,
    /// Arrangement of the docked panes (JSON, see `crate::dock`); empty in workspaces
    /// saved before panels could be docked.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dock: String,
    /// The windows of their own with panes (JSON, see `crate::pane_windows`); empty:
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pane_windows: String,
    /// The ribbon customisation (JSON, see `crate::ribbon::Custom`); empty: unchanged.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ribbon: String,
    /// Where the main window is (the files of a monitor setup, `crate::monitors`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_window: Option<crate::pane_windows::WindowPlace>,
    /// Where the windows of projects are, by project number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub project_windows: Vec<(u32, crate::pane_windows::WindowPlace)>,
    /// The panes hidden to an edge of the dock.
    #[serde(skip_serializing_if = "crate::dock::Hidden::is_empty")]
    pub hidden: crate::dock::Hidden,
}

impl openecraft_client::workspaces::Definition for Layout {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn description(&self) -> &str {
        &self.description
    }

    /// No arrangement of its own: applied, the workspace gets its default one.
    fn from_template(name: String, description: String, template: &str) -> Layout {
        Layout { name, description, workspace: template.into(), ..Layout::default() }
    }
}

impl Layout {
    /// Made from a template: the panes of its workspace at their default places.
    pub fn is_template(&self) -> bool {
        self.dock.is_empty() && self.windows.is_empty()
    }
}

/// Adds a layout or replaces the one with the same name; names are trimmed, empty
/// names are refused.
pub fn save(list: &mut Vec<Layout>, mut layout: Layout) -> bool {
    layout.name = layout.name.trim().to_string();
    if layout.name.is_empty() {
        return false;
    }
    match list.iter_mut().find(|l| l.name == layout.name) {
        Some(l) => *l = layout,
        None => list.push(layout),
    }
    true
}

pub fn remove(list: &mut Vec<Layout>, name: &str) {
    list.retain(|l| l.name != name);
}

/// The tool panes of the windows a workspace of the earlier editor had open.
pub fn window_panes(layout: &Layout) -> Vec<crate::dock::ToolPane> {
    use crate::dock::ToolPane as T;
    layout
        .windows
        .iter()
        .filter_map(|w| {
            Some(match w.as_str() {
                "reports" => T::Reports,
                "cables" => T::Cables,
                "macros" => T::Macros,
                "terminal_strips" => T::TerminalStrips,
                "potentials" => T::Potentials,
                "plc_overview" => T::PlcOverview,
                "revisions" => T::Revisions,
                "find" => T::Find,
                "forms" => T::Forms,
                "report_blocks" => T::ReportBlocks,
                "harnesses" => T::Harnesses,
                "field_wiring" => T::FieldWiring,
                "buildings" => T::Buildings,
                "plugs" => T::Plugs,
                "plc_hardware" => T::PlcHardware,
                "integration" => T::Integration,
                "process" => T::Process,
                "preplanning" => T::Preplanning,
                "electrical" => T::Electrical,
                "single_line" => T::SingleLine,
                "languages" => T::Languages,
                "tables" => T::Tables,
                "configurator" => T::Configurator,
                "project_template" => T::ProjectTemplate,
                "compare" => T::Compare,
                "import_preview" => T::ImportPreview,
                "replay_conflicts" => T::ReplayConflicts,
                "change_requests" => T::ChangeRequests,
                "structure" => T::Structure,
                "property_database" => T::PropertyDatabase,
                "projects" => T::Projects,
                "parts" => T::Parts,
                "symbol_editor" => T::SymbolEditor,
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
