//! A spatial index of one page (R-trees): the items whose boxes touch a point, for hit
//! tests, and the drawn geometry near a point, for object snaps (endpoint, midpoint,
//! intersection, perpendicular, tangent, centre). Both take time with the number of
//! items found, not with the number on the page. The index is built from a page and
//! rebuilt when the page changes; it holds no reference to the project.

use rstar::{RTree, RTreeObject, AABB};

use crate::geom::{dist_to_segment, p, P, R};
use crate::graphics;
use crate::model::{Project, ShapeKind};
use crate::render;

/// The kinds of items of a page a hit test looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Symbol,
    CableDef,
    ConnDef,
    Junction,
    Wire,
    Dimension,
    Shape,
    StructureBox,
    Image,
}

const KINDS: usize = 10;

fn corners(r: R) -> AABB<[f32; 2]> {
    AABB::from_corners([r.min.x, r.min.y], [r.max.x, r.max.y])
}

struct Item {
    kind: Kind,
    idx: usize,
    rect: R,
}

impl RTreeObject for Item {
    type Envelope = AABB<[f32; 2]>;
    fn envelope(&self) -> Self::Envelope {
        corners(self.rect)
    }
}

/// The indices (in their vectors of the page) of the items near a point, highest
/// index first: the order of drawing reversed, so the first one is on top.
#[derive(Default, Debug, PartialEq)]
pub struct Near([Vec<usize>; KINDS]);

impl Near {
    pub fn of(&self, kind: Kind) -> &[usize] {
        &self.0[kind as usize]
    }
}

/// One kind of object snap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapKind {
    Endpoint,
    Intersection,
    Midpoint,
    Centre,
    /// Foot of the perpendicular from the last point.
    Perpendicular,
    /// Where a line from the last point touches a circle or arc.
    Tangent,
}

impl SnapKind {
    pub const ALL: [SnapKind; 6] =
        [SnapKind::Endpoint, SnapKind::Midpoint, SnapKind::Intersection, SnapKind::Perpendicular, SnapKind::Tangent, SnapKind::Centre];

    /// English name (translate with `tr`).
    pub const fn name(self) -> &'static str {
        use openecraft_i18n::tr_const;
        match self {
            SnapKind::Endpoint => tr_const!("Endpoint"),
            SnapKind::Midpoint => tr_const!("Midpoint"),
            SnapKind::Intersection => tr_const!("Intersection"),
            SnapKind::Perpendicular => tr_const!("Perpendicular"),
            SnapKind::Tangent => tr_const!("Tangent"),
            SnapKind::Centre => tr_const!("Centre point"),
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The object snaps that are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SnapKinds(u8);

impl SnapKinds {
    pub fn has(self, kind: SnapKind) -> bool {
        self.0 & kind.bit() != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn toggled(self, kind: SnapKind) -> SnapKinds {
        SnapKinds(self.0 ^ kind.bit())
    }
}

/// A point found by an object snap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub point: P,
    pub kind: SnapKind,
}

/// What an object snap sees of the drawing. Angles are degrees, counter-clockwise on
/// the page like the arcs of the shapes (y points down).
#[derive(Clone, Copy, Debug)]
enum Prim {
    Point(P),
    Centre(P),
    Seg(P, P),
    Circle { c: P, r: f32 },
    Arc { c: P, r: f32, start: f32, sweep: f32 },
}

struct Geo {
    rect: R,
    prim: Prim,
}

impl RTreeObject for Geo {
    type Envelope = AABB<[f32; 2]>;
    fn envelope(&self) -> Self::Envelope {
        corners(self.rect)
    }
}

fn on_circle(c: P, r: f32, deg: f32) -> P {
    let t = deg.to_radians();
    p(c.x + r * t.cos(), c.y - r * t.sin())
}

fn angle_of(c: P, q: P) -> f32 {
    (-(q.y - c.y)).atan2(q.x - c.x).to_degrees()
}

fn in_sweep(start: f32, sweep: f32, deg: f32) -> bool {
    let d = if sweep >= 0.0 { (deg - start).rem_euclid(360.0) } else { (start - deg).rem_euclid(360.0) };
    d <= sweep.abs() + 1e-3
}

impl Prim {
    fn rect(self) -> R {
        match self {
            Prim::Point(q) | Prim::Centre(q) => R::from_points(q, q),
            Prim::Seg(a, b) => R::from_points(a, b),
            Prim::Circle { c, r } | Prim::Arc { c, r, .. } => R::from_points(c, c).expand(r),
        }
    }

    /// Does `q` (known to be on the circle of an arc) lie on this primitive?
    fn holds(self, q: P) -> bool {
        match self {
            Prim::Arc { c, start, sweep, .. } => in_sweep(start, sweep, angle_of(c, q)),
            _ => true,
        }
    }

    fn distance(self, q: P) -> f32 {
        match self {
            Prim::Point(o) | Prim::Centre(o) => q.dist(o),
            Prim::Seg(a, b) => dist_to_segment(q, a, b),
            Prim::Circle { c, r } => (q.dist(c) - r).abs(),
            Prim::Arc { c, r, start, sweep } => match in_sweep(start, sweep, angle_of(c, q)) {
                true => (q.dist(c) - r).abs(),
                false => q.dist(on_circle(c, r, start)).min(q.dist(on_circle(c, r, start + sweep))),
            },
        }
    }

    /// Points of the primitive itself: ends, middle, centre.
    fn points(self, out: &mut Vec<Snap>) {
        let mut add = |point, kind| out.push(Snap { point, kind });
        match self {
            Prim::Point(q) => add(q, SnapKind::Endpoint),
            Prim::Centre(q) => add(q, SnapKind::Centre),
            Prim::Seg(a, b) => {
                add(a, SnapKind::Endpoint);
                add(b, SnapKind::Endpoint);
                add((a + b) * 0.5, SnapKind::Midpoint);
            }
            Prim::Circle { c, .. } => add(c, SnapKind::Centre),
            Prim::Arc { c, r, start, sweep } => {
                add(c, SnapKind::Centre);
                add(on_circle(c, r, start), SnapKind::Endpoint);
                add(on_circle(c, r, start + sweep), SnapKind::Endpoint);
                add(on_circle(c, r, start + sweep / 2.0), SnapKind::Midpoint);
            }
        }
    }

    /// Where the line from `from` meets this primitive at a right angle.
    fn perpendicular(self, from: P, out: &mut Vec<P>) {
        match self {
            Prim::Seg(a, b) => {
                let ab = b - a;
                let l2 = ab.x * ab.x + ab.y * ab.y;
                let t = ((from.x - a.x) * ab.x + (from.y - a.y) * ab.y) / l2;
                if l2 > f32::EPSILON && (0.0..=1.0).contains(&t) {
                    out.push(a + ab * t);
                }
            }
            Prim::Circle { c, r } | Prim::Arc { c, r, .. } if from.dist(c) > f32::EPSILON => {
                let u = (from - c) * (1.0 / from.dist(c));
                out.extend([c + u * r, c - u * r].into_iter().filter(|q| self.holds(*q)));
            }
            _ => {}
        }
    }

    /// Where a line from `from` (outside) touches this circle or arc.
    fn tangent(self, from: P, out: &mut Vec<P>) {
        let (Prim::Circle { c, r } | Prim::Arc { c, r, .. }) = self else { return };
        let d = from.dist(c);
        if d <= r || r <= 0.0 {
            return;
        }
        let u = (from - c) * (1.0 / d);
        let turn = (r / d).acos().to_degrees();
        // `turned` goes counter-clockwise on the page, like the angles here.
        out.extend([turn, -turn].into_iter().map(|a| c + u.turned(a) * r).filter(|q| self.holds(*q)));
    }
}

/// Where two primitives cross.
fn crossings(a: Prim, b: Prim, out: &mut Vec<P>) {
    match (a, b) {
        (Prim::Seg(p1, p2), Prim::Seg(q1, q2)) => {
            let (r, s) = (p2 - p1, q2 - q1);
            let den = r.x * s.y - r.y * s.x;
            if den.abs() <= f32::EPSILON {
                return;
            }
            let d = q1 - p1;
            let t = (d.x * s.y - d.y * s.x) / den;
            let u = (d.x * r.y - d.y * r.x) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                out.push(p1 + r * t);
            }
        }
        (Prim::Seg(a, b), round @ (Prim::Circle { c, r } | Prim::Arc { c, r, .. }))
        | (round @ (Prim::Circle { c, r } | Prim::Arc { c, r, .. }), Prim::Seg(a, b)) => {
            let (d, f) = (b - a, a - c);
            let (qa, qb, qc) = (d.x * d.x + d.y * d.y, 2.0 * (f.x * d.x + f.y * d.y), f.x * f.x + f.y * f.y - r * r);
            let disc = qb * qb - 4.0 * qa * qc;
            if qa <= f32::EPSILON || disc < 0.0 {
                return;
            }
            let root = disc.sqrt();
            for t in [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)] {
                let at = a + d * t;
                if (0.0..=1.0).contains(&t) && round.holds(at) {
                    out.push(at);
                }
            }
        }
        _ => {}
    }
}

/// The index of one page.
#[derive(Default)]
pub struct PageIndex {
    items: RTree<Item>,
    geo: RTree<Geo>,
}

/// Most primitives one snap looks at, and of those most that are tested against each
/// other for intersections: a very dense spot snaps to what is found first.
const MAX_NEAR: usize = 256;
const MAX_CROSS: usize = 48;

impl PageIndex {
    /// Indexes page `page_i` of `prj`.
    pub fn of_page(prj: &Project, page_i: usize) -> PageIndex {
        let page = &prj.pages[page_i];
        let mut items = Vec::new();
        let mut geo = Vec::new();
        let mut item = |kind, idx, rect: R| {
            if rect.is_valid() && [rect.min.x, rect.min.y, rect.max.x, rect.max.y].iter().all(|v| v.is_finite()) {
                items.push(Item { kind, idx, rect });
            }
        };
        for (i, t) in page.texts.iter().enumerate() {
            item(Kind::Text, i, render::text_bounds(prj, page_i, t));
        }
        for (i, s) in page.symbols.iter().enumerate() {
            let Some(def) = prj.symbol(&s.sym) else { continue };
            item(Kind::Symbol, i, s.bounds(&def));
            geo.extend((0..def.pins.len()).map(|n| Prim::Point(def.pin_world(n, s.pos, s.rot, s.mirror))));
        }
        for (i, c) in page.cable_defs.iter().enumerate() {
            item(Kind::CableDef, i, R::from_points(c.a, c.b));
            for r in render::cable_def_text_bounds(prj, page, c) {
                item(Kind::CableDef, i, r);
            }
            geo.push(Prim::Seg(c.a, c.b));
        }
        for (i, c) in page.conn_defs.iter().enumerate().filter(|(_, c)| !c.hidden && c.planned().is_none()) {
            item(Kind::ConnDef, i, R::from_points(c.pos, c.pos));
        }
        for (i, j) in page.junctions.iter().enumerate() {
            item(Kind::Junction, i, R::from_points(j.pos, j.pos));
            geo.push(Prim::Point(j.pos));
        }
        for (i, w) in page.wires.iter().enumerate() {
            let mut r = R::nothing();
            w.drawn_points().into_iter().for_each(|q| r.extend(q));
            item(Kind::Wire, i, r);
            // A curved wire offers its ends only.
            match w.bend {
                None => geo.push(Prim::Seg(w.a, w.b)),
                Some(_) => geo.extend([Prim::Point(w.a), Prim::Point(w.b)]),
            }
        }
        for (i, d) in page.graphics().dimensions().iter().enumerate() {
            item(Kind::Dimension, i, graphics::dim_bounds(d).expand(2.5));
        }
        for (i, s) in page.graphics().shapes().iter().enumerate() {
            item(Kind::Shape, i, graphics::drawn_bounds(s, render::shape_width(s, graphics::Look::of(prj, &s.layer))));
            if graphics::shown(prj, &s.layer, false) {
                shape_prims(s, &mut geo);
            }
        }
        for (i, b) in page.structure_boxes.iter().enumerate() {
            item(Kind::StructureBox, i, b.rect());
        }
        for (i, img) in page.graphics().images().iter().enumerate() {
            let r = R::from_points(img.a, img.b);
            item(Kind::Image, i, R::from_points(r.center(), r.center()).expand(r.width().hypot(r.height()) / 2.0));
        }
        let geo = geo.into_iter().map(|prim| Geo { rect: prim.rect(), prim }).collect();
        PageIndex { items: RTree::bulk_load(items), geo: RTree::bulk_load(geo) }
    }

    /// The items whose boxes come within `margin` of `q`.
    pub fn near(&self, q: P, margin: f32) -> Near {
        let mut near = Near::default();
        for it in self.items.locate_in_envelope_intersecting(&corners(R::from_points(q, q).expand(margin))) {
            near.0[it.kind as usize].push(it.idx);
        }
        for v in &mut near.0 {
            v.sort_unstable_by(|a, b| b.cmp(a));
            v.dedup();
        }
        near
    }

    /// The object snap for the pointer at `q`: the nearest point of the kinds in `on`
    /// within `radius`. Perpendicular and tangent need `from`, the last point of the
    /// line being drawn, and apply where `q` is within `radius` of the object; they
    /// are taken when no point is near.
    pub fn snap(&self, q: P, radius: f32, from: Option<P>, on: SnapKinds) -> Option<Snap> {
        if on.is_empty() {
            return None;
        }
        let window = corners(R::from_points(q, q).expand(radius));
        let near: Vec<Prim> = self.geo.locate_in_envelope_intersecting(&window).take(MAX_NEAR).map(|g| g.prim).collect();
        let mut found = Vec::new();
        near.iter().for_each(|pr| pr.points(&mut found));
        if on.has(SnapKind::Intersection) {
            let mut at = Vec::new();
            let few = &near[..near.len().min(MAX_CROSS)];
            for (i, a) in few.iter().enumerate() {
                few[i + 1..].iter().for_each(|b| crossings(*a, *b, &mut at));
            }
            found.extend(at.into_iter().map(|point| Snap { point, kind: SnapKind::Intersection }));
        }
        let point = found
            .into_iter()
            .filter(|s| on.has(s.kind) && s.point.dist(q) <= radius)
            .min_by(|a, b| a.point.dist(q).total_cmp(&b.point.dist(q)).then(a.kind.cmp(&b.kind)));
        if point.is_some() {
            return point;
        }
        let from = from?;
        let mut best: Option<(f32, Snap)> = None;
        for pr in near.iter().filter(|pr| pr.distance(q) <= radius) {
            let mut feet = Vec::new();
            let mut touches = Vec::new();
            if on.has(SnapKind::Perpendicular) {
                pr.perpendicular(from, &mut feet);
            }
            if on.has(SnapKind::Tangent) {
                pr.tangent(from, &mut touches);
            }
            let all = feet
                .into_iter()
                .map(|point| Snap { point, kind: SnapKind::Perpendicular })
                .chain(touches.into_iter().map(|point| Snap { point, kind: SnapKind::Tangent }));
            for s in all {
                let d = s.point.dist(q);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, s));
                }
            }
        }
        best.map(|(_, s)| s)
    }
}

fn shape_prims(s: &crate::model::Shape, geo: &mut Vec<Prim>) {
    match s.kind {
        ShapeKind::Circle => geo.push(Prim::Circle { c: s.a, r: s.a.dist(s.b) }),
        ShapeKind::Arc => {
            let (r, start) = (s.a.dist(s.b), angle_of(s.a, s.b));
            geo.push(Prim::Arc { c: s.a, r, start, sweep: s.sweep });
            if s.pie {
                geo.extend([Prim::Seg(s.a, s.b), Prim::Seg(s.a, on_circle(s.a, r, start + s.sweep))]);
            }
        }
        ShapeKind::Ellipse => geo.push(Prim::Centre(R::from_points(s.a, s.b).center())),
        _ if graphics::is_spline(s) => geo.extend(s.pts.iter().map(|q| Prim::Point(*q))),
        _ => {
            let (pts, closed) = graphics::outline(s);
            let edges = if closed { pts.len() } else { pts.len().saturating_sub(1) };
            geo.extend((0..edges).map(|i| Prim::Seg(pts[i], pts[(i + 1) % pts.len()])));
        }
    }
}

#[cfg(test)]
mod tests;
