//! Cross selection between the page and the panel layout (`openecraft_core::cross_select`):
//! Cross-select mode keeps the selections of the schematic, the panel layout and its
//! 3D view in step, in both directions and across the windows of panes; Show in
//! schematic, Show in panel layout and Show in 3D view go to the counterpart, and a
//! double-click does where the user chose it. What one view deletes is taken out of the
//! selection of the others at once.

use super::edit_copy;
use crate::session::Session;
use openecraft_core::cross_select::{self, probe::Probe, Deleted, LayoutPick};
use openecraft_i18n::tr;
use std::collections::BTreeSet;

/// The page shown (its id) and what is selected on it.
pub type PageSelection = (u64, Vec<u64>);

/// The selections of the page and of the panel layout.
pub type Selections = (PageSelection, LayoutPick);

/// The selections of the views when they were last compared.
#[derive(Default)]
pub struct CrossState {
    /// What the selection of the page is in the panel layout, with what it was worked
    /// out for: the page, the selection, the analysis.
    pub page_pick: Option<((PageSelection, u64), LayoutPick)>,
    /// The selections as last kept in step: the page (its id, the selection) and the
    /// panel layout.
    pub last: Option<Selections>,
    /// The selections the probe was last taken from, kept in every mode.
    pub probe_seen: Option<Selections>,
    /// What was drawn highlighted when the frame before ended (`probe_repaint`): the
    /// probe, Highlight device and the analysis.
    pub probe_drawn: (Probe, bool, u64),
    /// The project revision the selections were last checked against.
    pub rev: u64,
}

/// Which of the two views changed its selection since they were last in step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    Nothing,
    Page,
    Layout,
}

/// What changed between `last` and now: a selection of the page (another page shown with
/// nothing selected is no change), otherwise the one of the panel layout; with nothing
/// compared yet the page's selection, if any.
pub fn changed(last: Option<&Selections>, page: &PageSelection, layout: &LayoutPick) -> Changed {
    match last {
        None if page.1.is_empty() => Changed::Nothing,
        None => Changed::Page,
        Some((p, _)) if p != page && (p.0 == page.0 || !page.1.is_empty()) => Changed::Page,
        Some((_, l)) if l != layout => Changed::Layout,
        _ => Changed::Nothing,
    }
}

/// Delete completely, as one undo step.
pub enum Step {
    /// Items of the panel layout: (row of the enclosure, its id, id of the item).
    Layout(Vec<(usize, u64, u64)>),
    /// What is selected on the page of the row and the id: the symbols, and the items that Delete takes off the page
    /// (the selection with the connection points of its device boxes) unless the page cannot be edited.
    Page { page: usize, id: u64, selected: Vec<u64>, items: BTreeSet<u64>, editable: bool },
}

/// Runs the deletion as one undo step; a layout or page that is not the one shown refuses and changes nothing. An id
/// that is gone is skipped. Gives what was deleted.
pub fn delete_step(session: &mut Session, step: Step) -> Result<Deleted, String> {
    let stale = || String::from(tr("The list changed since it was shown. Try again."));
    let mut done = Deleted::default();
    match step {
        Step::Layout(items) => edit_copy(session, "delete_layout_completely", |prj| {
            if items.iter().any(|(row, id, _)| prj.layout.enclosures.get(*row).is_none_or(|e| e.id != *id)) {
                return Err(stale());
            }
            let items: Vec<(usize, u64)> = items.iter().map(|(row, _, item)| (*row, *item)).collect();
            done = cross_select::delete_completely(prj, &items, &[]);
            Ok(())
        })?,
        Step::Page { page, id, selected, items, editable } => edit_copy(session, "delete_page_items_completely", |prj| {
            if prj.pages.get(page).is_none_or(|p| p.id != id) {
                return Err(stale());
            }
            let symbols: Vec<(usize, u64)> = selected.iter().map(|id| (page, *id)).collect();
            done = cross_select::delete_completely(prj, &[], &symbols);
            if editable {
                openecraft_core::ops::delete(&mut prj.pages[page], &items);
            }
            Ok(())
        })?,
    }
    Ok(done)
}
