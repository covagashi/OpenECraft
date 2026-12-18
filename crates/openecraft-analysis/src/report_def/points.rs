//! The rows of the roots on connection points and cable cores: what is connected at each
//! terminal, plug pin and device connection point, and at the ends of each core.

use super::{measured, text_value, DerivedRows, Target};
use crate::reports::{cable_connections, pin_place, sorted_cables};
use openecraft_core::format_lang::Value;
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::netlist::{pin_designation, Connection, PinRef};
use openecraft_core::properties::DerivedKind;
use openecraft_core::symbols::{Func, PinKind};
use openecraft_core::units::UnitGroup;
use openecraft_i18n::tr;
use std::collections::HashMap;

/// The side of a terminal or plug pin: its name as it is shown and its code, the same in every language.
type Side = (&'static str, &'static str);

/// The rows of connection points: one for each connection there, or one without a target.
struct Points<'a> {
    kind: DerivedKind,
    prj: &'a Project,
    /// The connections at each connection point with their other end, in the order of the connection list.
    at: HashMap<PinRef, Vec<(PinRef, &'a Connection)>>,
    rows: Vec<(Vec<Value>, Target)>,
}

impl<'a> Points<'a> {
    fn new(kind: DerivedKind, prj: &'a Project, conns: &'a [Connection]) -> Self {
        let mut at: HashMap<PinRef, Vec<(PinRef, &Connection)>> = HashMap::new();
        for c in conns {
            at.entry(c.a).or_default().push((c.b, c));
            if c.a != c.b {
                at.entry(c.b).or_default().push((c.a, c));
            }
        }
        Points { kind, prj, at, rows: Vec::new() }
    }

    /// The rows of one connection point with the cells `lead`; `sides` are its pins, each with its side if the kind
    /// has sides.
    fn push(&mut self, lead: &[Value], sides: &[(PinRef, Option<Side>)]) {
        let prj = self.prj;
        let target = |pin: PinRef| Some((pin.page, prj.pages[pin.page].symbols[pin.sym].id));
        let before = self.rows.len();
        for (pin, side) in sides {
            for (other, c) in self.at.get(pin).into_iter().flatten() {
                let mut cells = lead.to_vec();
                cells.extend(side.iter().flat_map(|(name, code)| [text_value(name), text_value(code)]));
                cells.extend([
                    text_value(&pin_designation(prj, *other)),
                    text_value(&c.number),
                    text_value(&c.cable),
                    text_value(&c.core),
                    text_value(&c.color),
                    text_value(&c.cross_section),
                    text_value(&pin_place(prj, *other)),
                ]);
                self.rows.push((cells, target(*pin)));
            }
        }
        if self.rows.len() == before {
            let mut cells = lead.to_vec();
            cells.resize(self.kind.names().len(), Value::Empty);
            self.rows.push((cells, sides.first().and_then(|(p, _)| target(*p))));
        }
    }

    fn rows(self) -> DerivedRows {
        DerivedRows::new(self.kind, self.rows)
    }
}

/// The terminals of the strips with the connections on their external and internal side; `page` is that of the target.
/// A terminal with nothing connected has one row without a side and a target.
pub(super) fn terminals(prj: &Project, conns: &[Connection]) -> DerivedRows {
    let mut points = Points::new(DerivedKind::Terminal, prj, conns);
    for strip in openecraft_core::strips::strip_tags(prj) {
        for term in openecraft_core::strips::terminals(prj, &strip) {
            let def = prj.symbol(&prj.pages[term.page].symbols[term.sym].sym);
            let side = |bottom: bool, side: Side| {
                let pins = def.as_ref().map_or(vec![usize::from(bottom)], |d| d.side_pins(bottom));
                pins.into_iter().map(move |pin| (PinRef { page: term.page, sym: term.sym, pin }, Some(side)))
            };
            let sides: Vec<_> = side(false, (tr("External"), "external")).chain(side(true, (tr("Internal"), "internal"))).collect();
            points.push(&[text_value(&strip), text_value(&term.key)], &sides);
        }
    }
    points.rows()
}

/// The pins of the plugs with the connections on their socket and pin side, as [`terminals`] has those of terminals.
pub(super) fn plug_pins(prj: &Project, conns: &[Connection]) -> DerivedRows {
    let plugs = openecraft_core::plugs::plug_tags(prj);
    let mut points = Points::new(DerivedKind::PlugPin, prj, if plugs.is_empty() { &[] } else { conns });
    let (socket, male) = (Some((tr("Socket side"), "socket")), Some((tr("Pin side"), "pin")));
    for plug in plugs {
        let pins = openecraft_core::plugs::pins(prj, &plug);
        for label in openecraft_core::plugs::designations(prj, &plug) {
            let mut sides = Vec::new();
            for p in pins.iter().filter(|p| p.label == label) {
                let pin = |pin| PinRef { page: p.page, sym: p.sym, pin };
                match p.kind {
                    PinKind::Pair => sides.extend([(pin(0), socket), (pin(1), male)]),
                    PinKind::Female => sides.push((pin(0), socket)),
                    PinKind::Male => sides.push((pin(0), male)),
                }
            }
            points.push(&[text_value(&plug), text_value(&label)], &sides);
        }
    }
    points.rows()
}

/// The connection points of the devices (main and auxiliary functions, PLC points; no terminals
/// and plugs) on the analysed pages with their connections; `function` is the name of the symbol as it is shown, `symbol` its key.
pub(super) fn connection_points(prj: &Project, conns: &[Connection]) -> DerivedRows {
    let mut points = Points::new(DerivedKind::ConnectionPoint, prj, conns);
    let mut of_tag: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    for (page, pg) in prj.pages.iter().enumerate().filter(|(_, p)| prj.analysed(p)) {
        for (sym, s) in pg.symbols.iter().enumerate().filter(|(_, s)| !s.tag.is_empty()) {
            of_tag.entry(&s.tag).or_default().push((page, sym));
        }
    }
    let mut devices: Vec<(&str, Vec<(usize, usize)>)> = of_tag.into_iter().collect();
    devices.sort_by(|a, b| natural_cmp(a.0, b.0).then(a.0.cmp(b.0)));
    for (tag, symbols) in devices {
        for (page, sym) in symbols {
            let s = &prj.pages[page].symbols[sym];
            let symbol = s.sym.as_str();
            let Some(def) = prj.symbol(symbol) else { continue };
            if matches!(s.func(&def), Func::Terminal | Func::Plug(_) | Func::Overview | Func::Potential | Func::Interruption | Func::Junction | Func::Graphic) {
                continue;
            }
            for pin in 0..def.pins.len() {
                let at = PinRef { page, sym, pin };
                let full = pin_designation(prj, at);
                let point = full.strip_prefix(tag).map_or(full.as_str(), |p| p.trim_start_matches(':'));
                points.push(&[text_value(tag), text_value(point), text_value(tr(def.name)), text_value(symbol)], &[(at, None)]);
            }
        }
    }
    points.rows()
}

/// The cores of the cables with both ends, `length` and `length_text` (as the report shows it) those of the cable. A
/// core without a connection is a `reserve`; its `potential` says so in the language of the run, as in the report.
pub(super) fn cores(prj: &Project, conns: &[Connection]) -> DerivedRows {
    let mut of_cable: HashMap<&str, Vec<&Connection>> = HashMap::new();
    for c in conns {
        of_cable.entry(&c.cable).or_default().push(c);
    }
    let mut rows = Vec::new();
    for cable in sorted_cables(prj) {
        let used = cable_connections(prj, of_cable.get(cable.tag.as_str()).into_iter().flatten().copied(), &cable.tag);
        let length = measured(cable.length, UnitGroup::Length, "m");
        let length_text = if cable.length > 0.0 { cable.length.to_string() } else { String::new() };
        let mut cores = cable.core_list();
        for c in &used {
            if !cores.contains(&c.core) {
                cores.push(c.core.clone());
            }
        }
        for core in cores {
            let mut push = |source: &str, target: &str, number: &str, potential: &str, cross_section: &str, reserve: bool, leads: Target| {
                let cells = vec![
                    text_value(&cable.tag),
                    text_value(&cable.cable_type),
                    length.clone(),
                    text_value(&length_text),
                    text_value(source),
                    text_value(&core),
                    text_value(target),
                    text_value(number),
                    text_value(potential),
                    text_value(if cross_section.is_empty() { &cable.cross_section } else { cross_section }),
                    Value::Bool(reserve),
                ];
                rows.push((cells, leads));
            };
            let mut reserve = true;
            for c in used.iter().filter(|c| c.core == core) {
                reserve = false;
                let leads = Some((c.a.page, prj.pages[c.a.page].symbols[c.a.sym].id));
                push(&pin_designation(prj, c.a), &pin_designation(prj, c.b), &c.number, &c.net, &c.cross_section, false, leads);
            }
            if reserve {
                push("", "", "", tr("Reserve"), "", true, None);
            }
        }
    }
    DerivedRows::new(DerivedKind::CableCore, rows)
}
