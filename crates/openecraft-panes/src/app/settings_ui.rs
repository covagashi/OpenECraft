//! The settings dialog: one window with a tree of the project settings (wire numbering,
//! cross references, wire crossings, checks, marking, settings scheme, and the tools
//! that keep further project settings) and the user settings (general, appearance, keys
//! and gestures, ribbon, servers, AI assistant).

use super::*;
use crate::gestures::MouseAction;

/// The command that sets the property definitions of macros is there (the plugin of the project management is switched on).
pub fn accept_properties_on(plugins: &openecraft_api::Plugins) -> bool {
    plugins.command(ACCEPT_PROPERTIES).is_some()
}

/// Why the choice of the property definitions of macros is unavailable (the text of the projects pane).
pub fn management_off() -> &'static str {
    super::projects_ui::plugin_off()
}

const ACCEPT_PROPERTIES: &str = "set_accept_properties_from_macros";

/// Sets whether macros bring their property definitions along by the command of the management plugin, as one undo
/// step (an edit still open is committed first). With the plugin switched off it gives [`management_off`] and changes
/// nothing (the dialog disables the choice).
pub fn set_accept_properties(session: &mut Session, plugins: &openecraft_api::Plugins, accept: openecraft_core::properties::AcceptProperties) -> Result<(), String> {
    if !accept_properties_on(plugins) {
        return Err(management_off().to_string());
    }
    super::plugins_ui::run_named(session, plugins, ACCEPT_PROPERTIES, serde_json::json!({ "value": accept.key() })).map(|_| ())
}

/// UI scales offered.
pub const SCALES: [f32; 7] = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    WireNumbering,
    DeviceTags,
    CrossReferences,
    Wires,
    Checks,
    Marking,
    Scheme,
    ProjectTools,
    Appearance,
    Startup,
    Shortcuts,
    Ribbon,
    Servers,
    Assistant,
    Updates,
    General,
    Environment,
    Paths,
    Import,
}

impl Node {
    pub const PROJECT: [Node; 8] = [Node::WireNumbering, Node::DeviceTags, Node::CrossReferences, Node::Wires, Node::Checks, Node::Marking, Node::Scheme, Node::ProjectTools];
    pub const USER: [Node; 11] = [Node::General, Node::Environment, Node::Paths, Node::Import, Node::Appearance, Node::Startup, Node::Shortcuts, Node::Ribbon, Node::Servers, Node::Assistant, Node::Updates];

    /// The node shown: the settings of the project wait for one (greyed out while none
    /// is open), the dialog shows the appearance instead.
    pub fn shown(self, project_open: bool) -> Node {
        if project_open || !Node::PROJECT.contains(&self) { self } else { Node::Appearance }
    }

    /// The name the node is kept by between sessions.
    pub fn key(self) -> &'static str {
        match self {
            Node::WireNumbering => "wire_numbering",
            Node::DeviceTags => "device_tags",
            Node::CrossReferences => "cross_references",
            Node::Wires => "wire_crossings",
            Node::Checks => "checks",
            Node::Marking => "marking",
            Node::Scheme => "scheme",
            Node::ProjectTools => "project_tools",
            Node::Appearance => "appearance",
            Node::Startup => "startup",
            Node::Shortcuts => "keys",
            Node::Ribbon => "ribbon",
            Node::Servers => "servers",
            Node::Assistant => "assistant",
            Node::Updates => "updates",
            Node::General => "general",
            Node::Environment => "environment",
            Node::Paths => "paths",
            Node::Import => "import",
        }
    }

    /// The node kept as `key` ([`Node::key`]).
    pub fn from_key(key: &str) -> Option<Node> {
        Node::PROJECT.into_iter().chain(Node::USER).find(|n| n.key() == key)
    }

    pub fn title(self) -> &'static str {
        match self {
            Node::WireNumbering => tr("Wire numbering"),
            Node::DeviceTags => tr("Device tags"),
            Node::CrossReferences => tr("Cross references"),
            Node::Wires => tr("Wire crossings"),
            Node::Checks => tr("Check settings"),
            Node::Marking => tr("Marking"),
            Node::Scheme => tr("Settings scheme"),
            Node::ProjectTools => tr("Further project settings"),
            Node::Appearance => tr("Appearance"),
            Node::Startup => tr("On startup"),
            Node::Shortcuts => tr("Keys and gestures"),
            Node::Ribbon => tr("Ribbon"),
            Node::Servers => tr("Servers"),
            Node::Assistant => tr("AI assistant"),
            Node::Updates => tr("Updates"),
            Node::General => tr("General"),
            Node::Environment => tr("2D and 3D environment"),
            Node::Paths => tr("Paths, categories and backup"),
            Node::Import => tr("Import of 3D data"),
        }
    }
}

pub struct SettingsUi {
    pub open: bool,
    pub node: Node,
    pub filter: String,
    /// Title of a new own group and its tab.
    pub new_group: String,
    /// Command search of the own groups.
    pub add_filter: String,
    pub ribbon_tab: usize,
    /// Own group (index) whose deletion waits for the confirmation.
    pub confirm_group: Option<usize>,
    /// Part of the keys and gestures shown.
    pub section: Section,
    /// Mouse action whose gesture is recorded, and whether it is added to the others.
    pub recording: Option<(MouseAction, bool)>,
    /// Why the gesture recorded last was not taken.
    pub refused: bool,
    /// The override identity being typed, written when the field loses the focus, the
    /// page is left or the dialog closes.
    pub identity: Option<String>,
    /// A number of the General or the environment page being dragged, written when the
    /// drag ends.
    pub counting: Option<(&'static str, usize)>,
    /// A folder or the category tree of the paths page being typed, written when the field
    /// loses the focus, the page is left or the dialog closes.
    pub typing: Option<(&'static str, String)>,
    /// A colour of the environment page being chosen, written when its picker closes.
    pub coloring: Option<(&'static str, [u8; 3])>,
    /// Writes a setting to the user's settings file (tests put their own in place).
    pub writer: fn(&str, &str) -> Result<(), String>,
}

/// The parts of the keys and gestures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Keys,
    Modifiers,
    Mouse,
    WheelTouch,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Keys, Section::Modifiers, Section::Mouse, Section::WheelTouch];

    pub fn title(self) -> &'static str {
        match self {
            Section::Keys => tr("Keyboard shortcuts"),
            Section::Modifiers => tr("Modifier keys"),
            Section::Mouse => tr("Mouse"),
            Section::WheelTouch => tr("Wheel and touch"),
        }
    }
}

impl Default for SettingsUi {
    fn default() -> Self {
        SettingsUi {
            open: false,
            node: Node::Appearance,
            filter: String::new(),
            new_group: String::new(),
            add_filter: String::new(),
            ribbon_tab: 0,
            confirm_group: None,
            section: Section::Keys,
            recording: None,
            refused: false,
            identity: None,
            counting: None,
            coloring: None,
            typing: None,
            writer: crate::io::set_user_setting,
        }
    }
}

impl SettingsUi {
    pub fn open_at(&mut self, node: Node) {
        self.open = true;
        self.node = node;
        if node == Node::Shortcuts {
            self.section = Section::Keys;
        }
    }

    /// A mouse gesture is being recorded: Esc cancels it instead of closing the dialog.
    pub fn recording(&self) -> bool {
        self.open && self.recording.is_some()
    }

    /// Opens the dialog at the node shown last.
    pub fn open(&mut self) {
        self.open = true;
    }
}
