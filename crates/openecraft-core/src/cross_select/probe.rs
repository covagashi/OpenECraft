//! The shared selection of the views of a project: the function being probed, with its
//! device. Whichever view the user selects in (schematic, panel layout and 3D view, bill
//! of materials, PLC overview) sets it, and [`Probe::shown`] says what it is in every
//! view, so each pair of views is in step through the one state, not through a mapping per
//! pair. No UI: the front ends read `shown` and draw their selections from it.

use super::{drawn_again, in_schematic, push, symbols_of, LayoutPick};
use crate::analysis::Analysis;
use crate::cross_select::BomLine;
use crate::model::plc_hw::bindings;
use crate::model::{Project, SymbolInst};
use crate::placements::{item_function, main_candidates};
use crate::{panel, plc};
use std::collections::BTreeSet;

/// The function being probed and the tag of its device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    pub tag: Option<String>,
    /// The hidden id of the function; none: the whole device.
    pub function: Option<u64>,
}

/// What the probe selects in each view, and the lines it marks in the lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// (page, item id) of the symbols of the device; of a function with further placements
    /// its symbols alone.
    pub schematic: Vec<(usize, u64)>,
    /// Its place in the panel layout and the 3D view (the 2D layout shows the same).
    pub layout: LayoutPick,
    /// Indices of the lines of the bill of materials it is a device of.
    pub bom: Vec<usize>,
    /// (page, symbol id, channel) of the PLC points of the function, otherwise of the
    /// points of the card or wired to the device.
    pub plc: Vec<(usize, u64, Option<usize>)>,
}

/// The device a PLC point belongs to or is wired to: the card, otherwise the first
/// connected device.
fn tag_of_point(p: &plc::Point) -> Option<String> {
    Some(p.card.clone()).filter(|c| !c.is_empty()).or_else(|| connected(p).next().map(str::to_string))
}

/// The device tags a PLC point is wired to (`-K1:A1, -K2:A1` gives `-K1`, `-K2`).
fn connected(p: &plc::Point) -> impl Iterator<Item = &str> {
    p.connected.split(", ").filter_map(|d| d.split(':').next()).filter(|t| !t.is_empty())
}

/// The points of the function `function`: its own and the ones linked with a channel of it.
fn points_of(prj: &Project, function: u64, points: &[plc::Point]) -> Vec<(usize, u64, Option<usize>)> {
    let symbol = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == function);
    let groups: Vec<_> = symbol.map(|s| s.plc_bindings.keys().filter_map(|i| bindings::group(s, *i)).collect()).unwrap_or_default();
    let group = |p: &plc::Point| bindings::group(prj.pages.get(p.page)?.symbols.get(p.sym).filter(|s| s.id == p.id)?, p.channel_index?);
    points.iter().filter(|p| p.id == function || group(p).is_some_and(|g| groups.contains(&g))).map(key).collect()
}

fn key(p: &plc::Point) -> (usize, u64, Option<usize>) {
    (p.page, p.id, p.channel_index)
}

impl Probe {
    /// The function of the first symbol with a tag among the items `sel` of page `page`.
    pub fn from_schematic(&mut self, prj: &Project, page: usize, sel: &BTreeSet<u64>) {
        let s = prj.pages.get(page).and_then(|p| p.symbols.iter().find(|s| sel.contains(&s.id) && !s.tag.is_empty()));
        *self = Probe { tag: s.map(|s| s.tag.clone()), function: s.map(|s| prj.function_of(s).id) };
    }

    /// The function of the first placed device of a selection of the panel layout or 3D
    /// view: the main one, or the terminal placed by itself.
    pub fn from_layout(&mut self, prj: &Project, pick: &LayoutPick) {
        let item = pick.items.iter().find_map(|&(ei, id)| Some((ei, prj.layout.enclosures.get(ei)?.item(id)?))).filter(|(_, it)| !it.tag.is_empty());
        let function = item.and_then(|(ei, it)| {
            if it.terminal.is_empty() {
                return item_function(prj, it);
            }
            symbols_of(prj, ei, it).first().map(|s| prj.function_id(s.1).unwrap_or(s.1))
        });
        *self = Probe { tag: item.map(|(_, it)| it.tag.clone()), function };
    }

    /// The main function of the first device of line `row` of the bill of materials.
    pub fn from_bom(&mut self, prj: &Project, lines: &[BomLine], row: usize) {
        let tag = lines.get(row).and_then(|l| l.devices.first().cloned());
        *self = Probe { function: tag.as_deref().and_then(|t| main_candidates(prj, t).first().copied()), tag };
    }

    pub fn from_plc(&mut self, point: &plc::Point) {
        *self = Probe { tag: tag_of_point(point), function: (!point.card.is_empty()).then_some(point.id) };
    }

    /// The symbol that holds the probed function now: another one may have taken it over.
    fn function_now(&self, prj: &Project) -> Option<u64> {
        self.function.map(|f| prj.function_id(f).unwrap_or(f))
    }

    /// Whether the symbol `s` shows the probed function; with `device`, whether it belongs
    /// to its device.
    fn shows<'a>(&'a self, prj: &'a Project, device: bool) -> impl Fn(&&SymbolInst) -> bool + 'a {
        let function = self.function_now(prj);
        move |s| self.tag.as_ref() == Some(&s.tag) && (device || function.is_some_and(|f| prj.function_of(s).id == f))
    }

    /// The symbols of the probed function on page `page`, drawn highlighted on every page
    /// while it is probed; with `device` (View › Highlight device) all of its device, the
    /// coil and its contacts.
    pub fn on_page(&self, prj: &Project, page: usize, device: bool) -> BTreeSet<u64> {
        prj.pages.get(page).map(|p| p.symbols.iter().filter(self.shows(prj, device)).map(|s| s.id).collect()).unwrap_or_default()
    }

    /// The items of the panel layout that show the probed function, marked there; without a
    /// function (a strip, an article placed by itself) those of the device with `device`.
    pub fn on_layout(&self, prj: &Project, device: bool) -> BTreeSet<u64> {
        self.items(prj, device && self.function.is_none()).into_iter().map(|i| i.1).collect()
    }

    /// The places of the symbols of [`Self::shows`] in the panel layout.
    fn items(&self, prj: &Project, device: bool) -> Vec<(usize, u64)> {
        let mut out = Vec::new();
        for s in prj.pages.iter().flat_map(|p| &p.symbols).filter(self.shows(prj, device)) {
            if let Some((ei, it)) = panel::locate_symbol(prj, s) {
                push(&mut out, (ei, it.id));
            }
        }
        out
    }

    /// What the probe is in every view while page `current` is shown; nothing when nothing
    /// is probed.
    pub fn shown(&self, prj: &Project, an: &Analysis, current: usize, bom: &[BomLine], points: &[plc::Point]) -> Shown {
        let Some(tag) = self.tag.as_deref() else { return Shown::default() };
        let function = self.function_now(prj);
        let mut out = Shown { layout: LayoutPick { items: self.items(prj, true), ..Default::default() }, ..Default::default() };
        out.schematic = function.and_then(|f| drawn_again(prj, tag, f, current)).unwrap_or_else(|| in_schematic(prj, an, &out.layout, current));
        if out.schematic.is_empty() {
            // Not placed in the layout: its symbols alone.
            out.schematic = prj.pages.iter().enumerate().flat_map(|(pi, p)| p.symbols.iter().filter(|s| s.tag == tag).map(move |s| (pi, s.id))).collect();
        }
        out.bom = bom.iter().enumerate().filter(|(_, l)| l.devices.iter().any(|d| d == tag)).map(|(i, _)| i).collect();
        out.plc = function.map(|f| points_of(prj, f, points)).unwrap_or_default();
        if out.plc.is_empty() {
            out.plc = points.iter().filter(|p| p.card == tag || connected(p).any(|t| t == tag)).map(key).collect();
        }
        out
    }
}

#[cfg(test)]
mod tests;
