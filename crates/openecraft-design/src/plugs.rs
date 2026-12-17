//! Plugs: pin order, the two sides of each pin (socket and pin side), unused pins
//! of the plug parts and placement problems (pins placed twice, more pins than the
//! parts have).

use openecraft_i18n::tr_fmt;
use crate::model::*;
use crate::netlist::{pin_designation, Netlist};
use crate::parts::FnKind;
use crate::symbols::{Func, PinKind};
pub use crate::model::plugs::{Pin, PlugData};

fn pin_kind(prj: &Project, s: &SymbolInst) -> Option<PinKind> {
    match prj.symbol(&s.sym).map(|d| s.func(&d)) {
        Some(Func::Plug(k)) => Some(k),
        _ => None,
    }
}

/// Tags of all plugs.
pub fn plug_tags(prj: &Project) -> Vec<String> {
    let mut v: Vec<String> = prj
        .pages
        .iter()
        .filter(|p| prj.analysed(p))
        .flat_map(|p| p.symbols.iter())
        .filter(|s| pin_kind(prj, s).is_some() && !s.tag.is_empty())
        .map(|s| s.tag.clone())
        .collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v
}

/// Pin symbols of a plug in plug order: the stored order, a pin not listed in it placed
/// by designation among the listed ones ([`manual_rank`]), then schematic order.
pub fn pins(prj: &Project, plug: &str) -> Vec<Pin> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate().filter(|(_, p)| prj.analysed(p)) {
        for (si, s) in pg.symbols.iter().enumerate() {
            if let (true, Some(kind)) = (s.tag == plug, pin_kind(prj, s)) {
                v.push(Pin { page: pi, sym: si, id: s.id, label: s.label.clone(), kind });
            }
        }
    }
    let order = prj.plugs.get(plug).map(|d| d.order.as_slice()).unwrap_or(&[]);
    sort_manually(&mut v, order, |p| &p.label, |a, b| natural_cmp(&a.label, &b.label).then((a.page, a.sym).cmp(&(b.page, b.sym))));
    v
}

/// Pin designations in plug order (each once).
pub fn designations(prj: &Project, plug: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in pins(prj, plug) {
        if !v.contains(&p.label) {
            v.push(p.label);
        }
    }
    v
}

/// The designation of pin `pin` among `labels`: the one written so, else the one that is
/// so without the blanks around it.
fn find_pin<'a>(labels: &'a [String], pin: &str, plug: &str) -> Result<&'a String, String> {
    labels.iter().find(|l| *l == pin).or_else(|| labels.iter().find(|l| l.trim() == pin.trim())).ok_or_else(|| tr_fmt!("No pin {} on plug {}", pin, plug))
}

/// Moves pin `pin` before pin `before`, or to the end of the plug (`None`), and stores
/// the order; nothing is renumbered. A pin is found by its designation as written, else
/// by the one without blanks around it.
pub fn move_pin(prj: &mut Project, plug: &str, pin: &str, before: Option<&str>) -> Result<(), String> {
    let mut labels = designations(prj, plug);
    let pin = find_pin(&labels, pin, plug)?.clone();
    let before = before.map(|b| find_pin(&labels, b, plug).cloned()).transpose()?;
    let i = labels.iter().position(|x| *x == pin).unwrap_or_default();
    let at = before.and_then(|b| labels.iter().position(|x| *x == b));
    if move_in_list(&mut labels, i, at) {
        prj.plugs.entry(plug.to_string()).or_default().order = labels;
    }
    Ok(())
}

/// Where the up and down buttons move the pin at `index` (in plug order): its designation
/// and the pin to put it before (`None`: the end); `None` when it cannot move that way.
pub fn step(prj: &Project, plug: &str, index: usize, up: bool) -> Option<(String, Option<String>)> {
    list_step(&designations(prj, plug), index, up)
}

/// Forgets the stored order: pins sorted by designation.
pub fn sort(prj: &mut Project, plug: &str) {
    prj.plugs.remove(plug);
}

/// Number of pins of the plug's parts (the part with the most `Plug pin` functions,
/// as male and female housings each carry all pins); `None` without such parts.
pub fn capacity(prj: &Project, plug: &str) -> Option<usize> {
    let data = prj.devices.get(plug)?;
    data.parts
        .iter()
        .filter_map(|r| prj.parts.iter().chain(crate::parts::catalog()).find(|p| p.number == r.number))
        .map(|p| p.functions.iter().filter(|f| f.kind == FnKind::PlugPin).count())
        .filter(|n| *n > 0)
        .max()
}

/// One pin designation of a plug with what is connected on both sides.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    /// Placed symbols of this pin; empty for unused pins of the plug parts.
    pub pins: Vec<Pin>,
    /// Connection points wired to the socket side (female) and to the pin side (male).
    pub socket: String,
    pub pin: String,
    pub potential: String,
    pub location: String,
    pub function_text: String,
}

fn targets(prj: &Project, open: &Netlist, ends: &[(u64, usize)], own: &[(usize, usize)]) -> String {
    let mut v: Vec<String> = ends
        .iter()
        .filter_map(|e| open.pin_net.get(e))
        .flat_map(|&n| open.nets[n].pins.iter())
        .filter(|p| !own.contains(&(p.page, p.sym)))
        .map(|p| pin_designation(prj, *p))
        .collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v.join(", ")
}

/// Plug diagram rows: one per pin designation in plug order, then the unused pins of
/// the plug parts. `nl`: potentials, `open`: plug sides apart.
pub fn rows(prj: &Project, plug: &str, nl: &Netlist, open: &Netlist) -> Vec<Row> {
    let all = pins(prj, plug);
    let own: Vec<(usize, usize)> = all.iter().map(|p| (p.page, p.sym)).collect();
    let mut out = Vec::new();
    for label in designations(prj, plug) {
        let pins: Vec<Pin> = all.iter().filter(|p| p.label == label).cloned().collect();
        let (mut socket, mut pin) = (Vec::new(), Vec::new());
        for p in &pins {
            match p.kind {
                PinKind::Pair => {
                    socket.push((p.id, 0));
                    pin.push((p.id, 1));
                }
                PinKind::Female => socket.push((p.id, 0)),
                PinKind::Male => pin.push((p.id, 0)),
            }
        }
        let first = &prj.pages[pins[0].page].symbols[pins[0].sym];
        let mut locations: Vec<String> = pins.iter().map(|p| crate::frame::reference(prj, p.page, prj.pages[p.page].symbols[p.sym].pos)).collect();
        locations.dedup();
        out.push(Row {
            socket: targets(prj, open, &socket, &own),
            pin: targets(prj, open, &pin, &own),
            potential: nl.pin_net.get(&(first.id, 0)).map(|&n| nl.nets[n].name.clone()).unwrap_or_default(),
            location: locations.join(", "),
            function_text: crate::text::function_text(prj, pins[0].page, first).replace('\n', " "),
            label,
            pins,
        });
    }
    if let Some(n) = capacity(prj, plug) {
        for i in 1..=n {
            let label = i.to_string();
            if !out.iter().any(|r| r.label == label) {
                out.push(Row { label, pins: Vec::new(), socket: String::new(), pin: String::new(), potential: String::new(), location: String::new(), function_text: "spare".into() });
            }
        }
    }
    out
}

/// Placement problems of all plugs: (message, jump target).
pub fn problems(prj: &Project) -> Vec<(String, Option<(usize, u64)>)> {
    let mut v = Vec::new();
    for plug in plug_tags(prj) {
        let all = pins(prj, &plug);
        let mut labels: Vec<&str> = Vec::new();
        for p in &all {
            if labels.contains(&p.label.as_str()) {
                continue;
            }
            labels.push(&p.label);
            let same: Vec<&Pin> = all.iter().filter(|x| x.label == p.label).collect();
            let males = same.iter().filter(|x| x.kind != PinKind::Female).count();
            let females = same.iter().filter(|x| x.kind != PinKind::Male).count();
            if males > 1 || females > 1 {
                let target = same.get(1).map(|x| (x.page, x.id));
                v.push((tr_fmt!("{}: pin {} placed {} times", plug, p.label, males.max(females)), target));
            }
        }
        if let Some(n) = capacity(prj, &plug).filter(|n| labels.len() > *n) {
            let target = all.first().map(|x| (x.page, x.id));
            v.push((tr_fmt!("{}: {} pins used, the plug parts have {}", plug, labels.len(), n), target));
        }
    }
    v
}
