//! Reports of the electrical calculations: short circuit, selectivity, loads, power
//! supply budgets, safety functions and the rule set verification.

use super::Table;
use openecraft_core::model::*;
use openecraft_core::netlist::{Connection, Netlist};
use openecraft_i18n::{tr, tr_const, tr_fmt};

fn num(v: f32, digits: usize) -> String {
    if v.is_finite() {
        let s = format!("{v:.digits$}");
        // No "-0.00" for a value that rounds to zero.
        match s.strip_prefix('-') {
            Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.into(),
            _ => s,
        }
    } else {
        "–".into()
    }
}

fn ok(good: bool) -> String {
    if good { tr("OK") } else { tr("Not OK") }.to_string()
}

pub(super) fn short_circuit(prj: &Project, nl: &Netlist, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Device"), 0.8),
        (tr_const!("Characteristic"), 0.7),
        (tr_const!("Rated current (A)"), 0.7),
        (tr_const!("Breaking capacity (kA)"), 0.8),
        (tr_const!("Ik max (kA)"), 0.7),
        (tr_const!("ip (kA)"), 0.6),
        (tr_const!("Cable"), 0.7),
        (tr_const!("Ik1 min (A)"), 0.7),
        (tr_const!("Disconnection (s)"), 0.8),
        (tr_const!("Permitted (s)"), 0.7),
        (tr_const!("Result"), 0.6),
    ]);
    for f in openecraft_core::shortcircuit::faults(prj, nl, conns) {
        let p = &f.protection;
        let disconnection = if f.residual.is_some() {
            tr_fmt!("RCD {} mA", f.residual.unwrap_or(0.0))
        } else if f.beyond_curve {
            // Rounded up to whole ms: a manufacturer's curve may end below 0.5 ms.
            format!("< {}", num((f.time * 1000.0 - 1e-3).ceil() / 1000.0, 3))
        } else {
            num(f.time, 2)
        };
        let breaking = match (&f.backup, p.breaking) {
            (Some(up), _) => tr_fmt!("back-up {}", up),
            (None, Some(b)) => num(b, 1),
            _ => "–".into(),
        };
        let cable = if f.feeders.is_empty() { f.cable.clone() } else { format!("{}, {}", f.feeders.join(", "), f.cable) };
        t.push(
            vec![
                f.device.clone(),
                p.characteristic.title().into(),
                num(p.rated, 1),
                breaking,
                num(f.ik_max / 1000.0, 2),
                num(f.ip / 1000.0, 2),
                cable,
                num(f.ik_min_end, 0),
                disconnection,
                f.limit.map(|l| num(l, 2)).unwrap_or_else(|| "–".into()),
                ok(f.is_ok()),
            ],
            Some(f.target),
        );
    }
    t
}

pub(super) fn selectivity(prj: &Project, nl: &Netlist, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Upstream"), 0.8),
        (tr_const!("Downstream"), 0.8),
        (tr_const!("Selective up to (A)"), 0.9),
        (tr_const!("Ik max (A)"), 0.8),
        (tr_const!("Selectivity"), 0.8),
        (tr_const!("Basis"), 1.0),
    ]);
    for s in openecraft_core::shortcircuit::selectivity(prj, nl, conns) {
        let grade = if s.is_total() { tr("Total") } else { tr("Partial") };
        t.push(vec![s.upstream.clone(), s.downstream.clone(), num(s.limit, 0), num(s.ik, 0), grade.into(), s.basis.title().into()], Some(s.target));
    }
    t
}

pub(super) fn load_calculation(prj: &Project, nl: &Netlist) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Device"), 0.8),
        (tr_const!("Kind"), 1.0),
        (tr_const!("Protective device"), 0.8),
        (tr_const!("Phases"), 0.7),
        (tr_const!("Power (kW)"), 0.6),
        (tr_const!("Apparent power (kVA)"), 0.8),
        (tr_const!("Current (A)"), 0.6),
    ]);
    let c = openecraft_core::loads::calculate(prj, nl);
    for l in &c.loads {
        let phases = l.phases.iter().cloned().collect::<Vec<_>>().join(" ");
        t.push(vec![l.device.clone(), l.kind.title().into(), l.feeder.clone(), phases, num(l.power, 2), num(l.apparent, 2), num(l.current, 2)], Some(l.target));
    }
    for f in &c.feeders {
        t.push(vec![f.device.clone(), tr_fmt!("Loads behind it: {}", f.loads), String::new(), String::new(), String::new(), num(f.rated, 1), num(f.current, 2)], Some(f.target));
    }
    let mut row = |label: String, kw: String, kva: String, a: String| t.push(vec![label, String::new(), String::new(), String::new(), kw, kva, a], None);
    row(tr("Installed").into(), num(c.installed.0, 2), num(c.installed.1, 2), String::new());
    row(tr_fmt!("Demand (diversity factor {})", num(c.diversity, 2)), String::new(), num(c.demand, 2), num(c.demand_current, 1));
    for (p, i) in &c.phases {
        row(tr_fmt!("Phase {}", p), String::new(), String::new(), num(*i, 2));
    }
    if c.phases.len() >= 3 {
        row(tr_fmt!("Unbalance {} %", num(c.unbalance, 0)), String::new(), String::new(), String::new());
    }
    t
}

pub(super) fn power_supply_budget(prj: &Project, nl: &Netlist) -> Table {
    let mut t = Table::with_widths(&[(tr_const!("Power supply"), 0.8), (tr_const!("Device"), 0.8), (tr_const!("Current (A)"), 0.6), (tr_const!("Rated current (A)"), 0.7), (tr_const!("Utilisation (%)"), 0.7)]);
    for b in openecraft_core::loads::calculate(prj, nl).budgets {
        for (tag, i) in &b.loads {
            t.push(vec![b.device.clone(), tag.clone(), num(*i, 3), String::new(), String::new()], Some(b.target));
        }
        for tag in &b.without_data {
            t.push(vec![b.device.clone(), tag.clone(), "?".into(), String::new(), String::new()], Some(b.target));
        }
        t.push(vec![b.device.clone(), tr("Total").into(), num(b.current, 2), num(b.rated, 1), num(b.current / b.rated.max(0.01) * 100.0, 0)], Some(b.target));
    }
    t
}

pub(super) fn safety_functions(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Safety function"), 1.0),
        (tr_const!("Subsystem"), 0.9),
        (tr_const!("Category"), 0.5),
        (tr_const!("DCavg (%)"), 0.5),
        (tr_const!("MTTFd (years)"), 0.6),
        (tr_const!("PFHd (1/h)"), 0.6),
        (tr_const!("PL"), 0.6),
        (tr_const!("Required"), 0.6),
        (tr_const!("Result"), 0.5),
    ]);
    let pfh = |p: Option<f32>| p.map(|p| format!("{p:.2e}")).unwrap_or_else(|| "–".into());
    for f in &prj.electrical.safety {
        let e = openecraft_core::safety::evaluate(prj, f);
        for (s, r) in f.subsystems.iter().zip(&e.subsystems) {
            t.push(
                vec![
                    f.name.clone(),
                    s.name.clone(),
                    s.category.title().into(),
                    num(r.dc, 0),
                    r.mttfd.map(|m| num(m, 1)).unwrap_or_else(|| "–".into()),
                    pfh(r.pfh),
                    openecraft_core::safety::pl_text(r.pl),
                    String::new(),
                    String::new(),
                ],
                None,
            );
        }
        t.push(
            vec![f.name.clone(), tr("Safety function").into(), String::new(), String::new(), String::new(), pfh(e.pfh), openecraft_core::safety::pl_text(e.achieved), openecraft_core::safety::pl_text(Some(f.required)), ok(e.is_met())],
            None,
        );
    }
    t
}

pub(super) fn verification(prj: &Project, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[(tr_const!("Rule set"), 0.8), (tr_const!("Rule"), 2.0), (tr_const!("Checked"), 0.5), (tr_const!("Violations"), 0.5), (tr_const!("Items"), 1.6)]);
    for r in openecraft_core::rules::verify(prj, conns) {
        let mut items: Vec<String> = r.failed.iter().take(8).map(|i| i.label.clone()).collect();
        if r.failed.len() > 8 {
            items.push("…".into());
        }
        let target = r.failed.iter().find_map(|i| i.target.filter(|t| t.1 != 0));
        t.push(vec![r.set.clone(), r.check.message.clone(), r.checked.to_string(), r.failed.len().to_string(), items.join(", ")], target);
    }
    t
}

/// The distribution board of device `tag`: the cabinet it is placed in; else the cabinet
/// of another device with the same function and location aspects (a device not placed
/// yet belongs to the board of its neighbours); else the location of its tag (empty
/// without one).
fn board_name(prj: &Project, tag: &str) -> String {
    if let Some(ei) = openecraft_core::installation::board_of(prj, tag) {
        return prj.layout.enclosures[ei].name.clone();
    }
    let dt = openecraft_core::structure::Dt::parse(tag);
    if dt.location.is_empty() {
        return String::new();
    }
    let same = |t: &str| {
        let o = openecraft_core::structure::Dt::parse(t);
        o.location == dt.location && o.function == dt.function
    };
    prj.layout
        .enclosures
        .iter()
        .find(|e| !e.is_room() && e.items.iter().any(|it| !it.tag.is_empty() && same(&it.tag)))
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("+{}", dt.location))
}

/// The cables leaving the load side (even designations, odd ones of a device fed at
/// its even ones: `turned`) of the symbols of device `tag`,
/// with type or cross-section, in schematic order; those of its circuit that leave the
/// board (start at no device of the circuit's rooms, e.g. at its terminals) when it
/// has any, the cross-section of its wires otherwise.
pub(super) fn outgoing_cables(prj: &Project, conns: &[Connection], turned: &std::collections::BTreeSet<u64>, tag: &str, circuit: Option<&openecraft_core::installation::Circuit>) -> Vec<String> {
    let of_circuit: Vec<String> = circuit
        .map(|c| c.legs.iter().filter(|l| !l.cable.is_empty() && c.device(&l.from).is_none()).map(|l| format!("{} {}", l.cable, l.cable_type).trim().to_string()).collect())
        .unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for c in of_circuit {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    if !out.is_empty() {
        return out;
    }
    for c in conns {
        for (at, other) in [(c.a, c.b), (c.b, c.a)] {
            let s = &prj.pages[at.page].symbols[at.sym];
            if s.tag != tag || prj.pages[other.page].symbols[other.sym].tag == tag || openecraft_core::sizing::on_line_side(s, at.pin, turned) != Some(false) {
                continue;
            }
            let text = match prj.cables.iter().find(|x| !c.cable.is_empty() && x.tag == c.cable) {
                Some(x) if !x.cable_type.is_empty() => format!("{} {}", x.tag, x.cable_type),
                Some(x) => format!("{} {}", x.tag, x.cross_section).trim().to_string(),
                None if !c.cable.is_empty() => c.cable.clone(),
                None => c.cross_section.clone(),
            };
            if !text.is_empty() && !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// The type of a protective device: characteristic and rated current ("B 16 A"), else
/// the rated current of its part.
fn protection_type(prj: &Project, tag: &str) -> String {
    match openecraft_core::protection::of_device(prj, tag) {
        Some(p) => format!("{} {} A", p.characteristic.title(), num(p.rated, if p.rated.fract() == 0.0 { 0 } else { 1 })),
        None => openecraft_core::sizing::device_parts(prj, tag).iter().map(|p| p.current.trim()).find(|c| !c.is_empty()).unwrap_or("").to_string(),
    }
}

/// `text` holds `word` as a whole word, ignoring case.
fn has_word(text: &str, word: &str) -> bool {
    let lower = text.to_lowercase();
    lower.split(|c: char| !c.is_alphanumeric()).any(|w| w == word)
}

/// Tech data of a part that detects arc faults (`Arc fault detection: yes`).
pub const AFDD_DATA: &str = "Arc fault detection";

/// Device `tag` detects arc faults: one of its parts says so in its tech data
/// (`Arc fault detection: yes`, or `no` against its description), else its description
/// or tech data names it (`AFDD`, `arc fault`).
fn is_afdd(prj: &Project, tag: &str) -> bool {
    let parts = openecraft_core::sizing::device_parts(prj, tag);
    if let Some(v) = parts.iter().find_map(|p| p.data_value(AFDD_DATA)) {
        return matches!(v.trim().to_ascii_lowercase().as_str(), "yes" | "true" | "1");
    }
    parts.iter().any(|p| {
        let text = format!("{} {}", p.description, p.tech_data);
        has_word(&text, "afdd") || text.to_lowercase().contains("arc fault")
    })
}

/// Tech data of a part that shows (`Show`) or leaves out (`Hide`) its devices in the
/// distribution board overview.
pub const BOARD_OVERVIEW_DATA: &str = "Distribution board overview";

/// Whether device `tag` is shown (`Some(true)`) or left out (`Some(false)`) of the board
/// overview: the device property *Distribution board overview*, else the tech data
/// `Distribution board overview: Show | Hide` of its part; `None`: as the functions of
/// its part say (protective, residual current, surge protective and arc fault detection
/// devices, switches on the mains of a board).
fn listed(prj: &Project, tag: &str) -> Option<bool> {
    let value = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
        "show" | "yes" | "true" => Some(true),
        "hide" | "no" | "false" => Some(false),
        _ => None,
    };
    if let Some(v) = openecraft_core::properties::stored(prj, &openecraft_core::properties::Object::Device(tag.into()), "device.board_overview").as_deref().and_then(value) {
        return Some(v);
    }
    openecraft_core::sizing::device_parts(prj, tag).iter().find_map(|p| p.data_value(BOARD_OVERVIEW_DATA).and_then(|v| value(&v)))
}

/// What a device of the board overview is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// A protective device fed from the mains.
    Protective,
    Rcd,
    Spd,
    /// A switch on the mains in a distribution board (main switch, switch disconnector).
    Switch,
    /// Any other device shown by its property.
    Other,
}

/// The kind of a device for the board overview: circuit breaker, fuse, RCBO, AFDD …
fn kind_text(prj: &Project, tag: &str, role: Role, sym: &str) -> String {
    use openecraft_core::parts::FnKind as F;
    let kinds: Vec<F> = openecraft_core::sizing::device_parts(prj, tag).iter().flat_map(|p| p.functions.iter().map(|f| f.kind)).collect();
    let afdd = is_afdd(prj, tag);
    let text = match role {
        Role::Protective if afdd => tr("Arc fault detection device"),
        Role::Protective if kinds.contains(&F::ResidualCurrent) || openecraft_core::parts::residual_release(sym) => tr("RCBO"),
        Role::Protective => match openecraft_core::parts::kind_of_symbol(sym) {
            Some(F::Fuse | F::Fuse3) => tr("Fuse"),
            Some(F::MotorProtection) => tr("Motor protection switch"),
            _ => tr("Circuit breaker"),
        },
        Role::Rcd if afdd => tr("Arc fault detection device"),
        Role::Rcd if kinds.iter().any(|k| matches!(k, F::Breaker1 | F::Breaker2 | F::Breaker3 | F::Breaker4)) => tr("RCBO"),
        Role::Rcd => tr("Residual current device"),
        Role::Spd => tr("Surge protective device"),
        Role::Switch if openecraft_core::parts::kind_of_symbol(sym) == Some(F::Disconnector3) => tr("Main switch"),
        Role::Switch => tr("Switch"),
        Role::Other => match kinds.first() {
            Some(k) => tr(k.title()),
            None => prj.symbol(sym).map(|d| tr(d.name)).unwrap_or(""),
        },
    };
    text.to_string()
}

/// A device of the board overview.
struct Item {
    page: usize,
    pos: openecraft_core::geom::P,
    tag: String,
    sym: String,
    id: u64,
    role: Role,
    board: String,
    /// Nets it is fed from and nets it feeds (protected nets of a protective device).
    line: std::collections::BTreeSet<usize>,
    load: std::collections::BTreeSet<usize>,
}

/// The nets of the line side (odd designations; every pin without designations) and of
/// the load side (even designations) of the schematic symbols of `tag`; the other way
/// round for a device fed at its even designations (`turned`).
fn sides_of(prj: &Project, nl: &Netlist, turned: &std::collections::BTreeSet<u64>, tag: &str) -> (std::collections::BTreeSet<usize>, std::collections::BTreeSet<usize>) {
    let (mut line, mut load) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for s in prj.pages.iter().filter(|p| p.kind == PageKind::Schematic).flat_map(|p| p.symbols.iter()).filter(|s| s.tag == tag) {
        for pin in 0..s.pins.len() {
            let Some(&n) = nl.pin_net.get(&(s.id, pin)) else { continue };
            match openecraft_core::sizing::on_line_side(s, pin, turned) {
                Some(false) => load.insert(n),
                _ => line.insert(n),
            };
        }
    }
    (line, load)
}

/// Device tags with runs of three or more numbers in a row shortened to their first and
/// last (`-XD1 – -XD5`), the others listed (`-XD1, -XD3`).
pub(super) fn tag_ranges(tags: &[&str]) -> String {
    // (stem, number) of a tag ending with a number.
    let split = |t: &str| {
        let digits = t.chars().rev().take_while(|c| c.is_ascii_digit()).count();
        let (stem, num) = t.split_at(t.len() - digits);
        num.parse::<u64>().ok().map(|n| (stem.to_string(), n))
    };
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tags.len() {
        let mut j = i;
        if let Some((stem, n)) = split(tags[i]) {
            while j + 1 < tags.len() && split(tags[j + 1]).is_some_and(|(s2, n2)| s2 == stem && n2 == n + (j + 1 - i) as u64) {
                j += 1;
            }
        }
        if j >= i + 2 {
            out.push(format!("{} – {}", tags[i], tags[j]));
        } else {
            out.extend(tags[i..=j].iter().map(|t| t.to_string()));
        }
        i = j + 1;
    }
    out.join(", ")
}

/// What a device feeds, as a text for one without a function text: the devices of its
/// circuit by kind (`Socket outlet: -XD1 – -XD5`), else the other devices on the nets it
/// feeds with their function texts (up to four).
fn fed_text(prj: &Project, nl: &Netlist, circuit: Option<&openecraft_core::installation::Circuit>, item: &Item, boards: &[Item]) -> String {
    if let Some(c) = circuit.filter(|c| !c.devices.is_empty()) {
        let mut by_kind: Vec<(openecraft_core::installation::Kind, Vec<&str>)> = Vec::new();
        for d in &c.devices {
            match by_kind.iter_mut().find(|(k, _)| *k == d.kind) {
                Some((_, tags)) => tags.push(&d.tag),
                None => by_kind.push((d.kind, vec![&d.tag])),
            }
        }
        return by_kind.iter().map(|(k, tags)| format!("{}: {}", k.title(), tag_ranges(tags))).collect::<Vec<_>>().join("; ");
    }
    let mut tags: Vec<String> = Vec::new();
    for &n in &item.load {
        let Some(net) = nl.nets.get(n) else { continue };
        for pr in &net.pins {
            let Some(s) = prj.pages.get(pr.page).filter(|pg| pg.kind == PageKind::Schematic).and_then(|pg| pg.symbols.get(pr.sym)) else { continue };
            let terminal = prj.symbol(&s.sym).is_some_and(|d| matches!(d.func, openecraft_core::symbols::Func::Terminal | openecraft_core::symbols::Func::Potential | openecraft_core::symbols::Func::Interruption));
            if s.tag.is_empty() || s.tag == item.tag || terminal || boards.iter().any(|b| b.tag == s.tag) {
                continue;
            }
            let text = openecraft_core::installation::text_of(prj, &s.tag).replace('\n', " ");
            let entry = format!("{} {}", s.tag, text).trim().to_string();
            if !tags.contains(&entry) {
                tags.push(entry);
            }
        }
    }
    if tags.len() > 4 {
        tags.truncate(4);
        tags.push("…".into());
    }
    tags.join(", ")
}

/// The devices of the board overview in tree order with their depth: the roots of each
/// board in schematic order, every device followed by those it feeds. A device is fed
/// by the nearest one of its board (fewest nets fed) whose load side holds a net of its
/// line side.
fn tree_order(items: &[Item]) -> Vec<(usize, u8)> {
    let parent: Vec<Option<usize>> = (0..items.len())
        .map(|i| {
            (0..items.len())
                .filter(|&j| j != i && items[j].board == items[i].board && items[j].role != Role::Spd && !items[j].load.is_disjoint(&items[i].line))
                .min_by_key(|&j| (items[j].load.len(), j))
        })
        .collect();
    let mut order: Vec<(usize, u8)> = Vec::new();
    let mut seen = vec![false; items.len()];
    fn visit(i: usize, depth: u8, parent: &[Option<usize>], seen: &mut [bool], order: &mut Vec<(usize, u8)>) {
        if std::mem::replace(&mut seen[i], true) {
            return;
        }
        order.push((i, depth));
        for c in (0..parent.len()).filter(|&c| parent[c] == Some(i)) {
            visit(c, depth.saturating_add(1), parent, seen, order);
        }
    }
    let mut boards: Vec<&str> = Vec::new();
    for i in items {
        if !boards.contains(&i.board.as_str()) {
            boards.push(&i.board);
        }
    }
    for board in boards {
        let mine: Vec<usize> = (0..items.len()).filter(|&i| items[i].board == board).collect();
        for &i in &mine {
            // Roots, and devices in a loop of feeds.
            let root = parent[i].is_none_or(|p| {
                let (mut at, mut steps) = (p, 0);
                while let Some(q) = parent[at] {
                    if q == i || steps > items.len() {
                        return true;
                    }
                    at = q;
                    steps += 1;
                }
                false
            });
            if root {
                visit(i, 0, &parent, &mut seen, &mut order);
            }
        }
        for &i in &mine {
            visit(i, 0, &parent, &mut seen, &mut order);
        }
    }
    order
}

/// Overview of the distribution boards: every protective device fed from the mains,
/// every residual current and surge protective device, the switches on the mains in the
/// boards and every device shown by its property *Board overview* (and none it hides),
/// board by board (the cabinet a device is placed in, or the location of its tag) as a
/// tree: each device below the one it is fed from in the same board (a circuit breaker
/// below its residual current device), in the order of the schematic. Kind, type,
/// phases, the residual current device protecting it, function text (else what it
/// feeds), the rooms of its circuit, the cables leaving the board and where it is drawn.
pub(super) fn board_overview(prj: &Project, an: &openecraft_core::analysis::Analysis) -> Table {
    use openecraft_core::parts::FnKind as F;
    let mut t = Table::with_widths(&[
        (tr_const!("Distribution board"), 0.7),
        (tr_const!("Device"), 0.9),
        (tr_const!("Kind"), 1.0),
        (tr_const!("Type"), 0.8),
        (tr_const!("Phases"), 0.6),
        (tr_const!("RCD"), 0.8),
        (tr_const!("Function text"), 1.6),
        (tr_const!("Rooms"), 1.0),
        (tr_const!("Cable"), 1.3),
        (tr_const!("Location"), 0.6),
    ]);
    t.tag_columns = vec![1, 5];
    t.tree_column = Some(1);
    let (nl, conns) = (&an.netlist, &an.connections);
    let feeds = openecraft_core::electrical::feeds(prj, nl);
    let turned = openecraft_core::sizing::fed_at_even(prj, nl);
    let spare: Vec<String> = openecraft_core::installation::breakers(prj, nl).into_iter().filter(|b| b.spare).map(|b| b.tag).collect();
    let circuits = openecraft_core::installation::circuits(prj, nl, conns, None);
    let mains = openecraft_core::electrical::mains(prj, nl);
    let on_mains = |s: &SymbolInst| (0..s.pins.len()).any(|pin| nl.pin_net.get(&(s.id, pin)).is_some_and(|n| mains.contains_key(n)));
    let mut items: Vec<Item> = Vec::new();
    // Switches count only in a board of the other devices (not those of the rooms).
    let mut switches: Vec<Item> = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, p)| p.kind == PageKind::Schematic) {
        for s in &pg.symbols {
            if s.tag.is_empty() || items.iter().chain(&switches).any(|i| i.tag == s.tag) || listed(prj, &s.tag) == Some(false) {
                continue;
            }
            let kind = openecraft_core::parts::kind_of_symbol(&s.sym);
            let feed = feeds.iter().find(|f| f.device == s.tag && f.symbol == s.id);
            let role = if feed.is_some() {
                Role::Protective
            } else if kind == Some(F::ResidualCurrent) {
                Role::Rcd
            } else if kind == Some(F::SurgeProtection) {
                Role::Spd
            } else if matches!(kind, Some(F::Disconnector3 | F::SwitchNo | F::SwitchNc)) && on_mains(s) {
                Role::Switch
            } else if listed(prj, &s.tag) == Some(true) || (kind.is_some() && is_afdd(prj, &s.tag)) {
                Role::Other
            } else {
                continue;
            };
            let (mut line, mut load) = sides_of(prj, nl, &turned, &s.tag);
            if let Some(f) = feed {
                line = f.line.clone();
                load = f.nets.clone();
            }
            if role == Role::Spd {
                line.append(&mut load);
            }
            let item = Item { page: pi, pos: s.pos, tag: s.tag.clone(), sym: s.sym.clone(), id: s.id, role, board: board_name(prj, &s.tag), line, load };
            if role == Role::Switch && listed(prj, &s.tag) != Some(true) { switches.push(item) } else { items.push(item) }
        }
    }
    let known: Vec<String> = items.iter().map(|i| i.board.clone()).collect();
    // A switch placed in a room (a light switch) is none of a board.
    let in_room = |tag: &str| prj.layout.find_device(tag).is_some_and(|(ei, _)| prj.layout.enclosures[ei].is_room());
    items.extend(switches.into_iter().filter(|i| openecraft_core::installation::board_of(prj, &i.tag).is_some() || (known.contains(&i.board) && !in_room(&i.tag))));
    items.sort_by(|a, b| (a.page, a.pos.x, a.pos.y).partial_cmp(&(b.page, b.pos.x, b.pos.y)).unwrap_or(std::cmp::Ordering::Equal));
    let order = tree_order(&items);
    let phases_of = |tag: &str| -> String {
        let mut v: Vec<&String> = Vec::new();
        for s in prj.pages.iter().filter(|p| p.kind == PageKind::Schematic).flat_map(|p| p.symbols.iter()).filter(|s| s.tag == tag) {
            for pin in 0..s.pins.len() {
                if let Some(ph) = nl.pin_net.get(&(s.id, pin)).and_then(|n| mains.get(n)) {
                    if !v.contains(&ph) {
                        v.push(ph);
                    }
                }
            }
        }
        v.sort();
        v.into_iter().cloned().collect::<Vec<_>>().join(", ")
    };
    for (i, depth) in order {
        let item = &items[i];
        let tag = &item.tag;
        let obj = openecraft_core::properties::Object::Device(tag.clone());
        let kind = match item.role {
            Role::Rcd => {
                let ma = openecraft_core::electrical::stated_residual_current(prj, tag).unwrap_or(30.0);
                format!("{} {}", protection_type(prj, tag), tr_fmt!("RCD {} mA", num(ma, 0))).trim().to_string()
            }
            Role::Spd => openecraft_core::properties::stored(prj, &obj, "device.spd_type").map(String::from).unwrap_or_else(|| protection_type(prj, tag)),
            _ => protection_type(prj, tag),
        };
        let protecting = match item.role {
            Role::Rcd => String::new(),
            // An RCBO is the residual current device of its own circuit: none of another.
            _ => feeds.iter().find(|f| &f.device == tag).and_then(|f| f.rcd.clone()).filter(|r| r != tag).unwrap_or_default(),
        };
        let circuit = circuits.iter().find(|c| &c.breaker == tag);
        let mut text = openecraft_core::installation::text_of(prj, tag).replace('\n', " ");
        if text.is_empty() && spare.contains(tag) {
            text = tr("Spare").to_string();
        } else if text.is_empty() && matches!(item.role, Role::Protective | Role::Switch | Role::Other) {
            text = fed_text(prj, nl, circuit, item, &items);
        }
        let mut rooms: Vec<&str> = circuit.map(|c| c.devices.iter().filter_map(|d| d.placed).map(|(ri, _)| prj.layout.enclosures[ri].name.as_str()).collect()).unwrap_or_default();
        rooms.sort();
        rooms.dedup();
        let cables = if item.role == Role::Rcd { Vec::new() } else { outgoing_cables(prj, conns, &turned, tag, circuit) };
        t.push_at(
            vec![
                item.board.clone(),
                tag.clone(),
                kind_text(prj, tag, item.role, &item.sym),
                kind,
                phases_of(tag),
                protecting,
                text,
                rooms.join(", "),
                cables.join(", "),
                super::loc_str(prj, item.page, item.pos),
            ],
            Some((item.page, item.id)),
            depth,
        );
    }
    t
}
