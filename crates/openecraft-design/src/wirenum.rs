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
            prj.symbol(&s.sym).map(|d| (*p, d.func.has_tag(), d.pin_world(p.pin, s.pos, s.rot, s.mirror)))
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
    crate::model::connection::effective(&point_number(index, net), wire_number(prj, net)).text
}

/// The number the definition points of a connection give.
fn point_number(index: &crate::model::connection::Index, net: &Net) -> crate::model::connection::Value {
    crate::model::connection::values_of(&crate::model::connection::definition_points_of(index, &net.wires)).number
}

/// Whether the number of a connection is set by hand: fixed on its wires or given by a
/// definition point of `index`.
pub fn fixed_in(prj: &Project, index: &crate::model::connection::Index, net: &Net) -> bool {
    wires_of(prj, net).iter().any(|w| w.number_fixed && !w.number.is_empty()) || !point_number(index, net).text.is_empty()
}

/// The first number found on the wires of a connection.
pub(crate) fn wire_number(prj: &Project, net: &Net) -> String {
    wires_of(prj, net).iter().find(|w| !w.number.is_empty()).map(|w| w.number.clone()).unwrap_or_default()
}

/// Different numbers on the wires of one connection (e.g. after joining two).
pub fn numbers_of(prj: &Project, net: &Net) -> Vec<String> {
    let mut v: Vec<String> = wires_of(prj, net).iter().filter(|w| !w.number.is_empty()).map(|w| w.number.clone()).collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v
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
    let mut used: HashSet<String> = HashSet::new();
    let mut todo = Vec::new();
    let mut skipped = Vec::new();
    for st in order {
        let net = &units[st.net];
        let kind = potential_of(prj, net, bridged).filter(|p| p.named).and_then(|p| def_of(&p.name)).map(|d| d.kind);
        if !overwrite_fixed && fixed_in(prj, &points, net) {
            used.insert(number_in(prj, &points, net));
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
    for (ni, number) in numbers {
        set(prj, &units[ni], &number, false);
    }
    for ni in skipped {
        set(prj, &units[ni], "", false);
    }
    count
}

/// Sets the number of a connection: of all its wires and of its definition points that
/// give one.
pub fn set(prj: &mut Project, net: &Net, number: &str, fixed: bool) {
    crate::model::connection::set_number(prj, &net.wires, number);
    set_wires(prj, net, number, fixed);
}

/// Sets the number of all wires of a connection.
pub(crate) fn set_wires(prj: &mut Project, net: &Net, number: &str, fixed: bool) {
    for (pi, id) in &net.wires {
        if let Some(w) = prj.pages[*pi].wires.iter_mut().find(|w| w.id == *id) {
            w.number = number.to_string();
            w.number_fixed = fixed && !number.is_empty();
        }
    }
}

/// Removes wire numbers (manually set ones, those of definition points too, only with
/// `include_fixed`). Returns the number of wires and points changed.
pub fn clear(prj: &mut Project, include_fixed: bool) -> usize {
    let mut n = 0;
    for c in prj.pages.iter_mut().flat_map(|pg| pg.conn_defs.iter_mut()).filter(|c| include_fixed && !c.number.is_empty()) {
        c.number.clear();
        n += 1;
    }
    for w in prj.pages.iter_mut().flat_map(|pg| pg.wires.iter_mut()) {
        if !w.number.is_empty() && (include_fixed || !w.number_fixed) {
            w.number.clear();
            w.number_fixed = false;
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
