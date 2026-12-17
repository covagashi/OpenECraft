//! Connection definition points: placed on a wire, they define the number, colour,
//! cross-section and connection class of the whole connection (the number of the wire
//! alone when the project numbers every wire) and the cable core of that wire. The
//! number is read from the point ([`effective`]), so it holds through edits to the line;
//! numbering writes it onto points too ([`set_number`]). The other values go onto the
//! wires when a point is placed or changed, or when the points are applied again.

use crate::geom::P;
use crate::model::*;
use crate::netlist::{Connection, ConnectionKey, Net, Netlist};
use crate::issue::{Issue, Severity};
use std::collections::{HashMap, HashSet};
pub use crate::model::connection::{definition_points_of, effective, locate, placing_page, set_number, set_numbers, values_of, Index, PinKey, Source, Value, Values};

/// Wire of the page the point `q` lies on.
pub fn wire_at(page: &Page, q: P) -> Option<&Wire> {
    page.wires.iter().find(|w| w.distance_to(q) < ON_WIRE)
}

/// The wire of a point: its line while it lies on it, else the wire at its place.
pub fn wire_of<'a>(page: &'a Page, cd: &ConnDef) -> Option<&'a Wire> {
    page.wires.iter().find(|w| w.id == cd.line && cd.lies_on(w)).or_else(|| wire_at(page, cd.pos))
}

fn net_of<'a>(page: &Page, open: &'a Netlist, cd: &ConnDef) -> Option<&'a Net> {
    wire_of(page, cd).and_then(|w| open.net_of_wire(w.id))
}

/// A new point at `pos` that shows the current values of the connection there; the
/// number only when set by hand, so that placing a point does not fix an automatic one.
pub fn adopt(prj: &Project, open: &Netlist, page: usize, pos: P) -> ConnDef {
    adopt_on(prj, open, page, 0, pos)
}

/// [`adopt`] on the wire `line` where several run through `pos` (0: the first one there).
pub fn adopt_on(prj: &Project, open: &Netlist, page: usize, line: u64, pos: P) -> ConnDef {
    let pg = &prj.pages[page];
    let mut cd = ConnDef { pos, line, ..Default::default() };
    cd.bind(&pg.wires);
    if let Some(w) = wire_of(pg, &cd) {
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
/// A point placed for a number or pre-planned gives the wires nothing; points placed for
/// another number ([`ConnDef::hidden`]) go. Returns the number
/// of wires changed.
pub fn apply(prj: &mut Project, open: &Netlist, page: usize, id: u64) -> usize {
    let Some(cd) = prj.pages[page].conn_defs.iter().find(|c| c.id == id && !c.hidden && c.planned().is_none()).cloned() else { return 0 };
    let Some(net) = net_of(&prj.pages[page], open, &cd).cloned() else { return 0 };
    let at = wire_of(&prj.pages[page], &cd).map(|w| w.id);
    let (win, own) = {
        let index = Index::new(prj, net.wires.iter().map(|w| w.0));
        let points: Vec<&ConnDef> = crate::wirenum::points_in(prj, &index, &net).into_iter().filter(|c| !c.hidden).collect();
        // A point not bound to its line yet gives its own values.
        let points = if points.iter().any(|c| c.id == cd.id) { points } else { vec![&cd] };
        let own = points.iter().find(|c| Some(c.line) == at).map_or_else(|| cd.clone(), |c| (*c).clone());
        (values_of(&points), own)
    };
    let before = prj.clone();
    let numbered = wire_of(&prj.pages[page], &cd).and_then(|w| crate::wirenum::unit_of_wire(prj, open, w.id));
    if let Some(unit) = numbered.filter(|_| !cd.number.is_empty()) {
        crate::model::connection::remove_overridden(prj, &unit.wires, &cd.number, true);
    }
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

/// Applies all connection definition points of the project but those placed for a number,
/// which give nothing else. Returns the number of wires changed.
pub fn apply_all(prj: &mut Project) -> usize {
    let open = Netlist::build(prj, false);
    let ids: Vec<(usize, u64)> = prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.conn_defs.iter().filter(|c| !c.hidden).map(move |c| (pi, c.id))).collect();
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
    v
}

/// Pre-planned points whose connection is drawn since ([`crate::netlist::connections`]): the drawn
/// connection does not read them.
pub fn drawn_plans(prj: &Project, connections: &[Connection]) -> Vec<Issue> {
    let plans: Vec<(usize, &ConnDef, ConnectionKey)> = prj.pages.iter().enumerate()
        .flat_map(|(pi, pg)| pg.conn_defs.iter().filter_map(move |c| c.planned().map(|(a, b)| (pi, c, ConnectionKey::new(a.into(), b.into())))))
        .collect();
    if plans.is_empty() {
        return Vec::new();
    }
    let drawn: HashSet<ConnectionKey> = connections.iter().filter(|c| !c.wires.is_empty()).map(|c| c.key).collect();
    plans.into_iter().filter(|(_, _, key)| drawn.contains(key))
        .map(|(pi, c, key)| crate::issue!(Severity::Warning, Some((pi, c.id)), "Connection {} is drawn: its planned definition point on page {} is not read", key, prj.pages[pi].name))
        .collect()
}

/// Points on no line: off their line with no wire under them to bind to, as when their
/// wire was deleted (check `orphan_definition_point`). A pre-planned point (on no line,
/// `from` / `to`) is one only when an end of its connection is gone, not while its symbol
/// belongs to an inactive option.
pub fn orphans(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    let parked = |id: u64| prj.model_options.options.iter().flat_map(|o| &o.parked).any(|p| match &p.item {
        crate::model::options::Item::Page(pg) => pg.symbols.iter().any(|s| s.id == id),
        item => item.id() == id,
    });
    for (pi, pg) in prj.pages.iter().enumerate() {
        let lost = |c: &ConnDef| match c.planned() {
            Some((a, b)) => [a, b].into_iter().any(|e| locate(prj, e).is_none() && !parked(e.0)),
            None => wire_of(pg, c).is_none(),
        };
        for cd in pg.conn_defs.iter().filter(|c| !c.hidden && lost(c)) {
            v.push(crate::issue!(Severity::Warning, Some((pi, cd.id)), "Connection definition point on page {} is not on a wire", pg.name));
        }
    }
    v
}

/// The pages of `prj` whose points are not bound as their wires are now, with the points as
/// they have to be ([`follow`]).
fn loose(prj: &Project, before: &Project, pages: Option<&[u64]>) -> Vec<(usize, Vec<ConnDef>)> {
    let mut out = Vec::new();
    for (i, pg) in prj.pages.iter().enumerate() {
        if pg.conn_defs.is_empty() || pages.is_some_and(|ids| !ids.contains(&pg.id)) {
            continue;
        }
        let old = before.pages.get(i).filter(|o| o.id == pg.id).or_else(|| before.pages.iter().find(|o| o.id == pg.id));
        if old.is_some_and(|o| o.wires == pg.wires && o.conn_defs == pg.conn_defs) {
            continue;
        }
        let mut points = pg.conn_defs.clone();
        let by_id = |pg: &Page| pg.wires.iter().enumerate().map(|(i, w)| (w.id, i)).collect::<HashMap<u64, usize>>();
        let (lines, old_lines) = (by_id(pg), old.map(by_id).unwrap_or_default());
        let old_points: HashMap<u64, &ConnDef> = old.iter().flat_map(|o| &o.conn_defs).map(|c| (c.id, c)).collect();
        for c in points.iter_mut().filter(|c| c.from.is_none()) {
            let Some(old) = old.filter(|_| old_points.get(&c.id).is_some_and(|x| x.pos == c.pos && x.line == c.line)) else { continue };
            let (Some(&was), Some(&now)) = (old_lines.get(&c.line), lines.get(&c.line)) else { continue };
            let (was, now) = (&old.wires[was], &pg.wires[now]);
            // Its wire runs elsewhere now, not only shorter (cut, or with an end moved along it).
            let left = now.bend != was.bend || was.distance_to(now.a) >= ON_WIRE || was.distance_to(now.b) >= ON_WIRE;
            if left && c.lies_on(was) && !c.lies_on(now) {
                c.pos = now.at_share(was.share_at(c.pos));
            }
        }
        bind_points(&mut points, &pg.wires);
        if points != pg.conn_defs {
            out.push((i, points));
        }
    }
    out
}

/// The ids of the pages [`follow`] would change.
pub fn loose_pages(prj: &Project, before: &Project, pages: Option<&[u64]>) -> Vec<u64> {
    loose(prj, before, pages).into_iter().map(|(i, _)| prj.pages[i].id).collect()
}

/// After a change since `before` (one undo step): the points of the changed pages are bound to
/// the wires as they are now ([`bind_points`]), and a point beside its wire because that was
/// bent or stretched by an edit that places no points goes to the same share of its length.
/// `pages`: the change touched these pages only.
pub fn follow(prj: &mut Project, before: &Project, pages: Option<&[u64]>) {
    for (i, points) in loose(prj, before, pages) {
        prj.pages[i].conn_defs = points;
    }
}

#[cfg(test)]
mod tests;
