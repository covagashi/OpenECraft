//! The hidden ids of the levels of the structure identifiers (roadmap 2.2a PR 2).
//!
//! Every identifier in use (pages, structure boxes, report blocks, pre-planning, device
//! tags and further designations), every defined one and every level above them has a
//! row in [`Structures::segments`] with a permanent hidden id: a rename changes the text
//! of the row, never its id. [`Project::sync_structure_ids`] keeps the rows in step with
//! what the project uses, as [`Project::sync_device_ids`] does for the devices (it is
//! called from there); an undefined row nobody needs is dropped.
//!
//! The project file writes one row per level (`model::structure`): the text of the level
//! and the id of the level above.

use super::{is_designation, Aspect, Dt, FURTHER_DESIGNATIONS};
use crate::model::options::Item;
use crate::model::structure::{split_level, StructureSegment, Structures};
use crate::model::{natural_cmp, Page, Project};
use std::collections::{HashMap, HashSet};

/// The identifiers a project needs a row for, per aspect (`Aspect as usize`): those in
/// use, the defined ones and every level above them.
type Needed = [HashSet<String>; 6];

/// The text of a tag that holds its structure: up to and with its last `-` (the one before
/// the device name), or all of a tag that starts with the sign of an aspect and has no
/// `-`. [`Dt::parse`] of it gives the aspects of the whole tag, but most tags of a project
/// share their structure, so only the distinct ones are parsed.
pub fn structure_prefix(tag: &str) -> &str {
    let tag = tag.trim();
    match tag.rfind('-') {
        Some(i) => &tag[..=i],
        None if tag.starts_with(['=', '+', '#']) => tag,
        None => "",
    }
}

/// Adds `id` and the levels above it.
fn add(needed: &mut Needed, aspect: Aspect, id: &str) {
    let set = &mut needed[aspect as usize];
    let mut level = id;
    while !set.contains(level) {
        set.insert(level.to_string());
        match split_level(aspect, level) {
            Some((above, _, _)) => level = above,
            None => break,
        }
    }
}

fn page_field(pg: &Page, aspect: Aspect) -> &str {
    match aspect {
        Aspect::Assignment => &pg.assignment,
        Aspect::Function => &pg.function,
        Aspect::Installation => &pg.installation,
        Aspect::Location => &pg.location,
        Aspect::Other => &pg.other,
        Aspect::Product => &pg.product,
    }
}

fn add_page(needed: &mut Needed, pg: &Page) {
    for a in Aspect::ALL {
        let id = page_field(pg, a);
        if !id.is_empty() {
            add(needed, a, id);
        }
    }
    for dt in pg.area_structures() {
        add_dt(needed, dt);
    }
}

fn add_dt(needed: &mut Needed, dt: &Dt) {
    for a in Aspect::ALL {
        if !dt.get(a).is_empty() {
            add(needed, a, dt.get(a));
        }
    }
}

impl Project {
    fn structure_needed(&self) -> Needed {
        let mut needed = Needed::default();
        for pg in &self.pages {
            add_page(&mut needed, pg);
        }
        for p in self.model_options.options.iter().flat_map(|o| &o.parked) {
            if let Item::Page(pg) = &p.item {
                add_page(&mut needed, pg);
            }
        }
        for b in &self.report_blocks {
            for (a, id) in [(Aspect::Function, &b.function), (Aspect::Location, &b.location)] {
                if !id.is_empty() {
                    add(&mut needed, a, id);
                }
            }
        }
        for s in &self.preplanning.segments {
            for (a, id) in [(Aspect::Function, &s.function), (Aspect::Location, &s.location)] {
                if !id.is_empty() {
                    add(&mut needed, a, id);
                }
            }
        }
        // The structure of a tag is the text before its name: most tags share one, so
        // only the distinct structures are parsed.
        let placed = self.pages.iter().flat_map(|pg| pg.symbols.iter()).map(|s| s.tag.as_str());
        let more = self.cables.iter().map(|c| c.tag.as_str()).chain(self.harnesses.iter().map(|h| h.tag.as_str()));
        let prefixes: HashSet<&str> = placed.chain(self.unplaced_tags()).chain(more).map(structure_prefix).filter(|p| !p.is_empty()).collect();
        for prefix in prefixes {
            add_dt(&mut needed, &Dt::parse(prefix));
        }
        for d in self.devices.values() {
            let Some(v) = d.values.get(FURTHER_DESIGNATIONS) else { continue };
            for line in v.lines().map(str::trim).filter(|l| is_designation(l)) {
                add_dt(&mut needed, &Dt::parse(line));
            }
        }
        for s in self.structures.segments.iter().filter(|s| s.defined) {
            add(&mut needed, s.aspect, &s.identifier);
        }
        // A counter keeps the row it is kept under, so that a number is not given again when the identifier comes back.
        let counted = self.numbering.row_ids();
        if !counted.is_empty() {
            for s in self.structures.segments.iter().filter(|s| counted.contains(&s.id)) {
                add(&mut needed, s.aspect, &s.identifier);
            }
        }
        needed
    }

    /// Whether every identifier the project needs has a row with an id of its own, and
    /// no row is left that nothing needs.
    pub fn structure_ids_current(&self) -> bool {
        self.structure_rows_match(&self.structure_needed())
    }

    fn structure_rows_match(&self, needed: &Needed) -> bool {
        let segments = &self.structures.segments;
        let (mut ids, mut seen) = (HashSet::new(), <[HashSet<&str>; 6]>::default());
        let unique = segments.iter().all(|s| s.id != 0 && ids.insert(s.id) && seen[s.aspect as usize].insert(s.identifier.as_str()) && needed[s.aspect as usize].contains(&s.identifier));
        // Each row is a different needed identifier: the same number means all have one.
        unique && segments.len() == needed.iter().map(HashSet::len).sum::<usize>()
    }

    /// Gives every identifier the project needs a row with an id, and drops the rows of
    /// identifiers that are not defined and that nothing uses or has a level below it in
    /// use. A row of a renamed level keeps its id. Changes nothing when the rows are
    /// current. Called by [`Project::sync_device_ids`]. The counters kept under the text of a
    /// structure move to the ids of its rows ([`crate::model::allocation::Numbering::key_by_ids`]).
    pub fn sync_structure_ids(&mut self) {
        self.sync_structure_rows();
        self.numbering.key_by_ids(&self.structures);
    }

    fn sync_structure_rows(&mut self) {
        let needed = self.structure_needed();
        if self.structure_rows_match(&needed) {
            return;
        }
        let mut kept: Vec<StructureSegment> = Vec::new();
        let mut at: HashMap<(Aspect, String), usize> = HashMap::new();
        for s in std::mem::take(&mut self.structures.segments) {
            if let Some(&i) = at.get(&(s.aspect, s.identifier.clone())) {
                // The same identifier twice (two files joined): one row, defined if either was,
                // keeping a manual place either had.
                if s.defined && !kept[i].defined {
                    kept[i].defined = true;
                    kept[i].description = s.description;
                }
                if kept[i].sort_key.is_empty() {
                    kept[i].sort_key = s.sort_key;
                }
            } else if s.defined || needed[s.aspect as usize].contains(&s.identifier) {
                at.insert((s.aspect, s.identifier.clone()), kept.len());
                kept.push(s);
            }
        }
        let mut ids = HashSet::new();
        for s in &mut kept {
            if s.id == 0 || !ids.insert(s.id) {
                s.id = self.new_id();
                ids.insert(s.id);
            }
        }
        let mut missing: Vec<(Aspect, &String)> = Aspect::ALL.into_iter().flat_map(|a| needed[a as usize].iter().map(move |id| (a, id))).filter(|(a, id)| !at.contains_key(&(*a, (*id).clone()))).collect();
        missing.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| natural_cmp(a.1, b.1)));
        for (aspect, identifier) in missing {
            let id = self.new_id();
            kept.push(StructureSegment { id, aspect, identifier: identifier.clone(), description: String::new(), defined: false, sort_key: String::new() });
        }
        self.structures.segments = kept;
        self.structures.sort();
    }
}

impl Structures {
    /// Whether the two hold the same structure management: everything but the hidden
    /// ids and the undefined rows, which follow from what the pages and devices use; the
    /// key of an undefined row counts where both have the row (a move), not where a page
    /// edit added or dropped it.
    pub fn same_content(&self, other: &Structures) -> bool {
        fn defined<'a>(s: &'a Structures, other: &Structures) -> Vec<(Aspect, &'a str, bool, &'a str, &'a str)> {
            let there: HashSet<(Aspect, &str)> = other.segments.iter().map(|e| (e.aspect, e.identifier.as_str())).collect();
            let kept = s.segments.iter().filter(|e| e.defined || (!e.sort_key.is_empty() && there.contains(&(e.aspect, e.identifier.as_str()))));
            let mut v: Vec<(Aspect, &str, bool, &str, &str)> = kept.map(|e| (e.aspect, e.identifier.as_str(), e.defined, e.description.as_str(), e.sort_key.as_str())).collect();
            v.sort();
            v
        }
        self.aspects == other.aspects
            && self.work_areas == other.work_areas
            && self.letters == other.letters
            && self.page_aspects == other.page_aspects
            && self.page_tree == other.page_tree
            && self.page_numbers == other.page_numbers
            && self.page_separator == other.page_separator
            && defined(self, other) == defined(other, self)
    }

    /// Gives the rows without an id the id of the row of `from` with the same identifier,
    /// and takes the rows of `from` this one lacks over, undefined (the sync that follows
    /// drops them when nothing needs them). For a project that went through a program that
    /// knows the identifiers by their text only (an external plugin).
    pub fn carry_ids(&mut self, from: &Structures) {
        let mut taken: HashSet<u64> = self.segments.iter().map(|s| s.id).filter(|id| *id != 0).collect();
        for s in self.segments.iter_mut().filter(|s| s.id == 0) {
            if let Some(f) = from.segments.iter().find(|f| f.aspect == s.aspect && f.identifier == s.identifier && !taken.contains(&f.id)) {
                s.id = f.id;
                taken.insert(f.id);
                if s.sort_key.is_empty() {
                    s.sort_key = f.sort_key.clone();
                }
            }
        }
        for f in &from.segments {
            if !self.segments.iter().any(|s| s.aspect == f.aspect && s.identifier == f.identifier) && taken.insert(f.id) {
                self.segments.push(StructureSegment { defined: false, description: String::new(), ..f.clone() });
            }
        }
        self.sort();
    }

    /// Joins the rows of the two sides of a merge ([`crate::collab::merge`]) into this
    /// one, which was taken from one of them: an identifier both have is one row and
    /// `theirs` keeps its id, unless another row here has that id (a level that was
    /// renamed and its old name used again); a row only one side has is taken over with
    /// its id, undefined (definitions belong to the side that holds the project lock),
    /// and the sync that follows drops it when nothing needs it. Two rows with one id
    /// (one side renamed the level) are told apart by that sync, which keeps the id of
    /// the one still in use.
    pub fn join(&mut self, theirs: &Structures, mine: &Structures) {
        let same = |a: &StructureSegment, b: &StructureSegment| a.aspect == b.aspect && a.identifier == b.identifier;
        for t in theirs.segments.iter().filter(|t| t.id != 0) {
            if let Some(i) = self.segments.iter().position(|s| same(s, t)) {
                if self.segments[i].id != t.id && !self.segments.iter().any(|s| s.id == t.id) {
                    self.segments[i].id = t.id;
                }
            }
        }
        for t in theirs.segments.iter().chain(&mine.segments) {
            if !self.segments.iter().any(|s| same(s, t)) {
                self.segments.push(StructureSegment { defined: false, description: String::new(), ..t.clone() });
            }
        }
        self.sort();
    }
}
