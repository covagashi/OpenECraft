//! An `.epr` file as a project: plants become functions (`=`), sheets pages, the
//! symbols of the file project symbols with their drawing and connection points.

mod rooms;

use super::file::{self, end, kind, object, sheet, File, Placed, Plant, Pt, Sheet, Symbol, TitleBlock};
use super::symbol::{self, mm, Drawn};
use super::{Import, Options};
use crate::frame::{Labels, Paper, PlotFrame};
use crate::geom::{p, P};
use crate::model::document::Document;
use crate::model::forms::{Form, FormItem, Show};
use crate::model::structure::Aspect;
use crate::model::symlib::{UserPin, UserSymbol};
use crate::model::*;
use crate::structure;
use crate::symbols::{Anchor, ContactKind, FieldKind, Func, Prim};
use crate::symlib;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_parts::{Part, PartRef, Shared};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Library of the symbols of an import.
const LIBRARY: &str = "Elektroplanung";
const TERMINAL: &str = "user:epr_terminal";
const BUSBAR: &str = "user:epr_busbar";
const REFERENCE: &str = "user:epr_reference";
const NOTE: &str = "user:epr_note";
/// Radius of the circle of a terminal: the wires end on it.
const TERMINAL_R: f32 = 0.8;
/// The border of the pages and the strip of the column numbers inside it, in mm.
const MARGIN: f32 = 5.0;
const STRIP: f32 = 5.0;
/// How far a drawing may reach over the drawing area before it counts as too large.
const SLACK: f32 = 3.0;
/// How far a wire end may be from what it names to be led there: the names of a
/// file are not always up to date.
const REACH: f32 = 2.0;
/// What an installation plan page keeps free around its plan, across and down, in mm.
const PLAN_ROOM: (f32, f32) = (22.0, 28.0);
/// Points per millimetre.
const PT: f32 = 25.4 / 72.0;
/// Width of a letter of a tag for its height, to place tags that end at a point.
const LETTER: f32 = 0.6;
const TAG_SIZE: f32 = 2.5;
const VALUE_SIZE: f32 = 2.0;

/// What kind of function the symbols of the old library with this name are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Coil,
    Contact(ContactKind),
    Other,
}

/// The symbols of the library of the old program whose function has a counterpart
/// here; all others are main functions of their device.
const CLASSES: [(&str, Class); 5] = [
    ("Relais", Class::Coil),
    ("Schließer", Class::Contact(ContactKind::No)),
    ("Öffner", Class::Contact(ContactKind::Nc)),
    ("Wechsler", Class::Contact(ContactKind::Changeover)),
    ("Leistungskontakt", Class::Contact(ContactKind::MainNo)),
];

fn class(name: &str) -> Class {
    CLASSES.iter().find(|(n, _)| *n == name).map_or(Class::Other, |(_, c)| *c)
}

/// What a placed symbol is for the device of its tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Role {
    Main,
    /// A contact of a device whose main function is placed elsewhere.
    Contact,
    /// A further function of the device.
    Extra,
    /// A symbol without connection points of a device that is drawn elsewhere.
    View,
    /// No tag: a drawing.
    Graphic,
}

/// How a symbol of the file is drawn for a placed symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Variant {
    symbol: u64,
    variant: i32,
    options: u32,
    alternative: i32,
}

impl Variant {
    fn of(pl: &Placed) -> Variant {
        Variant { symbol: pl.symbol, variant: pl.variant, options: pl.options, alternative: pl.alternative }
    }
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c if c.is_ascii_alphanumeric() => out.push(c),
            _ if !out.ends_with('_') => out.push('_'),
            _ => {}
        }
    }
    out.trim_matches('_').to_string()
}

/// The identifying letters of a tag or of the template of one (`-F%C`: `F`).
fn letters(template: &str) -> String {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '%' => {
                chars.next();
            }
            c if c.is_alphabetic() => out.push(c),
            _ if !out.is_empty() => break,
            _ => {}
        }
    }
    out
}

/// The tag of a placed symbol: `%C` in it stands for its counter, `%P` for the
/// location of the sheet.
fn tag_of(pl: &Placed, sh: &Sheet) -> String {
    let location = sh.location.trim().trim_start_matches('+');
    let mut tag = pl.tag.replace("%C", &pl.counter.max(0).to_string()).replace("%P", location);
    // Other placeholders are not known.
    while let Some(i) = tag.find('%') {
        let end = tag[i..].char_indices().nth(2).map_or(tag.len(), |(n, _)| i + n);
        tag.replace_range(i..end, "");
    }
    let tag = tag.trim().trim_end_matches('+');
    if tag.is_empty() || tag.starts_with(['-', '=', '+']) { tag.to_string() } else { format!("-{tag}") }
}

/// Rotation and mirroring here for a symbol the old program first turned by `turns`
/// quarter turns and then mirrored.
fn orientation(turns: u8, mirror_x: bool, mirror_y: bool) -> (u8, bool) {
    match (mirror_x, mirror_y) {
        (false, false) => (turns % 4, false),
        (true, false) => ((4 - turns % 4) % 4, true),
        (false, true) => ((6 - turns % 4) % 4, true),
        (true, true) => ((turns + 2) % 4, false),
    }
}

/// The designation of a plant for the pages: `=HV1 Hauptverteilung` gives `HV1`.
fn designation(plant: &Plant) -> String {
    let clean = |t: &str| t.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.')).collect::<String>();
    if let Some(rest) = plant.name.strip_prefix('=') {
        return clean(rest.split_whitespace().next().unwrap_or(""));
    }
    if !plant.short.trim().is_empty() {
        return clean(plant.short.trim().trim_start_matches('='));
    }
    let mut words = plant.name.split_whitespace();
    let mut out = clean(words.next().unwrap_or(""));
    if let Some(n) = words.next().filter(|w| w.chars().all(|c| c.is_ascii_digit())) {
        out.push_str(n);
    }
    out
}

/// Width and height of a JPEG picture in pixels.
fn jpeg_size(data: &[u8]) -> Option<[u32; 2]> {
    let mut i = 2;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            return None;
        }
        let marker = data[i + 1];
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
            let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
            return Some([w, h]);
        }
        i += 2 + len;
    }
    None
}

fn cross_section(hundredths: i32) -> String {
    if hundredths <= 0 {
        return String::new();
    }
    let text = format!("{:.2}", hundredths as f32 / 100.0);
    format!("{} mm²", text.trim_end_matches('0').trim_end_matches('.'))
}

fn helper(key: &str, name: &str, func: Func, prims: Vec<Prim>, pins: Vec<P>) -> UserSymbol {
    UserSymbol {
        key: key.into(),
        name: name.into(),
        library: LIBRARY.into(),
        letter: if func == Func::Terminal { "X".into() } else { String::new() },
        func,
        show_tag: false,
        show_pin_labels: false,
        prims,
        bridges: if pins.len() == 2 { vec![(0, 1)] } else { Vec::new() },
        // A reference also joins a wire that passes through its point.
        pins: pins.iter().map(|&pos| UserPin { pos, internal: func == Func::Interruption, ..Default::default() }).collect(),
        ..Default::default()
    }
}

/// The symbols that stand for terminals, busbars and references of the old program.
fn helper_symbol(key: &str) -> UserSymbol {
    let field = |kind, x: f32, y: f32, size, anchor| Prim::Field { kind, pos: p(x, y), size, anchor, angle: None };
    let arrow = || Prim::Poly { pts: vec![p(0.0, -1.2), p(2.4, 0.0), p(0.0, 1.2)], closed: true, fill: false };
    match key {
        TERMINAL => helper(
            key,
            tr("Terminal"),
            Func::Terminal,
            vec![
                Prim::Circle { c: p(0.0, 0.0), r: TERMINAL_R, fill: false, color: None },
                field(FieldKind::Tag, -1.4, 0.0, 2.0, Anchor::Right),
                field(FieldKind::Label, 1.4, 0.0, 2.0, Anchor::Left),
            ],
            vec![p(0.0, -TERMINAL_R), p(0.0, TERMINAL_R)],
        ),
        BUSBAR => helper(key, tr("Busbar"), Func::Potential, vec![field(FieldKind::Label, 0.0, -1.6, 2.5, Anchor::Left)], vec![p(0.0, 0.0)]),
        REFERENCE => helper(key, tr("Reference to another page"), Func::Interruption, vec![arrow(), field(FieldKind::Label, 3.2, 0.0, 2.2, Anchor::Left)], vec![p(0.0, 0.0)]),
        _ => helper(key, tr("Reference to another page"), Func::Graphic, vec![arrow(), field(FieldKind::Label, 3.2, 0.0, 2.2, Anchor::Left)], Vec::new()),
    }
}

/// How the drawing of a sheet lies on its page: scaled about a point and moved.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    factor: f32,
    about: P,
    moved: P,
}

impl View {
    const SAME: View = View { factor: 1.0, about: P { x: 0.0, y: 0.0 }, moved: P { x: 0.0, y: 0.0 } };

    fn at(self, q: Pt) -> P {
        self.of(mm(q))
    }

    fn of(self, q: P) -> P {
        self.about + (q - self.about) * self.factor + self.moved
    }

    /// The view that brings the drawing `min`..`max` into the area `a`..`b`.
    fn fit((min, max): (P, P), (a, b): (P, P)) -> View {
        let part = |have: f32, want: f32| if have > want && have > 0.0 { want / have } else { 1.0 };
        let factor = part(max.x - min.x, b.x - a.x).min(part(max.y - min.y, b.y - a.y));
        let scaled = View { factor, about: a, moved: p(0.0, 0.0) };
        let (min, max) = (scaled.of(min), scaled.of(max));
        let back = |low: f32, high: f32, from: f32, to: f32| if low < from { from - low } else if high > to { to - high } else { 0.0 };
        View { moved: p(back(min.x, max.x, a.x, b.x), back(min.y, max.y, a.y, b.y)), ..scaled }
    }
}

/// A reference that continues a wire, to find the one it continues on.
struct Reference {
    /// Plant, sheet and id of the object.
    at: (usize, usize, u64),
    /// Plant and sheet it points to.
    target: Option<(usize, usize)>,
    pos: Pt,
    text: String,
    column: i32,
    /// Its sheet and current path as the old program writes them: `2.1`.
    place: String,
}

/// What the title block of the old program shows for a placeholder.
const TITLE_FIELDS: [(&str, &str); 16] = [
    ("%Projekt", "{project}"),
    ("%Erstellt", "{prop:Created}"),
    ("%Geändert", "{date}"),
    ("%Datum", "{date}"),
    ("%Name", "{page.description}"),
    ("%Von", "{creator}"),
    ("%Seite", "{page.name}"),
    ("%Anzahl", "{sheets}"),
    ("%Max", "{sheets}"),
    ("%Status", "{rev.status}"),
    ("%Ort", "{page.location}"),
    ("%ZNR", "{prop:page.drawing_number}"),
    ("%Next", "{prop:page.next_local_name}"),
    ("%Prev", "{prop:page.previous_local_name}"),
    ("%Owner", "{prop:project.end_customer}"),
    ("%Kunde", "{prop:project.customer}"),
];
/// Height of a title block that does not say its own, in mm.
const TITLE_HEIGHT: f32 = 15.0;
/// Font size of a text of a title block for the height of its line: letters four
/// fifths of the line high.
const TITLE_FILL: f32 = 0.64;
/// What a text of a title block keeps free to the sides of its rectangle, in mm: forms
/// measure a text by the letters the exports draw, the font of the editor is up to a
/// few hundredths wider.
const TITLE_PAD: f32 = 0.8;
const TITLE_LINE: f32 = 0.25;

/// A text of a title block with the placeholders of this program; `plant` is what
/// the name of the plant is shown as.
fn title_text(text: &str, plant: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        if c == '%' {
            if let Some(tail) = rest.strip_prefix("%Anlage") {
                out.push_str(plant);
                rest = tail;
                continue;
            }
            if let Some((name, value)) = TITLE_FIELDS.iter().find(|(name, _)| rest.starts_with(name)) {
                out.push_str(value);
                rest = &rest[name.len()..];
                continue;
            }
            // A placeholder that has no counterpart shows nothing.
            let word = rest[1..].chars().take_while(|c| c.is_alphanumeric()).map(char::len_utf8).sum::<usize>();
            rest = &rest[1 + word..];
            continue;
        }
        match c {
            '{' => out.push_str("{{"),
            '}' => out.push_str("}}"),
            _ => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// A day counted from 1899-12-30 as `2026-11-28`; nothing for no day.
fn date(days: f64) -> String {
    if !days.is_finite() || days < 1.0 {
        return String::new();
    }
    let z = days.floor() as i64 - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Width and height of the paper of a sheet in mm, as it is drawn.
fn paper(plant: &Plant, sh: &Sheet) -> (f32, f32) {
    let (w, h) = if plant.paper.0 > 0 && plant.paper.1 > 0 { (plant.paper.0.min(plant.paper.1), plant.paper.0.max(plant.paper.1)) } else { (2100, 2970) };
    let (w, h) = (w as f32 / 10.0, h as f32 / 10.0);
    if sh.portrait { (w, h) } else { (h, w) }
}

/// The current path of a sheet a point lies in, as the old program numbers them.
fn column(plant: &Plant, sh: &Sheet, x: i32) -> i32 {
    let columns = if sh.paths > 0 { sh.paths } else { plant.paths }.max(1);
    let (left, right) = (MARGIN + STRIP, paper(plant, sh).0 - MARGIN);
    let n = ((x as f32 / 10.0 - left) / (right - left) * columns as f32).floor() as i32;
    n.clamp(0, columns - 1) + i32::from(!plant.zero_based)
}

/// The points a primitive of a symbol reaches.
fn reach(prim: &Prim) -> Vec<P> {
    match prim {
        Prim::Line { a, b, .. } => vec![*a, *b],
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.clone(),
        Prim::Circle { c, r, .. } => vec![*c - p(*r, *r), *c + p(*r, *r)],
        Prim::Text { pos, .. } => vec![*pos],
        _ => Vec::new(),
    }
}

/// What a tag belongs to: the plant, the location of the sheet and the tag.
type Device<'a> = (usize, &'a str, String);
/// A placed symbol of a tag: its rank for the main function, its id, its class and
/// whether it has connection points.
type Use = (u8, u64, Class, bool);

struct Converter<'a> {
    file: &'a File,
    prj: Project,
    symbols: HashMap<u64, &'a Symbol>,
    drawn: HashMap<Variant, Drawn>,
    /// Key of the project symbol of a variant in a role.
    keys: HashMap<(Variant, Role), String>,
    /// Role of the placed symbols by their id.
    roles: HashMap<u64, Role>,
    helpers: BTreeSet<&'static str>,
    /// The function (=) of the pages of each plant.
    functions: Vec<String>,
    /// The name of the references that continue a wire, by plant, sheet and object.
    labels: HashMap<(usize, usize, u64), String>,
    /// References joined by their order, and those that found no other end.
    by_order: usize,
    unpaired: usize,
    options: Options,
    /// How the sheet that is converted lies on its page.
    view: View,
    /// Sheets whose drawing is larger than the drawing area.
    oversized: usize,
    /// Terminals of a strip that were seen: their number gives the level of the next.
    terminals: HashMap<(String, i32), u8>,
    skipped: Vec<String>,
    parameters: bool,
    unknown: usize,
    levels: bool,
    /// The floor plans among the sheets, by plant and sheet.
    plans: BTreeMap<(usize, usize), rooms::FloorPlan>,
    /// The building of a plant and where its floor plan starts on the paper.
    buildings: HashMap<usize, (usize, [f32; 2])>,
    /// Rooms whose slanted walls were replaced by corners.
    squared: usize,
    /// Rooms, doors and devices of floor plans that found no place in the layout.
    lost: usize,
    /// The symbols a device connection box stands for in the rooms.
    boxes: BTreeSet<String>,
}

impl<'a> Converter<'a> {
    fn new(file: &'a File, options: Options) -> Converter<'a> {
        let mut prj = Project::default();
        prj.pages.clear();
        Converter {
            file,
            prj,
            symbols: file.symbols.iter().map(|s| (s.id, s)).collect(),
            drawn: HashMap::new(),
            keys: HashMap::new(),
            roles: HashMap::new(),
            helpers: BTreeSet::new(),
            functions: Vec::new(),
            labels: HashMap::new(),
            by_order: 0,
            unpaired: 0,
            options,
            view: View::SAME,
            oversized: 0,
            terminals: HashMap::new(),
            skipped: Vec::new(),
            parameters: false,
            unknown: 0,
            levels: false,
            plans: BTreeMap::new(),
            buildings: HashMap::new(),
            squared: 0,
            lost: 0,
            boxes: BTreeSet::new(),
        }
    }

    fn drawn(&mut self, v: Variant) -> Option<&Drawn> {
        let (sym, pens) = (*self.symbols.get(&v.symbol)?, &self.file.pens);
        Some(self.drawn.entry(v).or_insert_with(|| symbol::draw(sym, v.variant, v.options, v.alternative, pens)))
    }

    /// One main function for every tag: a coil before other symbols with connection
    /// points before contacts; the further symbols of the tag are its contacts,
    /// further functions and views.
    fn assign_roles(&mut self) {
        let file = self.file;
        let mut devices: BTreeMap<Device, Vec<Use>> = BTreeMap::new();
        for (pi, plant) in file.plants.iter().enumerate() {
            // The symbols of a floor plan are devices of its rooms, not of a page.
            for (si, sh) in plant.sheets.iter().enumerate() {
                if self.plans.contains_key(&(pi, si)) {
                    continue;
                }
                for pl in &sh.placed {
                    let Some(sym) = self.symbols.get(&pl.symbol).copied() else { continue };
                    let tag = tag_of(pl, sh);
                    if tag.is_empty() {
                        self.roles.insert(pl.id, Role::Graphic);
                        continue;
                    }
                    let pins = self.drawn(Variant::of(pl)).is_some_and(|d| !d.pins.is_empty());
                    let class = class(&sym.name);
                    let rank = match (class, pins) {
                        (_, false) => 3,
                        (Class::Coil, _) => 0,
                        (Class::Other, _) => 1,
                        (Class::Contact(_), _) => 2,
                    };
                    devices.entry((pi, sh.location.as_str(), tag)).or_default().push((rank, pl.id, class, pins));
                }
            }
        }
        for uses in devices.values() {
            let main = uses.iter().min_by_key(|u| u.0).map(|u| u.1);
            for (_, id, class, pins) in uses {
                let role = match class {
                    _ if Some(*id) == main => Role::Main,
                    _ if !pins => Role::View,
                    Class::Contact(_) => Role::Contact,
                    _ => Role::Extra,
                };
                self.roles.insert(*id, role);
            }
        }
    }

    /// The project symbol of a placed symbol, added to the project when it is new.
    fn symbol_key(&mut self, pl: &Placed, role: Role) -> Option<String> {
        let v = Variant::of(pl);
        if let Some(key) = self.keys.get(&(v, role)) {
            return Some(key.clone());
        }
        let sym = *self.symbols.get(&v.symbol)?;
        let drawn = self.drawn(v)?.clone();
        self.parameters |= drawn.parameters;
        self.unknown += drawn.unknown;
        let variant = usize::try_from(v.variant).ok().filter(|i| *i > 0).and_then(|i| sym.variants.get(i)).cloned().unwrap_or_default();
        let options: Vec<&str> = sym.options.iter().filter(|(bit, _)| v.options & bit != 0).map(|(_, n)| n.as_str()).collect();
        let mut name = sym.name.clone();
        let mut key = format!("user:epr_{}", slug(&sym.name));
        for part in std::iter::once(variant.as_str()).chain(options.iter().copied()).filter(|t| !t.is_empty()) {
            name = format!("{name}, {part}");
            key = format!("{key}_{}", slug(part));
        }
        if v.alternative > 0 {
            key = format!("{key}_t{}", v.alternative);
        }
        let (func, suffix) = match (role, class(&sym.name)) {
            (Role::Graphic, _) => (Func::Graphic, "_drawing"),
            (Role::View, _) => (Func::Overview, "_view"),
            (Role::Contact, Class::Contact(kind)) => (Func::Aux(kind), "_contact"),
            (Role::Extra, _) | (Role::Contact, _) => (Func::Auxiliary, "_function"),
            (Role::Main, Class::Coil) => (Func::Main { mirror: true }, ""),
            (Role::Main, _) => (Func::Main { mirror: false }, ""),
        };
        key.push_str(suffix);
        let mut unique = key.clone();
        let mut n = 2;
        while self.prj.symbols.iter().any(|s| s.key == unique) {
            unique = format!("{key}_{n}");
            n += 1;
        }
        let letter = Some(letters(&sym.template)).filter(|l| !l.is_empty()).unwrap_or_else(|| letters(&pl.tag));
        self.prj.symbols.push(UserSymbol {
            key: unique.clone(),
            source_data: Some(Shared::new(json!({ "epr": { "symbol": sym.name, "variant": variant, "options": options } }))),
            name,
            library: LIBRARY.into(),
            letter,
            func,
            show_tag: func.has_tag(),
            show_pin_labels: false,
            prims: drawn.prims,
            pins: drawn.pins.iter().map(|q| UserPin { pos: q.pos, label: q.name.clone(), internal: false }).collect(),
            ..Default::default()
        });
        self.keys.insert((v, role), unique.clone());
        Some(unique)
    }

    fn helper(&mut self, key: &'static str) -> String {
        if self.helpers.insert(key) {
            self.prj.symbols.push(helper_symbol(key));
        }
        key.to_string()
    }

    /// The plot frame of a sheet, with the title block of the file as its form.
    fn frame(&mut self, pi: usize, sh: &Sheet) -> String {
        let plant = &self.file.plants[pi];
        let columns = if sh.paths > 0 { sh.paths } else { plant.paths }.clamp(1, 40) as usize;
        let a3 = plant.paper.0.max(plant.paper.1) >= 4000;
        let name = match (a3, sh.portrait) {
            (false, true) => tr_fmt!("Imported A4 portrait, {} columns", columns),
            (false, false) => tr_fmt!("Imported A4 landscape, {} columns", columns),
            (true, true) => tr_fmt!("Imported A3 portrait, {} columns", columns),
            (true, false) => tr_fmt!("Imported A3 landscape, {} columns", columns),
        };
        // A plant with a title block of its own has frames of its own.
        let name = if plant.title.is_some() { format!("{name}, ={}", self.functions[pi]) } else { name };
        if !self.prj.forms.frames.iter().any(|f| f.name == name) {
            let mut frame = PlotFrame {
                name: name.clone(),
                paper: if a3 { Paper::A3 } else { Paper::A4 },
                landscape: !sh.portrait,
                margin: MARGIN,
                strip: STRIP,
                columns,
                rows: 1,
                column_labels: if plant.zero_based { Labels::ZeroBasedNumbers } else { Labels::Numbers },
                ..Default::default()
            };
            if let Some(title) = plant.title.as_ref().or(self.file.title.as_ref()) {
                let form = self.title_form(title, &name, frame.title_scale(), frame.border().width());
                self.prj.forms.title_blocks.push(form);
                frame.title_block = name.clone();
            }
            self.prj.forms.frames.push(frame);
        }
        name
    }

    /// The title block of the file as a form: it is drawn `scale` times as large as
    /// the form says and `width` mm wide, at the bottom of the area of title blocks.
    fn title_form(&self, title: &TitleBlock, name: &str, scale: f32, width: f32) -> Form {
        let height = if title.height > 0 { title.height as f32 / 10.0 } else { TITLE_HEIGHT };
        let at = |q: Pt| p(q.0 as f32 / 10_000.0 * width / scale, crate::frame::TITLE_H - (1.0 - q.1 as f32 / 10_000.0) * height / scale);
        // One plant: its name; several: the description of the function of the page.
        let plant = match self.file.plants.as_slice() {
            [only] => title_text(only.name.trim(), ""),
            _ => "{page.function.description}".to_string(),
        };
        let pad = TITLE_PAD / scale;
        let mut items = Vec::new();
        for r in &title.records {
            match r.kind {
                kind::LINE => items.push(FormItem::Line { a: at(r.pts[0]), b: at(r.pts[1]), width: TITLE_LINE, color: None, dashed: false, show: Show::default() }),
                kind::SYMBOL_TEXT => {
                    let Some(text) = usize::try_from(r.text - 1).ok().and_then(|i| title.texts.get(i)) else { continue };
                    let text = title_text(text, &plant);
                    // A rectangle that reaches over the block ends at its edge: the text
                    // stays inside the lines.
                    let inside = |q: Pt| (q.0.clamp(0, 10_000), q.1.clamp(0, 10_000));
                    let (a, b) = (at(inside(r.pts[0])), at(inside(r.pts[1])));
                    // The rectangle of a text is divided into its lines: one line lies in
                    // its middle, a text that keeps lines free for a long value starts in
                    // the first of them. Forms draw a text about the middle of its line.
                    let rows = text.split('\n').count().max(1) as f32;
                    let line = (b.y - a.y).abs() / rows;
                    let size = line * TITLE_FILL;
                    if text.trim().is_empty() || size <= 0.0 {
                        continue;
                    }
                    let anchor = symbol::anchor(r.align);
                    let x = match anchor {
                        Anchor::Left => a.x.min(b.x) + pad,
                        Anchor::Center => (a.x + b.x) / 2.0,
                        Anchor::Right => a.x.max(b.x) - pad,
                    };
                    items.push(FormItem::Text {
                        pos: p(x, a.y.min(b.y) + line / 2.0),
                        text: text.trim_end().to_string(),
                        size,
                        anchor,
                        label: false,
                        max_width: ((b.x - a.x).abs() - 2.0 * pad).max(0.0),
                        width_factor: 1.0,
                        bold: false,
                        italic: false,
                        angle: 0.0,
                        color: None,
                        show: Show::default(),
                    });
                }
                kind::PICTURE => items.push(FormItem::Image { a: at(r.pts[0]), b: at(r.pts[1]), picture: None, show: Show::default() }),
                _ => {}
            }
        }
        Form { name: name.to_string(), items }
    }

    /// The area a sheet is drawn in: inside the border and the column numbers, above
    /// the title block.
    fn area(&self, pi: usize, sh: &Sheet) -> (P, P) {
        let plant = &self.file.plants[pi];
        let (w, h) = paper(plant, sh);
        let title = match plant.title.as_ref().or(self.file.title.as_ref()) {
            Some(t) if t.height > 0 => t.height as f32 / 10.0,
            Some(_) => TITLE_HEIGHT,
            None => crate::frame::TITLE_H * ((w - 2.0 * MARGIN) / crate::frame::TITLE_W).min(1.0),
        };
        (p(MARGIN + STRIP, MARGIN + STRIP), p(w - MARGIN, h - MARGIN - title))
    }

    /// What the drawing of a sheet reaches, in mm on its paper.
    fn bounds(&mut self, sh: &Sheet) -> Option<(P, P)> {
        let mut pts: Vec<P> = sh.wires.iter().flat_map(|w| &w.points).map(|q| mm(*q)).collect();
        // A contact mirror lies below its coil, wherever the file puts it.
        for o in sh.objects.iter().filter(|o| o.kind != object::CONTACT_MIRROR) {
            pts.push(mm(o.pos));
            if o.kind == object::BUSBAR {
                pts.push(mm((o.pos.0 + o.length.max(0), o.pos.1)));
            }
        }
        for d in &sh.drawings {
            let n = match d.record.kind {
                kind::CURVE | kind::QUAD => 4,
                kind::TRIANGLE => 3,
                _ => 2,
            };
            pts.extend(d.record.pts[..n].iter().map(|q| mm(*q)));
        }
        for pl in &sh.placed {
            let pos = mm(pl.pos);
            let (rot, mirror) = orientation(pl.turns, pl.mirror_x, pl.mirror_y);
            let scale = if pl.scale.is_finite() && pl.scale > 0.0 { pl.scale } else { 1.0 };
            pts.push(pos);
            if let Some(d) = self.drawn(Variant::of(pl)) {
                let local = d.pins.iter().map(|q| q.pos).chain(d.prims.iter().flat_map(reach));
                pts.extend(local.map(|q| pos + (q * scale).transform(rot, mirror)));
            }
        }
        let first = *pts.first()?;
        Some(pts.iter().fold((first, first), |(min, max), q| (p(min.x.min(q.x), min.y.min(q.y)), p(max.x.max(q.x), max.y.max(q.y)))))
    }

    /// The drawing of a sheet and the drawing area of its page when the drawing
    /// reaches over the area.
    fn overflow(&mut self, pi: usize, sh: &Sheet) -> Option<((P, P), (P, P))> {
        let (a, b) = self.area(pi, sh);
        let (min, max) = self.bounds(sh)?;
        (min.x < a.x - SLACK || min.y < a.y - SLACK || max.x > b.x + SLACK || max.y > b.y + SLACK).then_some(((min, max), (a, b)))
    }

    /// The references that continue a wire get the name of the reference they continue
    /// on: the one of the sheet they point to that points back. The file does not name
    /// it; the text of a reference names the current path of the other one, and
    /// without that the references of two sheets are joined in their order.
    fn pair_references(&mut self) {
        let file = self.file;
        let mut refs: Vec<Reference> = Vec::new();
        for (pi, plant) in file.plants.iter().enumerate() {
            for (si, sh) in plant.sheets.iter().enumerate().filter(|(_, s)| s.kind == sheet::SCHEMATIC) {
                for o in sh.objects.iter().filter(|o| o.kind == object::REFERENCE) {
                    let pos = mm(o.pos);
                    let named = sh.wires.iter().flat_map(|w| w.ends).any(|e| e.kind == end::REFERENCE && e.id == o.id);
                    let touched = sh.wires.iter().flat_map(|w| w.points.windows(2)).any(|s| crate::geom::dist_to_segment(pos, mm(s[0]), mm(s[1])) < 0.01);
                    // A busbar is a conductor too.
                    let on_bar = sh.objects.iter().filter(|b| b.kind == object::BUSBAR).any(|b| crate::geom::dist_to_segment(pos, mm(b.pos), mm((b.pos.0 + b.length.max(0), b.pos.1))) < 0.01);
                    if !named && !touched && !on_bar {
                        continue;
                    }
                    let to = file.plants.iter().position(|a| a.id == o.target).unwrap_or(pi);
                    let target = file.plants[to].sheets.iter().position(|s| s.id == o.target_sheet).map(|s| (to, s));
                    let plant_name = file.plants.iter().position(|a| a.id == o.target).map(|i| format!("={}", self.functions[i]));
                    let text = o.text.replace("%O", plant_name.as_deref().unwrap_or("")).trim().to_string();
                    let column = column(plant, sh, o.pos.0);
                    refs.push(Reference { at: (pi, si, o.id), target, pos: o.pos, text, column, place: format!("{}.{column}", sh.number) });
                }
            }
        }
        // The current path a text names: the number behind its last dot or slash.
        let hint = |r: &Reference| r.text.rsplit(['.', '/']).next().filter(|_| r.text.contains(['.', '/'])).and_then(|n| n.trim().parse::<i32>().ok());
        let points_back = |r: &Reference, other: &Reference| r.target == Some((other.at.0, other.at.1)) && other.target == Some((r.at.0, r.at.1)) && r.at != other.at;
        let mut partner: Vec<Option<usize>> = vec![None; refs.len()];
        // By the texts: each names the current path of the other; then those where only
        // one of the two has such a text.
        for both in [true, false] {
            for i in 0..refs.len() {
                if partner[i].is_some() {
                    continue;
                }
                let back = |j: usize| if both { hint(&refs[j]) == Some(refs[i].column) } else { hint(&refs[j]).is_none() };
                let fits = |j: usize| points_back(&refs[i], &refs[j]) && hint(&refs[i]) == Some(refs[j].column) && back(j);
                let found: Vec<usize> = (0..refs.len()).filter(|j| partner[*j].is_none() && fits(*j)).collect();
                if let [j] = found[..] {
                    partner[i] = Some(j);
                    partner[j] = Some(i);
                }
            }
        }
        // By their order from the top, where two sheets have as many for each other.
        for i in 0..refs.len() {
            if partner[i].is_some() {
                continue;
            }
            let Some(to) = refs[i].target else { continue };
            let here = (refs[i].at.0, refs[i].at.1);
            let order = |list: &mut Vec<usize>| list.sort_by_key(|k| (refs[*k].pos.1, refs[*k].pos.0));
            let mut from: Vec<usize> = (0..refs.len()).filter(|k| partner[*k].is_none() && (refs[*k].at.0, refs[*k].at.1) == here && refs[*k].target == Some(to)).collect();
            let mut back: Vec<usize> = (0..refs.len()).filter(|k| partner[*k].is_none() && (refs[*k].at.0, refs[*k].at.1) == to && refs[*k].target == Some(here)).collect();
            order(&mut from);
            order(&mut back);
            let pairs: Vec<(usize, usize)> = if here == to {
                // References of one sheet to itself: two by two.
                if from.len().is_multiple_of(2) { from.chunks(2).map(|c| (c[0], c[1])).collect() } else { Vec::new() }
            } else if from.len() == back.len() {
                from.into_iter().zip(back).collect()
            } else {
                Vec::new()
            };
            for (a, b) in pairs {
                partner[a] = Some(b);
                partner[b] = Some(a);
                self.by_order += 1;
            }
        }
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut unique = |name: String| {
            let n = used.entry(name.clone()).or_insert(0);
            *n += 1;
            if *n > 1 { format!("{name} ({n})") } else { name }
        };
        for i in 0..refs.len() {
            if self.labels.contains_key(&refs[i].at) {
                continue;
            }
            match partner[i] {
                Some(j) => {
                    // The text of a reference says where the wire goes on; without a
                    // text that is the place of the other one.
                    let goes_to = |a: usize, b: usize| if refs[a].text.is_empty() { refs[b].place.as_str() } else { refs[a].text.as_str() };
                    let mut texts = vec![goes_to(i, j), goes_to(j, i)];
                    texts.sort_unstable();
                    texts.dedup();
                    let name = unique(texts.join(" / "));
                    self.labels.insert(refs[i].at, name.clone());
                    self.labels.insert(refs[j].at, name);
                }
                None => {
                    // No other end: a name of its own, so that it is joined to nothing.
                    self.unpaired += 1;
                    let name = unique(format!("{} ?", if refs[i].text.is_empty() { &refs[i].place } else { &refs[i].text }));
                    self.labels.insert(refs[i].at, name);
                }
            }
        }
    }

    fn page(&mut self, at: (usize, usize), names: &mut BTreeSet<String>) -> Option<Page> {
        let plant = &self.file.plants[at.0];
        let sh = &plant.sheets[at.1];
        let kind = match sh.kind {
            sheet::SCHEMATIC => PageKind::Schematic,
            sheet::COVER => PageKind::Cover,
            sheet::CONTENTS => PageKind::Report(ReportKind::TableOfContents.into()),
            // Objects with their sheet and current path: the device list.
            sheet::CROSS_REFERENCES => PageKind::Report(ReportKind::DeviceList.into()),
            // The protective devices of every board as a tree.
            sheet::FUSES => PageKind::Report(ReportKind::BoardOverview.into()),
            sheet::TERMINALS => PageKind::Report(ReportKind::TerminalDiagram.into()),
            sheet::PARTS => PageKind::Report(ReportKind::BillOfMaterials.into()),
            _ => {
                self.skipped.push(sh.name.clone());
                return None;
            }
        };
        let mut name = if sh.sub > 0 { format!("{}.{}", sh.number, sh.sub) } else { sh.number.to_string() };
        let mut n = 2;
        while !names.insert(name.clone()) {
            name = format!("{}.{n}", sh.number);
            n += 1;
        }
        let mut page = Page::new(self.prj.new_id(), &name, &sh.name, kind);
        page.function = self.functions[at.0].clone();
        page.location = sh.location.trim().trim_start_matches('+').to_string();
        page.frame = self.frame(at.0, sh);
        if !plant.number.trim().is_empty() {
            page.values.insert("page.drawing_number".into(), plant.number.trim().to_string());
        }
        if sh.kind == sheet::SCHEMATIC {
            // A floor plan is drawn from the rooms of its level; other sheets as they are.
            match self.level(at, &page) {
                Some((level, scale, size)) => {
                    page.kind = PageKind::InstallationPlan(level);
                    // At the scale of the sheet when the rooms fit the page so, else fitted.
                    let (a, b) = self.area(at.0, sh);
                    let fits = size[0] / scale <= b.x - a.x - PLAN_ROOM.0 && size[1] / scale <= b.y - a.y - PLAN_ROOM.1;
                    page.scale = if fits { scale } else { 1.0 };
                    // The tags as the old program writes them: without the plant.
                    page.plan.tag_parts = TagParts { product: true, ..TagParts::NONE };
                }
                None => self.content(at, &mut page),
            }
        }
        Some(page)
    }

    fn content(&mut self, at: (usize, usize), page: &mut Page) {
        let plant = &self.file.plants[at.0];
        let sh = &plant.sheets[at.1];
        // A drawing larger than the drawing area is scaled down when that is asked for.
        self.view = View::SAME;
        if let Some((bounds, area)) = self.overflow(at.0, sh) {
            if self.options.fit {
                self.view = View::fit(bounds, area);
            } else {
                self.oversized += 1;
            }
        }
        let view = self.view;
        // Where a wire that names an object and a connection point has to end.
        let mut pins: HashMap<(u64, i32), P> = HashMap::new();
        for pl in &sh.placed {
            self.place(pl, &tag_of(pl, sh), page, &mut pins);
        }
        // Wires are connected where the file says so, not where they happen to touch.
        page.values.insert("page.explicit_wire_junctions".into(), "true".into());
        let mut targets: HashMap<u64, Target> = HashMap::new();
        for o in &sh.objects {
            match o.kind {
                object::TERMINAL => self.terminal(plant, sh, o, page, &mut targets),
                object::BUSBAR => {
                    let name = plant.bars.iter().find(|b| b.0 == o.bar).map_or(o.text.clone(), |b| b.1.clone());
                    let (a, b) = (view.at(o.pos), view.at((o.pos.0 + o.length.max(0), o.pos.1)));
                    if !a.same(b) {
                        page.wires.push(Wire { id: self.prj.new_id(), a, b, ..Default::default() });
                    }
                    // Its potential is named at its start; at its end when another wire
                    // runs through the start, which the name would join to the busbar.
                    let crossed = |q: P| {
                        let named = |w: &file::Wire| w.ends.iter().any(|e| e.kind == end::BUSBAR && e.id == o.id);
                        sh.wires.iter().filter(|w| !named(w)).flat_map(|w| w.points.windows(2)).any(|s| crate::geom::on_segment_interior(q, view.at(s[0]), view.at(s[1])))
                    };
                    let at_end = crossed(a) && !crossed(b);
                    let sym = symlib::scaled_key(&self.helper(BUSBAR), view.factor);
                    page.symbols.push(SymbolInst { id: self.prj.new_id(), sym, pos: if at_end { b } else { a }, mirror: at_end, label: name, ..Default::default() });
                    targets.insert(o.id, Target::Line(a, b));
                }
                object::REFERENCE => {
                    let pos = view.at(o.pos);
                    // One that continues a wire has the name it shares with its other
                    // end; the others are notes. "%O" stands for the plant it points to.
                    let (key, label) = match self.labels.get(&(at.0, at.1, o.id)) {
                        Some(name) => (REFERENCE, name.clone()),
                        None => {
                            let target = self.file.plants.iter().position(|a| a.id == o.target).map(|i| format!("={}", self.functions[i]));
                            (NOTE, o.text.replace("%O", target.as_deref().unwrap_or("")).trim().to_string())
                        }
                    };
                    let sym = symlib::scaled_key(&self.helper(key), view.factor);
                    // The arrow of the symbol points to the right; directions are counter-clockwise.
                    let rot = ((3600 - o.direction.rem_euclid(3600)) as f32 / 900.0).round() as u8 % 4;
                    page.symbols.push(SymbolInst { id: self.prj.new_id(), sym, pos, rot, label, ..Default::default() });
                    targets.insert(o.id, Target::Points(vec![pos]));
                }
                // The contacts of a coil are listed below it by the editor itself.
                object::CONTACT_MIRROR => {}
                _ => self.unknown += 1,
            }
        }
        // Where a wire ends on a busbar or on another wire, and where it comes from.
        let mut tees = Vec::new();
        for w in &sh.wires {
            self.wire(w, &pins, &targets, page, &mut tees);
        }
        self.join_terminals(sh, &targets, page);
        for (q, from) in tees {
            // Two wires that end there are joined already.
            if page.wires.iter().flat_map(|w| [w.a, w.b]).filter(|e| e.same(q)).count() >= 2 {
                continue;
            }
            // Of the wires through the point, the end joins one it does not run along.
            let along = |w: &Wire| crate::geom::dist_to_segment(from, w.a, w.b) < 0.01 || crate::geom::dist_to_segment(w.a, from, q) < 0.01;
            let through: Vec<usize> = (0..page.wires.len()).filter(|i| page.wires[*i].contact_inside(q)).collect();
            let across: Vec<usize> = through.iter().copied().filter(|i| !along(&page.wires[*i])).collect();
            for i in if across.is_empty() { through } else { across }.into_iter().take(1) {
                let rest = Wire { id: self.prj.new_id(), a: q, ..page.wires[i].clone() };
                page.wires[i].b = q;
                page.wires.push(rest);
            }
        }
        for d in &sh.drawings {
            self.drawing(d, page);
        }
    }

    fn place(&mut self, pl: &Placed, entered: &str, page: &mut Page, pins: &mut HashMap<(u64, i32), P>) {
        let role = self.roles.get(&pl.id).copied().unwrap_or(Role::Graphic);
        let Some(key) = self.symbol_key(pl, role) else {
            self.unknown += 1;
            return;
        };
        let view = self.view;
        let pos = view.at(pl.pos);
        let (rot, mirror) = orientation(pl.turns, pl.mirror_x, pl.mirror_y);
        let scale = if pl.scale.is_finite() && pl.scale > 0.0 { pl.scale } else { 1.0 } * view.factor;
        let drawn = self.drawn.get(&Variant::of(pl)).cloned().unwrap_or_default();
        for q in &drawn.pins {
            pins.entry((pl.id, q.number)).or_insert(pos + (q.pos * scale).transform(rot, mirror));
        }
        let tag = if role == Role::Graphic { String::new() } else { structure::complete_at(page, pos, entered) };
        let mut s = SymbolInst {
            id: self.prj.new_id(),
            sym: symlib::scaled_key(&key, scale),
            pos,
            rot,
            mirror,
            tag: tag.clone(),
            function_text: pl.function.trim().to_string(),
            pins: drawn.pins.iter().map(|q| q.name.clone()).collect(),
            ..Default::default()
        };
        if role != Role::Graphic {
            // The old program writes the tag from the point down, ending or starting there.
            let width = if pl.tag_align == 2 { entered.chars().count() as f32 * TAG_SIZE * LETTER } else { 0.0 };
            s.tag_offset = Some(mm(pl.tag_at) * view.factor - p(width, 0.0));
            let value = pl.value.trim();
            if !value.is_empty() {
                let device = self.prj.devices.entry(tag.clone()).or_default();
                device.values.entry("device.technical".into()).or_insert_with(|| value.to_string());
                s.props.push(PlacedProp {
                    key: "device.technical".into(),
                    offset: (mm(pl.value_at) + p(0.0, VALUE_SIZE / 2.0)) * view.factor,
                    size: VALUE_SIZE * view.factor,
                    anchor: symbol::anchor(pl.value_align),
                    ..Default::default()
                });
            }
            if let Some(part) = self.file.parts.iter().find(|q| pl.part != 0 && q.id == pl.part) {
                let number = part_number(part);
                let device = self.prj.devices.entry(tag).or_default();
                if !device.parts.iter().any(|r| r.number == number) {
                    device.parts.push(PartRef { number, ..Default::default() });
                }
            }
        }
        page.symbols.push(s);
    }

    fn terminal(&mut self, plant: &Plant, sh: &Sheet, o: &file::Object, page: &mut Page, targets: &mut HashMap<u64, Target>) {
        let view = self.view;
        let radius = TERMINAL_R * view.factor;
        let c = view.at(o.pos);
        // Lies in the direction of its wires: those that name it, else one through it.
        let ends: Vec<P> = sh
            .wires
            .iter()
            .flat_map(|w| [(w.ends[0], w.points.first()), (w.ends[1], w.points.last())])
            .filter(|(e, _)| e.kind == end::TERMINAL && e.id == o.id)
            .filter_map(|(_, q)| q.map(|q| view.at(*q)))
            .collect();
        // Without such a wire: those that end on its circle.
        let ends = if ends.is_empty() {
            let beside = |q: &P| q.dist(c) <= radius + 0.3 && !q.same(c);
            sh.wires.iter().flat_map(|w| [w.points.first(), w.points.last()]).flatten().map(|q| view.at(*q)).filter(beside).collect()
        } else {
            ends
        };
        let through = sh.wires.iter().flat_map(|w| w.points.windows(2)).map(|s| (view.at(s[0]), view.at(s[1]))).find(|(a, b)| crate::geom::on_segment_interior(c, *a, *b));
        let across = match (ends.is_empty(), through) {
            (false, _) => ends.iter().filter(|e| (e.x - c.x).abs() > (e.y - c.y).abs()).count() * 2 > ends.len(),
            (true, Some((a, b))) => (a.x - b.x).abs() > (a.y - b.y).abs(),
            (true, None) => false,
        };
        let rot = u8::from(across);
        let strip = plant.strips.iter().find(|s| s.0 == o.strip).map_or(String::new(), |s| s.1.trim().to_string());
        let strip = if strip.is_empty() || strip.starts_with(['-', '=', '+']) { strip } else { format!("-{strip}") };
        let tag = structure::complete_at(page, c, &strip);
        let level = self.terminals.entry((tag.clone(), o.number)).or_insert(0);
        *level += 1;
        let label = if *level > 1 { format!("{}.{}", o.number, level) } else { o.number.to_string() };
        if *level > 1 {
            self.prj.strips.entry(tag.clone()).or_default().levels.insert(label.clone(), *level);
            self.levels = true;
        }
        let sym = symlib::scaled_key(&self.helper(TERMINAL), view.factor);
        page.symbols.push(SymbolInst { id: self.prj.new_id(), sym, pos: c, rot, tag, label, ..Default::default() });
        targets.insert(o.id, Target::Points(vec![c + p(0.0, -radius).transform(rot, false), c + p(0.0, radius).transform(rot, false)]));
    }

    fn wire(&mut self, w: &file::Wire, pins: &HashMap<(u64, i32), P>, targets: &HashMap<u64, Target>, page: &mut Page, tees: &mut Vec<(P, P)>) {
        // A point on a straight run is no end of a wire here: it would join the wire to
        // one it only crosses there.
        let mut pts: Vec<P> = Vec::new();
        let view = self.view;
        for q in w.points.iter().map(|q| view.at(*q)) {
            while pts.len() >= 2 && crate::geom::dist_to_segment(pts[pts.len() - 1], pts[pts.len() - 2], q) < 0.005 {
                pts.pop();
            }
            if !pts.last().is_some_and(|l| l.same(q)) {
                pts.push(q);
            }
        }
        let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else { return };
        let wire_type = self.file.wire_types.iter().find(|t| t.number == w.wire_type);
        let template = Wire {
            cross_section: wire_type.map_or(String::new(), |t| cross_section(t.cross_section)),
            wire_type: wire_type.map_or(String::new(), |t| t.name.trim().to_string()),
            // The label of a wire is its colour (BK, sw) or its number.
            color: Some(w.label.trim()).filter(|l| !l.chars().any(|c| c.is_ascii_digit())).unwrap_or("").to_string(),
            ..Default::default()
        };
        let number = Some(w.label.trim()).filter(|l| l.chars().any(|c| c.is_ascii_digit())).unwrap_or("").to_string();
        let mut numbered = number.is_empty();
        let mut add = |prj: &mut Project, a: P, b: P| {
            if !a.same(b) {
                let id = prj.new_id();
                page.wires.push(Wire { id, a, b, ..template.clone() });
                // The number, set by hand, on a definition point placed for it on the first piece.
                if !numbered {
                    numbered = true;
                    page.conn_defs.push(ConnDef { id: prj.new_id(), pos: a + (b - a) * 0.5, line: id, t: 0.5, hidden: true, fixed: true, number: number.clone(), ..Default::default() });
                }
            }
        };
        for s in pts.windows(2) {
            add(&mut self.prj, s[0], s[1]);
        }
        // A wire names what its ends are connected to: here they have to touch it, and
        // the busbar or wire an end lies on has to end there too.
        let ends = [(w.ends[0], first, pts.get(1).copied()), (w.ends[1], last, pts.len().checked_sub(2).map(|i| pts[i]))];
        for (e, at, before) in ends {
            let to = match e.kind {
                end::SYMBOL => pins.get(&(e.id, e.pin)).copied(),
                end::TERMINAL | end::REFERENCE => targets.get(&e.id).map(|t| t.nearest(at)),
                // The busbar or wire a file names is not always there any more: the end
                // then joins what it lies on.
                end::BUSBAR => Some(targets.get(&e.id).map(|t| t.nearest(at)).filter(|to| to.dist(at) <= REACH).unwrap_or(at)),
                end::WIRE => Some(at),
                _ => None,
            };
            let Some(to) = to.filter(|to| to.dist(at) <= REACH) else { continue };
            add(&mut self.prj, at, to);
            if matches!(e.kind, end::BUSBAR | end::WIRE) {
                tees.push((to, if to.same(at) { before.unwrap_or(at) } else { at }));
            }
        }
    }

    /// A wire drawn through a terminal ends on both sides of it, and one that ends on
    /// its circle from another direction is led to the nearer side.
    fn join_terminals(&mut self, sh: &Sheet, targets: &HashMap<u64, Target>, page: &mut Page) {
        for o in sh.objects.iter().filter(|o| o.kind == object::TERMINAL) {
            let (c, Some(Target::Points(sides))) = (self.view.at(o.pos), targets.get(&o.id)) else { continue };
            let radius = TERMINAL_R * self.view.factor;
            let side = |q: P| if sides[0].dist(q) <= sides[1].dist(q) { sides[0] } else { sides[1] };
            if let Some(i) = page.wires.iter().position(|w| w.contact_inside(c)) {
                let (a, b) = (page.wires[i].a, page.wires[i].b);
                let rest = Wire { id: self.prj.new_id(), a: side(b), b, ..page.wires[i].clone() };
                page.wires[i].b = side(a);
                page.wires.push(rest);
            }
            let beside = |q: P| q.dist(c) <= radius + 0.3 && !q.same(sides[0]) && !q.same(sides[1]);
            let ends: Vec<P> = page.wires.iter().flat_map(|w| [w.a, w.b]).filter(|q| beside(*q)).collect();
            for q in ends {
                if !page.wires.iter().any(|w| (w.a.same(q) && w.b.same(side(q))) || (w.b.same(q) && w.a.same(side(q)))) {
                    page.wires.push(Wire { id: self.prj.new_id(), a: q, b: side(q), ..Default::default() });
                }
            }
        }
    }

    fn drawing(&mut self, d: &file::Drawing, page: &mut Page) {
        let r = &d.record;
        let view = self.view;
        let at = |i: usize| view.at(r.pts[i]);
        let (width, color, dashed) = symbol::stroke(&self.file.pens, r.pen);
        let width = width * view.factor;
        let id = self.prj.new_id();
        let shape = |kind, a: P, b: P, pts: Vec<P>, fill| Shape { id, kind, a, b, pts, dashed, width, color, fill, ..Default::default() };
        match r.kind {
            kind::LINE => page.graphics_mut().shapes_mut().push(shape(ShapeKind::Line, at(0), at(1), Vec::new(), false)),
            kind::CURVE => page.graphics_mut().shapes_mut().push(shape(ShapeKind::Polyline, at(0), at(3), symbol::curve(&r.pts).into_iter().map(|q| view.of(q)).collect(), false)),
            kind::QUAD => {
                let straight = r.pts[0].1 == r.pts[1].1 && r.pts[1].0 == r.pts[2].0 && r.pts[2].1 == r.pts[3].1 && r.pts[3].0 == r.pts[0].0;
                page.graphics_mut().shapes_mut().push(if straight {
                    shape(ShapeKind::Rect, at(0), at(2), Vec::new(), r.filled)
                } else {
                    shape(ShapeKind::Polygon, at(0), at(2), (0..4).map(at).collect(), r.filled)
                });
            }
            kind::TRIANGLE => page.graphics_mut().shapes_mut().push(shape(ShapeKind::Polygon, at(0), at(2), (0..3).map(at).collect(), r.filled)),
            kind::ELLIPSE => page.graphics_mut().shapes_mut().push(shape(ShapeKind::Ellipse, at(0), at(1), Vec::new(), r.filled)),
            kind::TEXT => self.text(d, page),
            kind::PICTURE => match self.file.pictures.iter().find(|q| q.number == r.columns && !q.jpeg.is_empty()) {
                Some(pic) => page.graphics_mut().images_mut().push(ImageItem {
                    id,
                    a: at(0),
                    b: at(1),
                    file: Document::new(&format!("{}.jpg", pic.name.trim()), &pic.jpeg),
                    px: jpeg_size(&pic.jpeg).unwrap_or([1, 1]),
                    ..Default::default()
                }),
                None => self.unknown += 1,
            },
            kind::TABLE => self.table(d, page),
            _ => self.unknown += 1,
        }
    }

    fn text(&mut self, d: &file::Drawing, page: &mut Page) {
        let r = &d.record;
        let text = d.text.replace("\r\n", "\n").trim_end().to_string();
        if text.is_empty() {
            return;
        }
        let view = self.view;
        let (a, b) = (view.at(r.pts[0]), view.at(r.pts[1]));
        let align = symbol::anchor(r.align);
        let pos = if r.angle != 0 {
            p(a.x.min(b.x), a.y.max(b.y))
        } else {
            let x = match align {
                Anchor::Left => a.x.min(b.x),
                Anchor::Center => (a.x + b.x) / 2.0,
                Anchor::Right => a.x.max(b.x),
            };
            p(x, a.y.min(b.y))
        };
        page.texts.push(TextItem {
            id: self.prj.new_id(),
            pos,
            text,
            size: if r.size > 0 { r.size as f32 * PT } else { 3.0 } * view.factor,
            color: Some(r.color).filter(|c| *c != [0, 0, 0]),
            angle: r.angle as f32,
            align: if r.angle != 0 { Anchor::Left } else { align },
            width: if r.wrap && r.angle == 0 { (b.x - a.x).abs() } else { 0.0 },
            bold: r.bold,
            italic: r.italic,
            underline: r.underline,
            frame: r.frame,
            ..Default::default()
        });
    }

    /// A table: its grid as lines, its cells as texts.
    fn table(&mut self, d: &file::Drawing, page: &mut Page) {
        let r = &d.record;
        let (a, b) = (self.view.at(r.pts[0]), self.view.at(r.pts[1]));
        let (columns, rows) = (r.columns.clamp(1, 100) as usize, r.rows.clamp(1, 1000) as usize);
        let (w, h) = ((b.x - a.x) / columns as f32, (b.y - a.y) / rows as f32);
        page.graphics_mut().shapes_mut().push(Shape { id: self.prj.new_id(), kind: ShapeKind::Rect, a, b, ..Default::default() });
        for i in 1..columns {
            let x = a.x + w * i as f32;
            page.graphics_mut().shapes_mut().push(Shape { id: self.prj.new_id(), kind: ShapeKind::Line, a: p(x, a.y), b: p(x, b.y), ..Default::default() });
        }
        for j in 1..rows {
            let y = a.y + h * j as f32;
            page.graphics_mut().shapes_mut().push(Shape { id: self.prj.new_id(), kind: ShapeKind::Line, a: p(a.x, y), b: p(b.x, y), ..Default::default() });
        }
        for (n, cell) in d.cells.iter().enumerate().filter(|(n, c)| *n < columns * rows && !c.trim().is_empty()) {
            let pos = p(a.x + w * (n % columns) as f32 + 1.0, a.y + h * (n / columns) as f32 + h / 2.0);
            page.texts.push(TextItem { id: self.prj.new_id(), pos, text: cell.trim().to_string(), size: (h * 0.6).clamp(1.5, 3.0), valign: VAnchor::Middle, ..Default::default() });
        }
    }

    fn run(mut self) -> Import {
        let file = self.file;
        self.prj.info.name = file.name.trim().to_string();
        let set = |prj: &mut Project, key: &str, value: &str| {
            let value = value.replace("\r\n", "\n");
            if !value.trim().is_empty() {
                prj.info.properties.insert(key.to_string(), value.trim().to_string());
            }
        };
        set(&mut self.prj, "project.customer", &file.customer);
        set(&mut self.prj, "project.end_customer", &file.owner);
        self.prj.info.date = date(file.changed.max(file.created));
        set(&mut self.prj, "Created", &date(file.created));
        if let Some(plant) = file.plants.first() {
            self.prj.info.creator = plant.creator.trim().to_string();
            set(&mut self.prj, "project.number", &plant.number);
        }
        for part in &file.parts {
            let number = part_number(part);
            if !number.is_empty() && !self.prj.parts.iter().any(|q| q.number == number) {
                self.prj.parts.push(Part { number, type_number: part.type_number.trim().to_string(), description: part.name.trim().to_string(), ..Default::default() });
            }
        }
        // The plants are functions (=); one plant without a designation needs none.
        let mut functions: Vec<String> = file.plants.iter().map(designation).collect();
        if file.plants.len() == 1 && !file.plants[0].name.starts_with('=') {
            functions[0].clear();
        }
        for i in 0..functions.len() {
            if functions[i].is_empty() && file.plants.len() > 1 {
                functions[i] = format!("A{}", i + 1);
            }
            let mut n = 2;
            while functions[..i].contains(&functions[i]) {
                functions[i] = format!("{}_{n}", functions[i].trim_end_matches(|c: char| c == '_' || c.is_ascii_digit()));
                n += 1;
            }
        }
        // The name of a plant describes its function: title blocks show it.
        for (plant, function) in file.plants.iter().zip(&functions).filter(|(_, f)| !f.is_empty()) {
            let name = plant.name.trim();
            let description = name.strip_prefix('=').map_or(name, |rest| rest.split_once(char::is_whitespace).map_or("", |(_, d)| d.trim()));
            if !description.is_empty() {
                self.prj.structures.define(Aspect::Function, function, description);
            }
        }
        self.functions = functions;
        if self.options.rooms {
            self.find_plans();
        }
        self.assign_roles();
        self.pair_references();
        for (pi, plant) in file.plants.iter().enumerate() {
            let mut names = BTreeSet::new();
            for si in 0..plant.sheets.len() {
                if let Some(page) = self.page((pi, si), &mut names) {
                    self.prj.pages.push(page);
                }
            }
        }
        if self.prj.pages.is_empty() {
            self.prj.pages = Project::default().pages;
        }
        let mut left_out = Vec::new();
        if !self.skipped.is_empty() {
            left_out.push(tr_fmt!("Sheets of a kind that is not known: {}", self.skipped.join(", ")));
        }
        if self.levels {
            left_out.push(tr("The levels of multi-level terminals: terminals with the same number were put on levels in their order").into());
        }
        if self.by_order > 0 {
            left_out.push(tr_fmt!("Which reference continues a wire on the other sheet: {} pairs of references were joined in their order", self.by_order));
        }
        if self.unpaired > 0 {
            left_out.push(tr_fmt!("Where {} wires that end on a reference continue: no reference of the other sheet points back", self.unpaired));
        }
        if self.oversized > 0 {
            left_out.push(tr_fmt!("The drawing of {} sheets is larger than the drawing area of the page: the option to fit scales it down", self.oversized));
        }
        if self.parameters {
            left_out.push(tr("Texts of symbols that show a parameter of the placed symbol").into());
        }
        if !self.buildings.is_empty() {
            left_out.push(tr("What the floor plan sheets draw beside their rooms, such as legends and notes").into());
        }
        if self.squared > 0 {
            left_out.push(tr_fmt!("The slanted walls of {} rooms: they got corners at right angles", self.squared));
        }
        if !self.boxes.is_empty() {
            let names: Vec<&str> = self.boxes.iter().map(String::as_str).collect();
            left_out.push(tr_fmt!("The kind of the devices drawn as {} in floor plans: they stand in their rooms as device connection boxes", names.join(", ")));
        }
        if self.lost > 0 {
            left_out.push(tr_fmt!("{} rooms, doors and devices of floor plans that found no place in the layout", self.lost));
        }
        if self.unknown > 0 {
            left_out.push(tr_fmt!("{} objects of a kind that is not known", self.unknown));
        }
        Import { project: self.prj, left_out }
    }
}

fn part_number(part: &file::PartRecord) -> String {
    let article = part.article.trim();
    if article.is_empty() { part.name.trim().to_string() } else { article.to_string() }
}

/// What a wire end can be connected to on the page.
enum Target {
    /// The nearest of these points.
    Points(Vec<P>),
    /// Anywhere on this line.
    Line(P, P),
}

impl Target {
    fn nearest(&self, q: P) -> P {
        match self {
            Target::Points(pts) => pts.iter().copied().min_by(|a, b| a.dist(q).total_cmp(&b.dist(q))).unwrap_or(q),
            Target::Line(a, b) => p(q.x.clamp(a.x.min(b.x), a.x.max(b.x)), a.y),
        }
    }
}

/// A sheet whose drawing does not fit the drawing area of its page.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Oversized {
    /// The sheet as the user knows it: its number and name, after its plant when the
    /// file has several.
    pub sheet: String,
    /// How far the drawing reaches over the area, as a part of the width or the
    /// height of the area (the larger of the two).
    pub over: f32,
}

pub(super) use rooms::{floor_plans, Seen};

/// A sheet as the user knows it: its number and name, after its plant when the file
/// has several.
fn sheet_label(file: &File, pi: usize, sh: &Sheet) -> String {
    let number = if sh.sub > 0 { format!("{}.{}", sh.number, sh.sub) } else { sh.number.to_string() };
    let name = format!("{number} {}", sh.name.trim());
    if file.plants.len() > 1 { format!("{}, {}", file.plants[pi].name.trim(), name.trim()) } else { name.trim().to_string() }
}

/// The number of sheets with a drawing, and those of them that do not fit their page.
pub(super) fn oversized(file: &File) -> (usize, Vec<Oversized>) {
    let mut c = Converter::new(file, Options::default());
    let mut sheets = 0;
    let mut out = Vec::new();
    for (pi, plant) in file.plants.iter().enumerate() {
        for sh in plant.sheets.iter().filter(|s| s.kind == sheet::SCHEMATIC) {
            sheets += 1;
            let Some(((min, max), (a, b))) = c.overflow(pi, sh) else { continue };
            let over = |low: f32, high: f32, from: f32, to: f32| ((from - low).max(0.0) + (high - to).max(0.0)) / (to - from).max(1.0);
            out.push(Oversized { sheet: sheet_label(file, pi, sh), over: over(min.x, max.x, a.x, b.x).max(over(min.y, max.y, a.y, b.y)) });
        }
    }
    (sheets, out)
}

pub(super) fn convert_with(file: &File, options: Options) -> Import {
    Converter::new(file, options).run()
}

#[cfg(test)]
fn convert(file: &File) -> Import {
    convert_with(file, Options::default())
}

#[cfg(test)]
mod tests;
