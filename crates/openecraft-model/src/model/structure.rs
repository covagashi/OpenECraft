//! Data of `crate::structure` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Structure management of the project. In memory `segments` holds every identifier
/// with its full text; the file holds one row per level with a permanent hidden id
/// ([`Stored`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct Structures {
    /// Aspects the pages use; empty = function and location.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aspects: Vec<Aspect>,
    /// The identifiers of the project, defined (with a description) or only in use or
    /// above one in use, each with its hidden id. [`crate::structure`] keeps them in
    /// step with the pages and devices (`Project::sync_structure_ids`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub segments: Vec<StructureSegment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub work_areas: Vec<WorkArea>,
    /// Letter codes of the device tags (`crate::letter_codes`): new devices get them and
    /// the check compares the tags with them; none = the letters of the symbols.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letters: Option<LetterScheme>,
    /// Page aspects the pages use (document kind `&` …) with their codes, in the
    /// order of `crate::structure::PAGE_ASPECTS`; devices do not inherit them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_aspects: Vec<PageAspect>,
    /// Levels of the page tree by structure: keys of aspects and page aspects
    /// (`function`, `location`, `document` …); empty = one level per page designation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_tree: Vec<String>,
    /// What new page numbers count in.
    #[serde(skip_serializing_if = "PageNumbers::is_default")]
    pub page_numbers: PageNumbers,
    /// Between the number of a page's section and its number (`C.1`, `C1`, `C-1`); none:
    /// `.` ([`crate::sections::page_separator`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_separator: Option<String>,
}

/// One identifier of an aspect (`A1.P2`) with the hidden id every level of it has: the
/// last level `P2` is this row, `A1` is the row of the identifier above.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureSegment {
    /// The hidden object id; 0 = not given yet (`Project::sync_structure_ids` gives it).
    pub id: u64,
    pub aspect: Aspect,
    /// The whole text without prefix sign (`A1.P2`): derived data for readers, written
    /// in the file as the text of this level only.
    pub identifier: String,
    pub description: String,
    /// In the structure management with a description; else only in use or above a
    /// level in use.
    pub defined: bool,
    /// Place among the identifiers of its level, a key of `sort_key`; empty: after the
    /// ones with a key, by text. Given at the first move in the level.
    pub sort_key: String,
}

/// [`Structures`] as the file holds it. `segments` has a row per level; `entries`,
/// `more_entries` and `more_aspects` are what older versions wrote (read for the
/// upgrade, written only in a template file, see [`Structures::template`]).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aspects: Vec<Aspect>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    more_aspects: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    segments: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    entries: Vec<OldEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    more_entries: Vec<KeyedEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    work_areas: Vec<WorkArea>,
    #[serde(skip_serializing_if = "Option::is_none")]
    letters: Option<LetterScheme>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    page_aspects: Vec<PageAspect>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    page_tree: Vec<String>,
    #[serde(skip_serializing_if = "PageNumbers::is_default")]
    page_numbers: PageNumbers,
    #[serde(skip_serializing_if = "Option::is_none")]
    page_separator: Option<String>,
}

/// A level of an identifier in the file: its own text, the row of the level above (0 =
/// top level) and how it is joined to it; defaults are left out.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Row {
    #[serde(skip_serializing_if = "is_zero")]
    id: u64,
    aspect: AspectRef,
    #[serde(skip_serializing_if = "is_zero")]
    parent: u64,
    text: String,
    /// `-` between the levels of a product; empty = `.`.
    #[serde(skip_serializing_if = "is_dot")]
    join: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    defined: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    sort_key: String,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn is_dot(s: &str) -> bool {
    s.is_empty() || s == "."
}

/// An aspect in a row: the reserved id 1 to 6 ([`Aspect::reserved_id`], written), or its
/// key (`function`, read).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum AspectRef {
    Id(u64),
    Key(String),
}

impl Default for AspectRef {
    fn default() -> AspectRef {
        AspectRef::Id(0)
    }
}

impl AspectRef {
    fn aspect(&self) -> Option<Aspect> {
        match self {
            AspectRef::Id(n) => Aspect::from_reserved_id(*n),
            AspectRef::Key(k) => Aspect::ALL.into_iter().find(|a| a.key() == k),
        }
    }
}

/// An identifier of the versions before format 5.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct OldEntry {
    aspect: Option<Aspect>,
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    /// The manual place (template files and external plugins); none before 2.15.
    #[serde(skip_serializing_if = "String::is_empty")]
    sort_key: String,
}

/// An identifier of an aspect named by its key (the versions before format 5 wrote the
/// functional assignment and the other aspect so).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct KeyedEntry {
    aspect: String,
    id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    sort_key: String,
}

/// The aspects the first versions did not know, stored by their key in a template file.
const MORE: [(Aspect, &str); 2] = [(Aspect::Assignment, "assignment"), (Aspect::Other, "other")];

fn more_key(a: Aspect) -> Option<&'static str> {
    MORE.iter().find(|m| m.0 == a).map(|m| m.1)
}

fn more_aspect(key: &str) -> Option<Aspect> {
    MORE.iter().find(|m| m.1 == key).map(|m| m.0)
}

impl Aspect {
    /// The id of the aspect in the file: 1 for the functional assignment to 6 for the
    /// product, a number space of its own (4.6 adds user aspects as objects).
    pub fn reserved_id(self) -> u64 {
        match self {
            Aspect::Assignment => 1,
            Aspect::Function => 2,
            Aspect::Installation => 3,
            Aspect::Location => 4,
            Aspect::Other => 5,
            Aspect::Product => 6,
        }
    }

    pub fn from_reserved_id(id: u64) -> Option<Aspect> {
        Aspect::ALL.into_iter().find(|a| a.reserved_id() == id)
    }
}

/// Splits `id` at its last level separator (`.`, for a product also `-`): the text above,
/// the separator and the text of the last level. None for a top level; a separator at the
/// start belongs to the text.
pub fn split_level(aspect: Aspect, id: &str) -> Option<(&str, char, &str)> {
    let (at, c) = id.char_indices().rev().find(|&(i, c)| i > 0 && (c == '.' || (c == '-' && aspect == Aspect::Product)))?;
    Some((&id[..at], c, &id[at + c.len_utf8()..]))
}

/// Where an identifier stands among those of its aspect: for each of its levels whether
/// the level has no key, its key and its text.
pub(crate) type Place = (Aspect, Vec<(bool, String, String)>);

impl Structures {
    /// The places of identifiers, with the keys of the rows of their levels.
    pub(crate) fn places<'a>(&self, items: impl Iterator<Item = (Aspect, &'a str)>) -> Vec<Place> {
        let order = self.identifier_order();
        items.map(|(aspect, id)| order.place(aspect, id)).collect()
    }

    /// The order of the identifiers in the structure management (by their manual place,
    /// else by text), also for identifiers without a row: build it once, then rank or
    /// compare many identifiers with it.
    pub fn identifier_order(&self) -> IdentifierOrder<'_> {
        IdentifierOrder(self.segments.iter().filter(|s| !s.sort_key.is_empty()).map(|s| ((s.aspect, s.identifier.as_str()), s.sort_key.as_str())).collect())
    }
}

/// The place of an identifier, ordered as the structure management orders them; a key
/// for `sort_by_cached_key`.
#[derive(Clone, Debug)]
pub struct Rank(Place);

impl Ord for Rank {
    fn cmp(&self, other: &Rank) -> std::cmp::Ordering {
        cmp_place(&self.0, &other.0)
    }
}

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Rank) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Rank {
    fn eq(&self, other: &Rank) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Rank {}

/// The keys of the rows of a structure management, by aspect and identifier.
pub struct IdentifierOrder<'a>(HashMap<(Aspect, &'a str), &'a str>);

impl IdentifierOrder<'_> {
    fn place(&self, aspect: Aspect, id: &str) -> Place {
        let mut levels = Vec::new();
        let mut up = Some(id).filter(|id| !id.is_empty());
        while let Some(level) = up {
            let key = self.0.get(&(aspect, level)).copied().unwrap_or_default();
            levels.push((key.is_empty(), key.to_string(), level.to_string()));
            up = split_level(aspect, level).map(|(above, _, _)| above);
        }
        levels.reverse();
        (aspect, levels)
    }

    /// The rank of `id` of `aspect`.
    pub fn rank(&self, aspect: Aspect, id: &str) -> Rank {
        Rank(self.place(aspect, id))
    }

    /// The order of two identifiers of `aspect` (allocates: rank many with [`Self::rank`]).
    pub fn cmp(&self, aspect: Aspect, a: &str, b: &str) -> std::cmp::Ordering {
        cmp_place(&self.place(aspect, a), &self.place(aspect, b))
    }
}

/// The order of the structure management: by aspect, then level by level (those with a key
/// first, by key, then by text), each level before the levels below it.
pub(crate) fn cmp_place(a: &Place, b: &Place) -> std::cmp::Ordering {
    a.0.cmp(&b.0).then_with(|| {
        for (x, y) in a.1.iter().zip(&b.1) {
            let o = x.0.cmp(&y.0).then_with(|| x.1.cmp(&y.1)).then_with(|| super::natural_cmp(&x.2, &y.2));
            if o.is_ne() {
                return o;
            }
        }
        a.1.len().cmp(&b.1.len())
    })
}

/// `items` sorted by their places (stable).
pub fn in_places<T>(places: Vec<Place>, items: Vec<T>) -> Vec<T> {
    let mut v: Vec<(Place, T)> = places.into_iter().zip(items).collect();
    v.sort_by(|a, b| cmp_place(&a.0, &b.0));
    v.into_iter().map(|x| x.1).collect()
}

/// The rows of the segments. A level refers to the row above it when that has an id;
/// else the row holds the whole identifier, so that any state is written without loss.
fn write_rows(mut segments: Vec<StructureSegment>) -> Vec<Row> {
    // By aspect and id, not by text: a rename changes the row of the level only, never the order.
    segments.sort_by_key(|s| (s.aspect, s.id));
    let mut ids: HashMap<(Aspect, String), u64> = HashMap::new();
    for s in segments.iter().filter(|s| s.id != 0) {
        ids.entry((s.aspect, s.identifier.clone())).or_insert(s.id);
    }
    segments
        .into_iter()
        .map(|s| {
            let above = split_level(s.aspect, &s.identifier).and_then(|(up, join, text)| Some((*ids.get(&(s.aspect, up.to_string()))?, join, text.to_string())));
            let (parent, join, text) = above.unwrap_or_else(|| (0, '.', s.identifier.clone()));
            Row { id: s.id, aspect: AspectRef::Id(s.aspect.reserved_id()), parent, text, join: if join == '.' { String::new() } else { join.to_string() }, description: s.description, defined: s.defined, sort_key: s.sort_key }
        })
        .collect()
}

/// The segments of rows in any order. A row whose level above is missing, is not of its
/// aspect or leads back to itself is a top level; a row of an unknown aspect is dropped.
fn read_rows(rows: Vec<Row>) -> Vec<StructureSegment> {
    let aspects: Vec<Option<Aspect>> = rows.iter().map(|r| r.aspect.aspect()).collect();
    let mut by_id: HashMap<u64, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate().filter(|(_, r)| r.id != 0) {
        by_id.entry(r.id).or_insert(i);
    }
    let above = |i: usize| (rows[i].parent != 0).then_some(rows[i].parent).and_then(|p| by_id.get(&p).copied()).filter(|&p| p != i && aspects[p] == aspects[i]);
    let join = |i: usize| rows[i].join.chars().next().unwrap_or('.');
    let mut text: Vec<Option<String>> = vec![None; rows.len()];
    for start in 0..rows.len() {
        if text[start].is_some() {
            continue;
        }
        let (mut chain, mut seen) = (vec![start], HashSet::from([start]));
        let mut base = None;
        while let Some(p) = above(*chain.last().unwrap_or(&start)) {
            if let Some(known) = &text[p] {
                base = Some(known.clone());
                break;
            }
            if !seen.insert(p) {
                break;
            }
            chain.push(p);
        }
        for &k in chain.iter().rev() {
            let full = match &base {
                Some(up) => format!("{up}{}{}", join(k), rows[k].text),
                None => rows[k].text.clone(),
            };
            text[k] = Some(full.clone());
            base = Some(full);
        }
    }
    rows.into_iter()
        .zip(aspects)
        .zip(text)
        .filter_map(|((r, aspect), identifier)| Some(StructureSegment { id: r.id, aspect: aspect?, identifier: identifier?, description: r.description, defined: r.defined, sort_key: r.sort_key }))
        .collect()
}

impl From<Stored> for Structures {
    fn from(s: Stored) -> Structures {
        let mut aspects = s.aspects;
        aspects.extend(s.more_aspects.iter().filter_map(|k| more_aspect(k)));
        aspects.sort();
        aspects.dedup();
        let mut segments = read_rows(s.segments);
        if !s.entries.is_empty() || !s.more_entries.is_empty() {
            let old = s.entries.into_iter().filter_map(|e| Some((e.aspect?, e.id, e.description, e.sort_key)));
            let keyed = s.more_entries.into_iter().filter_map(|e| Some((more_aspect(&e.aspect)?, e.id, e.description, e.sort_key)));
            for (aspect, identifier, description, sort_key) in old.chain(keyed) {
                match segments.iter_mut().find(|x| x.aspect == aspect && x.identifier == identifier) {
                    Some(x) => {
                        x.defined = true;
                        x.description = description;
                        if !sort_key.is_empty() {
                            x.sort_key = sort_key;
                        }
                    }
                    None => segments.push(StructureSegment { id: 0, aspect, identifier, description, defined: true, sort_key }),
                }
            }
            // Back in the order of the aspects, as the structure management keeps them.
            segments.sort_by_key(|e| e.aspect);
        }
        let mut read = Structures { aspects, segments, work_areas: s.work_areas, letters: s.letters, page_aspects: s.page_aspects, page_tree: s.page_tree, page_numbers: s.page_numbers, page_separator: s.page_separator };
        // The file is not in the order of the texts: the structure management is.
        read.sort();
        read
    }
}

impl From<Structures> for Stored {
    fn from(s: Structures) -> Stored {
        Stored {
            aspects: s.aspects,
            segments: write_rows(s.segments),
            work_areas: s.work_areas,
            letters: s.letters,
            page_aspects: s.page_aspects,
            page_tree: s.page_tree,
            page_numbers: s.page_numbers,
            page_separator: s.page_separator,
            ..Stored::default()
        }
    }
}

impl Structures {
    /// The file of a user template: the text form of versions before format 5 (the
    /// defined identifiers of every aspect, without ids; `more_*` for the two aspects
    /// the first versions did not know). [`Structures::from_json`] reads it and the
    /// project file's form.
    pub fn template(&self) -> Stored {
        let (more, aspects): (Vec<Aspect>, Vec<Aspect>) = self.aspects.iter().copied().partition(|a| more_key(*a).is_some());
        let defined = self.segments.iter().filter(|s| s.defined);
        let (more_entries, entries): (Vec<&StructureSegment>, Vec<&StructureSegment>) = defined.partition(|s| more_key(s.aspect).is_some());
        Stored {
            aspects,
            more_aspects: more.into_iter().filter_map(more_key).map(String::from).collect(),
            entries: entries.into_iter().map(|e| OldEntry { aspect: Some(e.aspect), id: e.identifier.clone(), description: e.description.clone(), sort_key: e.sort_key.clone() }).collect(),
            more_entries: more_entries
                .into_iter()
                .map(|e| KeyedEntry { aspect: more_key(e.aspect).unwrap_or_default().to_string(), id: e.identifier.clone(), description: e.description.clone(), sort_key: e.sort_key.clone() })
                .collect(),
            work_areas: self.work_areas.clone(),
            letters: self.letters.clone(),
            page_aspects: self.page_aspects.clone(),
            page_tree: self.page_tree.clone(),
            page_numbers: self.page_numbers,
            // Changing it renames pages (`crate::sections::set_page_separator`): no template sets it.
            page_separator: None,
            segments: Vec::new(),
        }
    }

    /// Does the project use what older versions cannot keep (the functional assignment
    /// or the other aspect, letter codes)? Then it is written in the newer file format.
    pub fn uses_newer_data(&self) -> bool {
        self.letters.is_some()
            || self.aspects.iter().chain(self.segments.iter().map(|e| &e.aspect)).any(|a| more_key(*a).is_some())
            || self.work_areas.iter().any(|w| !w.filter.assignment.is_empty() || !w.filter.other.is_empty())
    }
}

/// An aspect of the page designation that devices do not inherit, with the codes of
/// its classification (DCC of IEC 61355-1, ICC of IEC/ISO 81355-1, a customer list).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageAspect {
    /// `document`; see `crate::structure::PAGE_ASPECTS`.
    pub key: String,
    /// Name of the classification, e.g. `IEC 61355-1 (DCC)`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme: String,
    /// Defined codes; their order is the order of the pages.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<Code>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Code {
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// What a new page number counts in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageNumbers {
    /// The pages of the section with the same designation: `&EFS/1` and `&EMA/1`.
    PerDesignation,
    /// The pages of the section (`3` exists once per section); also for values of
    /// newer versions.
    #[default]
    #[serde(other)]
    PerSection,
}

impl PageNumbers {
    pub fn is_default(&self) -> bool {
        *self == PageNumbers::PerSection
    }
}

/// Aspect of a structure identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Aspect {
    /// `==` the functional assignment, a grouping above the functions.
    Assignment,
    /// `=` what the system does.
    Function,
    /// `++` the plant, building or area.
    Installation,
    /// `+` where it is mounted (enclosure, field).
    Location,
    /// `#` any other aspect the project defines.
    Other,
    /// `-` the higher-level product (assembly) the device belongs to.
    Product,
}

/// Letter codes of device tags after a classification such as IEC 81346-2: the code of
/// every object class (`crate::letter_codes::CLASSES` and the scheme's own `classes`).
/// A built-in scheme is stored by its name alone, one of a plugin with its codes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LetterScheme {
    /// snake_case, unique among the schemes.
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Code of each class (`contactor` → `QA`); further codes it accepts follow after
    /// `|` (`QA|FC`).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub codes: std::collections::BTreeMap<String, String>,
    /// Classes the scheme adds to the built-in ones: key (snake_case) → title. Devices
    /// get them from their own class, their symbol or their part.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub classes: std::collections::BTreeMap<String, String>,
    /// A device of no class keeps only the first letter of its symbol's letters.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub one_letter: bool,
}

/// A defined part of the project: only the pages and devices whose structure
/// matches the filter are shown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkArea {
    pub name: String,
    /// Pattern per aspect: empty = any, `*` = any characters; without `*` the
    /// identifier and its sub-levels (`A1.2`, `U1-A3`) match.
    pub filter: Dt,
}

/// A structure box drawn on a schematic page: the devices whose insertion point lies
/// in the rectangle `a`..`b` take the aspects set in `structure` instead of the
/// page's (empty aspects are inherited from the page or an enclosing box).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StructureBox {
    pub id: u64,
    /// Corners: `a` top left, `b` bottom right.
    #[serde(skip_serializing_if = "crate::model::stored_default")]
    pub a: crate::geom::P,
    #[serde(skip_serializing_if = "crate::model::stored_default")]
    pub b: crate::geom::P,
    /// Aspects the box sets (without prefix signs); `name` is not used.
    #[serde(skip_serializing_if = "crate::model::stored_default", with = "super::structure_refs::box_structure")]
    pub structure: Dt,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Corner of the box where its identifiers are written.
    #[serde(skip_serializing_if = "is_top_left")]
    pub label: BoxCorner,
    /// Shift of the identifiers from their corner.
    #[serde(skip_serializing_if = "is_origin")]
    pub label_offset: crate::geom::P,
    #[serde(skip_serializing_if = "is_dash_dot")]
    pub line: BoxLine,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoxCorner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Outline of a structure box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoxLine {
    #[default]
    DashDot,
    Dashed,
    Solid,
}

fn is_top_left(c: &BoxCorner) -> bool {
    *c == BoxCorner::TopLeft
}

fn is_origin(q: &crate::geom::P) -> bool {
    q.x == 0.0 && q.y == 0.0
}

fn is_dash_dot(l: &BoxLine) -> bool {
    *l == BoxLine::DashDot
}

/// A device tag split into its aspects (stored without the prefix signs, except
/// the device name which keeps its `-`). Product levels are separated by `-`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dt {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub assignment: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub function: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub installation: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub location: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub other: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub product: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}
