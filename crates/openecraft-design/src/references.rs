//! Live function references shared by property fields, drawing and extension queries.

use crate::index::{Index, Loc};
use crate::model::{Project, SymbolInst, DEFAULT_INTERRUPTION_TEXT};
use crate::netlist::PinRef;
use crate::symbols::{BlockRow, Func, Prim, SymbolDef};
use std::cell::OnceCell;

pub const PROPERTY: &str = crate::properties::CROSS_REFERENCES;

/// The cross reference text of an interruption point that differs from the project's
/// ([`crate::model::CrossRefs::interruption_text`]).
pub const TEXT_PROPERTY: &str = "function.cross_reference_text";

/// Whether an interruption point is incoming or outgoing in the chain of
/// [`crate::model::InterruptionMode::Chain`]: `Incoming`, `Outgoing`, or none to take it from
/// the direction of its arrow.
pub const DIRECTION_PROPERTY: &str = "function.interruption_direction";

/// The direction an interruption point is given by [`DIRECTION_PROPERTY`]: `Some(true)`
/// outgoing, `Some(false)` incoming, `None` from its arrow.
pub fn chain_direction(symbol: &SymbolInst) -> Option<bool> {
    let value = symbol.values.get(DIRECTION_PROPERTY)?.trim();
    if value.eq_ignore_ascii_case("outgoing") {
        Some(true)
    } else if value.eq_ignore_ascii_case("incoming") {
        Some(false)
    } else {
        None
    }
}

/// The placeholders of the cross reference text of interruption points.
pub const PLACEHOLDERS: [&str; 7] = ["ref", "page", "column", "device", "device.short", "pin", "label"];

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub text: String,
    pub page: Option<usize>,
}

/// An authored field replaces the automatic reference annotation.
pub fn has_field(def: &SymbolDef, symbol: &SymbolInst) -> bool {
    symbol.props.iter().any(|p| p.key == PROPERTY) || def.prims.iter().any(|p| matches!(p,
        Prim::PropertyBlock(block) if block.rows.iter().any(|row| matches!(row, BlockRow::Property(key) if key == PROPERTY))))
}

/// References follow the current device index, section names and reference settings.
pub fn of_symbol(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, symbol: &SymbolInst) -> Vec<Reference> {
    let mut refs = Vec::new();
    let mut add = |loc: &Loc| {
        if loc.sym_id != symbol.id { refs.push(Reference { text: loc.reference_from(prj, page_i), page: Some(loc.page) }); }
    };
    let device = idx.devices.get(&symbol.tag);
    match def.func {
        Func::Aux(_) | Func::Auxiliary => {
            if let Some(device) = device.filter(|d| !d.mains.is_empty()) {
                for loc in &device.mains { add(loc); }
            } else { refs.push(Reference { text: "?".into(), page: None }); }
        }
        Func::Overview | Func::Plc => {
            if let Some(device) = device { for loc in &device.mains { add(loc); } }
        }
        Func::Main { .. } if !symbol.box_role.is_device() => {
            if let Some(device) = device { for loc in device.mains.iter().filter(|l| l.page != page_i) { add(loc); } }
        }
        Func::Main { .. } => {
            if let Some(device) = device { for loc in device.auxs.iter().chain(&device.plc_points).chain(device.boxes.iter().filter(|l| l.page != page_i)) { add(loc); } }
        }
        Func::Interruption => {
            let others = idx.interruption_targets(prj, &symbol.interruption_key(), symbol.id);
            refs.extend(others.iter().map(|loc| Reference { text: interruption_text(prj, idx, page_i, symbol, loc), page: Some(loc.page) }));
            if refs.is_empty() { refs.push(Reference { text: "?".into(), page: None }); }
        }
        _ => {}
    }
    if matches!(def.func, Func::Main { .. }) && !symbol.tag.is_empty() {
        refs.extend(fluid(prj, idx, page_i, &symbol.tag).into_iter().map(|(text, page)| Reference { text, page }));
    }
    refs
}

pub fn text(refs: &[Reference]) -> String {
    refs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// Linked devices of the other discipline, shared with electro-fluid annotations.
pub fn fluid(prj: &Project, idx: &Index, page_i: usize, tag: &str) -> Vec<(String, Option<usize>)> {
    let forward = prj.fluid.links.get(tag).into_iter().flatten();
    let reverse = prj.fluid.links.iter().filter(|(_, tags)| tags.iter().any(|t| t == tag)).map(|(t, _)| t);
    forward.chain(reverse).map(|other| {
        let rel = crate::structure::relative(&prj.pages[page_i], other);
        match idx.devices.get(other).and_then(|d| d.mains.first()) {
            Some(m) => (format!("{rel} {}", m.reference_from(prj, page_i)), Some(m.page)),
            None => (format!("{rel} ?"), None),
        }
    }).collect()
}

/// The cross reference text of an interruption point: its own or the project's.
pub fn interruption_pattern<'a>(prj: &'a Project, symbol: &'a SymbolInst) -> &'a str {
    let project = Some(prj.xref.interruption_text.as_str()).filter(|t| !t.trim().is_empty()).unwrap_or(DEFAULT_INTERRUPTION_TEXT);
    symbol.values.get(TEXT_PROPERTY).map(String::as_str).filter(|t| !t.trim().is_empty()).unwrap_or(project)
}

/// The cross reference of an interruption point to one of its counterparts, as its
/// text sets it ([`interruption_pattern`]): `{ref}` the reference as for any
/// function, `{page}` and `{column}` of the counterpart, `{label}` its name,
/// `{device}` the tag of the device its conductor lands on ([`landing`]),
/// `{device.short}` that tag without the structure in effect at the point,
/// `{pin}` the connection point there (`A1`, `3@2:a` for a terminal). A text that
/// comes out empty shows the reference.
pub fn interruption_text(prj: &Project, idx: &Index, page_i: usize, symbol: &SymbolInst, loc: &Loc) -> String {
    let reference = || loc.reference_from(prj, page_i);
    let landed = OnceCell::new();
    let landed = || *landed.get_or_init(|| landing(prj, idx, loc));
    let device = || {
        let pin = landed()?;
        let s = &prj.pages[pin.page].symbols[pin.sym];
        Some(if s.tag.is_empty() { String::new() } else { crate::structure::complete_at(&prj.pages[pin.page], s.pos, &s.tag) })
    };
    let text = fill(interruption_pattern(prj, symbol), |name| {
        Some(match name {
            "ref" => reference(),
            "page" => prj.pages[loc.page].name.clone(),
            "column" => crate::frame::of_page(prj, loc.page).column_of(loc.pos),
            "label" => prj.pages[loc.page].symbols.iter().find(|s| s.id == loc.sym_id).map(|s| s.label.clone()).unwrap_or_default(),
            "device" => device().unwrap_or_default(),
            "device.short" => device().map(|tag| crate::structure::relative_at(&prj.pages[page_i], symbol.pos, &tag)).unwrap_or_default(),
            "pin" => landed().map(|pin| pin_text(prj, pin)).unwrap_or_default(),
            _ => return None,
        })
    });
    if text.is_empty() { reference() } else { text }
}

/// The device connection point the conductor of an interruption point lands on: the
/// first one reached along the wires of its page ([`crate::netlist::landings`], worked
/// out once per page and index).
pub fn landing(prj: &Project, idx: &Index, loc: &Loc) -> Option<PinRef> {
    let mut cache = idx.landings.0.lock().unwrap_or_else(|e| e.into_inner());
    let page = cache.entry(loc.page).or_insert_with(|| crate::netlist::landings(prj, loc.page).into_iter().map(|(id, p)| (id, (p.sym, p.pin))).collect());
    page.get(&loc.sym_id).map(|&(sym, pin)| PinRef { page: loc.page, sym, pin })
}

/// The designation of a connection point as a cross reference shows it after the
/// device: the terminal (with its level), plug pin or PLC address, followed by the
/// connection point designation if it has one, or the connection point designation.
fn pin_text(prj: &Project, pin: PinRef) -> String {
    let s = &prj.pages[pin.page].symbols[pin.sym];
    let designation = s.pins.get(pin.pin).map(String::as_str).unwrap_or("");
    let point = match prj.symbol(&s.sym).map(|d| (d.func, d.plc_channel.is_none() && d.plc_channels.is_empty())) {
        Some((Func::Terminal, _)) => s.terminal_key(),
        Some((Func::Plug(_), _)) | Some((Func::Plc, true)) => s.label.clone(),
        _ => return designation.to_string(),
    };
    if designation.is_empty() || point.is_empty() { format!("{point}{designation}") } else { format!("{point}:{designation}") }
}

/// Fills the placeholders of a text (`{name}`) with `value`; a name it does not know
/// (None) stays as written. An empty value drops the text between it and the next
/// placeholder (the one before it for the last), so that no separator stays without
/// its value: `{device}:{pin} {ref}` without device and pin is the reference alone.
pub fn fill(pattern: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    // texts[i] comes before values[i], the last text after the last value.
    let (mut texts, mut values) = (vec![String::new()], Vec::new());
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        let text = texts.last_mut().expect("a text");
        text.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            text.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &after[..close];
        if name.contains('{') {
            text.push('{');
            rest = after;
            continue;
        }
        match value(name) {
            Some(v) => {
                values.push(v);
                texts.push(String::new());
            }
            None => text.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    texts.last_mut().expect("a text").push_str(rest);
    let mut keep = vec![true; texts.len()];
    for i in (0..values.len()).filter(|&i| values[i].is_empty()) {
        if i + 1 < values.len() {
            keep[i + 1] = false;
        } else if i > 0 {
            keep[i] = false;
        }
    }
    let mut out = String::new();
    for (i, text) in texts.iter().enumerate() {
        if keep[i] {
            out.push_str(text);
        }
        if let Some(v) = values.get(i) {
            out.push_str(v);
        }
    }
    out.trim().to_string()
}

/// Individual property queries; batch drawing/query callers reuse their index instead.
pub fn property(prj: &Project, page_i: usize, symbol: &SymbolInst) -> String {
    prj.symbol(&symbol.sym).map(|def| text(&of_symbol(prj, &Index::build(prj), page_i, &def, symbol))).unwrap_or_default()
}

#[cfg(test)]
mod tests;
