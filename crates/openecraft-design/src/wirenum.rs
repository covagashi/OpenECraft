//! Wire numbers. A number belongs to a connection: a net with the terminal sides
//! kept apart (`Netlist::build(prj, false)`), so the wires on both sides of a
//! terminal get their own numbers. All wire segments of a connection carry it.
//! With `NumberPer::Wire` (project setting) every wire of a connection between two
//! device connection points ([`split`]) gets its own number instead.

use crate::model::*;
use crate::netlist::{Net, Netlist, PinRef};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// What carries one number: the connections of `open`, or with `NumberPer::Wire`
/// their wires ([`split`]).
pub fn units<'a>(prj: &Project, open: &'a Netlist) -> Vec<Cow<'a, Net>> {
    open.nets.iter().flat_map(|n| units_of(prj, n)).collect()
}

/// The parts of a connection that carry one number each (see [`units`]); hoses and
/// pipes stay whole.
pub fn units_of<'a>(prj: &Project, net: &'a Net) -> Vec<Cow<'a, Net>> {
    if prj.wire_numbering.per == NumberPer::Wire && !net.fluid {
        split(prj, net).into_iter().map(Cow::Owned).collect()
    } else {
        vec![Cow::Borrowed(net)]
    }
}

/// The part of its connection that carries the number of wire `id` (see [`units`]).
pub fn unit_of_wire(prj: &Project, open: &Netlist, id: u64) -> Option<Net> {
    let net = open.net_of_wire(id)?;
    units_of(prj, net).into_iter().find(|u| u.wires.iter().any(|w| w.1 == id)).map(Cow::into_owned)
}

/// The wires of a connection as drawn: its wire segments split at the connection
/// points of devices, so a connection looped from A over B to C gives the wires A–B
/// and B–C. Segments meeting at a corner or a junction stay one wire, and so do those
/// at potentials and interruption points (the wire goes on on another page). Each
/// part keeps the connection points it touches, a looped device is in both.
pub fn split(prj: &Project, net: &Net) -> Vec<Net> {
    let wires: Vec<(usize, u64, &Wire)> =
        net.wires.iter().filter_map(|&(pi, id)| prj.pages[pi].wires.iter().find(|w| w.id == id).map(|w| (pi, id, w))).collect();
    // (pin, of a device, position)
    let pins: Vec<(PinRef, bool, _)> = net
        .pins
        .iter()
        .filter_map(|p| {
            let s = &prj.pages[p.page].symbols[p.sym];
            prj.symbol(&s.sym).map(|d| (*p, s.func(&d).has_tag(), d.pin_world(p.pin, s.pos, s.rot, s.mirror)))
        })
        .collect();
    let touches = |w: &Wire, q| w.a.same(q) || w.b.same(q) || w.contact_inside(q);
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let join = |parent: &mut Vec<usize>, of: &[usize]| {
        for w in of.windows(2) {
            let (a, b) = (root(parent, w[0]), root(parent, w[1]));
            parent[a] = b;
        }
    };
    let device = |page: usize, q| pins.iter().any(|(p, dev, at)| *dev && p.page == page && at.same(q));
    // Wire ends and connecting junctions join the wires there, except at a device.
    let mut points: Vec<(usize, _)> = wires.iter().flat_map(|(pi, _, w)| [(*pi, w.a), (*pi, w.b)]).collect();
    for pi in wires.iter().map(|w| w.0).collect::<HashSet<_>>() {
        points.extend(prj.pages[pi].junctions.iter().filter(|j| j.connects()).map(|j| (pi, j.pos)));
    }
    let mut seen = HashSet::new();
    for (pi, q) in points {
        if !seen.insert((pi, q.key())) || device(pi, q) {
            continue;
        }
        let at: Vec<usize> = (0..wires.len()).filter(|&i| wires[i].0 == pi && touches(wires[i].2, q)).collect();
        join(&mut parent, &at);
    }
    let elsewhere: Vec<usize> = (0..wires.len()).filter(|&i| pins.iter().any(|(p, dev, q)| !dev && p.page == wires[i].0 && touches(wires[i].2, *q))).collect();
    join(&mut parent, &elsewhere);
    let mut groups: Vec<(usize, Net)> = Vec::new();
    for (i, &(pi, id, _)) in wires.iter().enumerate() {
        let r = root(&mut parent, i);
        let g = match groups.iter().position(|g| g.0 == r) {
            Some(g) => g,
            None => {
                groups.push((r, Net { name: net.name.clone(), named: net.named, fluid: net.fluid, mixed: net.mixed, ..Default::default() }));
                groups.len() - 1
            }
        };
        groups[g].1.wires.push((pi, id));
    }
    for (_, g) in &mut groups {
        g.pins = pins
            .iter()
            .filter(|(p, _, q)| wires.iter().any(|(pi, id, w)| *pi == p.page && g.wires.contains(&(*pi, *id)) && touches(w, *q)))
            .map(|x| x.0)
            .collect();
    }
    if groups.is_empty() {
        return vec![net.clone()];
    }
    groups.into_iter().map(|g| g.1).collect()
}

/// The wire segments of a net.
pub fn wires_of<'a>(prj: &'a Project, net: &Net) -> Vec<&'a Wire> {
    let mut v: Vec<&Wire> =
        net.wires.iter().filter_map(|(pi, id)| prj.pages[*pi].wires.iter().find(|w| w.id == *id)).collect();
    v.sort_by_key(|w| w.id);
    v
}

/// Number of a connection ([`crate::model::connection::effective`]).
pub fn number_of(prj: &Project, net: &Net) -> String {
    number_in(prj, &crate::model::connection::Index::new(prj, net.wires.iter().map(|w| w.0)), net)
}

/// Number of a connection with the definition points of `index` (built once for many).
pub fn number_in(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> String {
    number_value_in(prj, index, net).text
}

/// The number the definition points of a connection give, with where it comes from.
pub fn number_value_in(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> crate::model::connection::Value {
    crate::model::connection::effective(&point_number(prj, index, net), wire_number(prj, net))
}

/// The number the definition points of a connection give.
fn point_number(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> crate::model::connection::Value {
    crate::model::connection::values_of(&points_in(prj, index, net)).number
}

/// The definition points of a connection ([`crate::model::connection::definition_points_of`]):
/// of those placed by hand, on a connection between two connection points the one nearer
/// its source along the wires comes first, else the lowest ID (decision 7 of plan 2.20).
/// Only the wires on the page of the source count: a point on another page comes after
/// those on it, by ID.
pub fn points_in<'a>(prj: &Project, index: &crate::model::connection::Index<'a>, net: &Net) -> Vec<&'a ConnDef> {
    let mut v = crate::model::connection::definition_points_of(index, &net.wires);
    if v.iter().filter(|c| !c.hidden).count() > 1 {
        if let Some(far) = source_distances(prj, net) {
            let d = |c: &ConnDef| far.get(&c.line).map_or(f32::INFINITY, |&(da, db, len)| (da + c.t * len).min(db + (1.0 - c.t) * len));
            v.sort_by(|x, y| x.hidden.cmp(&y.hidden).then(d(x).total_cmp(&d(y))).then(x.id.cmp(&y.id)));
        }
    }
    v
}

/// For a connection between two connection points: each wire of the page of its source
/// ([`crate::netlist::source_of`]) by ID, with the length along the wires from the source
/// to its ends `a` and `b` (infinite where not reached) and its own drawn length.
fn source_distances(prj: &Project, net: &Net) -> Option<HashMap<u64, (f32, f32, f32)>> {
    let mut pins = net.pins.clone();
    pins.sort_by_key(|p| (p.page, p.sym, p.pin));
    pins.dedup();
    let [a, b] = pins[..] else { return None };
    let src = crate::netlist::source_of(prj, net, [a, b]);
    let s = &prj.pages[src.page].symbols[src.sym];
    let q = prj.symbol(&s.sym).filter(|d| src.pin < d.pins.len())?.pin_world(src.pin, s.pos, s.rot, s.mirror);
    let wires: Vec<&Wire> = net.wires.iter().filter(|w| w.0 == src.page).filter_map(|&(pi, id)| prj.pages[pi].wires.iter().find(|w| w.id == id)).collect();
    let length = |w: &Wire| w.drawn_points().windows(2).map(|s| s[0].dist(s[1])).sum::<f32>();
    let wires: Vec<(&Wire, f32)> = wires.into_iter().map(|w| (w, length(w))).collect();
    // shortcut: wires meet at their ends only (a T onto the middle of a wire is not followed); enough for two connection points.
    let mut dist: HashMap<(i64, i64), f32> = wires.iter().flat_map(|(w, _)| [w.a, w.b]).filter(|e| e.same(q)).map(|e| (e.key(), 0.0)).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for &(w, len) in &wires {
            for (x, y) in [(w.a, w.b), (w.b, w.a)] {
                let Some(&d) = dist.get(&x.key()) else { continue };
                let e = dist.entry(y.key()).or_insert(f32::INFINITY);
                if d + len < *e {
                    *e = d + len;
                    changed = true;
                }
            }
        }
    }
    let at = |k: (i64, i64)| dist.get(&k).copied().unwrap_or(f32::INFINITY);
    Some(wires.iter().map(|&(w, len)| (w.id, (at(w.a.key()), at(w.b.key()), len))).collect())
}

/// Whether the number of a connection is set by hand ([`ConnDef::fixes_number`]), by a
/// definition point of `index` or on a wire not read since (see [`wire_number`]).
#[allow(deprecated)]
pub fn fixed_in(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> bool {
    crate::model::connection::definition_points_of(index, &net.wires).iter().any(|c| c.fixes_number())
        || wires_of(prj, net).iter().any(|w| w.number_fixed && !w.number.is_empty())
}

/// The first number found on the wires of a connection: the wires of a project only read
/// carry none, their numbers are on definition points ([`Project::normalize`]).
#[allow(deprecated)]
pub(crate) fn wire_number(prj: &Project, net: &Net) -> String {
    wires_of(prj, net).iter().find(|w| !w.number.is_empty()).map(|w| w.number.clone()).unwrap_or_default()
}

/// Different numbers of one connection (e.g. after joining two): those of its points
/// placed by hand, else those of its points placed for a number, and of its wires.
pub fn numbers_of(prj: &Project, net: &Net) -> Vec<String> {
    numbers_in(prj, &crate::model::connection::Index::new(prj, net.wires.iter().map(|w| w.0)), net)
}

/// [`numbers_of`] with the definition points of `index` (built once for many).
#[allow(deprecated)]
pub fn numbers_in(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> Vec<String> {
    let points = crate::model::connection::definition_points_of(index, &net.wires);
    let by_hand = points.iter().any(|c| !c.hidden && !c.number.is_empty());
    let mut v: Vec<String> = points.iter().filter(|c| c.hidden != by_hand).map(|c| c.number.clone()).chain(wires_of(prj, net).iter().map(|w| w.number.clone())).filter(|n| !n.is_empty()).collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v
}

/// The number of every wire (by its ID) of the connections in `open`, of the page `page`
/// only when given; for what reads a wire alone (names in messages, search, lists).
pub fn wire_numbers(prj: &Project, open: &Netlist, page: Option<usize>) -> HashMap<u64, String> {
    let nets: Vec<&Net> = open.nets.iter().filter(|n| page.is_none_or(|p| n.wires.iter().any(|w| w.0 == p))).collect();
    let index = crate::model::connection::Index::new(prj, nets.iter().flat_map(|n| n.wires.iter().map(|w| w.0)));
    let mut out = HashMap::new();
    for unit in nets.into_iter().flat_map(|n| units_of(prj, n)) {
        let number = number_in(prj, &index, &unit);
        if !number.is_empty() {
            out.extend(unit.wires.iter().filter(|w| page.is_none_or(|p| w.0 == p)).map(|w| (w.1, number.clone())));
        }
    }
    out
}

/// Where a connection starts: page, column (1-based) and row label.
/// Schematic order: page, column, top to bottom, left to right.
type Order = (usize, usize, i64, i64);

struct Start {
    net: usize,
    page: usize,
    /// Column (1-based) on its page: the numbers count per page and column.
    col: usize,
    /// The column as the numbers show it, continued after the numbering of the frame.
    shown_col: usize,
    row: String,
}

/// Connections that get a number (they have wires and connect something), in
/// schematic order (page, column, top to bottom), with the place where they start.
fn connections_in_order(prj: &Project, nets: &[Cow<Net>]) -> Vec<Start> {
    let mut v: Vec<(Order, usize, String)> = Vec::new();
    let offsets = crate::frame::column_offsets(prj);
    for (ni, net) in nets.iter().enumerate() {
        if net.wires.is_empty() || net.pins.is_empty() {
            continue;
        }
        let start = net
            .wires
            .iter()
            .filter_map(|(pi, id)| prj.pages[*pi].wires.iter().find(|w| w.id == *id).map(|w| (*pi, w)))
            .flat_map(|(pi, w)| {
                let frame = crate::frame::of_page(prj, pi);
                [w.a, w.b].map(|q| ((pi, frame.column_index(q) + 1, (q.y * 10.0) as i64, (q.x * 10.0) as i64), frame.row_of(q)))
            })
            .min_by(|a, b| a.0.cmp(&b.0));
        if let Some((start, row)) = start {
            v.push((start, ni, row));
        }
    }
    v.sort_by_key(|a| a.0);
    v.into_iter().map(|((page, col, _, _), net, row)| Start { net, page, col, shown_col: col + offsets[page], row }).collect()
}

/// The potential (bridged net) a connection belongs to.
pub fn potential_of<'a>(prj: &Project, net: &Net, bridged: &'a Netlist) -> Option<&'a Net> {
    let pin = net.pins[0];
    let sym = prj.pages[pin.page].symbols[pin.sym].id;
    bridged.pin_net.get(&(sym, pin.pin)).map(|&n| &bridged.nets[n])
}

/// Code of a potential kind in number formats.
pub fn kind_code(k: crate::model::potentials::PotentialKind) -> &'static str {
    use crate::model::potentials::PotentialKind as K;
    match k {
        K::L => "L",
        K::N => "N",
        K::Pe => "PE",
        K::DcPlus => "+",
        K::DcMinus => "-",
        K::Signal => "S",
        K::Other => "",
    }
}

/// Numbers all connections (or their wires, see [`units`]) according to the
/// project's settings; hoses and pipes
/// (fluid nets) are counted apart with the fluid prefix (`H1`, `H2` …). Manually set
/// numbers stay unless `overwrite_fixed`. Connections of skipped potential kinds lose
/// their automatic number. Returns the number of numbered connections.
#[allow(clippy::too_many_lines)]
pub fn renumber(prj: &mut Project, open: &Netlist, bridged: &Netlist, overwrite_fixed: bool) -> usize {
    let settings = prj.wire_numbering.clone();
    let step = settings.step.max(1);
    let digits = settings.digits as usize;
    let count_text = |n: u32| format!("{n:0digits$}");
    let units = units(prj, open);
    let order = connections_in_order(prj, &units);
    let points = crate::model::connection::Index::all(prj);
    let def_of = |name: &str| prj.potentials.iter().find(|d| d.name == name);
    // The numbers of the connections planned and not drawn yet are taken.
    let mut used: HashSet<String> = prj.pages.iter().flat_map(|pg| &pg.conn_defs).filter(|c| c.planned().is_some() && !c.number.is_empty()).map(|c| c.number.clone()).collect();
    let mut todo = Vec::new();
    let mut skipped = Vec::new();
    let mut kept = Vec::new();
    let mut overridden = Vec::new();
    for st in order {
        let net = &units[st.net];
        let kind = potential_of(prj, net, bridged).filter(|p| p.named).and_then(|p| def_of(&p.name)).map(|d| d.kind);
        if !overwrite_fixed && fixed_in(prj, &points, net) {
            let number = number_in(prj, &points, net);
            // A number set by hand on points placed for it, one on each wire of an older file,
            // goes onto one of them, unless a page of the connection is released.
            let on = crate::model::connection::definition_points_of(&points, &net.wires);
            let unlocked = net.wires.iter().all(|w| !prj.pages[w.0].locked);
            if unlocked && on.len() > 1 && on.iter().all(|c| c.hidden) && numbers_in(prj, &points, net).len() == 1 {
                kept.push((st.net, number.clone()));
            } else if unlocked && on.iter().any(|c| !c.hidden && c.number == number) {
                overridden.push((st.net, number.clone()));
            }
            used.insert(number);
        } else if !net.fluid && kind.is_some_and(|k| settings.skip_kinds.contains(&k)) {
            skipped.push(st.net);
        } else {
            todo.push(st);
        }
    }
    let mut counter = settings.start;
    let mut next_counted = |used: &HashSet<String>| loop {
        let n = format!("{}{}", settings.prefix, count_text(counter));
        counter += step;
        if !used.contains(&n) {
            return n;
        }
    };
    let mut groups: HashMap<String, u32> = HashMap::new();
    let mut per_column: HashMap<(usize, usize), u32> = HashMap::new();
    let mut numbers = Vec::new();
    let mut hoses = 0;
    for st in todo {
        let net = &units[st.net];
        let number = match settings.scheme {
            _ if net.fluid => loop {
                hoses += 1;
                let n = format!("{}{hoses}", prj.fluid.prefix);
                if !used.contains(&n) {
                    break n;
                }
            },
            NumberScheme::Sequential => next_counted(&used),
            NumberScheme::PageColumn => loop {
                let k = per_column.entry((st.page, st.col)).or_insert(0);
                *k += 1;
                let n = format!("{}{}.{}.{k}", settings.prefix, prj.pages[st.page].name, st.shown_col);
                if !used.contains(&n) {
                    break n;
                }
            },
            NumberScheme::Potential => match potential_of(prj, net, bridged) {
                // Shared on purpose by all connections of the potential.
                Some(pot) if pot.named => pot.name.clone(),
                _ => next_counted(&used),
            },
            NumberScheme::Format => {
                let pot = potential_of(prj, net, bridged).filter(|p| p.named);
                let def = pot.and_then(|p| def_of(&p.name));
                let w = wires_of(prj, net);
                let color = w.iter().map(|w| w.color.as_str()).find(|c| !c.is_empty()).or(def.map(|d| d.color.as_str())).unwrap_or("");
                let cs = w.iter().map(|w| w.cross_section.as_str()).find(|c| !c.is_empty()).or(def.map(|d| d.cross_section.as_str())).unwrap_or("");
                let format = if settings.format.trim().is_empty() { "{n}" } else { settings.format.as_str() };
                let base = format
                    .replace("{page}", &prj.pages[st.page].name)
                    .replace("{column}", &st.shown_col.to_string())
                    .replace("{row}", &st.row)
                    .replace("{potential}", pot.map(|p| p.name.as_str()).unwrap_or(""))
                    .replace("{kind}", def.map(|d| kind_code(d.kind)).unwrap_or(""))
                    .replace("{color}", color)
                    .replace("{cross_section}", &cs.replace(' ', ""));
                let base = format!("{}{base}", settings.prefix);
                if base.contains("{n}") {
                    let c = groups.entry(base.clone()).or_insert(settings.start);
                    loop {
                        let n = base.replace("{n}", &count_text(*c));
                        *c += step;
                        if !used.contains(&n) {
                            break n;
                        }
                    }
                } else {
                    // Shared by all connections with the same text.
                    base
                }
            }
        };
        used.insert(number.clone());
        numbers.push((st.net, number));
    }
    let count = numbers.len();
    let mut all: Vec<(&[(usize, u64)], &str)> = numbers.iter().map(|(ni, n)| (units[*ni].wires.as_slice(), n.as_str())).collect();
    all.extend(skipped.iter().map(|ni| (units[*ni].wires.as_slice(), "")));
    crate::model::connection::set_numbers(prj, &all, false);
    let kept: Vec<(&[(usize, u64)], &str)> = kept.iter().map(|(ni, n)| (units[*ni].wires.as_slice(), n.as_str())).collect();
    crate::model::connection::set_numbers(prj, &kept, true);
    // Another connection may have got the automatic number a point placed by hand overrides.
    for (ni, given) in overridden {
        crate::model::connection::remove_overridden(prj, &units[ni].wires, &given, false);
    }
    count
}

/// Sets the number of a connection, by hand when `fixed`: on its definition points, placing
/// one where it has none ([`crate::model::connection::set_number`]).
pub fn set(prj: &mut Project, net: &Net, number: &str, fixed: bool) {
    crate::model::connection::set_number(prj, &net.wires, number, fixed);
}

/// Removes wire numbers (manually set ones, those of definition points placed by hand
/// too, only with `include_fixed`), also those left on wires. Returns the number of points
/// and wires changed.
#[allow(deprecated)]
pub fn clear(prj: &mut Project, include_fixed: bool) -> usize {
    let mut n = 0;
    for pg in &mut prj.pages {
        let before = pg.conn_defs.len();
        pg.conn_defs.retain(|c| !c.hidden || c.number.is_empty() || (c.fixes_number() && !include_fixed));
        n += before - pg.conn_defs.len();
        for c in pg.conn_defs.iter_mut().filter(|c| include_fixed && !c.number.is_empty()) {
            c.number.clear();
            n += 1;
        }
        // A number an older clip or a project built in code left on a wire (see [`wire_number`]).
        for w in pg.wires.iter_mut().filter(|w| !w.number.is_empty() && (include_fixed || !w.number_fixed)) {
            w.clear_legacy_number();
            n += 1;
        }
    }
    n
}

/// Wire of a connection on a page that carries its label (the longest one).
pub fn label_wire<'a>(page: &'a Page, page_i: usize, net: &Net) -> Option<&'a Wire> {
    net.wires
        .iter()
        .filter(|(pi, _)| *pi == page_i)
        .filter_map(|(_, id)| page.wires.iter().find(|w| w.id == *id))
        .filter(|w| !w.hide_labels)
        .max_by(|a, b| (a.b - a.a).len().total_cmp(&(b.b - b.a).len()).then(b.id.cmp(&a.id)))
}
