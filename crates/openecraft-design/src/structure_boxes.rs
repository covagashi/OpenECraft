//! Structure boxes: rectangles on a schematic page whose devices take other structure
//! identifiers (`=` function, `+` location …) than the page (see
//! [`crate::structure::scope`]).
//!
//! Tags stay stored complete. A device takes the structure of the place of its main
//! function: an aspect of its tag equal to the structure in effect there is
//! inherited, any other aspect is the device's own and stays. When a main function
//! moves into or out of a box, or a box is moved, resized, changed or deleted,
//! [`follow`] renames the device (all its functions and data) so that its inherited
//! aspects match the new place; a tag that exists already is refused and reported
//! instead of merging two devices.
//!
//! Regions (roadmap 2.37, `crate::model::region`) give structure identifiers in the same way
//! with an outline of any shape; until device tags are derived from their structure (2.2b),
//! devices follow them by the same rename.

use openecraft_i18n::tr_fmt;
use crate::geom::{p, P, R};
use crate::issue::{Issue, Severity};
use crate::model::region::{self, Fault, Region};
use crate::model::{Page, Project, SymbolInst};
use crate::structure::{self, Aspect, Dt, Giver, Here, StructureBox};
use crate::symbols::Func;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The tag a device placed at `old_pos` on `old` gets at `new_pos` on `new`: aspects
/// whose structure box or region changed and that were inherited take the new value. Changes
/// of the page structure itself are left to `ops::set_page_structure`.
pub fn moved_tag(old: &Page, old_pos: P, new: &Page, new_pos: P, tag: &str) -> String {
    let (before, after) = (Here::at(old, old_pos), Here::at(new, new_pos));
    let mut dt = Dt::parse(tag);
    for a in Aspect::ALL {
        let (was, now) = (before.giver_of(a).map(|g| g.1), after.giver_of(a).map(|g| g.1));
        if (was.is_some() || now.is_some()) && was != now && dt.get(a) == before.scope.get(a) {
            *dt.get_mut(a) = after.scope.get(a).to_string();
        }
    }
    if dt == Dt::parse(tag) { tag.to_string() } else { dt.tag() }
}

/// Lets the devices follow the structure boxes and regions after a change from `before` to `prj`
/// (one undo step): main functions that kept their tag but now lie in another
/// structure scope get their device renamed. Returns the devices that could not
/// follow, with the reason.
pub fn follow(prj: &mut Project, before: &Project) -> Vec<String> {
    // Called after every edit in the editor: without boxes or regions there is nothing to do.
    let boxed: HashMap<u64, &Page> = before.pages.iter().filter(|p| structure::has_givers(p)).map(|p| (p.id, p)).collect();
    if boxed.is_empty() && !prj.pages.iter().any(structure::has_givers) {
        return Vec::new();
    }
    let mut moved: Vec<(&SymbolInst, String, String)> = Vec::new();
    for page in &prj.pages {
        let old = match boxed.get(&page.id) {
            Some(old) => *old,
            None if !structure::has_givers(page) => continue,
            None => match before.pages.iter().find(|o| o.id == page.id) {
                Some(old) => old,
                None => continue,
            },
        };
        if page == old {
            continue;
        }
        let was: HashMap<u64, _> = old.symbols.iter().map(|s| (s.id, s)).collect();
        for s in page.symbols.iter().filter(|s| !s.is_placement()) {
            let Some(o) = was.get(&s.id).filter(|o| !s.tag.is_empty() && o.tag == s.tag) else { continue };
            let to = moved_tag(old, o.pos, page, s.pos, &s.tag);
            if to != s.tag {
                moved.push((s, s.tag.clone(), to));
            }
        }
    }
    if moved.is_empty() {
        return Vec::new();
    }
    // Only main functions decide the structure of their device.
    let symbols = prj.symbol_table();
    let mut wanted: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (s, from, to) in moved {
        if matches!(symbols.get(&s.sym).map(|d| s.func(&d)), Some(Func::Main { .. })) {
            wanted.entry(from).or_default().insert(to);
        }
    }
    let mut problems = Vec::new();
    let mut existing = structure::device_tags(prj);
    for (from, targets) in wanted {
        if targets.len() > 1 {
            let list: Vec<&str> = targets.iter().map(String::as_str).collect();
            problems.push(tr_fmt!("{} keeps its structure: its main functions lie in different structure boxes or regions ({})", from, list.join(", ")));
            continue;
        }
        let Some(to) = targets.into_iter().next() else { continue };
        if existing.contains(&to) {
            problems.push(tr_fmt!("{} keeps its structure: {} exists already", from, to));
            continue;
        }
        if let Some(e) = crate::ops::rename_problem(prj, &from, &to) {
            problems.push(e);
            continue;
        }
        crate::ops::rename_device(prj, &from, &to);
        existing.remove(&from);
        existing.insert(to);
    }
    problems
}

/// Structure boxes that overlap without one lying inside the other (their common
/// area has no clear structure), boxes that set no identifier, devices inside a box
/// or region whose tag has another value for an aspect it sets, and the problems of
/// regions ([`region_problems`]).
pub fn problems(prj: &Project) -> Vec<Issue> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for (a, _) in structure::overlapping(pg) {
            v.push(crate::issue!(Severity::Warning, Some((pi, a)), "Structure boxes on page {} overlap without one lying inside the other: devices in both take the structure of the smaller one", pg.name));
        }
        for b in pg.structure_boxes.iter().filter(|b| b.identifiers().is_empty()) {
            v.push(crate::issue!(Severity::Info, Some((pi, b.id)), "Structure box on page {} sets no structure identifier", pg.name));
        }
        v.extend(region_problems(pi, pg));
        if !structure::has_givers(pg) {
            continue;
        }
        for s in pg.symbols.iter().filter(|s| !s.tag.is_empty() && !crate::device_boxes::continues_device(prj, pg, s)) {
            let (here, have) = (Here::at(pg, s.pos), Dt::parse(&s.tag));
            // The innermost giver of an aspect the tag has another value for.
            let giver = Aspect::ALL.into_iter().filter(|a| here.scope.get(*a) != have.get(*a)).find_map(|a| here.giver_of(a)).map(|g| g.0);
            match giver {
                Some(Giver::Box(id)) => {
                    let ids = pg.structure_boxes.iter().find(|b| b.id == id).map(StructureBox::identifiers).unwrap_or_default();
                    v.push(crate::issue!(Severity::Warning, Some((pi, s.id)), "{} is inside the structure box {} but has another structure", s.tag, ids));
                }
                Some(Giver::Region(id)) => {
                    let name = pg.regions.iter().find(|r| r.id == id).map(|r| region_name(pg, r)).unwrap_or_default();
                    v.push(crate::issue!(Severity::Warning, Some((pi, s.id)), "{} is inside the region {} but has another structure", s.tag, name));
                }
                None => {}
            }
        }
    }
    v
}

/// The name of a region in messages: its name, else what it gives; where that is empty or
/// another region of the page has it too, followed by where its label is (`Field [120, 40]`), so
/// that the message leads to one region without its hidden object id.
pub fn region_name(page: &Page, r: &Region) -> String {
    let title = r.title();
    if !title.is_empty() && !page.regions.iter().any(|o| o.id != r.id && o.title() == title) {
        return title;
    }
    let at = r.label_pos();
    format!("{title} [{:.0}, {:.0}]", at.x, at.y).trim_start().to_string()
}

/// The name of a structure box in messages: its identifiers, else where its label is.
fn box_name(b: &StructureBox) -> String {
    let ids = b.identifiers();
    if !ids.is_empty() {
        return ids;
    }
    let at = label_pos(b);
    format!("[{:.0}, {:.0}]", at.x, at.y)
}

/// Whether two regions give an object on their common edge different values: an aspect both
/// set differently, or a property both have a different value of. Different aspects or keys
/// do not clash: the object takes each from the region that has it.
fn clash(a: &Region, b: &Region) -> bool {
    Aspect::ALL.into_iter().any(|x| !a.assigns.get(x).is_empty() && !b.assigns.get(x).is_empty() && a.assigns.get(x) != b.assigns.get(x))
        || a.values.iter().any(|(k, v)| b.values.get(k).is_some_and(|w| w != v))
}

/// Whether both give a value for one aspect.
fn share_aspect(a: &Dt, b: &Dt) -> bool {
    Aspect::ALL.into_iter().any(|x| !a.get(x).is_empty() && !b.get(x).is_empty())
}

/// Whether the two regions compete for what the objects in their common area take: they are of
/// one kind, give one aspect or give a value of one property.
fn compete(a: &Region, b: &Region) -> bool {
    a.kind() == b.kind() || share_aspect(&a.assigns, &b.assigns) || a.values.keys().any(|k| b.values.contains_key(k))
}

/// Regions with an outline that is no region; regions that overlap without one lying inside
/// the other while they compete (see [`compete`]), and regions that overlap a structure box so
/// while both give one aspect: their common area has no clear structure; and objects on the
/// common edge of two regions that give them different values (see [`clash`]).
fn region_problems(pi: usize, pg: &Page) -> Vec<Issue> {
    let mut v = Vec::new();
    // Each outline is checked once per run.
    let mut valid: Vec<&Region> = Vec::new();
    for r in &pg.regions {
        let (at, name, page) = (Some((pi, r.id)), region_name(pg, r), &pg.name);
        match region::check_polygon(&r.polygon) {
            Ok(()) => valid.push(r),
            Err(Fault::TooFewCorners) => v.push(crate::issue!(Severity::Error, at, "Region {} on page {} has fewer than 3 corners", name, page)),
            Err(Fault::TooManyCorners) => v.push(crate::issue!(Severity::Error, at, "Region {} on page {} has more than {} corners", name, page, region::MAX_CORNERS)),
            Err(Fault::NotFinite) => v.push(crate::issue!(Severity::Error, at, "Region {} on page {} has a corner that is no finite number", name, page)),
            Err(Fault::TooFar) => v.push(crate::issue!(Severity::Error, at, "Region {} on page {} has a corner more than {} mm from the origin", name, page, region::MAX_COORD)),
            Err(Fault::NoArea) => v.push(crate::issue!(Severity::Error, at, "Region {} on page {} encloses no area", name, page)),
            Err(Fault::Crosses) => v.push(crate::issue!(Severity::Error, at, "The outline of region {} on page {} crosses itself", name, page)),
        }
    }
    for (i, r) in valid.iter().enumerate() {
        for o in valid[i + 1..].iter().filter(|o| compete(r, o) && r.bounds().expand(region::EDGE_TOL).overlaps(&o.bounds())) {
            if r.overlaps_without_nesting(&o.polygon) {
                v.push(crate::issue!(Severity::Warning, Some((pi, r.id)), "Regions {} and {} on page {} overlap without one lying inside the other", region_name(pg, r), region_name(pg, o), pg.name));
            }
        }
        for b in pg.structure_boxes.iter().filter(|b| share_aspect(&r.assigns, &b.structure) && r.bounds().expand(region::EDGE_TOL).overlaps(&b.rect())) {
            if r.overlaps_without_nesting(&b.outline()) {
                v.push(crate::issue!(Severity::Warning, Some((pi, r.id)), "Region {} and structure box {} on page {} overlap without one lying inside the other", region_name(pg, r), box_name(b), pg.name));
            }
        }
    }
    for s in pg.symbols.iter().filter(|s| !s.tag.is_empty()) {
        let on: Vec<&Region> = valid.iter().copied().filter(|r| r.bounds().expand(region::EDGE_TOL).contains(s.pos) && r.on_outline(s.pos)).collect();
        let split = on.iter().enumerate().find_map(|(i, a)| {
            on[i + 1..].iter().find(|b| clash(a, b) && !a.encloses(&b.polygon) && !b.encloses(&a.polygon)).map(|b| (*a, *b))
        });
        if let Some((a, b)) = split {
            v.push(crate::issue!(Severity::Warning, Some((pi, s.id)), "{} lies on the common edge of the regions {} and {}, which give it different values", s.tag, region_name(pg, a), region_name(pg, b)));
        }
    }
    v
}

/// Whether a crossing selection window `sel` leaves out the structure box or region `id` that its
/// bounds alone would select: a crossing window inside one touches its devices, not it, and one
/// that touches only the bounds of a region, not its outline or inside, misses the region.
pub fn window_passes_over(page: &Page, id: u64, sel: R, crossing: bool) -> bool {
    if !crossing {
        return false;
    }
    if page.structure_boxes.iter().any(|b| b.id == id && b.rect().contains_rect(&sel)) {
        return true;
    }
    page.regions.iter().find(|r| r.id == id).is_some_and(|r| r.encloses(&sel.corners()) || !r.touches(sel))
}

/// A new structure box with the corners `a` and `b` (in any order).
pub fn new_box(prj: &mut Project, a: P, b: P, structure: Dt, description: &str) -> StructureBox {
    let r = R::from_points(a, b);
    StructureBox { id: prj.new_id(), a: r.min, b: r.max, structure: clean(structure), description: description.to_string(), ..Default::default() }
}

/// The aspects of a box without prefix signs and blanks, without a device name.
pub fn clean(dt: Dt) -> Dt {
    let mut out = Dt::default();
    for a in Aspect::ALL {
        *out.get_mut(a) = structure::clean_aspect(dt.get(a));
    }
    out
}

/// Lines of the box label: the identifiers it sets and the description.
pub fn label_lines(b: &StructureBox) -> Vec<String> {
    [b.identifiers(), b.description.clone()].into_iter().filter(|l| !l.is_empty()).collect()
}

/// Where the label lines start: inside the chosen corner, shifted by the offset.
pub fn label_pos(b: &StructureBox) -> P {
    let r = b.rect();
    let m = 1.0;
    let corner = match b.label {
        structure::BoxCorner::TopLeft => p(r.min.x + m, r.min.y + m),
        structure::BoxCorner::TopRight => p(r.max.x - m, r.min.y + m),
        structure::BoxCorner::BottomLeft => p(r.min.x + m, r.max.y - m),
        structure::BoxCorner::BottomRight => p(r.max.x - m, r.max.y - m),
    };
    corner + b.label_offset
}

/// Distance of `q` from the outline of the box.
pub fn outline_distance(b: &StructureBox, q: P) -> f32 {
    let corners = b.outline();
    (0..4).map(|i| crate::geom::dist_to_segment(q, corners[i], corners[(i + 1) % 4])).fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests;
