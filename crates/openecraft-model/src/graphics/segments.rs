//! The segment table of a shape (F02.9): its points with typed coordinates, the straight
//! segments between them with their lengths and angles, and the start and end angles of
//! arcs and sectors. Angles are in degrees counter-clockwise as seen on the page (y down),
//! 0 pointing right, like the typed `length<angle` of a point.

use super::turn_about;
use crate::geom::{p, P, R};
use crate::model::*;

/// What a point of the table is to its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The first point of a line.
    Start,
    /// The last point of a line.
    End,
    /// Point `n` (from 0) of a polyline, polygon or spline, or corner `n` of a rectangle.
    Corner(usize),
    /// The middle of a rectangle, circle, ellipse, arc or sector.
    Centre,
    /// Where the arc of an arc or a sector starts.
    ArcStart,
    /// Where the arc of an arc or a sector ends.
    ArcEnd,
}

/// A straight segment of the table: from point `from` to point `to` of [`points`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub from: usize,
    pub to: usize,
    pub length: f32,
    pub angle: f32,
    /// A typed length or angle moves the end point; the closing segment of a polygon and
    /// the sides of a rectangle follow their points.
    pub editable: bool,
}

/// The direction from `a` to `b` in degrees, 0 to below 360, counter-clockwise.
pub fn direction(a: P, b: P) -> f32 {
    let d = (-(b.y - a.y)).atan2(b.x - a.x).to_degrees();
    normal(d)
}

/// The vector of `length` in direction `angle` (degrees counter-clockwise).
pub fn polar(length: f32, angle: f32) -> P {
    let t = angle.to_radians();
    p(length * t.cos(), -length * t.sin())
}

/// An angle from 0 to below 360 degrees; a value that shows as 360 is 0.
fn normal(deg: f32) -> f32 {
    let a = deg.rem_euclid(360.0);
    if (360.0 - a).abs() < 1e-4 { 0.0 } else { a }
}

/// The corners of a rectangle before its angle: top left, top right, bottom right, bottom
/// left as stored (y down).
fn flat_corners(r: R) -> [P; 4] {
    [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)]
}

/// The points of the table of a shape, in its order: the ends of a line, the points of a
/// polyline, polygon or spline, the middle and the corners of a rectangle, the middle of
/// a circle or an ellipse, the middle and the ends of the arc of an arc or a sector.
/// Shapes of a later version have none.
pub fn points(s: &Shape) -> Vec<(Role, P)> {
    match s.kind {
        ShapeKind::Line => vec![(Role::Start, s.a), (Role::End, s.b)],
        ShapeKind::Polyline | ShapeKind::Polygon => s.pts.iter().enumerate().map(|(i, q)| (Role::Corner(i), *q)).collect(),
        ShapeKind::Rect => {
            let r = R::from_points(s.a, s.b);
            let c = r.center();
            let mut v = vec![(Role::Centre, c)];
            v.extend(flat_corners(r).into_iter().enumerate().map(|(i, q)| (Role::Corner(i), turn_about(c, q, s.angle))));
            v
        }
        ShapeKind::Ellipse => vec![(Role::Centre, R::from_points(s.a, s.b).center())],
        ShapeKind::Circle => vec![(Role::Centre, s.a)],
        ShapeKind::Arc => {
            let (_, end) = arc_angles(s).unwrap_or_default();
            vec![(Role::Centre, s.a), (Role::ArcStart, s.b), (Role::ArcEnd, s.a + polar(s.a.dist(s.b), end))]
        }
        ShapeKind::Other(_) => Vec::new(),
    }
}

/// The straight segments of the table: of a line, between the points of a polyline,
/// polygon or spline (the chords of a spline) and the sides of a rectangle.
pub fn segments(s: &Shape) -> Vec<Segment> {
    let pts = points(s);
    let seg = |from: usize, to: usize, editable: bool| Segment { from, to, length: pts[from].1.dist(pts[to].1), angle: direction(pts[from].1, pts[to].1), editable };
    match s.kind {
        ShapeKind::Line => vec![seg(0, 1, true)],
        ShapeKind::Polyline | ShapeKind::Polygon => {
            let n = pts.len();
            let mut v: Vec<Segment> = (1..n).map(|i| seg(i - 1, i, true)).collect();
            if s.kind == ShapeKind::Polygon && n > 2 {
                v.push(seg(n - 1, 0, false));
            }
            v
        }
        ShapeKind::Rect => (1..=4).map(|i| seg(i, i % 4 + 1, false)).collect(),
        _ => Vec::new(),
    }
}

/// The start and end angle of the arc of an arc or a sector; none for other shapes.
pub fn arc_angles(s: &Shape) -> Option<(f32, f32)> {
    if s.kind != ShapeKind::Arc {
        return None;
    }
    let start = direction(s.a, s.b);
    Some((start, normal(start + s.sweep)))
}

/// The sweep from `start` to `end` in the direction of `sweep` (counter-clockwise when
/// not negative); the same angles give a full turn.
fn sweep_between(start: f32, end: f32, sweep: f32) -> f32 {
    let d = normal(end - start);
    match (sweep >= 0.0, d == 0.0) {
        (true, true) => 360.0,
        (true, false) => d,
        (false, true) => -360.0,
        (false, false) => d - 360.0,
    }
}

/// Sets the start and the end angle of an arc or a sector (only the given ones): the
/// centre, the radius and the direction of the arc stay. False for other shapes and for
/// angles that are no numbers.
pub fn set_arc_angles(s: &mut Shape, start: Option<f32>, end: Option<f32>) -> bool {
    let Some((old_start, old_end)) = arc_angles(s) else { return false };
    if [start, end].into_iter().flatten().any(|a| !a.is_finite()) {
        return false;
    }
    let (start, end) = (start.map_or(old_start, normal), end.map_or(old_end, normal));
    s.sweep = sweep_between(start, end, s.sweep);
    let r = s.a.dist(s.b);
    if r > 0.0 {
        s.b = s.a + polar(r, start);
    }
    true
}

/// Moves point `i` of the table ([`points`]) to `q`: the end of a line or a point of a
/// polyline alone; the middle moves the whole rectangle, circle, ellipse, arc or sector;
/// a corner of a rectangle keeps the opposite corner and the angle; the start of an arc
/// sets its radius and start angle (the sweep stays), the end its end angle. False when
/// there is no such point or `q` is no point.
pub fn set_point(s: &mut Shape, i: usize, q: P) -> bool {
    let Some(&(role, old)) = points(s).get(i) else { return false };
    if !(q.x.is_finite() && q.y.is_finite()) {
        return false;
    }
    let rect = s.kind == ShapeKind::Rect;
    match role {
        Role::Start => s.a = q,
        Role::End => s.b = q,
        Role::Corner(k) if rect => {
            let r = R::from_points(s.a, s.b);
            let c = r.center();
            let local = turn_about(c, q, -s.angle);
            let opposite = flat_corners(r)[(k + 2) % 4];
            let nb = R::from_points(opposite, local);
            let centre = turn_about(c, nb.center(), s.angle);
            let half = p(nb.max.x - nb.min.x, nb.max.y - nb.min.y) * 0.5;
            (s.a, s.b) = (centre - half, centre + half);
        }
        Role::Corner(k) => s.pts[k] = q,
        Role::Centre => {
            let d = q - old;
            super::map_shape(s, |x| x + d);
        }
        Role::ArcStart => s.b = q,
        Role::ArcEnd => {
            if q.dist(s.a) > 0.0 {
                set_arc_angles(s, None, Some(direction(s.a, q)));
            }
        }
    }
    true
}

/// Gives segment `i` of the table ([`segments`]) the length and the angle (only the given
/// ones) by moving its end point; its start stays. False for a segment
/// that follows its points, a negative length and values that are no numbers.
pub fn set_segment(s: &mut Shape, i: usize, length: Option<f32>, angle: Option<f32>) -> bool {
    let Some(seg) = segments(s).get(i).copied().filter(|g| g.editable) else { return false };
    if length.is_some_and(|l| !l.is_finite() || l < 0.0) || angle.is_some_and(|a| !a.is_finite()) {
        return false;
    }
    let from = points(s)[seg.from].1;
    let to = from + polar(length.unwrap_or(seg.length), angle.unwrap_or(seg.angle));
    set_point(s, seg.to, to)
}

/// The fewest points a polyline (and an open spline) or a polygon (and a closed spline)
/// keeps.
fn fewest(s: &Shape) -> usize {
    if s.kind == ShapeKind::Polygon { 3 } else { 2 }
}

/// Splits segment `i` of a polyline, polygon or spline at its middle: a new point there,
/// after its start. Gives the index of the new point.
pub fn insert_point(s: &mut Shape, i: usize) -> Option<usize> {
    if !matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) {
        return None;
    }
    let seg = *segments(s).get(i)?;
    let middle = (s.pts[seg.from] + s.pts[seg.to]) * 0.5;
    s.pts.insert(seg.from + 1, middle);
    Some(seg.from + 1)
}

/// Removes point `i` of a polyline, polygon or spline that keeps enough points: two of
/// an open one, three of a closed one.
pub fn remove_point(s: &mut Shape, i: usize) -> bool {
    if !matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) || i >= s.pts.len() || s.pts.len() <= fewest(s) {
        return false;
    }
    s.pts.remove(i);
    true
}

/// Whether point `i` of the table can be removed ([`remove_point`]).
pub fn removable(s: &Shape, i: usize) -> bool {
    matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) && i < s.pts.len() && s.pts.len() > fewest(s)
}

#[cfg(test)]
mod tests;
