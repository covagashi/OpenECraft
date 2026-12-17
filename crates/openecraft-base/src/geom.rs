//! Basic 2D geometry in page coordinates (millimetres, y pointing down).

use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Neg, Sub};

/// Drawing grid in millimetres (EPLAN IEC default is 4 mm).
pub const GRID: f32 = 4.0;

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P {
    pub x: f32,
    pub y: f32,
}

pub const fn p(x: f32, y: f32) -> P {
    P { x, y }
}

impl P {
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn dist(self, o: P) -> f32 {
        (self - o).len()
    }

    /// Turned by `deg` degrees counter-clockwise as seen on the page (y down).
    pub fn turned(self, deg: f32) -> P {
        if deg == 0.0 {
            return self;
        }
        let (s, c) = deg.to_radians().sin_cos();
        p(self.x * c + self.y * s, self.y * c - self.x * s)
    }

    pub fn snap(self, grid: f32) -> P {
        p((self.x / grid).round() * grid, (self.y / grid).round() * grid)
    }

    /// Rotate by `quarter` quarter turns clockwise (as seen on screen, y down)
    /// after optionally mirroring along the vertical axis.
    pub fn transform(self, rot: u8, mirror: bool) -> P {
        let mut q = if mirror { p(-self.x, self.y) } else { self };
        for _ in 0..(rot % 4) {
            q = p(-q.y, q.x);
        }
        q
    }

    /// Inverse of [`P::transform`]: from page directions back to the symbol's own.
    pub fn untransform(self, rot: u8, mirror: bool) -> P {
        let mut q = self;
        for _ in 0..(rot % 4) {
            q = p(q.y, -q.x);
        }
        if mirror { p(-q.x, q.y) } else { q }
    }

    /// Integer key used for connectivity (0.01 mm resolution).
    pub fn key(self) -> (i64, i64) {
        ((self.x * 100.0).round() as i64, (self.y * 100.0).round() as i64)
    }

    pub fn same(self, o: P) -> bool {
        self.key() == o.key()
    }
}

impl Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        p(self.x + o.x, self.y + o.y)
    }
}

impl Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        p(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for P {
    type Output = P;
    fn mul(self, s: f32) -> P {
        p(self.x * s, self.y * s)
    }
}

impl Neg for P {
    type Output = P;
    fn neg(self) -> P {
        p(-self.x, -self.y)
    }
}

/// Axis aligned rectangle.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct R {
    pub min: P,
    pub max: P,
}

impl R {
    pub fn from_points(a: P, b: P) -> R {
        R {
            min: p(a.x.min(b.x), a.y.min(b.y)),
            max: p(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    pub fn nothing() -> R {
        R {
            min: p(f32::INFINITY, f32::INFINITY),
            max: p(f32::NEG_INFINITY, f32::NEG_INFINITY),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x && self.min.y <= self.max.y
    }

    pub fn extend(&mut self, q: P) {
        self.min.x = self.min.x.min(q.x);
        self.min.y = self.min.y.min(q.y);
        self.max.x = self.max.x.max(q.x);
        self.max.y = self.max.y.max(q.y);
    }

    pub fn union(&mut self, o: R) {
        if o.is_valid() {
            self.extend(o.min);
            self.extend(o.max);
        }
    }

    pub fn expand(self, m: f32) -> R {
        R {
            min: p(self.min.x - m, self.min.y - m),
            max: p(self.max.x + m, self.max.y + m),
        }
    }

    pub fn contains(&self, q: P) -> bool {
        q.x >= self.min.x && q.x <= self.max.x && q.y >= self.min.y && q.y <= self.max.y
    }

    /// The corners, clockwise from `min` (page coordinates, y down).
    pub fn corners(&self) -> [P; 4] {
        [self.min, p(self.max.x, self.min.y), self.max, p(self.min.x, self.max.y)]
    }

    pub fn contains_rect(&self, o: &R) -> bool {
        self.contains(o.min) && self.contains(o.max)
    }

    pub fn center(&self) -> P {
        p((self.min.x + self.max.x) * 0.5, (self.min.y + self.max.y) * 0.5)
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    /// Do the two rectangles share more than an edge?
    pub fn overlaps(&self, o: &R) -> bool {
        self.min.x < o.max.x && o.min.x < self.max.x && self.min.y < o.max.y && o.min.y < self.max.y
    }

    /// Does the segment `a`-`b` run through the rectangle?
    pub fn crosses(&self, a: P, b: P) -> bool {
        self.clip(a, b).is_some()
    }

    /// The part of the segment `a`-`b` inside the rectangle (Liang–Barsky clipping).
    pub fn clip(&self, a: P, b: P) -> Option<(P, P)> {
        let d = b - a;
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (pp, q) in [(-d.x, a.x - self.min.x), (d.x, self.max.x - a.x), (-d.y, a.y - self.min.y), (d.y, self.max.y - a.y)] {
            if pp == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let t = q / pp;
                if pp < 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
                if t0 > t1 {
                    return None;
                }
            }
        }
        Some((a + d * t0, a + d * t1))
    }
}

/// Distance from point `q` to segment `a`-`b`.
pub fn dist_to_segment(q: P, a: P, b: P) -> f32 {
    let ab = b - a;
    let l2 = ab.x * ab.x + ab.y * ab.y;
    if l2 <= f32::EPSILON {
        return q.dist(a);
    }
    let t = (((q.x - a.x) * ab.x + (q.y - a.y) * ab.y) / l2).clamp(0.0, 1.0);
    q.dist(a + ab * t)
}

/// True if `q` lies on the segment `a`-`b` strictly between its end points.
pub fn on_segment_interior(q: P, a: P, b: P) -> bool {
    if q.same(a) || q.same(b) {
        return false;
    }
    dist_to_segment(q, a, b) < 0.01
}

/// A cubic Bézier piece: start, first and second control point, end.
pub type Cubic = [P; 4];

/// The smooth curve through `pts` (a spline) as cubic Bézier pieces, one from each point
/// to the next: a centripetal Catmull-Rom curve (α = 0.5), which passes through every
/// point, has no loops or cusps inside a piece and moves only near a point that moves.
/// `closed` adds the piece from the last point back to the first and makes the curve
/// smooth there too; an open curve leaves its ends towards its neighbouring point (the
/// end points mirrored). Fewer than two points give no piece.
pub fn catmull_rom(pts: &[P], closed: bool) -> Vec<Cubic> {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let at = |i: isize| -> P {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            pts[0] * 2.0 - pts[1]
        } else if i >= n as isize {
            pts[n - 1] * 2.0 - pts[n - 2]
        } else {
            pts[i as usize]
        }
    };
    let pieces = if closed { n } else { n - 1 } as isize;
    (0..pieces).map(|i| centripetal(at(i - 1), at(i), at(i + 1), at(i + 2))).collect()
}

/// The Bézier piece from `p1` to `p2` of the centripetal Catmull-Rom curve through
/// `p0` … `p3`.
fn centripetal(p0: P, p1: P, p2: P, p3: P) -> Cubic {
    // The square roots of the distances: the knot steps of α = 0.5.
    let d = |a: P, b: P| a.dist(b).sqrt();
    let d2 = d(p1, p2);
    if d2 < 1e-4 {
        return [p1, p1, p2, p2];
    }
    let d1 = match d(p0, p1) {
        v if v < 1e-4 => d2,
        v => v,
    };
    let d3 = match d(p2, p3) {
        v if v < 1e-4 => d2,
        v => v,
    };
    let b1 = (p2 * (d1 * d1) - p0 * (d2 * d2) + p1 * (2.0 * d1 * d1 + 3.0 * d1 * d2 + d2 * d2)) * (1.0 / (3.0 * d1 * (d1 + d2)));
    let b2 = (p1 * (d3 * d3) - p3 * (d2 * d2) + p2 * (2.0 * d3 * d3 + 3.0 * d3 * d2 + d2 * d2)) * (1.0 / (3.0 * d3 * (d3 + d2)));
    [p1, b1, b2, p2]
}

/// The point at `t` (0 … 1) of a Bézier piece.
pub fn cubic_at(c: &Cubic, t: f32) -> P {
    let u = 1.0 - t;
    c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t)
}

/// Points along Bézier pieces that follow one another: the start of the first, then
/// points about every half millimetre (8 to 64 per piece) up to the end of each piece.
/// Pieces of no length add nothing.
pub fn cubic_points(pieces: &[Cubic]) -> Vec<P> {
    flatten(pieces, |_, len| (len / 0.5).ceil().clamp(8.0, 64.0) as usize)
}

/// [`cubic_points`] with as few points as keep the line between them within `tol` mm of
/// the curve (at most 64 per piece): for a view, whose scale says how exact is enough.
pub fn cubic_points_within(pieces: &[Cubic], tol: f32) -> Vec<P> {
    flatten(pieces, |c, _| {
        // The chord over a step h leaves the curve by at most h² / 8 of its second derivative,
        // which is at most six times the larger second difference of the control points.
        let bend = (c[0] - c[1] * 2.0 + c[2]).len().max((c[1] - c[2] * 2.0 + c[3]).len());
        (0.75 * bend / tol.max(1e-6)).sqrt().ceil().clamp(1.0, 64.0) as usize
    })
}

/// The points of the pieces, `steps` of each (from the piece and the length of its control line).
fn flatten(pieces: &[Cubic], steps: impl Fn(&Cubic, f32) -> usize) -> Vec<P> {
    let mut v = Vec::new();
    for c in pieces {
        if v.is_empty() {
            v.push(c[0]);
        }
        let len = c[0].dist(c[1]) + c[1].dist(c[2]) + c[2].dist(c[3]);
        if len < 1e-6 {
            continue;
        }
        let steps = steps(c, len);
        v.extend((1..=steps).map(|i| cubic_at(c, i as f32 / steps as f32)));
    }
    v
}

#[cfg(test)]
mod tests;
