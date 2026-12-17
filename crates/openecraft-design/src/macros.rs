//! Macros: reusable circuit parts. A window macro is a selection of a page, a page
//! macro a complete page. Placeholders `{NAME}` in tags, texts, function texts,
//! designations and connection points are filled from value sets when inserting.
//! A macro can have variants (A, B, …): the same function in other versions, e.g. a
//! motor feeder direct on line or star-delta, chosen when inserting.

use crate::ops::ClipExt;
use openecraft_i18n::tr_fmt;
use crate::model::*;
use crate::ops::{self, Clip};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MacroKind {
    #[default]
    Window,
    Page,
}

/// Named values for the placeholders of a macro (e.g. "Pump 1.5 kW").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ValueSet {
    pub name: String,
    pub values: BTreeMap<String, String>,
}

/// A further variant of a macro.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MacroVariant {
    pub name: String,
    pub description: String,
    pub clip: Clip,
    pub page_description: String,
}

/// Name of the variant a macro holds in its own items when none is given.
pub const FIRST_VARIANT: &str = "A";

/// A PXF window with several identified devices, or with connection symbols,
/// interruption points, connection definition points or structure boxes, becomes a
/// native multi-object macro; its wires are the automatic connections.
/// Its individual definitions are installed with the variant's symbol library.
pub fn eplan_window(v: &crate::symlib::ema::Variant) -> Option<Macro> {
    (!v.devices.is_empty() || !v.connections.is_empty()).then(|| window(v))
}

/// The page macro of a variant read from a page of a project export: what
/// [`eplan_window`] makes of a window, also for a page that only has graphics.
///
/// The items stay where the page has them (no anchor). What the page draws of its own
/// (lines, polygons, texts) becomes native shapes and texts; what is left of its
/// drawing is one symbol without an electrical function.
pub fn eplan_page(v: &crate::symlib::ema::Variant) -> Macro {
    let mut base = v.symbol.clone();
    let (shapes, texts) = native_items(&mut base.prims);
    if base.pins.is_empty() {
        base.func = crate::symbols::Func::Graphic;
        base.show_tag = false;
    }
    let mut m = Macro { kind: MacroKind::Page, page_description: v.description.clone(), ..window_of(v, &base) };
    m.clip.anchor = None;
    m.clip.shapes = shapes;
    m.clip.texts = texts;
    m
}

/// The lines, polygons, circles and texts of a drawing as page items (ids from 1);
/// the other primitives stay in `prims`.
fn native_items(prims: &mut Vec<crate::symbols::Prim>) -> (Vec<Shape>, Vec<TextItem>) {
    use crate::symbols::Prim;
    let (mut shapes, mut texts) = (Vec::new(), Vec::new());
    let mut id = 0;
    let mut next = || {
        id += 1;
        id
    };
    prims.retain(|prim| {
        match prim {
            Prim::Line { a, b, dashed } => shapes.push(Shape { id: next(), kind: ShapeKind::Line, a: *a, b: *b, dashed: *dashed, ..Default::default() }),
            Prim::Poly { pts, closed, fill } => shapes.push(poly(next(), pts, *closed, *fill, 0.0, None, false)),
            Prim::Path { pts, closed, fill, color, width, dashed } => shapes.push(poly(next(), pts, *closed, *fill, *width, *color, *dashed)),
            Prim::Circle { c, r, fill, color } => {
                shapes.push(Shape { id: next(), kind: ShapeKind::Circle, a: *c, b: *c + crate::geom::p(*r, 0.0), fill: *fill, color: *color, ..Default::default() })
            }
            Prim::Text { pos, text, size, anchor, angle, color } => {
                // Upside-down text is turned half a turn and anchored on the other side,
                // as a symbol draws its texts.
                let mut angle = ((angle.unwrap_or_default() + 180.0).rem_euclid(360.0)) - 180.0;
                let mut align = *anchor;
                let mut valign = VAnchor::Top;
                if angle > 90.0 || angle <= -90.0 {
                    angle += if angle > 0.0 { -180.0 } else { 180.0 };
                    align = match align {
                        crate::symbols::Anchor::Left => crate::symbols::Anchor::Right,
                        crate::symbols::Anchor::Right => crate::symbols::Anchor::Left,
                        centre => centre,
                    };
                    valign = VAnchor::Bottom;
                }
                texts.push(TextItem { id: next(), pos: *pos, text: text.clone(), size: *size, align, valign, angle, color: *color, ..Default::default() })
            }
            _ => return true,
        }
        false
    });
    (shapes, texts)
}

fn poly(id: u64, pts: &[crate::geom::P], closed: bool, fill: bool, width: f32, color: Option<[u8; 3]>, dashed: bool) -> Shape {
    let kind = if closed && fill { ShapeKind::Polygon } else { ShapeKind::Polyline };
    let mut pts = pts.to_vec();
    if closed && !fill {
        pts.extend(pts.first().copied());
    }
    Shape { id, kind, pts, width, color, dashed, fill: closed && fill, ..Default::default() }
}

fn window(v: &crate::symlib::ema::Variant) -> Macro {
    window_of(v, &v.symbol)
}

fn window_of(v: &crate::symlib::ema::Variant, base: &crate::symlib::UserSymbol) -> Macro {
    let mut clip = Clip { anchor: Some(Default::default()), ..Clip::new() };
    for (symbol, tag, pos) in
        std::iter::once((base, "", Default::default())).chain(v.devices.iter().map(|d| (&d.symbol, d.tag.as_str(), d.position)))
    {
        if symbol.prims.is_empty() && symbol.pins.is_empty() {
            continue;
        }
        clip.symbol_defs.push(symbol.clone());
        clip.symbols.push(SymbolInst {
            id: clip.symbols.len() as u64 + 1,
            sym: symbol.key.clone(),
            tag: tag.into(),
            pos,
            // A terminal is numbered; its definition holds the number the file gives it.
            label: if symbol.func == crate::symbols::Func::Terminal { symbol.default_label.clone() } else { String::new() },
            pins: symbol.pins.iter().map(|p| p.label.clone()).collect(),
            ..Default::default()
        });
    }
    let c = &v.connections;
    for s in &c.interruptions {
        clip.symbols.push(SymbolInst { id: clip.symbols.len() as u64 + 1, ..s.clone() });
    }
    clip.junctions.clone_from(&c.junctions);
    clip.conn_defs.clone_from(&c.conn_defs);
    clip.structure_boxes.clone_from(&c.structure_boxes);
    Macro { name: v.symbol.name.clone(), category: "EPLAN".into(), description: v.description.clone(), clip, autoconnect: true, ..Default::default() }
}

/// The window macro ([`eplan_window`]) of a variant as a part stores it
/// (`Part::eplan_variants`), with the variant.
pub fn eplan_window_of(value: &serde_json::Value) -> Option<(crate::symlib::ema::Variant, Macro)> {
    if !value["devices"].is_array() && !value["connections"].is_object() {
        return None;
    }
    let v: crate::symlib::ema::Variant = serde::Deserialize::deserialize(value).ok()?;
    let m = eplan_window(&v)?;
    Some((v, m))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Macro {
    pub name: String,
    pub category: String,
    pub description: String,
    pub kind: MacroKind,
    pub clip: Clip,
    /// Page macros: description of the inserted page.
    pub page_description: String,
    pub value_sets: Vec<ValueSet>,
    /// Name of the variant held in `clip` (empty: [`FIRST_VARIANT`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant: String,
    /// The other variants.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<MacroVariant>,
    /// User defined property definitions the values of the clip use.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<crate::properties::PropDef>,
    /// Inserting it draws the automatic connections of its items (EPLAN window macros
    /// hold no wires).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub autoconnect: bool,
}

/// The macro library (stored with the application, like the parts database).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MacroLibrary {
    pub macros: Vec<Macro>,
}

impl MacroLibrary {
    /// A macro library file, or a file with a single macro. (Every object would parse
    /// as an empty library because of the defaults, so the key decides.)
    pub fn from_json(text: &str) -> Result<MacroLibrary, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if value.get("macros").is_some() {
            serde_json::from_value(value).map_err(|e| e.to_string())
        } else {
            serde_json::from_value::<Macro>(value).map(|m| MacroLibrary { macros: vec![m] }).map_err(|e| e.to_string())
        }
    }

    /// The library as the applications store it between sessions.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Adds a macro or replaces the one with the same name.
    pub fn upsert(&mut self, m: Macro) {
        match self.macros.iter_mut().find(|x| x.name == m.name) {
            Some(x) => *x = m,
            None => self.macros.push(m),
        }
        self.macros.sort_by(|a, b| natural_cmp(&a.category, &b.category).then_with(|| natural_cmp(&a.name, &b.name)));
    }

    /// Saves `m` as variant `variant` of the macro with its name: a new macro, or a
    /// new / replaced variant of an existing one. Returns whether the variant existed.
    pub fn upsert_variant(&mut self, mut m: Macro, variant: &str) -> bool {
        let variant = if variant.trim().is_empty() { FIRST_VARIANT } else { variant.trim() };
        match self.macros.iter_mut().find(|x| x.name == m.name) {
            Some(x) => {
                for d in std::mem::take(&mut m.properties) {
                    match x.properties.iter_mut().find(|e| e.key == d.key) {
                        Some(e) => *e = d,
                        None => x.properties.push(d),
                    }
                }
                x.set_variant(variant, m.description, m.clip, m.page_description)
            }
            None => {
                m.variant = if variant == FIRST_VARIANT { String::new() } else { variant.to_string() };
                self.upsert(m);
                false
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&Macro> {
        self.macros.iter().find(|m| m.name == name)
    }

    /// The macro `name` as variant `variant` (empty: its own); without a name the only
    /// macro of the library.
    pub fn pick(&self, name: Option<&str>, variant: &str) -> Result<Macro, String> {
        let m = match name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(name) => self.get(name).ok_or_else(|| tr_fmt!("No macro named {}", name))?,
            None if self.macros.len() == 1 => &self.macros[0],
            None => return Err(tr_fmt!("The library holds {} macros; name one", self.macros.len())),
        };
        m.with_variant(variant.trim()).ok_or_else(|| tr_fmt!("Macro {} has no variant {}", m.name, variant.trim()))
    }

    /// Removes the macro `name`, or only its further variant `variant`.
    pub fn remove(&mut self, name: &str, variant: &str) -> Result<(), String> {
        let i = self.macros.iter().position(|m| m.name == name).ok_or_else(|| tr_fmt!("No macro named {}", name))?;
        let variant = variant.trim();
        if variant.is_empty() {
            self.macros.remove(i);
            return Ok(());
        }
        let m = &mut self.macros[i];
        if variant == m.main_variant() {
            return Err(tr_fmt!("Variant {} is the macro itself; delete the macro instead", variant));
        }
        if m.remove_variant(variant) { Ok(()) } else { Err(tr_fmt!("Macro {} has no variant {}", name, variant)) }
    }

    /// Adds the macros of another library (same names are replaced). Returns the count.
    pub fn merge(&mut self, other: MacroLibrary) -> usize {
        let n = other.macros.len();
        for m in other.macros {
            self.upsert(m);
        }
        n
    }
}

pub fn scan(s: &str, out: &mut BTreeSet<String>) {
    let mut rest = s;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if end > 0 && after[..end].chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' ' || c == '.') => {
                out.insert(after[..end].to_string());
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
}

pub fn fill(s: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = s.to_string();
    for (k, v) in values {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Calls `f` with every tag a clip names through the setter of its holder (a symbol's device, the
/// cable of a wire, a connection definition and a cable definition), and sets what `f` made of it:
/// [`texts_mut`] leaves them out, so that no holder stays bound to the device or cable its text was.
fn each_named_tag(clip: &mut Clip, mut f: impl FnMut(&mut String)) {
    for s in &mut clip.symbols {
        let mut tag = s.tag.clone();
        f(&mut tag);
        s.set_tag(tag);
    }
    for w in &mut clip.wires {
        let mut tag = w.cable.clone();
        f(&mut tag);
        w.set_cable(tag);
    }
    for c in &mut clip.conn_defs {
        let mut tag = c.cable.clone();
        f(&mut tag);
        c.set_cable(tag);
    }
    for c in &mut clip.cable_defs {
        let mut tag = c.cable.clone();
        f(&mut tag);
        c.set_cable(tag);
    }
}

/// Every other text of a clip that may hold placeholders.
fn texts_mut(clip: &mut Clip) -> Vec<&mut String> {
    let mut v: Vec<&mut String> = Vec::new();
    for s in &mut clip.symbols {
        v.push(&mut s.label);
        v.push(&mut s.function_text);
        v.extend(s.values.values_mut());
        v.extend(s.pins.iter_mut());
    }
    for definition in clip.symbol_defs.iter_mut() {
        v.extend([&mut definition.letter,&mut definition.default_label,&mut definition.default_function_text]);
        v.extend(definition.default_values.values_mut());
        v.extend(definition.pins.iter_mut().map(|pin|&mut pin.label));
        for primitive in &mut definition.prims {
            match primitive {
                crate::symbols::Prim::Text {text,..}=>v.push(text),
                crate::symbols::Prim::PropertyBlock(block)=>{
                    v.extend(block.rows.iter_mut().filter_map(|row|match row {
                        crate::symbols::BlockRow::Text(text)=>Some(text),
                        _=>None,
                    }));
                }
                _=>{}
            }
        }
    }
    for w in &mut clip.wires {
        v.push(&mut w.color);
        v.push(&mut w.cross_section);
        v.push(&mut w.core);
    }
    for cable in &mut clip.cables {
        v.extend([&mut cable.tag,&mut cable.cable_type,&mut cable.cores,&mut cable.cross_section,
                  &mut cable.part,&mut cable.description]);
        v.extend(cable.values.values_mut());
    }
    for definition in &mut clip.conn_defs {
        v.push(&mut definition.core);
    }
    v.extend(clip.texts.iter_mut().map(|t| &mut t.text));
    for device in clip.devices.values_mut() {
        v.push(&mut device.description);
        v.extend(device.values.values_mut());
        v.extend(device.parts.iter_mut().map(|p| &mut p.number));
    }
    for part in &mut clip.parts {
        v.push(&mut part.number);
        v.push(&mut part.description);
    }
    v
}

impl Macro {
    /// Placeholders used in the macro, sorted.
    pub fn placeholders(&self) -> Vec<String> {
        let mut clip = self.clip.clone();
        let mut set = BTreeSet::new();
        for t in texts_mut(&mut clip) {
            scan(t, &mut set);
        }
        each_named_tag(&mut clip, |t| scan(t, &mut set));
        for tag in clip.devices.keys() {
            scan(tag, &mut set);
        }
        for (tag,numbers) in &clip.device_part_additions {
            scan(tag,&mut set);
            for number in numbers {scan(number,&mut set);}
        }
        scan(&self.page_description, &mut set);
        set.into_iter().collect()
    }

    /// The macro's items with the placeholders filled in (unknown ones stay).
    pub fn resolve(&self, values: &BTreeMap<String, String>) -> Clip {
        let mut clip = self.clip.clone();
        for t in texts_mut(&mut clip) {
            *t = fill(t, values);
        }
        each_named_tag(&mut clip, |t| *t = fill(t, values));
        clip.devices = clip.devices.into_iter().map(|(tag, data)| (fill(&tag, values), data)).collect();
        let labels = |v: Vec<String>| v.into_iter().map(|l| fill(&l, values)).collect();
        clip.strips = clip.strips.into_iter().map(|(tag, s)| (fill(&tag, values), crate::model::StripData {
            order: labels(s.order),
            jumpers: s.jumpers.into_iter().map(|(l, n)| (fill(&l, values), n)).collect(),
            levels: s.levels.into_iter().map(|(l, n)| (fill(&l, values), n)).collect(),
            ..s
        })).collect();
        clip.plugs = clip.plugs.into_iter().map(|(tag, p)| (fill(&tag, values), crate::model::plugs::PlugData { order: labels(p.order) })).collect();
        clip.plc_cards = clip.plc_cards.into_iter().map(|(tag, card)| (fill(&tag, values), card)).collect();
        clip.device_part_additions=clip.device_part_additions.into_iter().map(|(tag,numbers)|(fill(&tag,values),numbers.into_iter().map(|number|fill(&number,values)).collect())).collect();
        clip
    }

    /// Name of the variant held in the macro's own items.
    pub fn main_variant(&self) -> &str {
        if self.variant.is_empty() { FIRST_VARIANT } else { &self.variant }
    }

    /// All variant names, the macro's own first.
    pub fn variant_names(&self) -> Vec<String> {
        std::iter::once(self.main_variant().to_string()).chain(self.variants.iter().map(|v| v.name.clone())).collect()
    }

    /// The macro as variant `name` (its items, page and variant description); `None`
    /// if there is no such variant. An empty name is the macro's own variant.
    pub fn with_variant(&self, name: &str) -> Option<Macro> {
        if name.is_empty() || name == self.main_variant() {
            return Some(Macro { variants: Vec::new(), ..self.clone() });
        }
        let v = self.variants.iter().find(|v| v.name == name)?;
        Some(Macro {
            clip: v.clip.clone(),
            page_description: v.page_description.clone(),
            description: if v.description.is_empty() { self.description.clone() } else { v.description.clone() },
            variant: v.name.clone(),
            variants: Vec::new(),
            ..self.clone()
        })
    }

    /// Sets the items of a variant (adds it if new). Returns whether it existed.
    pub fn set_variant(&mut self, name: &str, description: String, clip: Clip, page_description: String) -> bool {
        if name == self.main_variant() {
            self.clip = clip;
            self.page_description = page_description;
            return true;
        }
        match self.variants.iter_mut().find(|v| v.name == name) {
            Some(v) => {
                v.clip = clip;
                v.page_description = page_description;
                v.description = description;
                true
            }
            None => {
                self.variants.push(MacroVariant { name: name.to_string(), description, clip, page_description });
                self.variants.sort_by(|a, b| natural_cmp(&a.name, &b.name));
                false
            }
        }
    }

    /// Removes a further variant (the macro's own variant stays).
    pub fn remove_variant(&mut self, name: &str) -> bool {
        let n = self.variants.len();
        self.variants.retain(|v| v.name != name);
        n != self.variants.len()
    }

    /// Number of symbols / wires / texts and graphics.
    pub fn summary(&self) -> String {
        let c = &self.clip;
        tr_fmt!("{} symbols, {} wires, {} texts / graphics", c.symbols.len(), c.wires.len(), c.texts.len() + c.shapes.len())
    }
}

impl Macro {
    /// Takes over the user defined definitions of `prj` whose keys the values of the
    /// clip use, so that inserting the macro into another project can bring them along.
    pub fn include_properties(&mut self, prj: &Project) {
        let used: BTreeSet<&str> = std::iter::once(&self.clip)
            .chain(self.variants.iter().map(|v| &v.clip))
            .flat_map(|clip| {
                clip.symbols
                    .iter()
                    .flat_map(|s| s.values.keys())
                    .chain(clip.devices.values().flat_map(|d| d.values.keys()))
                    .chain(clip.cables.iter().flat_map(|c| c.values.keys()))
                    .chain(clip.regions.iter().flat_map(|r| r.values.keys()))
            })
            .map(|k| crate::properties::split_key(k).0)
            .collect();
        let mut taken: Vec<&crate::properties::PropDef> = prj.property_db.properties.iter().filter(|d| used.contains(d.key.as_str())).collect();
        // The properties the formats of those read come along, and those the formats of
        // these read: the macro must compute the same values in the project it is put into.
        let mut at = 0;
        while at < taken.len() {
            for b in &taken[at].format.bindings {
                if let Some(d) = prj.property_db.properties.iter().find(|d| d.id == b.id && !b.id.is_none()) {
                    if !taken.iter().any(|t| t.id == d.id) {
                        taken.push(d);
                    }
                }
            }
            at += 1;
        }
        self.properties = taken.into_iter().cloned().collect();
    }
}

/// The definitions of a macro that `prj` does not have yet.
pub fn missing_properties(prj: &Project, m: &Macro) -> Vec<crate::properties::PropDef> {
    m.properties.iter().filter(|d| !prj.property_db.properties.iter().any(|x| x.key == d.key)).cloned().collect()
}

/// Takes the missing definitions of a macro over into the project. Returns the number
/// taken over.
pub fn accept_properties(prj: &mut Project, m: &Macro) -> usize {
    let mut properties = missing_properties(prj, m);
    // What the formats of the macro's definitions read, by key, before the ids change: ids
    // mean something only in the project the macro was made in.
    let bound = crate::properties::Library { properties: m.properties.clone(), ..Default::default() }.bound_formats();
    // Custom ids are per client: an id another definition of this project has must
    // not match it in the merge, so a fresh one is assigned instead.
    for d in &mut properties {
        if prj.property_db.properties.iter().any(|x| x.id == d.id) {
            d.id = crate::properties::PropId(0);
        }
    }
    let lib = crate::properties::Library { properties, ..Default::default() };
    crate::properties::merge_library_bound(prj, lib, bound)
}

/// Applies the project setting before a macro is inserted. With `interactive` and the
/// setting "ask" nothing is taken over and the missing definitions are returned, for
/// the front end to ask about ([`accept_properties`] after a yes); otherwise "ask"
/// takes them over like "always".
pub fn import_properties(prj: &mut Project, m: &Macro, interactive: bool) -> Vec<crate::properties::PropDef> {
    use crate::properties::AcceptProperties;
    match prj.accept_properties_from_macros {
        AcceptProperties::Never => {}
        AcceptProperties::Always => {
            accept_properties(prj, m);
        }
        AcceptProperties::Ask if interactive => return missing_properties(prj, m),
        AcceptProperties::Ask => {
            accept_properties(prj, m);
        }
    }
    Vec::new()
}

/// Window macro from the selected items of a page.
pub fn from_selection(page: &Page, sel: &BTreeSet<u64>, name: &str) -> Macro {
    Macro { name: name.into(), kind: MacroKind::Window, clip: ops::copy(page, sel), ..Default::default() }
}

/// Page macro from a complete page.
pub fn from_page(page: &Page, name: &str) -> Macro {
    let all = ops::all_ids(page).into_iter().collect();
    Macro {
        name: name.into(),
        kind: MacroKind::Page,
        clip: ops::copy(page, &all),
        page_description: page.description.clone(),
        description: page.description.clone(),
        ..Default::default()
    }
}

/// A macro of page `page_i` with the project data it needs in another project (symbol
/// definitions, device assignments, cables, parts), as the editor saves it: the items
/// `items` (device boxes with their points) as a window macro, the whole page as a
/// page macro (`None`).
pub fn capture(prj: &Project, page_i: usize, items: Option<&BTreeSet<u64>>, name: &str) -> Result<Macro, String> {
    let page = &prj.pages[page_i];
    let mut m = match items {
        None => from_page(page, name),
        Some(items) => {
            if items.is_empty() {
                return Err(tr_fmt!("No items to save in {}", page.name));
            }
            let all: BTreeSet<u64> = ops::all_ids(page).into_iter().collect();
            if let Some(id) = items.iter().find(|id| !all.contains(id)) {
                return Err(tr_fmt!("No item with id {}", id));
            }
            from_selection(page, &crate::device_boxes::with_points(prj, page_i, items), name)
        }
    };
    m.clip.include_project_data(prj);
    m.include_properties(prj);
    Ok(m)
}

/// Inserts a page macro as a new schematic page after page `after`, in the structure
/// of the macro's page. Returns the index of the new page.
pub fn insert_page(prj: &mut Project, after: usize, m: &Macro, values: &BTreeMap<String, String>) -> usize {
    let clip = m.resolve(values);
    let at = (after + 1).min(prj.pages.len());
    let id = prj.new_id();
    let mut page = Page::new(id, &ops::next_page_name(prj, at), &fill(&m.page_description, values), PageKind::Schematic);
    clip.structure().apply_to(&mut page);
    ops::insert_page(prj, at, page);
    // Items keep their position on the page.
    let origin = clip.bounds().min;
    ops::paste(prj, at, &clip, origin);
    at
}
