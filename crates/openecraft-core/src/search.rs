//! Project-wide find and replace (in the spirit of EPLAN's Find): page names and
//! descriptions, device tags, function texts, free texts, wire numbers, terminals,
//! cables, part numbers and the values of defined properties (found by key or name,
//! compared in their units: `> 2 kW`). Replacing changes texts only (free texts, function texts,
//! page, device and cable descriptions) and leaves released pages alone; tags are
//! renamed with `ops::rename_device`.

use crate::model::properties::{ObjectClass, PropDef};
use crate::model::Project;
use crate::properties::{self, Object};
use crate::schema::path::{self, Comparison, Path};
use crate::schema::{applies, Schema};
use crate::symbols::Func;
use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    /// Page name or description.
    Page,
    Device,
    FunctionText,
    /// Free text on a page.
    Text,
    WireNumber,
    Terminal,
    Cable,
    Part,
    /// Device or cable description.
    Description,
    /// Value of a property defined by the project (or the named one).
    Property,
}

impl Kind {
    pub const ALL: [Kind; 10] =
        [Kind::Page, Kind::Device, Kind::FunctionText, Kind::Text, Kind::WireNumber, Kind::Terminal, Kind::Cable, Kind::Part, Kind::Description, Kind::Property];

    pub fn code(self) -> &'static str {
        match self {
            Kind::Page => "page",
            Kind::Device => "device",
            Kind::FunctionText => "function_text",
            Kind::Text => "text",
            Kind::WireNumber => "wire_number",
            Kind::Terminal => "terminal",
            Kind::Cable => "cable",
            Kind::Part => "part",
            Kind::Description => "description",
            Kind::Property => "property",
        }
    }

    pub fn from_code(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.code() == s.trim().to_ascii_lowercase())
    }

    /// Kinds whose texts can be replaced.
    pub fn replaceable(self) -> bool {
        matches!(self, Kind::Page | Kind::FunctionText | Kind::Text | Kind::Description)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub case_sensitive: bool,
    /// Only whole words (bounded by anything but letters, digits and `_`).
    pub whole_word: bool,
    /// Kinds searched; empty = all.
    pub kinds: Vec<Kind>,
    /// Restricts [`Kind::Property`] to the property with this key or name (built-in ones too).
    pub property: String,
    /// With `property`: instead of the text, the values that satisfy this comparison
    /// (`> 2 kW`, in the units of the property). Check with [`check`].
    pub compare: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: Kind,
    /// Page index, if the hit is on a page.
    pub page: Option<usize>,
    /// Id of the item (symbol, wire, text, cable); 0 for pages and devices without one.
    pub item: u64,
    /// The text that matched.
    pub text: String,
}

/// `hay` lower-cased character by character, with the byte offset in `hay` for every
/// byte offset of the result where the lower case form of a character starts (and for
/// its end); `None` inside such a form.
fn folded(hay: &str) -> (String, Vec<Option<usize>>) {
    let mut out = String::with_capacity(hay.len());
    let mut offsets = Vec::with_capacity(hay.len() + 1);
    for (i, c) in hay.char_indices() {
        offsets.push(Some(i));
        out.extend(c.to_lowercase());
        offsets.resize(out.len(), None);
    }
    offsets.push(Some(hay.len()));
    (out, offsets)
}

impl Query {
    pub fn new(text: &str) -> Query {
        Query { text: text.into(), ..Default::default() }
    }

    fn wants(&self, k: Kind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&k)
    }

    /// Byte ranges of the matches in `hay`.
    fn ranges(&self, hay: &str) -> Vec<(usize, usize)> {
        if self.text.is_empty() {
            return Vec::new();
        }
        let (h, n, offsets) = if self.case_sensitive {
            (hay.to_string(), self.text.clone(), None)
        } else {
            let (h, offsets) = folded(hay);
            (h, self.text.chars().flat_map(char::to_lowercase).collect(), Some(offsets))
        };
        // Lower-casing can change byte lengths: positions in `h` back to `hay`.
        let original = |k: usize| match &offsets {
            Some(o) => o[k],
            None => Some(k),
        };
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(at) = h[from..].find(&n) {
            let (a, b) = (from + at, from + at + n.len());
            // Matches that begin or end inside the lower case form of one character are none.
            if let (Some(oa), Some(ob)) = (original(a), original(b)) {
                if !self.whole_word || (!word(hay[..oa].chars().next_back()) && !word(hay[ob..].chars().next())) {
                    out.push((oa, ob));
                }
            }
            from = b.max(a + 1);
            while from < h.len() && !h.is_char_boundary(from) {
                from += 1;
            }
        }
        out
    }

    pub fn matches(&self, hay: &str) -> bool {
        !self.ranges(hay).is_empty()
    }

    /// `hay` with every match replaced by `with`; None without a match.
    pub fn replace(&self, hay: &str, with: &str) -> Option<String> {
        let ranges = self.ranges(hay);
        if ranges.is_empty() {
            return None;
        }
        let mut out = String::new();
        let mut last = 0;
        for (a, b) in ranges {
            out.push_str(&hay[last..a]);
            out.push_str(with);
            last = b;
        }
        out.push_str(&hay[last..]);
        Some(out)
    }
}

/// The definitions `name` denotes: a key, a short name of an object class or a title.
fn named<'a>(prj: &'a Project, name: &str) -> Result<Vec<&'a PropDef>, String> {
    let schema = Schema::of(prj);
    let name = name.trim();
    if let Some(d) = schema.by_name(name) {
        return Ok(vec![d]);
    }
    let mut out: Vec<&PropDef> = Vec::new();
    for class in OBJECTS {
        if let Some(d) = schema.by_short_name(class, name)? {
            if !out.iter().any(|o| o.id == d.id) {
                out.push(d);
            }
        }
    }
    if out.is_empty() {
        out = schema.iter().filter(|d| d.title().eq_ignore_ascii_case(name)).collect();
    }
    if out.is_empty() {
        return Err(tr_fmt!("Unknown property: {}", name));
    }
    Ok(out)
}

/// Classes of the objects whose properties are searched.
const OBJECTS: [ObjectClass; 5] = [ObjectClass::Project, ObjectClass::Page, ObjectClass::Device, ObjectClass::Cable, ObjectClass::Part];

/// Whether the property and the comparison of a query can be used: the property has a
/// definition, a comparison names one and reads.
pub fn check(prj: &Project, q: &Query) -> Result<(), String> {
    let defs = if q.property.trim().is_empty() { Vec::new() } else { named(prj, &q.property)? };
    if !q.compare.trim().is_empty() {
        if q.property.trim().is_empty() {
            return Err(tr("Give the property to compare").to_string());
        }
        let compare = Comparison::parse(&q.compare)?;
        let fits: Vec<_> = defs.iter().map(|d| compare.fits(d)).collect();
        if let Some(Err(e)) = fits.iter().find(|r| r.is_err()).filter(|_| fits.iter().all(Result::is_err)) {
            return Err(e.clone());
        }
    }
    Ok(())
}

/// The hits of [`Kind::Property`]: the values of the properties of every object.
fn find_properties(prj: &Project, q: &Query, out: &mut Vec<Hit>) {
    let named_only = !q.property.trim().is_empty();
    let defs = if named_only { named(prj, &q.property).ok() } else { None };
    if named_only && defs.is_none() {
        return;
    }
    let compare = Some(&q.compare).filter(|c| !c.trim().is_empty()).and_then(|c| Comparison::parse(c).ok());
    for class in OBJECTS {
        let class_defs: Vec<&PropDef> = match &defs {
            Some(d) => d.iter().copied().filter(|d| applies(d, class)).collect(),
            None => Schema::of(prj).all(class).filter(|d| !d.builtin).collect(),
        };
        if class_defs.is_empty() {
            continue;
        }
        for obj in path::objects(prj, class) {
            for d in &class_defs {
                for key in d.value_keys() {
                    let text = properties::display(prj, &obj, &key);
                    let hit = match &compare {
                        Some(c) => Path::parse(&key).and_then(|p| path::resolve_with_unit(prj, &obj, &p)).and_then(|(v, u)| c.matches(&v, u)).unwrap_or(false),
                        None => !text.is_empty() && q.matches(&text),
                    };
                    if hit {
                        let at = match &obj {
                            Object::Page(id) => prj.pages.iter().position(|p| p.id == *id).map(|p| (p, 0)),
                            Object::Device(tag) => first_location(prj, tag),
                            _ => None,
                        };
                        out.push(Hit { kind: Kind::Property, page: at.map(|a| a.0), item: at.map_or(0, |a| a.1), text: format!("{}: {} = {}", obj.title(prj), d.title_of(&key), text.replace('\n', " ")) });
                    }
                }
            }
        }
    }
}

/// Everything in the project that matches, in page order (project-wide hits last).
pub fn find(prj: &Project, q: &Query) -> Vec<Hit> {
    let mut out = Vec::new();
    let mut devices: BTreeSet<String> = BTreeSet::new();
    let mut numbers: BTreeSet<String> = BTreeSet::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        if q.wants(Kind::Page) && (q.matches(&pg.name) || q.matches(&pg.description)) {
            out.push(Hit { kind: Kind::Page, page: Some(pi), item: 0, text: format!("{} {}", pg.name, pg.description).trim().to_string() });
        }
        for s in &pg.symbols {
            let func = prj.symbol(&s.sym).map(|d| s.func(&d));
            if func == Some(Func::Terminal) || matches!(func, Some(Func::Plug(_))) {
                let t = format!("{}:{}", s.tag, if func == Some(Func::Terminal) { s.terminal_key() } else { s.label.clone() });
                if q.wants(Kind::Terminal) && q.matches(&t) {
                    out.push(Hit { kind: Kind::Terminal, page: Some(pi), item: s.id, text: t });
                }
            } else if q.wants(Kind::Device) && !s.tag.is_empty() && q.matches(&s.tag) && devices.insert(s.tag.clone()) {
                out.push(Hit { kind: Kind::Device, page: Some(pi), item: s.id, text: s.tag.clone() });
            }
            if !s.is_placement() && q.wants(Kind::FunctionText) && q.matches(&s.function_text) {
                out.push(Hit { kind: Kind::FunctionText, page: Some(pi), item: s.id, text: s.function_text.replace('\n', " ") });
            }
        }
        for t in &pg.texts {
            if q.wants(Kind::Text) && q.matches(&t.text) {
                out.push(Hit { kind: Kind::Text, page: Some(pi), item: t.id, text: t.text.replace('\n', " ") });
            }
        }
        if q.wants(Kind::WireNumber) {
            // The number of a connection is on its definition points; the hit is their wire.
            for c in pg.conn_defs.iter().filter(|c| !c.number.is_empty() && q.matches(&c.number)) {
                if pg.wires.iter().any(|w| w.id == c.line && c.lies_on(w)) && numbers.insert(c.number.clone()) {
                    out.push(Hit { kind: Kind::WireNumber, page: Some(pi), item: c.line, text: c.number.clone() });
                }
            }
        }
    }
    for c in &prj.cables {
        if q.wants(Kind::Cable) && (q.matches(&c.tag) || q.matches(&c.cable_type)) {
            out.push(Hit { kind: Kind::Cable, page: None, item: c.id, text: format!("{} {}", c.tag, c.cable_type).trim().to_string() });
        }
        if q.wants(Kind::Description) && q.matches(&c.description) {
            out.push(Hit { kind: Kind::Description, page: None, item: c.id, text: format!("{}: {}", c.tag, c.description) });
        }
    }
    for (tag, d) in &prj.devices {
        let at = first_location(prj, tag);
        if q.wants(Kind::Part) {
            for r in d.parts.iter().filter(|r| q.matches(&r.number)) {
                out.push(Hit { kind: Kind::Part, page: at.map(|a| a.0), item: at.map_or(0, |a| a.1), text: format!("{tag}: {}", r.number) });
            }
        }
        if q.wants(Kind::Description) && q.matches(&d.description) {
            out.push(Hit { kind: Kind::Description, page: at.map(|a| a.0), item: at.map_or(0, |a| a.1), text: format!("{tag}: {}", d.description) });
        }
    }
    if q.wants(Kind::Property) && (!q.text.is_empty() || !q.compare.trim().is_empty()) {
        find_properties(prj, q, &mut out);
    }
    out
}

/// First place of a device (page, symbol id).
fn first_location(prj: &Project, tag: &str) -> Option<(usize, u64)> {
    prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().find(|s| s.tag == tag).map(|s| (pi, s.id)))
}

/// Replaces the matches in the replaceable texts the query covers (released pages
/// stay as they are). Returns the number of changed texts.
pub fn replace(prj: &mut Project, q: &Query, with: &str) -> usize {
    let mut n = 0;
    let mut swap = |s: &mut String| {
        if let Some(new) = q.replace(s, with) {
            *s = new;
            n += 1;
        }
    };
    for pg in prj.pages.iter_mut().filter(|pg| !pg.locked) {
        if q.wants(Kind::Page) {
            swap(&mut pg.description);
        }
        if q.wants(Kind::FunctionText) {
            pg.symbols.iter_mut().for_each(|s| swap(&mut s.function_text));
        }
        if q.wants(Kind::Text) {
            pg.texts.iter_mut().for_each(|t| swap(&mut t.text));
        }
    }
    if q.wants(Kind::Description) {
        prj.devices.values_mut().for_each(|d| swap(&mut d.description));
        prj.cables.iter_mut().for_each(|c| swap(&mut c.description));
    }
    n
}

#[cfg(test)]
mod tests;
