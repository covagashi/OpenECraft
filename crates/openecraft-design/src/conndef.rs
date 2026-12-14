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
use std::collections::HashMap;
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
/// the point: those of the point nearer the source where several give one
/// ([`crate::wirenum::points_in`]), the cable core of the first on the wire under it.
/// A point placed for a number or pre-planned gives the wires nothing. Returns the number
/// of wires changed.
pub fn apply(prj: &mut Project, open: &Netlist, page: usize, id: u64) -> usize {
    let Some(cd) = prj.pages[page].conn_defs.iter().find(|c| c.id == id && !c.hidden && c.planned().is_none()).cloned() else { return 0 };
    let Some(net) = net_of(&prj.pages[page], open, &cd).cloned() else { return 0 };
    let at = wire_at(&prj.pages[page], cd.pos).map(|w| w.id);
    let (win, own) = {
        let index = Index::new(prj, net.wires.iter().map(|w| w.0));
        let points: Vec<&ConnDef> = crate::wirenum::points_in(prj, &index, &net).into_iter().filter(|c| !c.hidden).collect();
        // A point not bound to its line yet gives its own values.
        let points = if points.iter().any(|c| c.id == cd.id) { points } else { vec![&cd] };
        let own = points.iter().find(|c| Some(c.line) == at).map_or_else(|| cd.clone(), |c| (*c).clone());
        (values_of(&points), own)
    };
    let before = prj.clone();
    for (pi, wid) in &net.wires {
        if let Some(w) = prj.pages[*pi].wires.iter_mut().find(|w| w.id == *wid) {
            if !win.color.text.is_empty() {
                w.color = win.color.text.clone();
            }
            if !win.cross_section.text.is_empty() {
                w.cross_section = win.cross_section.text.clone();
            }
            if !win.class.text.is_empty() {
                w.class = win.class.text.clone();
            }
        }
    }
    if let Some(w) = prj.pages[page].wires.iter_mut().find(|w| Some(w.id) == at) {
        w.set_cable(own.cable.clone());
        w.core = if own.cable.is_empty() { String::new() } else { own.core.clone() };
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
/// cross-sections, connection classes or, on one wire, cable cores (check
/// `conflicting_definition_points`): the point nearer the source wins
/// ([`crate::wirenum::points_in`]), the number per part that carries one
/// ([`crate::wirenum::units_of`]); one issue per connection, on the first point that loses.
/// A pre-planned point for a connection that is drawn is one too: the drawn connection
/// does not read it.
pub fn conflicts(prj: &Project, open: &Netlist) -> Vec<Issue> {
    let index = Index::all(prj);
    let visible = |net: &Net| -> Vec<&ConnDef> { crate::wirenum::points_in(prj, &index, net).into_iter().filter(|c| !c.hidden).collect() };
    let mut v = Vec::new();
    for net in &open.nets {
        let points = visible(net);
        if points.len() < 2 {
            continue;
        }
        let win = values_of(&points);
        // The number that wins on each line, and the part that carries it.
        let units = crate::wirenum::units_of(prj, net);
        let mut number: HashMap<u64, (String, usize)> = HashMap::new();
        for (u, unit) in units.iter().enumerate() {
            let won = values_of(&visible(unit)).number.text;
            number.extend(unit.wires.iter().map(|w| (w.1, (won.clone(), u))));
        }
        let differs = |mine: &String, won: &str| !mine.is_empty() && mine != won;
        let loses = |c: &ConnDef| {
            let line = values_of(&points.iter().copied().filter(|o| o.line == c.line).collect::<Vec<_>>());
            number.get(&c.line).is_some_and(|(won, _)| differs(&c.number, won))
                || differs(&c.color, &win.color.text)
                || differs(&c.cross_section, &win.cross_section.text)
                || differs(&c.class, &win.class.text)
                || differs(&c.cable, &line.cable.text)
                || differs(&c.core, &line.core.text)
        };
        let Some(loser) = points.iter().find(|c| loses(c)) else { continue };
        let unit = number.get(&loser.line).map_or(net, |&(_, u)| &*units[u]);
        let page = net.wires.iter().map(|w| w.0).find(|&pi| prj.pages[pi].conn_defs.iter().any(|c| c.id == loser.id));
        v.push(crate::issue!(Severity::Warning, page.map(|pi| (pi, loser.id)), "Connection {} has contradicting connection definition points", crate::wirenum::number_in(prj, &index, unit)));
    }
    v.extend(planned_but_drawn(prj, open));
    v
}

/// Pre-planned points whose connection is drawn: its two ends on one connection of `open`.
// shortcut: on a connection of three or more connection points the two ends may not be joined by a wire of their own; compare with `netlist::connections` if that reports too much.
fn planned_but_drawn(prj: &Project, open: &Netlist) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for cd in pg.conn_defs.iter().filter(|c| !c.hidden) {
            let Some((from, to)) = cd.planned() else { continue };
            let net = |e: PinKey| open.connection_point_net.get(&(e.0, e.1));
            if net(from).is_some_and(|n| Some(n) == net(to)) {
                v.push(crate::issue!(Severity::Warning, Some((pi, cd.id)), "Connection {} is drawn: its planned definition point on page {} is not read", crate::model::connection::ConnectionKey::new(from.into(), to.into()), pg.name));
            }
        }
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
