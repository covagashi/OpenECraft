//! The keyboard cursor of the page editor (F02.6): a point on the page the arrow keys
//! move by the increment and Shift with an arrow moves to the next insertion or element
//! point in that direction; Enter clicks there with the tool. Moving or pressing the
//! mouse gives the pointer back. View state like the base point: nothing of it is saved.

use openecraft_core::geom::{p, P};
use openecraft_core::graphics;
use openecraft_core::model::{Page, Project, ShapeKind};

/// A direction of the arrow keys on the page (y pointing down).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];

    /// One mm in the direction.
    pub fn unit(self) -> P {
        match self {
            Dir::Left => p(-1.0, 0.0),
            Dir::Right => p(1.0, 0.0),
            Dir::Up => p(0.0, -1.0),
            Dir::Down => p(0.0, 1.0),
        }
    }
}

/// What the arrow keys move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrows {
    /// The selection, by the increment.
    Selection,
    /// The keyboard cursor, shown by the first press.
    Cursor,
}

/// The arrow keys move the selection while something is selected and the keyboard
/// cursor is not shown, the keyboard cursor otherwise.
pub fn arrows(shown: bool, selection: bool) -> Arrows {
    if selection && !shown { Arrows::Selection } else { Arrows::Cursor }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyCursor {
    /// The page (id) and the point the cursor is on; none: the pointer has the page.
    pub at: Option<(u64, P)>,
    /// Keyboard cursor was switched on: it is shown on the page drawn next.
    pub show: bool,
    /// A field had the keyboard when the page was drawn last: an Enter that ends it is not
    /// for the page.
    pub typing: bool,
}

impl KeyCursor {
    /// The point of the cursor on page `page`, while it is shown there.
    pub fn on(&self, page: u64) -> Option<P> {
        self.at.filter(|(id, _)| *id == page).map(|(_, q)| q)
    }

    /// Shown or about to be (the command is drawn as on).
    pub fn active(&self) -> bool {
        self.show || self.at.is_some()
    }

    /// Switches the cursor on or off.
    pub fn toggle(&mut self) {
        if self.active() {
            self.hide();
        } else {
            self.show = true;
        }
    }

    /// The pointer takes over again.
    pub fn hide(&mut self) {
        self.at = None;
        self.show = false;
    }
}

/// Where the cursor starts on a page: the pointer, else the last point clicked, else the
/// middle of the page, on the steps of `inc` counted from `origin` (the base point).
pub fn start(pointer: Option<P>, last: Option<P>, middle: P, origin: P, inc: f32) -> P {
    let q = pointer.or(last).unwrap_or(middle);
    if inc > 0.0 && inc.is_finite() { (q - origin).snap(inc) + origin } else { q }
}

/// `q` kept on the page of `size` (mm): off it, the last step of `inc` from `origin` that is
/// on the page.
pub fn on_page(q: P, origin: P, inc: f32, size: P) -> P {
    let axis = |v: f32, o: f32, max: f32| {
        let max = max.max(0.0);
        let edge = v.clamp(0.0, max);
        if edge == v || !(inc > 0.0 && inc.is_finite()) {
            return edge;
        }
        let steps = (edge - o) / inc;
        let last = o + inc * if v > edge { steps.floor() } else { steps.ceil() };
        if (0.0..=max).contains(&last) { last } else { edge }
    };
    p(axis(q.x, origin.x, size.x), axis(q.y, origin.y, size.y))
}

/// `at` moved one increment `inc` towards `dir`. A step that would leave the page of `size`
/// (mm) is not taken: the edge need not lie on the steps, and the cursor would go on beside them.
pub fn step(at: P, dir: Dir, inc: f32, size: P) -> P {
    const EDGE: f32 = 0.01;
    let to = at + dir.unit() * inc;
    let inside = match dir {
        Dir::Left => to.x >= -EDGE,
        Dir::Right => to.x <= size.x + EDGE,
        Dir::Up => to.y >= -EDGE,
        Dir::Down => to.y <= size.y + EDGE,
    };
    if inside { to } else { at }
}

/// The point of `points` that comes next from `from` towards `dir`: points ahead within
/// 45 degrees of the direction first, else any point ahead; the nearest of them, a point
/// off to the side counting twice its distance aside. None when no point lies ahead.
pub fn jump(from: P, dir: Dir, points: &[P]) -> Option<P> {
    const AHEAD: f32 = 0.01;
    let u = dir.unit();
    let side = p(-u.y, u.x);
    let ahead: Vec<(f32, f32, P)> = points
        .iter()
        .map(|q| {
            let d = *q - from;
            (d.x * u.x + d.y * u.y, (d.x * side.x + d.y * side.y).abs(), *q)
        })
        .filter(|(along, _, _)| *along > AHEAD)
        .collect();
    let best = |cone: bool| {
        ahead
            .iter()
            .filter(|(along, aside, _)| !cone || aside <= along)
            .min_by(|a, b| (a.0 + 2.0 * a.1).total_cmp(&(b.0 + 2.0 * b.1)).then(a.2.x.total_cmp(&b.2.x)).then(a.2.y.total_cmp(&b.2.y)))
            .map(|(_, _, q)| *q)
    };
    best(true).or_else(|| best(false))
}

/// The points of `page` the cursor jumps to: insertion and connection points of the
/// symbols, junctions, wire ends, texts and the points of the shapes on shown layers.
pub fn page_points(prj: &Project, page: &Page) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    let symbols = prj.symbol_table();
    for s in &page.symbols {
        out.push(s.pos);
        if let Some(def) = symbols.get(&s.sym) {
            out.extend((0..def.pins.len()).map(|i| def.pin_world(i, s.pos, s.rot, s.mirror)));
        }
    }
    out.extend(page.junctions.iter().map(|j| j.pos));
    out.extend(page.wires.iter().flat_map(|w| [w.a, w.b]));
    out.extend(page.texts.iter().filter(|t| graphics::shown(prj, &t.layer, false)).map(|t| t.pos));
    for s in page.graphics().shapes().iter().filter(|s| graphics::shown(prj, &s.layer, false)) {
        match s.kind {
            ShapeKind::Circle | ShapeKind::Arc => out.extend([s.a, s.b]),
            ShapeKind::Ellipse => out.push(p((s.a.x + s.b.x) / 2.0, (s.a.y + s.b.y) / 2.0)),
            // The points it runs through, not the many the curve is drawn with.
            _ if graphics::is_spline(s) => out.extend(s.pts.iter().copied()),
            _ => out.extend(graphics::outline(s).0),
        }
    }
    out.retain(|q| q.x.is_finite() && q.y.is_finite());
    out
}

#[cfg(test)]
mod tests;
