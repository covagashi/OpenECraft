//! Connection definition points: placed on a wire, they define the number, colour,
//! cross-section and connection class of the whole connection (the number of the wire
//! alone when the project numbers every wire) and the cable core of that wire. The wires
//! take the values when a point is placed, changed or applied again.

use crate::geom::P;
use crate::model::*;
use crate::netlist::{Net, Netlist};
use crate::issue::{Issue, Severity};
pub use crate::model::connection::{definition_points_of, effective, values_of, Index, Source, Value, Values};

/// Wire of the page the point `q` lies on.
pub fn wire_at(page: &Page, q: P) -> Option<&Wire> {
    page.wires.iter().find(|w| w.distance_to(q) < 0.01)
}

fn net_of<'a>(page: &Page, open: &'a Netlist, cd: &ConnDef) -> Option<&'a Net> {
    wire_at(page, cd.pos).and_then(|w| open.net_of_wire(w.id))
}

/// A new point at `pos` that shows the current values of the connection there.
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
        cd.number = w.number.clone();
        if let Some(unit) = crate::wirenum::unit_of_wire(prj, open, w.id) {
            cd.number = crate::wirenum::number_of(prj, &unit);
        }
    }
    cd
}

/// Values of the point that differ from its connection (empty values define nothing).
fn differs(prj: &Project, open: &Netlist, page: usize, cd: &ConnDef, net: &Net) -> bool {
    let pg = &prj.pages[page];
    let numbered = wire_at(pg, cd.pos).and_then(|w| crate::wirenum::unit_of_wire(prj, open, w.id)).map(|u| u.wires).unwrap_or_default();
    let wires = net.wires.iter().filter_map(|(pi, id)| prj.pages[*pi].wires.iter().find(|w| w.id == *id).map(|w| (numbered.contains(&(*pi, *id)), w)));
    let mut differs = false;
    for (numbered, w) in wires {
        differs |= numbered && !cd.number.is_empty() && (w.number != cd.number || !w.number_fixed);
        differs |= !cd.color.is_empty() && w.color != cd.color;
        differs |= !cd.cross_section.is_empty() && w.cross_section != cd.cross_section;
        differs |= !cd.class.is_empty() && w.class != cd.class;
    }
    if let Some(w) = wire_at(pg, cd.pos) {
        differs |= w.cable != cd.cable || (!cd.cable.is_empty() && w.core != cd.core);
    }
    differs
}

/// Gives the connection under point `id` its values. Returns the number of wires changed.
pub fn apply(prj: &mut Project, open: &Netlist, page: usize, id: u64) -> usize {
    let Some(cd) = prj.pages[page].conn_defs.iter().find(|c| c.id == id).cloned() else { return 0 };
    let Some(net) = net_of(&prj.pages[page], open, &cd).cloned() else { return 0 };
    let before = prj.clone();
    let numbered = wire_at(&prj.pages[page], cd.pos).and_then(|w| crate::wirenum::unit_of_wire(prj, open, w.id));
    if let Some(unit) = numbered.filter(|_| !cd.number.is_empty()) {
        crate::wirenum::set(prj, &unit, &cd.number, true);
    }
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

/// Several points on one connection that contradict each other, and points whose
/// values the wires do not have.
pub fn problems(prj: &Project, open: &Netlist) -> Vec<Issue> {
    let mut v = Vec::new();
    // (connection, page, point, wires with its number)
    type Seen = (usize, usize, u64, Vec<(usize, u64)>);
    let mut seen: Vec<Seen> = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for cd in &pg.conn_defs {
            let target = Some((pi, cd.id));
            // A point on no wire is an orphan ([`orphans`]).
            let Some(w) = wire_at(pg, cd.pos) else { continue };
            let Some(&n) = open.wire_net.get(&w.id) else { continue };
            let numbered = crate::wirenum::unit_of_wire(prj, open, w.id).map(|u| u.wires).unwrap_or_default();
            if let Some((_, opi, oid, other_wires)) = seen.iter().find(|s| s.0 == n) {
                // Numbered per wire, points on different wires may give different numbers.
                let one_number = other_wires == &numbered;
                let other = prj.pages[*opi].conn_defs.iter().find(|c| c.id == *oid);
                let same = other.is_some_and(|o| (o.number == cd.number || !one_number) && o.color == cd.color && o.cross_section == cd.cross_section && o.class == cd.class);
                if !same {
                    v.push(crate::issue!(Severity::Warning, target, "Connection {} has contradicting connection definition points", crate::wirenum::number_of(prj, &open.nets[n])));
                }
            } else {
                seen.push((n, pi, cd.id, numbered));
            }
            if differs(prj, open, pi, cd, &open.nets[n]) {
                v.push(crate::issue!(Severity::Info, target, "Connection definition point on page {} is not applied to its connection", pg.name));
            }
        }
    }
    v
}

/// Points on no line: off their line with no wire under them to bind to, as when their
/// wire was deleted (check `orphan_definition_point`). A pre-planned point (on no line,
/// `from` / `to`) is none.
pub fn orphans(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for cd in pg.conn_defs.iter().filter(|c| c.from.is_none() && !c.on_line(&pg.wires) && wire_at(pg, c.pos).is_none()) {
            v.push(crate::issue!(Severity::Warning, Some((pi, cd.id)), "Connection definition point on page {} is not on a wire", pg.name));
        }
    }
    v
}

#[cfg(test)]
mod tests;
