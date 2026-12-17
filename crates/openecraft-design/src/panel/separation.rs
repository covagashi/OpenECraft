//! Internal separation of an assembly (IEC 61439-2, 8.101): the partitions and
//! barriers of a cabinet ([`super::PlaneKind::separates`]) divide its inside into compartments
//! ([`compartments`]); the form of separation of the cabinet ([`Enclosure::separation`])
//! says which parts have to be in different ones: the busbars, the functional units
//! (the power devices of a circuit from a busbar system, [`units`]) and the terminals
//! for external conductors. [`problems`] checks them.
//!
//! A compartment is a cell of the inside between the sheets of the separating planes
//! and the walls; a sheet that does not reach a wall or another sheet, or a cutout in
//! it, leaves a gap that joins the spaces on both sides. An item is in the compartment
//! of the middle of its box. A device on a busbar system may reach through a separating
//! sheet: its own housing closes the opening (IEC 61439-2, 8.101: separation by the
//! integral housing of a device).

use crate::panel::EnclosureExt;
use super::{busbars, item_box, Enclosure, ItemKind, PanelItem};
use crate::issue::{Issue, Severity};
use crate::model::Project;
use crate::netlist::Netlist;
use crate::parts::vec3::V3;
use crate::symbols::Func;
use openecraft_i18n::tr_fmt;
use std::collections::{BTreeMap, BTreeSet};
pub use crate::model::panel::Separation;

/// The compartments of a cabinet: the cells of its inside between the sheets of its
/// separating planes, joined where no sheet lies between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Compartments {
    /// Bounds of the cells along x, y and z (enclosure coordinates).
    edges: [Vec<f32>; 3],
    /// The compartment of each cell, none in a sheet.
    cells: Vec<Option<usize>>,
    /// Number of compartments.
    pub count: usize,
}

impl Compartments {
    fn index(&self, c: [usize; 3]) -> usize {
        let n = self.sizes();
        (c[1] * n[0] + c[0]) * n[2] + c[2]
    }

    fn sizes(&self) -> [usize; 3] {
        std::array::from_fn(|k| self.edges[k].len().saturating_sub(1))
    }

    /// The compartment a point of the cabinet is in (enclosure coordinates; a point
    /// outside the inside is taken to the nearest point of it, a point in a sheet to a
    /// compartment beside it). None for a cabinet without inside.
    pub fn at(&self, q: V3) -> Option<usize> {
        let n = self.sizes();
        if n.contains(&0) {
            return None;
        }
        let c: [usize; 3] = std::array::from_fn(|k| {
            let e = &self.edges[k];
            e.partition_point(|&v| v <= q[k]).saturating_sub(1).min(n[k] - 1)
        });
        if let Some(found) = self.cells[self.index(c)] {
            return Some(found);
        }
        // In a sheet: the cell beside it, along the axis the sheet is thin in.
        (0..3).flat_map(|k| [(k, -1i64), (k, 1)]).find_map(|(k, d)| {
            let mut b = c;
            let v = b[k] as i64 + d;
            if v < 0 || v >= n[k] as i64 {
                return None;
            }
            b[k] = v as usize;
            self.cells[self.index(b)]
        })
    }

    /// The compartment of an item: of the middle of its box.
    pub fn of_item(&self, e: &Enclosure, it: &PanelItem) -> Option<usize> {
        let (lo, hi) = item_box(e, it);
        self.at(std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0))
    }

    /// The box around compartment `c` (enclosure coordinates).
    pub fn bounds(&self, c: usize) -> Option<(V3, V3)> {
        let n = self.sizes();
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for y in 0..n[1] {
            for x in 0..n[0] {
                for z in 0..n[2] {
                    let at = [x, y, z];
                    if self.cells[self.index(at)] == Some(c) {
                        for k in 0..3 {
                            lo[k] = lo[k].min(self.edges[k][at[k]]);
                            hi[k] = hi[k].max(self.edges[k][at[k] + 1]);
                        }
                    }
                }
            }
        }
        lo[0].is_finite().then_some((lo, hi))
    }
}

/// The space of a cabinet its partitions and barriers divide: inside its walls, in front
/// of its mounting plate (the space behind the plate holds nothing); none for a room or
/// an open assembly.
pub fn inside(e: &Enclosure) -> Option<(V3, V3)> {
    if e.is_room() || e.is_assembly() {
        return None;
    }
    let t = e.wall();
    let back = if e.no_implicit_plate || super::is_rack(e) { t } else { e.mounting_z().max(t) };
    let (lo, hi) = ([t, t, back], [e.width - t, e.height - t, e.depth - t]);
    (0..3).all(|k| hi[k] > lo[k]).then_some((lo, hi))
}

/// The compartments of a cabinet: its [`inside`] divided by the sheets of its
/// partitions and barriers. Numbered from the top, then from the left, then from the
/// back; one for a cabinet without them, none for a room or an open assembly.
pub fn compartments(e: &Enclosure) -> Compartments {
    let Some((lo, hi)) = inside(e) else { return Compartments::default() };
    let sheets: Vec<(V3, V3)> = e
        .planes
        .iter()
        .filter(|pl| pl.kind.separates())
        .flat_map(|pl| super::planes::sheet_pieces(e, pl))
        .map(|(a, b)| (std::array::from_fn(|k| a[k].clamp(lo[k], hi[k])), std::array::from_fn(|k| b[k].clamp(lo[k], hi[k]))))
        .filter(|(a, b): &(V3, V3)| (0..3).all(|k| b[k] > a[k]))
        .collect();
    let edges: [Vec<f32>; 3] = std::array::from_fn(|k| {
        let mut v: Vec<f32> = [lo[k], hi[k]].into_iter().chain(sheets.iter().flat_map(|(a, b)| [a[k], b[k]])).collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        v
    });
    let mut c = Compartments { edges, cells: Vec::new(), count: 0 };
    let n = c.sizes();
    let mid = |k: usize, i: usize| (c.edges[k][i] + c.edges[k][i + 1]) / 2.0;
    let mut solid = vec![false; n[0] * n[1] * n[2]];
    for y in 0..n[1] {
        for x in 0..n[0] {
            for z in 0..n[2] {
                let q = [mid(0, x), mid(1, y), mid(2, z)];
                solid[c.index([x, y, z])] = sheets.iter().any(|(a, b)| (0..3).all(|k| q[k] > a[k] && q[k] < b[k]));
            }
        }
    }
    let mut cells = vec![None; solid.len()];
    let mut count = 0;
    for y in 0..n[1] {
        for x in 0..n[0] {
            for z in 0..n[2] {
                let start = c.index([x, y, z]);
                if solid[start] || cells[start].is_some() {
                    continue;
                }
                // Fills the compartment from this cell.
                let mut todo = vec![[x, y, z]];
                cells[start] = Some(count);
                while let Some(at) = todo.pop() {
                    for k in 0..3 {
                        for d in [-1i64, 1] {
                            let v = at[k] as i64 + d;
                            if v < 0 || v >= n[k] as i64 {
                                continue;
                            }
                            let mut b = at;
                            b[k] = v as usize;
                            let i = c.index(b);
                            if !solid[i] && cells[i].is_none() {
                                cells[i] = Some(count);
                                todo.push(b);
                            }
                        }
                    }
                }
                count += 1;
            }
        }
    }
    c.cells = cells;
    c.count = count;
    c
}

/// The separating sheets of a cabinet seen edge on from a face: their pieces in the
/// coordinates of the face (x, y, distance from it), those standing in front of it.
/// What the front view of the face draws of them.
pub fn sheets_across(e: &Enclosure, face: super::Face) -> Vec<(V3, V3)> {
    let [_, _, _, n] = super::face_frame(e, face);
    e.planes
        .iter()
        .filter(|pl| pl.kind.separates())
        .filter(|pl| {
            let m = super::plane_normal(e, pl, 0);
            (0..3).map(|k| m[k] * n[k]).sum::<f32>().abs() < 0.5
        })
        .flat_map(|pl| super::planes::sheet_pieces(e, pl))
        .filter_map(|(a, b)| {
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for c in 0..8 {
                let q = [if c & 1 == 0 { a[0] } else { b[0] }, if c & 2 == 0 { a[1] } else { b[1] }, if c & 4 == 0 { a[2] } else { b[2] }];
                let f = super::point_on_face(e, face, q);
                for k in 0..3 {
                    lo[k] = lo[k].min(f[k]);
                    hi[k] = hi[k].max(f[k]);
                }
            }
            (hi[2] > 0.01).then_some((lo, hi))
        })
        .collect()
}

/// A functional unit (IEC 61439-1, 3.1.2): the power devices of one circuit at a
/// busbar system, joined by their main circuit without the bars: the device on the bars
/// or fed from them and what follows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    /// Its first device on the bars or at their conductors, which names it.
    pub name: String,
    pub devices: BTreeSet<String>,
}

/// The functional units of a project and the terminals of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Units {
    pub units: Vec<Unit>,
    /// Per terminal (device tag and terminal designation) the units whose main circuit
    /// it is connected to.
    pub terminals: BTreeMap<(String, String), BTreeSet<usize>>,
}

impl Units {
    /// The unit of a device tag.
    pub fn of(&self, tag: &str) -> Option<usize> {
        self.units.iter().position(|u| u.devices.contains(tag))
    }

    /// The units the terminals of a layout item are connected to: of its terminal if it
    /// is one, of every terminal of its strip otherwise.
    pub fn of_terminals(&self, it: &PanelItem) -> BTreeSet<usize> {
        self.terminals.iter().filter(|((tag, label), _)| *tag == it.tag && (it.terminal.is_empty() || *label == it.terminal)).flat_map(|(_, u)| u.iter().copied()).collect()
    }
}

/// The functional units of a project: the power devices ([`busbars::switches_power`])
/// joined by the conductors of their main circuits that are not on a busbar system,
/// those groups that are on the bars or at their conductors; with the terminals at the
/// conductors of each.
pub fn units(prj: &Project, nl: &Netlist) -> Units {
    let alias = busbars::conductors(prj, nl);
    let canon = |n: usize| *alias.get(&n).unwrap_or(&n);
    let uses = busbars::uses(prj, nl);
    let on_bars: BTreeSet<&str> = uses.iter().flat_map(|u| u.devices.iter().map(String::as_str)).collect();
    let bar_nets: BTreeSet<usize> = uses.iter().flat_map(|u| u.nets.iter().copied()).collect();
    let mut power: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    let mut terminals: BTreeMap<(String, String), BTreeSet<usize>> = BTreeMap::new();
    for s in prj.pages.iter().filter(|p| prj.analysed(p)).flat_map(|p| &p.symbols).filter(|s| !s.tag.is_empty()) {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        let nets = (0..def.pins.len()).filter_map(|i| nl.pin_net.get(&(s.id, i)).map(|&n| canon(n)));
        if def.func == Func::Terminal {
            terminals.entry((s.tag.clone(), s.label.clone())).or_default().extend(nets);
        } else if crate::parts::kind_of_symbol(&s.sym).is_some_and(busbars::switches_power) {
            power.entry(s.tag.as_str()).or_default().extend(nets);
        }
    }
    // Groups of devices sharing a conductor beside the bars.
    let tags: Vec<&str> = power.keys().copied().collect();
    let mut parent: Vec<usize> = (0..tags.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, tag) in tags.iter().enumerate() {
        for &n in power[tag].iter().filter(|n| !bar_nets.contains(n)) {
            match first.get(&n) {
                Some(&j) => {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a.max(b)] = a.min(b);
                }
                None => {
                    first.insert(n, i);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..tags.len() {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let at_bars = |i: &usize| on_bars.contains(tags[*i]) || power[tags[*i]].iter().any(|n| bar_nets.contains(n));
    let mut out = Units::default();
    let mut unit_of_net: BTreeMap<usize, usize> = BTreeMap::new();
    for members in groups.values() {
        let Some(head) = members.iter().find(|i| at_bars(i)) else { continue };
        let k = out.units.len();
        for &i in members {
            for &n in power[tags[i]].iter().filter(|n| !bar_nets.contains(n)) {
                unit_of_net.insert(n, k);
            }
        }
        out.units.push(Unit { name: tags[*head].to_string(), devices: members.iter().map(|&i| tags[i].to_string()).collect() });
    }
    for (key, nets) in terminals {
        let of: BTreeSet<usize> = nets.iter().filter_map(|n| unit_of_net.get(n).copied()).collect();
        out.terminals.insert(key, of);
    }
    out
}

/// What an item of a cabinet is for its separation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Busbar,
    /// A device of functional unit `n` ([`Units::units`]).
    Unit(usize),
    /// Terminals for external conductors.
    Terminal,
}

/// The device tags whose symbols are all terminals.
fn terminal_tags(prj: &Project) -> BTreeSet<&str> {
    let mut all: BTreeMap<&str, bool> = BTreeMap::new();
    for s in prj.pages.iter().filter(|p| prj.analysed(p)).flat_map(|p| &p.symbols).filter(|s| !s.tag.is_empty()) {
        let terminal = prj.symbol(&s.sym).is_some_and(|d| s.func(&d) == Func::Terminal);
        *all.entry(s.tag.as_str()).or_insert(true) &= terminal;
    }
    all.into_iter().filter(|(_, t)| *t).map(|(tag, _)| tag).collect()
}

/// The items of a cabinet that its separation is about, with their role and their
/// compartment: busbar systems, the devices of functional units, terminals.
pub fn roles(prj: &Project, e: &Enclosure, units: &Units, cmp: &Compartments) -> Vec<(u64, Role, usize)> {
    let terminals = terminal_tags(prj);
    e.items
        .iter()
        .filter_map(|it| {
            let role = match it.kind {
                ItemKind::Busbar => Role::Busbar,
                ItemKind::Device if terminals.contains(it.tag.as_str()) => Role::Terminal,
                ItemKind::Device => Role::Unit(units.of(&it.tag)?),
                _ => return None,
            };
            Some((it.id, role, cmp.of_item(e, it)?))
        })
        .collect()
}

/// Name of an item in a message: its device tag, of a terminal placed alone with its
/// designation.
fn name(e: &Enclosure, id: u64) -> String {
    match e.item(id) {
        Some(it) if !it.terminal.is_empty() => format!("{}:{}", it.tag, it.terminal),
        _ => super::item_name(e, id),
    }
}

/// Parts of cabinets in one compartment that their form of separation separates: an
/// issue for each, at the item on the mounting layout page of its cabinet.
pub fn problems(prj: &Project, nl: &Netlist) -> Vec<Issue> {
    let separated = |e: &Enclosure| e.separation.is_some_and(|f| f != Separation::Form1);
    if !prj.layout.enclosures.iter().any(separated) {
        return Vec::new();
    }
    let units = units(prj, nl);
    (0..prj.layout.enclosures.len()).flat_map(|ei| enclosure_problems(prj, &units, ei)).collect()
}

/// The problems of the separation of cabinet `ei` (see [`problems`]).
pub fn enclosure_problems(prj: &Project, units: &Units, ei: usize) -> Vec<Issue> {
    let mut v = Vec::new();
    let Some(e) = prj.layout.enclosures.get(ei) else { return v };
    if let Some(form) = e.separation.filter(|f| *f != Separation::Form1) {
        let cmp = compartments(e);
        let page = prj.pages.iter().position(|pg| pg.kind.enclosure() == Some(e.id));
        let at = |id: u64| page.map(|pi| (pi, id));
        let roles = roles(prj, e, units, &cmp);
        let on_bars = busbars::on_bars(prj, e);
        let bar_rooms: BTreeSet<usize> = roles.iter().filter(|r| r.1 == Role::Busbar).map(|r| r.2).collect();
        let code = form.code();
        // The units in each compartment, with the first item of each.
        let mut unit_rooms: BTreeMap<usize, BTreeMap<usize, u64>> = BTreeMap::new();
        for &(id, role, c) in &roles {
            if let Role::Unit(u) = role {
                unit_rooms.entry(c).or_default().entry(u).or_insert(id);
            }
        }
        for &(id, role, c) in &roles {
            match role {
                Role::Unit(_) if form.busbars_from_units() && bar_rooms.contains(&c) && !on_bars.contains(&id) => {
                    v.push(crate::issue!(Severity::Warning, at(id), "{}: {} of a functional unit is in compartment {} with a busbar system: form {} separates them", e.name, name(e, id), c + 1, code));
                }
                Role::Terminal => terminal_problems(e, form, units, &roles, &unit_rooms, &bar_rooms, (id, c), &mut |id, issue| v.push(Issue { target: at(id), ..issue })),
                _ => {}
            }
        }
        if form.units_from_each_other() {
            // Each further unit of a compartment, at its first item.
            for (c, m) in &unit_rooms {
                let mut it = m.values();
                let Some(&first) = it.next() else { continue };
                for &id in it {
                    v.push(crate::issue!(Severity::Warning, at(id), "{}: the functional units of {} and {} are both in compartment {}: form {} separates them", e.name, name(e, first), name(e, id), c + 1, code));
                }
            }
        }
    }
    v
}

/// The problems of a terminal item `id` in compartment `c`.
#[allow(clippy::too_many_arguments)]
fn terminal_problems(
    e: &Enclosure,
    form: Separation,
    units: &Units,
    roles: &[(u64, Role, usize)],
    unit_rooms: &BTreeMap<usize, BTreeMap<usize, u64>>,
    bar_rooms: &BTreeSet<usize>,
    (id, c): (u64, usize),
    push: &mut impl FnMut(u64, Issue),
) {
    let code = form.code();
    let n = c + 1;
    let Some(it) = e.item(id) else { return };
    let own = units.of_terminals(it);
    let here = unit_rooms.get(&c);
    if form.terminals_from_busbars() && bar_rooms.contains(&c) {
        push(id, crate::issue!(Severity::Warning, None, "{}: terminal {} is in compartment {} with a busbar system: form {} separates them", e.name, name(e, id), n, code));
    }
    if form.terminals_from_each_other() && own.len() > 1 {
        let names: Vec<&str> = own.iter().map(|&u| units.units[u].name.as_str()).collect();
        push(id, crate::issue!(Severity::Warning, None, "{}: terminal {} joins the functional units {} in compartment {}: form {} separates their terminals", e.name, name(e, id), names.join(", "), n, code));
    }
    if form.terminals_from_units() {
        // Form 3 and 4b: no unit in the compartment; form 4a: none but its own.
        let keep_own = form == Separation::Form4a;
        if let Some((_, &device)) = here.and_then(|m| m.iter().find(|(u, _)| !(keep_own && own.contains(u)))) {
            push(id, crate::issue!(Severity::Warning, None, "{}: terminal {} is in compartment {} with the functional unit of {}: form {} separates them", e.name, name(e, id), n, name(e, device), code));
        }
        if keep_own {
            for &u in &own {
                let rooms: Vec<usize> = roles.iter().filter(|r| r.1 == Role::Unit(u)).map(|r| r.2).collect();
                if !rooms.is_empty() && !rooms.contains(&c) {
                    push(id, crate::issue!(Severity::Warning, None, "{}: terminal {} is not in the compartment of its functional unit {}: form {} keeps them together", e.name, name(e, id), units.units[u].name, code));
                }
            }
        }
    }
    if form.terminals_from_each_other() && own.len() == 1 {
        // The terminals of another unit in the same compartment (each pair once).
        let other = roles.iter().filter(|r| r.1 == Role::Terminal && r.2 == c && r.0 < id).find(|r| {
            let theirs = e.item(r.0).map(|t| units.of_terminals(t)).unwrap_or_default();
            !theirs.is_empty() && theirs != own
        });
        if let Some(&(o, _, _)) = other {
            push(id, crate::issue!(Severity::Warning, None, "{}: the terminals {} and {} of different functional units are both in compartment {}: form {} separates them", e.name, name(e, o), name(e, id), n, code));
        }
    }
}

/// Sets the form of separation of a cabinet (none: not declared).
pub fn set_form(e: &mut Enclosure, form: Option<Separation>) -> Result<(), String> {
    if e.is_room() || e.is_assembly() {
        return Err(tr_fmt!("{} is no cabinet: only cabinets have a form of internal separation", e.name));
    }
    e.separation = form;
    Ok(())
}
