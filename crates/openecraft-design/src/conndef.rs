//! Connection definition points: placed on a wire, they define the number, colour,
//! cross-section and connection class of the whole connection (the number of the wire
//! alone when the project numbers every wire) and the cable core of that wire. The
//! number is read from the point ([`effective`]), so it holds through edits to the line;
//! numbering writes it onto points too ([`set_number`]). The other values go onto the
//! wires when a point is placed or changed, or when the points are applied again.

use crate::geom::P;
use crate::model::*;
use crate::netlist::{Net, Netlist};
use crate::issue::{Issue, Severity};
pub use crate::model::connection::{definition_points_of, effective, locate, placing_page, set_number, set_numbers, values_of, Index, PinKey, Source, Value, Values};

/// Wire of the page the point `q` lies on.
pub fn wire_at(page: &Page, q: P) -> Option<&Wire> {
    page.wires.iter().find(|w| w.distance_to(q) < 0.01)
}

fn net_of<'a>(page: &Page, open: &'a Netlist, cd: &ConnDef) -> Option<&'a Net> {
    wire_at(page, cd.pos).and_then(|w| open.net_of_wire(w.id))
}

/// A new point at `pos` that shows the current values of the connection there; the
/// number only when set by hand, so that placing a point does not fix an automatic one.
pub fn adopt(prj: &Project, open: &Netlist, page: usize, pos: P) -> ConnDef {
    let pg = &prj.pages[page];
    let mut cd = ConnDef { pos, ..Default::default() };
    cd.bind(&pg.wires);
    if let Some(w) = wire_at(pg, pos) {
        cd.color = w.color.clone();
        cd.cross_section = w.cross_section.clone();
        cd.class = w.class.clone();
        cd.set_cable(w.cable.clone());
        cd.core = w.core.clone();
        if let Some(unit) = crate::wirenum::unit_of_wire(prj, open, w.id) {
            let index = Index::new(prj, unit.wires.iter().map(|w| w.0));
            if crate::wirenum::fixed_in(prj, &index, &unit) {
                cd.number = crate::wirenum::number_in(prj, &index, &unit);
            }
        }
    }
    cd
}

/// Gives the connection under point `id` its values but the number, which is read from
/// the point. Returns the number of wires changed.
pub fn apply(prj: &mut Project, open: &Netlist, page: usize, id: u64) -> usize {
    let Some(cd) = prj.pages[page].conn_defs.iter().find(|c| c.id == id).cloned() else { return 0 };
    let Some(net) = net_of(&prj.pages[page], open, &cd).cloned() else { return 0 };
    let before = prj.clone();
    for (pi, wid) in &net.wires {
        if let Some(w) = prj.pages[*pi].wires.iter_mut().find(|w| w.id == *wid) {
            if !cd.color.is_empty() {
                w.color = cd.color.clone();
            }
            if !cd.cross_section.is_empty() {
                w.cross_section = cd.cross_section.clone();
            }
            if !cd.class.is_empty() {
                w.class = cd.class.clone();
            }
        }
    }
    let at = wire_at(&prj.pages[page], cd.pos).map(|w| w.id);
    if let Some(w) = prj.pages[page].wires.iter_mut().find(|w| Some(w.id) == at) {
        w.set_cable(cd.cable.clone());
        w.core = if cd.cable.is_empty() { String::new() } else { cd.core.clone() };
    }
    count_changed(&before, prj)
}

fn count_changed(before: &Project, after: &Project) -> usize {
    before
        .pages
        .iter()
        .zip(&after.pages)
        .map(|(a, b)| a.wires.iter().zip(&b.wires).filter(|(x, y)| x != y).count())
        .sum()
}

/// Applies all connection definition points of the project. Returns the number of
/// wires changed.
pub fn apply_all(prj: &mut Project) -> usize {
    let open = Netlist::build(prj, false);
    let ids: Vec<(usize, u64)> = prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.conn_defs.iter().map(move |c| (pi, c.id))).collect();
    let before = prj.clone();
    for (pi, id) in ids {
        apply(prj, &open, pi, id);
    }
    count_changed(&before, prj)
}

/// Text shown beside the point.
pub fn label(cd: &ConnDef) -> String {
    let mut parts: Vec<&str> = [&cd.number, &cd.class, &cd.color, &cd.cross_section].into_iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
    let core = if cd.cable.is_empty() { String::new() } else { format!("{}:{}", cd.cable, cd.core) };
    if !core.is_empty() {
        parts.push(&core);
    }
    parts.join("  ")
}

/// Connections whose points placed by hand give different numbers, colours,
/// cross-sections or connection classes (check `conflicting_definition_points`): the point
/// nearer the source wins ([`crate::wirenum::points_in`]); one issue per connection, on the
/// first point that loses.
pub fn conflicts(prj: &Project, open: &Netlist) -> Vec<Issue> {
    let index = Index::all(prj);
    let mut v = Vec::new();
    for unit in crate::wirenum::units(prj, open) {
        let points: Vec<&ConnDef> = crate::wirenum::points_in(prj, &index, &unit).into_iter().filter(|c| !c.hidden).collect();
        let Some((first, rest)) = points.split_first() else { continue };
        let fields: [fn(&ConnDef) -> &String; 4] = [|c| &c.number, |c| &c.color, |c| &c.cross_section, |c| &c.class];
        let Some(loser) = rest.iter().find(|c| fields.iter().any(|f| !f(c).is_empty() && !f(first).is_empty() && f(c) != f(first))) else { continue };
        let page = unit.wires.iter().map(|w| w.0).find(|&pi| prj.pages[pi].conn_defs.iter().any(|c| c.id == loser.id));
        v.push(crate::issue!(Severity::Warning, page.map(|pi| (pi, loser.id)), "Connection {} has contradicting connection definition points", crate::wirenum::number_in(prj, &index, &unit)));
    }
    v
}

/// Points on no line: off their line with no wire under them to bind to, as when their
/// wire was deleted (check `orphan_definition_point`). A pre-planned point (on no line,
/// `from` / `to`) is one only when an end of its connection is gone.
pub fn orphans(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        let lost = |c: &ConnDef| match c.planned() {
            Some((a, b)) => [a, b].into_iter().any(|e| crate::model::connection::locate(prj, e).is_none()),
            None => !c.on_line(&pg.wires) && wire_at(pg, c.pos).is_none(),
        };
        for cd in pg.conn_defs.iter().filter(|c| !c.hidden && lost(c)) {
            v.push(crate::issue!(Severity::Warning, Some((pi, cd.id)), "Connection definition point on page {} is not on a wire", pg.name));
        }
    }
    v
}

#[cfg(test)]
mod tests;
