//! The structure part of a rename of a level (roadmap 2.2a PR 4): the texts of every holder
//! of an identifier and the rows of [`Structures::segments`], without the devices.
//!
//! [`Project::visit_levels`] is the one list of the model fields that hold an identifier or a pattern of
//! one ([`crate::structure::tag_fields::visit`] takes its levels from it). [`Project::rename_level`]
//! moves a level and the levels below it in all of them and in the rows (each row keeps its
//! id); it is what [`crate::engine::TypedOp::RenameSegment`] applies, and its inverse is the
//! same rename the other way round. Kept in the layer of the model, so that the engine can use it.

use super::options::Item;
use super::structure::{cmp_place, split_level, Aspect, Structures};
use super::{Page, Project};
use std::collections::BTreeSet;

/// What a visited text holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// A structure identifier without its sign (`A1.P2`).
    Level,
    /// A pattern of structure identifiers (`A1*`).
    Pattern,
}

/// The identifier of `aspect` of a page.
pub fn page_aspect(page: &Page, aspect: Aspect) -> &str {
    match aspect {
        Aspect::Assignment => &page.assignment,
        Aspect::Function => &page.function,
        Aspect::Installation => &page.installation,
        Aspect::Location => &page.location,
        Aspect::Other => &page.other,
        Aspect::Product => &page.product,
    }
}

/// The field of a page that holds `aspect`.
pub fn page_aspect_mut(page: &mut Page, aspect: Aspect) -> &mut String {
    match aspect {
        Aspect::Assignment => &mut page.assignment,
        Aspect::Function => &mut page.function,
        Aspect::Installation => &mut page.installation,
        Aspect::Location => &mut page.location,
        Aspect::Other => &mut page.other,
        Aspect::Product => &mut page.product,
    }
}

impl Project {
    /// Calls `f` with every identifier and pattern of the pages (also the parked ones) and their
    /// structure boxes, the report blocks, the pre-planning segments and the work areas.
    pub fn visit_levels(&mut self, f: &mut dyn FnMut(Held, Aspect, &mut String)) {
        self.pages.iter_mut().for_each(|pg| visit_page(pg, f));
        for p in self.model_options.options.iter_mut().flat_map(|o| o.parked.iter_mut()) {
            if let Item::Page(pg) = &mut p.item {
                visit_page(pg, f);
            }
        }
        for b in &mut self.report_blocks {
            f(Held::Level, Aspect::Function, &mut b.function);
            f(Held::Level, Aspect::Location, &mut b.location);
        }
        for s in &mut self.preplanning.segments {
            f(Held::Level, Aspect::Function, &mut s.function);
            f(Held::Level, Aspect::Location, &mut s.location);
        }
        for w in &mut self.structures.work_areas {
            for a in Aspect::ALL {
                f(Held::Pattern, a, w.filter.get_mut(a));
            }
        }
    }
}

fn visit_page(pg: &mut Page, f: &mut dyn FnMut(Held, Aspect, &mut String)) {
    for a in Aspect::ALL {
        f(Held::Level, a, page_aspect_mut(pg, a));
    }
    for dt in pg.area_structures_mut() {
        for a in Aspect::ALL {
            f(Held::Level, a, dt.get_mut(a));
        }
    }
}

/// `id` with its level `old` and the levels below renamed to `new` (`A1.P2` with `A1`
/// → `B1` is `B1.P2`); None if `id` is not `old` or below it.
pub fn renamed(aspect: Aspect, id: &str, old: &str, new: &str) -> Option<String> {
    if id == old {
        return Some(new.to_string());
    }
    let rest = id.strip_prefix(old)?;
    (rest.starts_with('.') || (aspect == Aspect::Product && rest.starts_with('-'))).then(|| format!("{new}{rest}"))
}

/// Whether `id` is the level `base` or lies below it.
pub fn at_or_below(aspect: Aspect, id: &str, base: &str) -> bool {
    id == base || id.strip_prefix(base).is_some_and(|rest| rest.starts_with('.') || (aspect == Aspect::Product && rest.starts_with('-')))
}

impl Structures {
    /// Renames the rows of the level `old` and those below it, each keeping its id. An
    /// identifier that exists already takes the renamed row's place: it stays (defined,
    /// when either was) and the renamed row goes. Returns the rows that went: their id and the id of the row they joined.
    pub fn rename_rows(&mut self, aspect: Aspect, old: &str, new: &str) -> Vec<(u64, u64)> {
        let moved: Vec<usize> = (0..self.segments.len()).filter(|&i| self.segments[i].aspect == aspect && renamed(aspect, &self.segments[i].identifier, old, new).is_some()).collect();
        let mut gone = BTreeSet::new();
        let mut joined = Vec::new();
        for &i in &moved {
            let Some(to) = renamed(aspect, &self.segments[i].identifier, old, new) else { continue };
            let kept = (0..self.segments.len()).find(|j| !moved.contains(j) && self.segments[*j].aspect == aspect && self.segments[*j].identifier == to);
            match kept {
                Some(j) => {
                    let (defined, description) = (self.segments[i].defined, std::mem::take(&mut self.segments[i].description));
                    if defined && !self.segments[j].defined {
                        self.segments[j].defined = true;
                        self.segments[j].description = description;
                    }
                    gone.insert(i);
                    joined.push((self.segments[i].id, self.segments[j].id));
                }
                None => {
                    // A key is a place among the identifiers of one level: one moved to another level loses it.
                    if self.segments[i].identifier == old && parent(aspect, old) != parent(aspect, new) {
                        self.segments[i].sort_key.clear();
                    }
                    self.segments[i].identifier = to;
                }
            }
        }
        // The file writes the rows by id, so that a rename changes the rows of the renamed levels only.
        let mut at = 0;
        self.segments.retain(|_| {
            at += 1;
            !gone.contains(&(at - 1))
        });
        self.sort();
        joined
    }

    /// Whether the rows are in the order [`Structures::sort`] gives them, each identifier once.
    fn rows_sorted(&self) -> bool {
        let places = self.places(self.segments.iter().map(|s| (s.aspect, s.identifier.as_str())));
        places.windows(2).all(|w| cmp_place(&w[0], &w[1]).is_lt())
    }
}

/// The identifier above `id` (None: a top level).
fn parent(aspect: Aspect, id: &str) -> Option<&str> {
    split_level(aspect, id).map(|(up, _, _)| up)
}

/// Why a level cannot be renamed by an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameError {
    /// No row has the id.
    Missing,
    /// The row does not hold the identifier the operation expects.
    Stale,
    /// The rename would join the level with another one (a merge), would move a level with a
    /// manual place to another level, or the rows are not in order.
    Invalid,
}

impl Project {
    /// Renames the level `before` of the row `id` and the levels below it to `after` in every
    /// holder ([`Project::visit_levels`]) and in the rows, which keep their ids. Fails, changing nothing, when no
    /// row has the id, the row is not `before`, or the rename is not a plain one: a row or text
    /// outside the renamed levels is `after` or lies below it (that is a merge, which this does not
    /// do) or the rows are not in order. With those checked, the rename the other way round
    /// restores the project exactly.
    pub fn rename_level(&mut self, id: u64, before: &str, after: &str) -> Result<(), RenameError> {
        let aspect = match self.structures.segments.iter().find(|s| s.id == id) {
            None => return Err(RenameError::Missing),
            Some(s) if s.identifier != before => return Err(RenameError::Stale),
            Some(s) => s.aspect,
        };
        let clear = |id: &str| renamed(aspect, id, before, after).is_some() || !at_or_below(aspect, id, after);
        let mut clear_texts = true;
        self.visit_levels(&mut |_, a, s| clear_texts &= a != aspect || clear(s));
        // The key of a row moved to another level is dropped, which this op could not undo.
        let keyed = self.structures.segments.iter().any(|s| s.id == id && !s.sort_key.is_empty());
        if keyed && parent(aspect, before) != parent(aspect, after) {
            return Err(RenameError::Invalid);
        }
        if before == after || !self.structures.rows_sorted() || !clear_texts || !self.structures.segments.iter().all(|s| s.aspect != aspect || clear(&s.identifier)) {
            return Err(RenameError::Invalid);
        }
        self.rename_level_texts(aspect, before, after);
        // A plain rename joins no rows (checked above).
        self.structures.rename_rows(aspect, before, after);
        Ok(())
    }

    /// The texts of every holder ([`Project::visit_levels`]) of the level `old` of `aspect` and the levels below
    /// it become those of `new`; the rows stay ([`Structures::rename_rows`]).
    pub fn rename_level_texts(&mut self, aspect: Aspect, old: &str, new: &str) {
        self.visit_levels(&mut |_, a, s| {
            if a == aspect {
                if let Some(to) = renamed(aspect, s, old, new) {
                    *s = to;
                }
            }
        });
    }
}
