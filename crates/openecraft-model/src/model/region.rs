//! Regions (roadmap 2.37, `docs/architecture/domain-model.md#regions`): objects with a closed
//! outline on a page that give the objects inside them structure identifiers and property
//! values. Which objects lie inside is geometry, asked when read ([`Page::regions_at`]); nothing
//! about it is stored on the objects.

use super::properties::Values;
use super::structure::Dt;
use super::Page;
use crate::geom::{dist_to_segment, P, R};
use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};

/// The kind of a region without one: a structure box.
pub const STRUCTURE_BOX: &str = "structure_box";

/// The most corners an outline may have: its checks compare every edge with every other.
pub const MAX_CORNERS: usize = 1000;

/// The largest coordinate of a corner in mm (a kilometre): far beyond any page, small enough
/// that an edge is drawn in a bounded number of strokes and computed without losing precision.
pub const MAX_COORD: f32 = 1.0e6;

/// How close to an edge a point counts as on it (mm), for every test of the outline and for
/// the bounds that come before them.
pub const EDGE_TOL: f32 = 0.01;

/// Why an outline is no region ([`check_polygon`]); the check of the structure gives each its
/// own message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    TooFewCorners,
    TooManyCorners,
    NotFinite,
    TooFar,
    NoArea,
    Crosses,
}

impl Fault {
    /// The reason as a sentence, for the commands that refuse the outline.
    pub fn message(self) -> String {
        match self {
            Fault::TooFewCorners => tr("A region needs at least 3 corners").into(),
            Fault::TooManyCorners => tr_fmt!("A region has at most {} corners", MAX_CORNERS),
            Fault::NotFinite => tr("A corner of the region is no finite number").into(),
            Fault::TooFar => tr_fmt!("A corner of the region lies more than {} mm from the origin", MAX_COORD),
            Fault::NoArea => tr("The outline of the region encloses no area").into(),
            Fault::Crosses => tr("The outline of the region crosses itself").into(),
        }
    }
}

/// A region on a page: the objects whose insertion point lies inside `polygon` (edges included)
/// take the aspects of `assigns` instead of the page's and, for properties that opt in
/// (`PropDef::inherit_from_region`), the values of `values`. Regions nest by their geometry: of
/// nested regions the innermost wins.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Region {
    pub id: u64,
    /// Shown name; need not be unique.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Region type (`structure_box`, `device_box`, `macro_box`, `mounting_panel` or a company
    /// key, as the help of the `kind` parameter of the region commands lists them); empty =
    /// [`STRUCTURE_BOX`]. For now it only groups regions for the overlap check: every type gives
    /// structure identifiers and values like a structure box.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Corners of the closed outline in page coordinates (at least 3, not crossing itself).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<P>,
    /// Structure identifiers the region gives (without prefix signs); `name` is not used.
    #[serde(skip_serializing_if = "crate::model::stored_default", with = "super::structure_refs::box_structure")]
    pub assigns: Dt,
    /// Property values the objects inside take while they have none of their own.
    #[serde(skip_serializing_if = "Values::is_empty")]
    pub values: Values,
}

impl Region {
    /// The kind, [`STRUCTURE_BOX`] for none.
    pub fn kind(&self) -> &str {
        if self.kind.is_empty() { STRUCTURE_BOX } else { &self.kind }
    }

    pub fn bounds(&self) -> R {
        let mut r = R::nothing();
        for q in &self.polygon {
            r.extend(*q);
        }
        r
    }

    /// Area enclosed by the outline.
    pub fn area(&self) -> f32 {
        area(&self.polygon)
    }

    /// Whether `q` lies inside the outline or on it.
    pub fn contains(&self, q: P) -> bool {
        contains(&self.polygon, q)
    }

    /// Whether the outline of `other` lies inside this one (touching included).
    pub fn encloses(&self, other: &[P]) -> bool {
        encloses(&self.polygon, other)
    }

    /// Whether the two outlines overlap without one lying inside the other (see [`overlaps`]).
    pub fn overlaps_without_nesting(&self, other: &[P]) -> bool {
        overlaps(&self.polygon, other)
    }

    /// Whether a crossing selection window `w` touches the outline or its inside (not only its
    /// bounds): a corner of one lies in the other or an edge of the outline meets the window.
    pub fn touches(&self, w: R) -> bool {
        let corners = w.corners();
        self.polygon.iter().any(|q| w.contains(*q)) || corners.iter().any(|q| self.contains(*q)) || edges(&self.polygon).any(|(a, b)| edges(&corners).any(|(c, d)| segments_meet(a, b, c, d)))
    }

    /// Where the label starts: inside the outline at its top left, whatever corner the outline
    /// starts with (the top left of the bounds, else the top left corner, else any corner,
    /// moved 1 mm inwards; the middle of the bounds as the last resort).
    pub fn label_pos(&self) -> P {
        let b = self.bounds();
        let inward = |q: P| [P { x: q.x + 1.0, y: q.y + 1.0 }, P { x: q.x - 1.0, y: q.y + 1.0 }, P { x: q.x + 1.0, y: q.y - 1.0 }, P { x: q.x - 1.0, y: q.y - 1.0 }];
        let mut corners = self.polygon.clone();
        corners.sort_by(|a, c| (a.y, a.x).partial_cmp(&(c.y, c.x)).unwrap_or(std::cmp::Ordering::Equal));
        std::iter::once(b.min).chain(corners).flat_map(inward).find(|q| strictly_inside(&self.polygon, *q)).unwrap_or_else(|| b.center())
    }

    /// Whether `q` lies on the outline.
    pub fn on_outline(&self, q: P) -> bool {
        on_outline(&self.polygon, q)
    }

    /// Distance of `q` from the nearest edge of the outline (infinite without edges): where a
    /// click picks the region.
    pub fn outline_distance(&self, q: P) -> f32 {
        if self.polygon.len() < 2 {
            return f32::INFINITY;
        }
        edges(&self.polygon).map(|(a, b)| dist_to_segment(q, a, b)).fold(f32::INFINITY, f32::min)
    }

    /// Whether the region gives a structure identifier.
    pub fn gives_structure(&self) -> bool {
        !self.assigns.structure().is_empty()
    }

    /// How lists name the region: its name, else its identifiers, else nothing (like other
    /// items without a name; the object id is hidden).
    pub fn title(&self) -> String {
        [self.name.clone(), self.identifiers()].into_iter().find(|t| !t.is_empty()).unwrap_or_default()
    }

    /// The identifiers the region gives, e.g. `=A1+CAB1` (empty if none).
    pub fn identifiers(&self) -> String {
        self.assigns.structure()
    }
}

/// The edges of a closed outline.
fn edges(poly: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    (0..poly.len()).map(move |i| (poly[i], poly[(i + 1) % poly.len()]))
}

/// Area of a closed outline (shoelace formula).
pub fn area(poly: &[P]) -> f32 {
    (edges(poly).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>() * 0.5).abs()
}

/// Whether `q` lies on the closed outline.
pub fn on_outline(poly: &[P], q: P) -> bool {
    edges(poly).any(|(a, b)| dist_to_segment(q, a, b) < EDGE_TOL)
}

/// Whether `q` lies inside the closed outline or on it (crossing number).
pub fn contains(poly: &[P], q: P) -> bool {
    if poly.len() < 3 {
        return false;
    }
    if on_outline(poly, q) {
        return true;
    }
    let mut inside = false;
    for (a, b) in edges(poly) {
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}

fn cross(o: P, a: P, b: P) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// Whether the segments cross at a point inside both (touching and overlapping on a line do not count).
fn segments_cross(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// Whether the segments cross, touch or overlap on a line.
fn segments_meet(a: P, b: P, c: P, d: P) -> bool {
    segments_cross(a, b, c, d) || [dist_to_segment(a, c, d), dist_to_segment(b, c, d), dist_to_segment(c, a, b), dist_to_segment(d, a, b)].iter().any(|x| *x < EDGE_TOL)
}

/// Whether an edge of one outline crosses an edge of the other.
fn crosses(a: &[P], b: &[P]) -> bool {
    edges(a).any(|(p1, p2)| edges(b).any(|(q1, q2)| segments_cross(p1, p2, q1, q2)))
}

/// Whether the outline `b` lies inside the outline `a` (touching included). Besides its corners
/// the middle of every piece of an edge of `b` between the corners of `a` on it must lie in `a`:
/// an edge of `b` that only touches `a` at corners or runs along an edge of `a` may still leave it
/// (the notch of a U).
pub fn encloses(a: &[P], b: &[P]) -> bool {
    if b.is_empty() || crosses(a, b) || !b.iter().all(|q| contains(a, *q)) {
        return false;
    }
    edges(b).all(|(p, q)| {
        let d = q - p;
        let l2 = d.x * d.x + d.y * d.y;
        if l2 <= f32::EPSILON {
            return true;
        }
        let mut ts: Vec<f32> = a.iter().filter(|v| dist_to_segment(**v, p, q) < EDGE_TOL).map(|v| ((v.x - p.x) * d.x + (v.y - p.y) * d.y) / l2).collect();
        ts.extend([0.0, 1.0]);
        ts.sort_by(f32::total_cmp);
        ts.windows(2).all(|w| {
            let t = (w[0] + w[1]) * 0.5;
            contains(a, P { x: p.x + d.x * t, y: p.y + d.y * t })
        })
    })
}

/// Whether `q` lies inside the outline and not on it.
fn strictly_inside(poly: &[P], q: P) -> bool {
    !on_outline(poly, q) && contains(poly, q)
}

/// The corners and the middles of the edges of an outline: where an outline that shares edge
/// lines with another shows whether their insides meet.
fn samples(poly: &[P]) -> impl Iterator<Item = P> + '_ {
    edges(poly).flat_map(|(a, b)| [a, P { x: (a.x + b.x) * 0.5, y: (a.y + b.y) * 0.5 }])
}

/// Whether two outlines share inside area without one lying inside the other; equal outlines
/// overlap too (their common area has no innermost one). Outlines that only touch, side by side
/// on a common edge, do not overlap.
pub fn overlaps(a: &[P], b: &[P]) -> bool {
    let (ab, ba) = (encloses(a, b), encloses(b, a));
    if ab || ba {
        return ab && ba;
    }
    crosses(a, b) || samples(b).any(|q| strictly_inside(a, q)) || samples(a).any(|q| strictly_inside(b, q))
}

/// The outline without a last corner that repeats the first: closed rings of other formats
/// (GeoJSON, WKT, DXF) list it, a region is closed anyway.
pub fn without_closing_corner(mut poly: Vec<P>) -> Vec<P> {
    if poly.len() > 3 && poly.first().zip(poly.last()).is_some_and(|(a, z)| a.dist(*z) < EDGE_TOL) {
        poly.pop();
    }
    poly
}

/// Refuses an outline that is no region: fewer than 3 or more than [`MAX_CORNERS`] corners, a
/// coordinate that is no finite number or lies beyond [`MAX_COORD`], no area, or edges that
/// cross, touch or run over each other (a retraced edge would count its area twice and its
/// inside as outside).
pub fn check_polygon(poly: &[P]) -> Result<(), Fault> {
    if poly.len() < 3 {
        return Err(Fault::TooFewCorners);
    }
    if poly.len() > MAX_CORNERS {
        return Err(Fault::TooManyCorners);
    }
    if poly.iter().any(|q| !q.x.is_finite() || !q.y.is_finite()) {
        return Err(Fault::NotFinite);
    }
    if poly.iter().any(|q| q.x.abs() > MAX_COORD || q.y.abs() > MAX_COORD) {
        return Err(Fault::TooFar);
    }
    if area(poly) <= EDGE_TOL {
        return Err(Fault::NoArea);
    }
    let n = poly.len();
    for i in 0..n {
        let (a, b, c) = (poly[i], poly[(i + 1) % n], poly[(i + 2) % n]);
        // A corner on no edge of its own, and an edge that turns back on the one before.
        if dist_to_segment(a, b, b) < EDGE_TOL || dist_to_segment(c, a, b) < EDGE_TOL || dist_to_segment(a, b, c) < EDGE_TOL {
            return Err(Fault::Crosses);
        }
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if segments_meet(poly[i], poly[(i + 1) % n], poly[j], poly[(j + 1) % n]) {
                return Err(Fault::Crosses);
            }
        }
    }
    Ok(())
}

impl Page {
    /// The regions of the page that contain `q`, innermost (smallest, of equal ones the lower id)
    /// first: the containment query of `docs/architecture/queries.md#regions`. The order is the
    /// one of `structure::givers_at`, so structure and property values come from the same region.
    pub fn regions_at(&self, q: P) -> Vec<&Region> {
        let mut v: Vec<(f32, &Region)> = self.regions.iter().filter(|r| r.bounds().expand(EDGE_TOL).contains(q) && r.contains(q)).map(|r| (r.area(), r)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
        v.into_iter().map(|(_, r)| r).collect()
    }

    /// The structure identifiers the structure boxes and regions of the page give.
    pub fn area_structures(&self) -> impl Iterator<Item = &Dt> {
        self.structure_boxes.iter().map(|b| &b.structure).chain(self.regions.iter().map(|r| &r.assigns))
    }

    /// [`Page::area_structures`] to change them.
    pub fn area_structures_mut(&mut self) -> impl Iterator<Item = &mut Dt> {
        self.structure_boxes.iter_mut().map(|b| &mut b.structure).chain(self.regions.iter_mut().map(|r| &mut r.assigns))
    }
}

#[cfg(test)]
mod tests;
