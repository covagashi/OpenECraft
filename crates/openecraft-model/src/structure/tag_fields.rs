//! Every field of the project that holds the tag of a device or cable, a connection
//! point (`tag:pin`), the key of a route made of them, a structure identifier or a
//! pattern of one (roadmap 2.2a).
//!
//! [`visit`] is the one list of them: [`crate::ops::rename_device`], the routes of
//! [`crate::ops::rename_cable`] and [`super::rename`] go through it, so a new field is
//! added in one place. Maps keyed by tag are visited by their keys too. The tests fail
//! for a new field of `model/` that looks like a tag and is neither visited nor named
//! in `tests.rs` (`NOT_VISITED`), and for an old tag left in a stored example.
//!
//! Not visited: texts people typed, page codes (`&EFS`), revisions, baselines, the
//! source records of importers, and names of enclosures and buildings (often a location,
//! but free text), and the ends of field bonds (bonding points by name, not devices).

use super::{Aspect, FURTHER_DESIGNATIONS};
use crate::model::options::Item;
use crate::model::panel::PvArray;
use crate::model::structure_levels::Held;
use crate::model::{Page, Project, SymbolInst};
use std::collections::BTreeMap;

/// What a visited text holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The tag of a device (also the tag of a function of a device).
    Device,
    /// The tag of a cable or a harness; a device rename leaves it, a cable rename
    /// ([`crate::ops::rename_cable`]) and [`super::rename`] move it.
    Cable,
    /// A device tag or a connection point `tag:pin`.
    Pin,
    /// The key of a route: a wire `a|b` with two connection points, a tube
    /// `hose:a|b`, a cable its tag.
    Route,
    /// A place of the route network: a device tag, or a location (`+CAB1`) that is found
    /// by the name of its enclosure too and therefore stays in [`super::rename`].
    Place,
    /// Patterns of device tags, separated by `,`: typed, no rename changes them.
    Tags,
    /// Further designations of a device, one per line.
    Designations,
    /// A structure identifier without its sign (`A1.P2`).
    Level(Aspect),
    /// An identifier of the structure management.
    Entry(Aspect),
    /// A pattern of structure identifiers.
    Pattern(Aspect),
}

/// Calls `f` with every text of the project that names a device, a cable, a connection
/// point or a route, and with every key of a map by tag (the map is built again with
/// the changed keys; an entry that already exists under the new key stays).
pub fn visit(prj: &mut Project, f: &mut dyn FnMut(Kind, &mut String)) {
    // The identifiers and patterns of the pages, boxes, report blocks, pre-planning and work
    // areas: the list of `Project::visit_levels`.
    prj.visit_levels(&mut |held, aspect, s| f(if held == Held::Level { Kind::Level(aspect) } else { Kind::Pattern(aspect) }, s));
    prj.pages.iter_mut().for_each(|pg| page(pg, f));
    for p in prj.model_options.options.iter_mut().flat_map(|o| o.parked.iter_mut()) {
        match &mut p.item {
            Item::Page(pg) => page(pg, f),
            Item::Symbol(s) => symbol(s, f),
            Item::Wire(w) => cable(f, &mut w.cable, &mut w.cable_ref),
            Item::ConnDef(c) => cable(f, &mut c.cable, &mut c.cable_ref),
            Item::CableDef(c) => cable(f, &mut c.cable, &mut c.cable_ref),
            Item::Text(_) | Item::Shape(_) | Item::Dimension(_) | Item::Image(_) | Item::Junction(_) => {}
        }
    }
    for c in &mut prj.cables {
        f(Kind::Cable, &mut c.tag);
        for key in ["cable.source", "cable.target"] {
            if let Some(v) = c.values.get_mut(key) {
                f(Kind::Device, v);
            }
        }
    }
    for h in &mut prj.harnesses {
        f(Kind::Cable, &mut h.tag);
        for c in &mut h.connections {
            for end in c.iter_mut() {
                f(Kind::Pin, end.parts_mut().0);
            }
        }
        h.nodes.iter_mut().flat_map(|n| n.connectors.iter_mut()).for_each(|t| f(Kind::Device, t.parts_mut().0));
        for e in &mut h.ends {
            f(Kind::Device, &mut e.device);
        }
    }
    rekey_rows(&mut prj.devices, Kind::Device, f);
    rekey_rows(&mut prj.strips, Kind::Device, f);
    rekey_rows(&mut prj.plugs, Kind::Device, f);
    rekey_rows(&mut prj.plc_cards, Kind::Device, f);
    rekey_names(&mut prj.names, f);
    for d in prj.devices.values_mut() {
        for key in ["device.material_owner", "device.driven_by"] {
            if let Some(v) = d.values.get_mut(key) {
                f(Kind::Device, v);
            }
        }
        if let Some(v) = d.values.get_mut(FURTHER_DESIGNATIONS) {
            f(Kind::Designations, v);
        }
    }
    for e in &mut prj.layout.enclosures {
        f(Kind::Device, &mut e.device_tag);
        f(Kind::Device, &mut e.owner_device);
        for it in &mut e.items {
            f(Kind::Device, &mut it.tag);
            f(Kind::Device, &mut it.owner_device);
        }
    }
    for pl in prj.layout.manufacturing.bars.iter_mut().filter_map(|b| b.place.as_mut()) {
        f(Kind::Device, &mut pl.start_joint);
        f(Kind::Device, &mut pl.end_joint);
    }
    for t in &mut prj.layout.terminations {
        f(Kind::Pin, &mut t.at);
        f(Kind::Pin, &mut t.to);
    }
    for c in &mut prj.layout.connection_sources {
        f(Kind::Pin, &mut c.source);
        f(Kind::Pin, &mut c.target);
    }
    for r in &mut prj.layout.frozen {
        f(Kind::Route, &mut r.key);
    }
    for r in &mut prj.layout.controls {
        f(Kind::Route, &mut r.key);
    }
    rekey(&mut prj.layout.laying, Kind::Route, f, |_, _| {});
    prj.layout.plot.solar.iter_mut().for_each(|a| solar(a, f));
    for b in &mut prj.layout.buildings {
        b.electrodes.iter_mut().for_each(|e| f(Kind::Device, &mut e.busbar));
        b.roofs.iter_mut().flat_map(|r| r.solar.iter_mut()).for_each(|a| solar(a, f));
    }
    for m in &mut prj.wiring_marks {
        f(Kind::Pin, &mut m.from);
        f(Kind::Pin, &mut m.to);
    }
    for r in &mut prj.inspection.results {
        f(Kind::Device, &mut r.circuit);
    }
    for s in &mut prj.inspection.sources {
        f(Kind::Device, &mut s.device);
    }
    for s in &mut prj.plc.stations {
        f(Kind::Device, &mut s.tag);
    }
    for c in &mut prj.plc.connections {
        f(Kind::Cable, &mut c.cable);
    }
    for g in &mut prj.fluid.groups {
        f(Kind::Device, &mut g.tag);
        g.members.iter_mut().for_each(|t| f(Kind::Device, t));
    }
    rekey(&mut prj.fluid.links, Kind::Device, f, |kept, moved| kept.extend(moved));
    for t in prj.fluid.links.values_mut().flatten() {
        f(Kind::Device, t);
    }
    for m in &mut prj.simulation.motions {
        m.forward.iter_mut().chain(&mut m.back).for_each(|t| f(Kind::Device, t));
        m.switches.iter_mut().for_each(|c| f(Kind::Device, &mut c.device));
    }
    for step in prj.simulation.scenarios.iter_mut().flat_map(|s| &mut s.steps) {
        use crate::model::simulation::Step;
        if let Step::Set { device, .. } | Step::Expect { device, .. } | Step::Fault { device, .. } = step {
            f(Kind::Device, device);
        }
    }
    for p in &mut prj.field.places {
        f(Kind::Place, &mut p.tag);
    }
    for a in &mut prj.field.accessories {
        f(Kind::Cable, &mut a.cable);
        f(Kind::Device, &mut a.at);
    }
    for r in &mut prj.field.routes {
        f(Kind::Cable, &mut r.cable);
    }
    for l in &mut prj.pct_loops {
        l.devices.iter_mut().for_each(|t| f(Kind::Device, t));
    }
    for s in prj.electrical.safety.iter_mut().flat_map(|x| x.subsystems.iter_mut()) {
        s.devices.iter_mut().for_each(|t| f(Kind::Device, t));
        s.channel2.iter_mut().for_each(|t| f(Kind::Device, t));
    }
    for r in &mut prj.review.requests {
        r.devices.iter_mut().for_each(|t| f(Kind::Device, t));
    }
    for b in &mut prj.report_blocks {
        f(Kind::Tags, &mut b.groups);
    }
    for e in &mut prj.structures.segments {
        f(Kind::Entry(e.aspect), &mut e.identifier);
    }
}

fn page(pg: &mut Page, f: &mut dyn FnMut(Kind, &mut String)) {
    pg.symbols.iter_mut().for_each(|s| symbol(s, f));
    pg.wires.iter_mut().for_each(|w| cable(f, &mut w.cable, &mut w.cable_ref));
    pg.conn_defs.iter_mut().for_each(|c| cable(f, &mut c.cable, &mut c.cable_ref));
    pg.cable_defs.iter_mut().for_each(|c| cable(f, &mut c.cable, &mut c.cable_ref));
}

/// A cable text of a wire, connection definition or cable definition: one that `f` changed is not
/// bound to its cable any more (the cable row moves with it, and the commit binds it again).
fn cable(f: &mut dyn FnMut(Kind, &mut String), text: &mut String, r: &mut crate::model::device_ref::CableRef) {
    if r.id().is_none() {
        f(Kind::Cable, text);
    } else if changes(text, |t| f(Kind::Cable, t)) {
        *r = Default::default();
    }
}

fn symbol(s: &mut SymbolInst, f: &mut dyn FnMut(Kind, &mut String)) {
    let cable = s.values.get("function.cable").is_some_and(|v| *v == s.tag);
    if cable && s.cable_ref.id().is_some() {
        if changes(&mut s.tag, |t| f(Kind::Cable, t)) {
            s.cable_ref = Default::default();
        }
    } else {
        f(if cable { Kind::Cable } else { Kind::Device }, &mut s.tag);
    }
    if let Some(v) = s.values.get_mut("function.cable") {
        f(Kind::Cable, v);
    }
}

/// Whether `edit` changed `text`; a tag of usual length is compared with a copy on the stack, so
/// that a walk whose visitor leaves the cables alone allocates nothing.
pub fn changes(text: &mut String, edit: impl FnOnce(&mut String)) -> bool {
    let mut copy = [0u8; 64];
    let Some(before) = copy.get_mut(..text.len()) else {
        let before = text.clone();
        edit(text);
        return *text != before;
    };
    before.copy_from_slice(text.as_bytes());
    edit(text);
    text.as_bytes() != before
}

fn solar(a: &mut PvArray, f: &mut dyn FnMut(Kind, &mut String)) {
    f(Kind::Device, &mut a.device);
    f(Kind::Device, &mut a.earthing);
    f(Kind::Device, &mut a.combiner);
    a.strings.iter_mut().for_each(|s| f(Kind::Device, &mut s.inverter));
}

/// Moves the entries of a map to the keys `f` changes. An entry that exists under the
/// new key stays; `merge` joins the moved value into it.
fn rekey<V>(map: &mut BTreeMap<String, V>, kind: Kind, f: &mut dyn FnMut(Kind, &mut String), merge: impl Fn(&mut V, V)) {
    let mut renamed = Vec::new();
    // One buffer for all keys: a rename of many devices comes here for each of them.
    let mut to = String::new();
    for key in map.keys() {
        to.clone_from(key);
        f(kind, &mut to);
        if to != *key {
            renamed.push((key.clone(), to.clone()));
        }
    }
    let moved: Vec<(String, V)> = renamed.into_iter().filter_map(|(key, to)| Some((to, map.remove(&key)?))).collect();
    for (to, v) in moved {
        match map.get_mut(&to) {
            Some(kept) => merge(kept, v),
            None => {
                map.insert(to, v);
            }
        }
    }
}

/// [`rekey`] for the names of the devices: a moved name keeps its id; one that exists under the new tag stays.
fn rekey_names(table: &mut crate::model::name_table::NameTable, f: &mut dyn FnMut(Kind, &mut String)) {
    let mut renamed = Vec::new();
    let mut to = String::new();
    for key in table.keys() {
        to.clone_from(key);
        f(Kind::Device, &mut to);
        if to != *key {
            renamed.push((key.clone(), to.clone()));
        }
    }
    let moved: Vec<(String, u64)> = renamed.into_iter().filter_map(|(key, to)| Some((to, table.remove(&key)?))).collect();
    for (to, id) in moved {
        if !table.contains_key(&to) {
            table.insert(to, id);
        }
    }
}

/// [`rekey`] for the rows of a table by device: a moved row keeps its id.
fn rekey_rows<V>(table: &mut crate::model::ByDevice<V>, kind: Kind, f: &mut dyn FnMut(Kind, &mut String)) {
    let mut renamed = Vec::new();
    let mut to = String::new();
    for key in table.keys() {
        to.clone_from(key);
        f(kind, &mut to);
        if to != *key {
            renamed.push((key.clone(), to.clone()));
        }
    }
    let moved: Vec<(String, u64, V)> = renamed.into_iter().filter_map(|(key, to)| table.remove_with_id(&key).map(|(id, v)| (to, id, v))).collect();
    for (to, id, v) in moved {
        if !table.contains_key(&to) {
            table.insert_with_id(to, id, v);
        }
    }
}

/// `tag` or `tag:pin` with `old` as the tag renamed to `new`.
fn rename_pin(s: &mut String, old: &str, new: &str) {
    if s.strip_prefix(old).is_some_and(|rest| rest.is_empty() || rest.starts_with(':')) {
        s.replace_range(..old.len(), new);
    }
}

/// The route key of a wire or tube with `old` renamed to `new` in its ends; the key of a
/// cable (its tag) stays, also when a device has the same tag.
fn rename_route(s: &mut String, old: &str, new: &str) {
    if !s.contains('|') || !s.contains(old) {
        return;
    }
    let (prefix, ends) = s.strip_prefix("hose:").map_or(("", s.as_str()), |ends| ("hose:", ends));
    let mut ends: Vec<String> = ends.split('|').map(String::from).collect();
    ends.iter_mut().for_each(|end| rename_pin(end, old, new));
    *s = format!("{prefix}{}", ends.join("|"));
}

/// What [`visit`] does to rename the device `old` to `new`: the cable and harness tags
/// stay. The caller keeps the order of the harness connections and gives the request
/// records that named the device a new revision.
pub fn renamer<'a>(old: &'a str, new: &'a str) -> impl FnMut(Kind, &mut String) + 'a {
    move |kind, s| match kind {
        Kind::Device | Kind::Place if s == old => *s = new.to_string(),
        Kind::Pin => rename_pin(s, old, new),
        Kind::Route => rename_route(s, old, new),
        _ => {}
    }
}
