//! Electrical sizing: current-carrying capacity of the wires behind protective
//! devices (IEC 60204-1, table 6, installation method B2, copper, PVC, 40 °C,
//! corrected for the installation conditions of the project) and the voltage drop of
//! cables to their loads. Rated currents come from the parts (`Current` field, e.g.
//! "16 A" or the setting range "2.5 - 4 A"); fuse bases and fuse switch disconnectors
//! protect at the rated current of the fuse links put into them ([`FUSE_LINK`]).

use crate::electrical::ConditionsExt;
use openecraft_i18n::tr_fmt;
use crate::model::*;
pub use crate::units::{check_rating, parse_current, parse_voltage};
use crate::netlist::{Connection, Netlist, PinRef};
use crate::parts::{kind_of_symbol, FnKind, Part};
use crate::potentials::props_of;
pub use crate::functions::{declared_partner, primary_partner};
use crate::issue::{Issue, Severity};
use crate::symbols::{ContactKind, Func};
use std::collections::{BTreeSet, HashSet, VecDeque};

/// Current-carrying capacity (A) per cross-section (mm²), IEC 60204-1 table 6, B2.
const AMPACITY: [(f32, f32); 14] = [
    (0.75, 7.6),
    (1.0, 10.4),
    (1.5, 13.5),
    (2.5, 18.3),
    (4.0, 25.0),
    (6.0, 32.0),
    (10.0, 44.0),
    (16.0, 60.0),
    (25.0, 77.0),
    (35.0, 97.0),
    (50.0, 117.0),
    (70.0, 149.0),
    (95.0, 180.0),
    (120.0, 208.0),
];

pub use crate::model::rules::VOLTAGE_DROP_LIMIT;

/// Current-carrying capacity of a copper cross-section; `None` above the table.
/// Smaller sections than the table are scaled down from 0.75 mm².
pub fn ampacity(mm2: f32) -> Option<f32> {
    if mm2 <= 0.0 {
        return None;
    }
    if mm2 < AMPACITY[0].0 {
        return Some(AMPACITY[0].1 * mm2 / AMPACITY[0].0);
    }
    AMPACITY.iter().rev().find(|(cs, _)| mm2 >= *cs - 0.001).filter(|_| mm2 <= AMPACITY[AMPACITY.len() - 1].0 + 0.001).map(|x| x.1)
}

/// The cross-sections of the table, mm².
pub fn sections() -> impl Iterator<Item = f32> {
    AMPACITY.iter().map(|x| x.0)
}

/// Current-carrying capacity under the installation conditions of the project.
pub fn capacity(prj: &Project, mm2: f32) -> Option<f32> {
    ampacity(mm2).map(|i| i * prj.electrical.conditions.factor())
}




pub fn part<'a>(prj: &'a Project, number: &str) -> Option<&'a Part> {
    prj.parts.iter().chain(crate::parts::catalog()).find(|p| p.number == number)
}

pub fn device_parts<'a>(prj: &'a Project, tag: &str) -> Vec<&'a Part> {
    prj.devices.get(tag).map(|d| d.parts.iter().filter_map(|r| part(prj, &r.number)).collect()).unwrap_or_default()
}

pub(crate) const PROTECTIVE: [FnKind; 7] =
    [FnKind::Breaker1, FnKind::Breaker2, FnKind::Breaker3, FnKind::Breaker4, FnKind::MotorProtection, FnKind::Fuse, FnKind::Fuse3];

pub fn is_protective(key: &str) -> bool {
    kind_of_symbol(key).is_some_and(|k| PROTECTIVE.contains(&k))
}

/// The current passes through these from one designation to the next (1 → 2).
pub fn passes_current(prj: &Project, s: &SymbolInst) -> bool {
    matches!(
        kind_of_symbol(&s.sym),
        Some(FnKind::MainContacts3 | FnKind::MainContacts4 | FnKind::MainContact | FnKind::Overload | FnKind::Disconnector3 | FnKind::ResidualCurrent)
    )
        || prj.symbol(&s.sym).is_some_and(|d| d.func == Func::Aux(ContactKind::MainNo))
        || (is_protective(&s.sym) && isolates_only(prj, &s.tag))
}

/// Subgroup of the fuse links (NH, D, cylindrical) put into fuse bases and fuse switch
/// disconnectors.
pub const FUSE_LINK: &str = "Fuse link";

/// Subgroup of the solid links put into fuse bases and fuse switch disconnectors in
/// place of fuse links: the device isolates (the isolation of a transformer metering),
/// it does not protect.
pub const SOLID_LINK: &str = "Solid link";

/// A fuse base or fuse switch disconnector fitted with solid links.
pub fn isolates_only(prj: &Project, tag: &str) -> bool {
    !tag.is_empty() && device_parts(prj, tag).iter().any(|p| p.subgroup == SOLID_LINK)
}

/// The fuse link of a device (the one with the highest rated current), if it has one.
pub fn fuse_link<'a>(prj: &'a Project, tag: &str) -> Option<&'a Part> {
    let current = |p: &Part| parse_current(&p.current).unwrap_or(0.0);
    device_parts(prj, tag).into_iter().filter(|p| p.subgroup == FUSE_LINK && parse_current(&p.current).is_some()).max_by(|a, b| current(a).total_cmp(&current(b)))
}

/// Rated current of a protective device: that of its fuse links, otherwise the largest
/// rated current of its protective parts ([`protective_parts`]).
pub fn protective_current(prj: &Project, tag: &str) -> Option<f32> {
    rated_current(prj, tag, None)
}

/// [`protective_current`] for a caller that holds the symbol of the device already.
fn rated_current(prj: &Project, tag: &str, symbol: Option<&str>) -> Option<f32> {
    if isolates_only(prj, tag) {
        return None;
    }
    if let Some(link) = fuse_link(prj, tag) {
        return parse_current(&link.current);
    }
    protective_parts(prj, tag, symbol).into_iter().filter_map(|(p, _)| parse_current(&p.current)).reduce(f32::max)
}

/// The parts of the device `tag` that protect, with their protective function, chosen
/// for the device as a whole: the parts whose function templates name a protective
/// function. Only when none does, the main part of the device (its first part that is
/// not an accessory) if it has no function templates at all, as parts of the EPLAN Data
/// Portal come, with the function of the protective symbol the device is drawn with
/// (`symbol`, else looked up by the tag). Accessories never protect this way, and fuse
/// bases are left out of it: without templates their links cannot be told from the base.
pub(crate) fn protective_parts<'a>(prj: &'a Project, tag: &str, symbol: Option<&str>) -> Vec<(&'a Part, FnKind)> {
    let parts = device_parts(prj, tag);
    let templated: Vec<(&Part, FnKind)> =
        parts.iter().filter_map(|p| p.functions.iter().find(|f| PROTECTIVE.contains(&f.kind)).map(|f| (*p, f.kind))).collect();
    if !templated.is_empty() || tag.is_empty() {
        return templated;
    }
    let Some(main) = parts.into_iter().find(|p| !p.accessory).filter(|p| p.functions.is_empty()) else { return Vec::new() };
    let protective = |key: &str| kind_of_symbol(key).filter(|k| PROTECTIVE.contains(k) && !matches!(k, FnKind::Fuse | FnKind::Fuse3));
    let kind = match symbol {
        Some(key) => protective(key),
        None => prj.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| s.tag == tag).find_map(|s| protective(&s.sym)),
    };
    kind.map(|k| vec![(main, k)]).unwrap_or_default()
}

/// Smallest cross-section of the table that carries `current` under the installation
/// conditions of the project (mm²); `None` above the table.
pub fn cross_section_for(prj: &Project, current: f32) -> Option<f32> {
    AMPACITY.iter().map(|x| x.0).find(|&a| capacity(prj, a).is_some_and(|iz| iz + 0.01 >= current))
}

/// Gives the wires behind protective devices that carry less than the device lets
/// through the smallest cross-section that carries it (wires of cables keep the
/// cross-section of their cable). Returns the number of wires changed.
pub fn size_wires(prj: &mut Project) -> usize {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let mut needed: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    for o in overloads(prj, &nl, &open) {
        if let Some(&n) = open.wire_net.get(&o.target.1) {
            let rated = needed.entry(n).or_insert(0.0);
            *rated = rated.max(o.rated);
        }
    }
    let mut changed = 0;
    for (n, rated) in needed {
        let Some(mm2) = cross_section_for(prj, rated) else { continue };
        let cs = format!("{mm2} mm²");
        for &(pi, wid) in &open.nets[n].wires {
            if let Some(w) = prj.pages[pi].wires.iter_mut().find(|w| w.id == wid && w.cable.is_empty()) {
                w.cross_section = cs.clone();
                changed += 1;
            }
        }
    }
    changed
}

pub fn designation_number(s: &SymbolInst, pin: usize) -> Option<u32> {
    s.pins.get(pin)?.trim().parse().ok()
}

/// The function definition of the symbol passes the current and has pairs of its own that
/// do not fit it ([`crate::functions::fitting_pairs`]): they are not used.
pub fn unfitting_pairs(prj: &Project, s: &SymbolInst) -> bool {
    crate::functions::of_symbol(prj, s).is_some_and(|d| crate::functions::passes_through(d.kind) && !crate::functions::fitting_pairs(prj, d))
}

/// The conductor passes through from `pin` to this one, whatever the kind of the device:
/// the other end of the primary of a current transformer, a pair declared by the
/// function definition ([`declared_partner`]).
pub fn conductor_partner(prj: &Project, s: &SymbolInst, pin: usize) -> Option<usize> {
    primary_partner(s, pin).or_else(|| declared_partner(prj, s, pin))
}

/// [`partner_pin`] with the pairs declared by the function definition first.
pub fn through_partner(prj: &Project, s: &SymbolInst, pin: usize) -> Option<usize> {
    conductor_partner(prj, s, pin).or_else(|| partner_pin(s, pin))
}

/// Pin of the other side of a pass-through or protective device (1 ↔ 2, 3 ↔ 4 …),
/// the other end of the primary of a current transformer.
pub fn partner_pin(s: &SymbolInst, pin: usize) -> Option<usize> {
    if let Some(j) = primary_partner(s, pin) {
        return Some(j);
    }
    let d = designation_number(s, pin)?;
    let partner = if d % 2 == 1 { d + 1 } else { d - 1 };
    (0..s.pins.len()).find(|&j| designation_number(s, j) == Some(partner))
}

/// Ids of the symbols of the mains fed at their even connection points (drawn with
/// the supply at 2, 4, 6, as a switch through which the power flows upwards): walking
/// breadth first from the phase potentials through protective and pass-through
/// devices and the primaries of current transformers, each device is reached first
/// at the side that faces the supply.
pub fn fed_at_even(prj: &Project, nl: &Netlist) -> BTreeSet<u64> {
    let phase = |name: &str| crate::potentials::net_kind(prj, name) == crate::model::potentials::PotentialKind::L;
    let mut queue: VecDeque<usize> = nl.nets.iter().enumerate().filter(|(_, n)| n.named && phase(&n.name)).map(|(i, _)| i).collect();
    let mut seen: BTreeSet<usize> = queue.iter().copied().collect();
    let (mut entered, mut out) = (BTreeSet::new(), BTreeSet::new());
    while let Some(n) = queue.pop_front() {
        for p in &nl.nets[n].pins {
            let s = &prj.pages[p.page].symbols[p.sym];
            if !passes_current(prj, s) && !is_protective(&s.sym) && conductor_partner(prj, s, p.pin).is_none() {
                continue;
            }
            let Some(j) = through_partner(prj, s, p.pin) else { continue };
            if let Some(d) = designation_number(s, p.pin) {
                if entered.insert(s.id) && d % 2 == 0 {
                    out.insert(s.id);
                }
            }
            if let Some(&m) = nl.pin_net.get(&(s.id, j)) {
                if seen.insert(m) {
                    queue.push_back(m);
                }
            }
        }
    }
    out
}

/// The connection point `pin` is on the line side of its device (`None`: it has no
/// designation number): the odd designations, the even ones of a device fed at them
/// (`turned`, [`fed_at_even`]).
pub fn on_line_side(s: &SymbolInst, pin: usize, turned: &BTreeSet<u64>) -> Option<bool> {
    designation_number(s, pin).map(|d| (d % 2 == 1) != turned.contains(&s.id))
}

/// Nets (of the netlist with bridged terminals) behind a protective device symbol:
/// from its load side ([`on_line_side`]) through main contacts and overload relays.
pub fn protected_nets(prj: &Project, nl: &Netlist, page: usize, sym: usize, turned: &BTreeSet<u64>) -> BTreeSet<usize> {
    let s = &prj.pages[page].symbols[sym];
    let mut todo: Vec<usize> =
        (0..s.pins.len()).filter(|&i| on_line_side(s, i, turned) == Some(false)).filter_map(|i| nl.pin_net.get(&(s.id, i)).copied()).collect();
    let mut seen = BTreeSet::new();
    while let Some(n) = todo.pop() {
        if !seen.insert(n) {
            continue;
        }
        for p in &nl.nets[n].pins {
            let other = &prj.pages[p.page].symbols[p.sym];
            if other.id == s.id {
                continue;
            }
            if let Some(&m) = conductor_partner(prj, other, p.pin).and_then(|j| nl.pin_net.get(&(other.id, j))) {
                todo.push(m);
                continue;
            }
            if !passes_current(prj, other) {
                continue;
            }
            if let Some(&m) = partner_pin(other, p.pin).and_then(|j| nl.pin_net.get(&(other.id, j))) {
                todo.push(m);
            }
        }
    }
    seen
}

/// A wire or cable whose cross-section carries less than its protective device lets through.
#[derive(Clone, Debug, PartialEq)]
pub struct Overload {
    pub device: String,
    pub rated: f32,
    pub cross_section: String,
    pub ampacity: f32,
    pub target: (usize, u64),
}

/// Cross-section of a connection: resolved (wire, potential, default), cable cores
/// from their cable.
fn cross_section_of(prj: &Project, nl: &Netlist, net: &crate::netlist::Net) -> String {
    let props = props_of(prj, nl, net);
    if !props.cross_section.is_empty() {
        return props.cross_section;
    }
    crate::wirenum::wires_of(prj, net).iter().find_map(|w| prj.cable(&w.cable)).map(|c| c.cross_section.clone()).unwrap_or_default()
}

/// The rated current of the protective devices other than `tag` whose line side is on
/// the connection `net` (`None`: there is none): the conductor to them is protected
/// against overload at its end (IEC 60364-4-43, 433.2.2), as a tap from a busbar to a
/// circuit breaker is. Not when it feeds the line side of a contact or switch too, or
/// of a protective device without a rated current (a fuse switch with solid links,
/// which may be fed from either side, is neither).
fn protected_at_end(prj: &Project, net: &crate::netlist::Net, tag: &str, turned: &BTreeSet<u64>) -> Option<f32> {
    let mut rated: Option<f32> = None;
    for p in &net.pins {
        let s = &prj.pages[p.page].symbols[p.sym];
        if s.tag == tag || on_line_side(s, p.pin, turned) != Some(true) {
            continue;
        }
        if is_protective(&s.sym) && !isolates_only(prj, &s.tag) && !s.tag.is_empty() {
            let r = rated_current(prj, &s.tag, Some(&s.sym))?;
            rated = Some(rated.map_or(r, |x| x.max(r)));
        } else if (passes_current(prj, s) || declared_partner(prj, s, p.pin).is_some()) && !is_protective(&s.sym) {
            return None;
        }
    }
    rated
}

/// Connections behind protective devices whose cross-section is too small for the
/// rated current of the device; not those protected at their end by a smaller device
/// ([`protected_at_end`]).
pub fn overloads(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Overload> {
    let mut out = Vec::new();
    let turned = fed_at_even(prj, nl);
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, p)| p.kind == PageKind::Schematic) {
        for (si, s) in pg.symbols.iter().enumerate() {
            if !is_protective(&s.sym) || s.tag.is_empty() {
                continue;
            }
            let Some(rated) = rated_current(prj, &s.tag, Some(&s.sym)) else { continue };
            let mut checked: HashSet<usize> = HashSet::new();
            for n in protected_nets(prj, nl, pi, si, &turned) {
                for (wp, wid) in &nl.nets[n].wires {
                    let Some(&on) = open.wire_net.get(wid) else { continue };
                    if !checked.insert(on) {
                        continue;
                    }
                    let cs = cross_section_of(prj, nl, &open.nets[on]);
                    let Some(iz) = crate::production::cross_section_mm2(&cs).and_then(|a| capacity(prj, a)) else { continue };
                    let at_end = protected_at_end(prj, &open.nets[on], &s.tag, &turned).is_some_and(|r| r <= iz + 0.01);
                    if iz + 0.01 < rated && !at_end {
                        out.push(Overload { device: s.tag.clone(), rated, cross_section: cs, ampacity: iz, target: (*wp, *wid) });
                    }
                }
            }
        }
    }
    out
}

/// Voltage drop of a cable to its load.
#[derive(Clone, Debug, PartialEq)]
pub struct CableDrop {
    pub cable: String,
    pub length: f32,
    pub cross_section: String,
    /// The load at the cable's ends with the highest rated current.
    pub load: String,
    pub current: Option<f32>,
    pub voltage: Option<f32>,
    pub three_phase: bool,
    /// Voltage drop in V and in % of the voltage.
    pub drop: Option<(f32, f32)>,
    pub ampacity: Option<f32>,
}

/// Voltage drop and current-carrying capacity of every cable.
pub fn cable_drops(prj: &Project, conns: &[Connection]) -> Vec<CableDrop> {
    let mut out = Vec::new();
    for cable in &prj.cables {
        let on: Vec<&Connection> = conns.iter().filter(|c| c.cable == cable.tag).collect();
        // The load: the device at the cable's ends with the highest rated current
        // (terminals, plugs, protective devices, meters and current transformers are no
        // loads). A junction box is none either (its rating is that of its terminals): a
        // cable ending at it carries the loads of the cables starting there, as far as the
        // cables know their source and target (`place_installation`; a cable drawn in
        // the schematic passes on none). The load and the cable it was found at.
        let mut load: Option<(String, f32, Option<f32>, &str)> = None;
        let mut tags: Vec<&str> = Vec::new();
        let end = |tag: &str, key: &str| prj.cables.iter().find(|c| c.tag == tag).and_then(|c| c.values.get(key)).map(String::as_str);
        let mut queue: Vec<(PinRef, &str)> = on.iter().flat_map(|c| [(c.a, cable.tag.as_str()), (c.b, cable.tag.as_str())]).collect();
        let mut cables: Vec<&str> = vec![cable.tag.as_str()];
        let mut boxes: Vec<&str> = Vec::new();
        let mut k = 0;
        while k < queue.len() {
            let (p, by) = queue[k];
            k += 1;
            let s = &prj.pages[p.page].symbols[p.sym];
            if matches!(s.sym.as_str(), "jbox" | "jbox3" | "inst_junction") {
                if s.tag.is_empty() || end(by, "cable.target") != Some(s.tag.as_str()) || boxes.contains(&s.tag.as_str()) {
                    continue;
                }
                boxes.push(&s.tag);
                let at_box = |c: &&Connection| [c.a, c.b].iter().any(|q| prj.pages[q.page].symbols[q.sym].tag == s.tag);
                let leaving: Vec<&str> = conns.iter().filter(at_box).map(|c| c.cable.as_str()).filter(|t| !t.is_empty()).collect();
                for t in leaving {
                    if cables.contains(&t) || end(t, "cable.source") != Some(s.tag.as_str()) {
                        continue;
                    }
                    cables.push(t);
                    queue.extend(conns.iter().filter(|c| c.cable == t).flat_map(|c| [(c.a, t), (c.b, t)]));
                }
                continue;
            }
            let func = prj.symbol(&s.sym).map(|d| d.func);
            let measuring = matches!(kind_of_symbol(&s.sym), Some(FnKind::Meter | FnKind::CurrentTransformer));
            if func.is_some_and(|f| f.is_feedthrough()) || is_protective(&s.sym) || measuring || tags.contains(&s.tag.as_str()) {
                continue;
            }
            tags.push(&s.tag);
            // The parts providing the function at the cable (the motor operator on a
            // circuit breaker, not the breaker), all parts if none does.
            let parts = device_parts(prj, &s.tag);
            let kind = kind_of_symbol(&s.sym);
            let providing: Vec<&Part> = parts.iter().copied().filter(|p| kind.is_some_and(|k| p.functions.iter().any(|f| f.kind == k))).collect();
            for part in if providing.is_empty() { parts } else { providing } {
                if let Some(i) = parse_current(&part.current) {
                    if load.as_ref().is_none_or(|l| i > l.1) {
                        load = Some((s.tag.clone(), i, parse_voltage(&part.voltage), by));
                    }
                }
            }
        }
        // Three-phase where the cable and the cable at its load are (a single-phase load
        // behind a junction box on a five-core feeder draws on one phase).
        let phases = |t: &str| conns.iter().filter(|c| c.cable == t && !crate::potentials::is_protective(prj, &c.net)).map(|c| c.core.as_str()).collect::<BTreeSet<&str>>().len();
        let three_phase = phases(&cable.tag) >= 3 && load.as_ref().is_none_or(|l| phases(l.3) >= 3);
        let voltage = load.as_ref().and_then(|l| l.2).or_else(|| on.iter().find_map(|c| prj.potential(&c.net).and_then(|d| parse_voltage(&d.voltage))));
        let mm2 = crate::production::cross_section_mm2(&cable.cross_section);
        let current = load.as_ref().map(|l| l.1);
        let drop = match (current, voltage, mm2) {
            (Some(i), Some(u), Some(a)) if cable.length > 0.0 && u > 0.0 => {
                let du = if three_phase { 3f32.sqrt() } else { 2.0 } * i * cable.length * prj.electrical.conditions.rho_hot() / a;
                Some((du, du / u * 100.0))
            }
            _ => None,
        };
        out.push(CableDrop {
            cable: cable.tag.clone(),
            length: cable.length,
            cross_section: cable.cross_section.clone(),
            load: load.as_ref().map(|l| l.0.clone()).unwrap_or_default(),
            current,
            voltage,
            three_phase,
            drop,
            ampacity: mm2.and_then(|a| capacity(prj, a)),
        });
    }
    out
}

/// Check messages: wires and cables too thin (errors), voltage drops above the limit.
pub fn problems(prj: &Project, nl: &Netlist, open: &Netlist, conns: &[Connection]) -> Vec<Issue> {
    let limits = crate::rules::limits(prj);
    let mut v = Vec::new();
    let mut issue = |error: bool, message: String, target| v.push(Issue::plain(if error { Severity::Error } else { Severity::Warning }, message, target));
    for o in overloads(prj, nl, open) {
        let message = tr_fmt!(
            "Cross-section {} carries {} A, less than the {} A of {}",
            o.cross_section,
            format!("{:.1}", o.ampacity),
            format!("{}", o.rated),
            o.device
        );
        issue(true, message, Some(o.target));
    }
    for d in cable_drops(prj, conns) {
        if let (Some(i), Some(iz)) = (d.current, d.ampacity) {
            if iz + 0.01 < i {
                issue(true, tr_fmt!("{}: {} carries {} A, the load {} needs {} A", d.cable, d.cross_section, format!("{iz:.1}"), d.load, format!("{i}")), None);
            }
        }
        if let Some((du, pct)) = d.drop.filter(|x| x.1 > limits.voltage_drop) {
            issue(false, tr_fmt!("{}: voltage drop {} V ({} %) above {} %", d.cable, format!("{du:.1}"), format!("{pct:.1}"), limits.voltage_drop), None);
        }
    }
    v
}
