//! The ribbon (see `crate::ribbon`): the quick access row, the tabs with the File tab
//! that opens the backstage, the command groups of the active tab, the favorite and
//! recent plugin commands and the external plugins on the Plugins tab, the user's own
//! groups and the key tips (Alt or F10).

use super::*;
use crate::ribbon::{self, TabId};

/// Key tips shown: on the tabs, or on the commands of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tips {
    Tabs,
    Commands(TabId),
}

pub struct RibbonUi {
    pub tab: TabId,
    pub custom: ribbon::Custom,
    pub tips: Option<Tips>,
    pub alt_down: bool,
    pub alt_used: bool,
}

impl Default for RibbonUi {
    fn default() -> Self {
        RibbonUi { tab: TabId::Home, custom: Default::default(), tips: None, alt_down: false, alt_used: false }
    }
}

impl RibbonUi {
    /// The context tab of a workspace comes to the front, a hidden one goes.
    pub fn follow_workspace(&mut self, w: Workspace) {
        match w {
            Workspace::Panel => self.tab = TabId::LayoutSpace,
            Workspace::Wiring | Workspace::Mounting => self.tab = TabId::Wiring,
            Workspace::Simulation => self.tab = TabId::Simulation,
            Workspace::Lighting => self.tab = TabId::Lighting,
            _ if ribbon::tab(self.tab).context => self.tab = TabId::Home,
            _ => {}
        }
    }
}

/// Height of a small button in the density of `ui`; a group is three of them high.
pub fn row(ui: &egui::Ui) -> f32 {
    crate::style::ribbon_row(ui.spacing())
}
pub const LARGE_W: f32 = 54.0;

/// The title below a group, as wide as the group.
pub fn group_title(ui: &mut egui::Ui, title: &str, width: f32) {
    // A title longer than its group widens the group instead of being cut off.
    let text = RichText::new(title).small().weak();
    let width = width.max(32.0).max(egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Small).size().x);
    ui.allocate_ui_with_layout(egui::vec2(width, 14.0), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(text).extend());
    });
}

/// The letter or digit of a key.
pub fn key_char(k: Key) -> Option<char> {
    let name = k.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase()),
        _ => None,
    }
}

/// A small key tip badge placed at `pos` (below a tab, in a corner of a button, over
/// the icon of a small button), so that the title stays readable.
pub fn key_tip(ui: &egui::Ui, pos: egui::Pos2, align: egui::Align2, c: char) {
    let font = egui::FontId::monospace(10.0);
    let galley = ui.painter().layout_no_wrap(c.to_string(), font, ui.visuals().strong_text_color());
    let r = align.anchor_size(pos, galley.size() + egui::vec2(6.0, 2.0));
    let layer = ui.painter().clone().with_layer_id(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("key_tip")));
    layer.rect(r, 2.0, ui.visuals().extreme_bg_color, ui.visuals().widgets.active.bg_stroke, egui::StrokeKind::Inside);
    layer.galley(r.min + egui::vec2(3.0, 1.0), galley, ui.visuals().strong_text_color());
}

/// `set_wire_defaults` → `Set wire defaults`.
pub fn humanize(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}
