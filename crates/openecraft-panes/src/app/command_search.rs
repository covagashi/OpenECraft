//! The command search (Ctrl+Shift+P, the box in the quick access row): every command of
//! the editor and of the plugins by its title, tooltip, id and place in the ribbon;
//! arrows choose, Enter runs, Esc or a click outside closes. The entries of the fixed menus (Align left,
//! New cover sheet, …) are found as well; a menu command opens its menu in a small
//! window.

use super::*;
use openecraft_api::Plugins;
use openecraft_i18n::tr_const;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct SearchUi {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus: bool,
    /// The list scrolls to the selected entry with the next frame: after it was opened,
    /// an arrow key or a change of the query, not while the wheel scrolls it.
    pub reveal: bool,
    /// The menu command whose entries are shown in a window.
    pub menu: Option<Cmd>,
    /// The text of the command line in the status bar.
    pub line: String,
    /// The command line takes the keyboard focus with the next frame.
    pub line_focus: bool,
}

impl SearchUi {
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus = true;
        self.reveal = true;
    }

    /// The search or a menu opened from it is shown.
    pub fn is_open(&self) -> bool {
        self.open || self.menu.is_some()
    }
}

/// An entry of the search: a command of the editor or of a plugin.
#[derive(Clone)]
pub enum Entry {
    Cmd(Cmd),
    Plugin(openecraft_api::Command),
    /// An entry of the Align menu.
    Align(openecraft_core::arrange::Align),
    /// An entry of the Distribute menu (horizontally).
    Distribute(bool),
    /// An entry of the New page menu.
    NewPage(PageKind),
}

impl Entry {
    /// The command whose menu holds the entry.
    pub fn cmd(&self) -> Option<Cmd> {
        match self {
            Entry::Cmd(c) => Some(*c),
            Entry::Plugin(_) => None,
            Entry::Align(_) => Some(Cmd::Align),
            Entry::Distribute(_) => Some(Cmd::Distribute),
            Entry::NewPage(_) => Some(Cmd::NewPage),
        }
    }
}

/// The page kinds of the New page menu besides the schematic page (a command).
pub fn new_page_entries() -> [(PageKind, &'static str); 3] {
    [(PageKind::Cover, tr_const!("New cover sheet")), (PageKind::Overview, tr_const!("New overview page")), (PageKind::Graphic, tr_const!("New graphics page"))]
}

/// The items `selection` of the page at `page` aligned to `how` by the command `align_items` of the drawing plugin, as
/// one undo step after an edit still open; with the plugin switched off, or with an id the page no longer has, nothing
/// changes. Gives how many items moved.
pub fn align_selection(session: &mut Session, plugins: &Plugins, page: usize, selection: &BTreeSet<u64>, how: openecraft_core::arrange::Align) -> Result<usize, String> {
    arrange_selection(session, plugins, page, "align_items", json!({ "ids": selection, "align": how.code() }))
}

/// The items `selection` of the page at `page` distributed evenly (`horizontal`ly or vertically) by the command
/// `distribute_items`: see [`align_selection`].
pub fn distribute_selection(session: &mut Session, plugins: &Plugins, page: usize, selection: &BTreeSet<u64>, horizontal: bool) -> Result<usize, String> {
    arrange_selection(session, plugins, page, "distribute_items", json!({ "ids": selection, "vertical": !horizontal }))
}

fn arrange_selection(session: &mut Session, plugins: &Plugins, page: usize, command: &str, mut args: serde_json::Value) -> Result<usize, String> {
    let name = super::numbering_ui::page_name(&session.prj, page)?;
    args["page"] = name.into();
    let answer = super::plugins_ui::run_named(session, plugins, command, args)?;
    Ok(answer["moved"].as_u64().unwrap_or(0) as usize)
}
