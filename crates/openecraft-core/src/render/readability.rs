//! What the items of a page draw, as far as reading it goes ([`drawn`]): every text with
//! the box its letters cover and the item it belongs to, and every line; and where a text
//! of one item overlaps a text of another or lies on a line of another ([`findings`]), for
//! the check `readability`. The page is drawn through [`draw_sheet`], the path of the
//! canvas and the exports, so what is checked is what is printed.

use super::*;
use crate::netlist::Netlist;
use rstar::{RTree, RTreeObject, AABB};

/// How deep two boxes, or a box and a line, have to overlap to count (mm): letters that
/// only touch are still read.
const TOUCH: f32 = 0.1;
/// Height of the capitals of Helvetica (718/1000 em) at the 1.25 rendering scale, in
/// text sizes; descenders are left out, so a wire number just above its wire is clear.
const CAP: f32 = 0.9;
/// Corners of the polygon a circle is checked as.
const CIRCLE_STEPS: usize = 16;

/// A text as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnText {
    /// The item of the page it belongs to (a placed symbol, a wire, a free text, …).
    pub owner: u64,
    /// The owner is a placed symbol.
    pub symbol: bool,
    pub text: String,
    /// The anchor point and the turn of the text (degrees, counter-clockwise).
    pub at: P,
    pub angle: f32,
    /// The box of the letters around `at` before the turn: from the baseline up to the
    /// height of the capitals, as wide as the PDF export draws it.
    pub local: R,
}

impl DrawnText {
    /// The corners of the box on the page.
    pub fn corners(&self) -> [P; 4] {
        self.local.corners().map(|q| self.at + text::rotate(q, self.angle))
    }

    fn bounds(&self) -> R {
        let mut r = R::nothing();
        self.corners().into_iter().for_each(|q| r.extend(q));
        r
    }

    /// A point of the page in the frame of the text (its anchor at the origin, not turned).
    fn local_point(&self, q: P) -> P {
        text::rotate(q - self.at, -self.angle)
    }

    /// The box of `other` in the frame of this text.
    fn local_bounds(&self, other: &DrawnText) -> R {
        let mut r = R::nothing();
        for q in other.local.expand(-TOUCH / 2.0).corners() {
            r.extend(self.local_point(other.at + text::rotate(q, other.angle)));
        }
        r
    }

    /// Do the letters of the two texts overlap? Two boxes overlap when they do in the
    /// directions of both (separating axes).
    pub fn overlaps(&self, other: &DrawnText) -> bool {
        let inside = |a: &DrawnText, b: &DrawnText| {
            let r = a.local.expand(-TOUCH / 2.0);
            r.is_valid() && r.overlaps(&a.local_bounds(b))
        };
        inside(self, other) && inside(other, self)
    }

    /// Does the line `a`-`b` run through the letters?
    pub fn crossed_by(&self, a: P, b: P) -> bool {
        let r = self.local.expand(-TOUCH);
        r.is_valid() && r.crosses(self.local_point(a), self.local_point(b))
    }
}

/// A line as drawn (also the edges of polygons and circles).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    pub owner: u64,
    pub symbol: bool,
    pub a: P,
    pub b: P,
}

/// What the items of a page draw, in the order they are drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub texts: Vec<DrawnText>,
    pub lines: Vec<DrawnLine>,
}

/// A [`Draw`] that keeps the texts and lines of the items of a page.
#[derive(Default)]
struct Recorder {
    drawn: Drawn,
    item: Option<u64>,
    symbol: Option<u64>,
}

impl Recorder {
    fn owner(&self) -> Option<(u64, bool)> {
        self.symbol.map(|s| (s, true)).or(self.item.map(|i| (i, false)))
    }

    /// Lines in these inks are not read: backgrounds of texts, previews, connection points shown on screen.
    fn kept(ink: Ink) -> bool {
        !matches!(ink, Ink::Paper | Ink::Ghost | Ink::Pin)
    }

    fn edge(&mut self, a: P, b: P, ink: Ink) {
        if let (Some((owner, symbol)), true) = (self.owner(), Self::kept(ink)) {
            self.drawn.lines.push(DrawnLine { owner, symbol, a, b });
        }
    }
}

impl Draw for Recorder {
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.edge(a, b, ink);
    }

    fn poly(&mut self, pts: &[P], closed: bool, _: f32, ink: Ink, _: bool) {
        for w in pts.windows(2) {
            self.edge(w[0], w[1], ink);
        }
        if let (true, [first, .., last]) = (closed, pts) {
            self.edge(*last, *first, ink);
        }
    }

    fn circle(&mut self, c: P, r: f32, _: f32, ink: Ink, _: bool) {
        let at = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / CIRCLE_STEPS as f32;
            c + p(a.cos(), a.sin()) * r
        };
        for i in 0..CIRCLE_STEPS {
            self.edge(at(i), at(i + 1), ink);
        }
    }

    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
    }

    fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, ink: Ink) {
        let Some((owner, symbol)) = self.owner() else { return };
        if !Self::kept(ink) || shown.trim().is_empty() || style.size <= 0.0 {
            return;
        }
        let s = style.size;
        let w = shown.lines().map(|l| text::drawn_width(l, s, style.bold)).fold(0.0, f32::max) * style.width;
        let x = match style.h {
            Anchor::Left => 0.0,
            Anchor::Center => -w / 2.0,
            Anchor::Right => -w,
        };
        // The baseline as the PDF and SVG exports place it.
        let base = match style.v {
            VAnchor::Top => s * 0.95,
            VAnchor::Middle => s * 0.35,
            VAnchor::Bottom => -s * 0.1,
        };
        let local = R::from_points(p(x, base - s * CAP), p(x + w, base));
        self.drawn.texts.push(DrawnText { owner, symbol, text: shown.to_string(), at: pos, angle: style.angle, local });
    }

    fn image(&mut self, _: &ImageItem) {}

    fn image_quad(&mut self, _: &ImageItem, _: &[P; 4]) {}

    fn begin_symbol(&mut self, _: &SymbolDef, s: &SymbolInst) {
        self.symbol = Some(s.id);
    }

    fn end_symbol(&mut self) {
        self.symbol = None;
    }

    fn item(&mut self, id: Option<u64>) {
        self.item = id;
    }
}

/// What the items of page `page_i` draw as printed: without the frame, the revision marks,
/// the reference drawings, the drawing (pictures, shapes, dimensions: graphics, which no check
/// reads, so that a page on disk loads none) and what the kind of the page generates (reports,
/// mounting layouts), with the layers that are printed.
pub fn drawn(prj: &Project, idx: &Index, nets: &Netlist, open: &Netlist, page_i: usize) -> Drawn {
    let labels = core_labels_with_index(prj, idx, page_i);
    let opts = Opts { hide_frame: true, hide_ref_drawings: true, hide_revision_marks: true, plain_wires: true, hide_drawing: true, ..Default::default() };
    let mut rec = Recorder::default();
    draw_sheet(&mut rec, prj, idx, (nets, open), page_i, &opts, &labels);
    rec.drawn
}

/// What a text of an item runs into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// A text of another item (`Finding::other_text`).
    Text,
    /// A wire or a line of another item that is not a symbol (shapes, junctions, cable
    /// definitions, …).
    Line,
    /// The graphics of another placed symbol.
    Symbol,
}

/// A text of `item` that runs into `other`; one per pair of items and kind of clash. An item
/// is its id with whether it is a placed symbol, as [`DrawnText`] has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub clash: Clash,
    pub item: (u64, bool),
    pub other: (u64, bool),
    /// The text of `item` (index into [`Drawn::texts`]).
    pub text: usize,
    /// The text of `other` it overlaps ([`Clash::Text`]).
    pub other_text: Option<usize>,
}

struct Boxed {
    i: usize,
    r: R,
}

impl RTreeObject for Boxed {
    type Envelope = AABB<[f32; 2]>;
    fn envelope(&self) -> Self::Envelope {
        AABB::from_corners([self.r.min.x, self.r.min.y], [self.r.max.x, self.r.max.y])
    }
}

/// Where a text of one item overlaps a text of another or lies on a line of another. The
/// texts and lines of one item never count against each other: a symbol draws its texts on
/// and beside its own graphics by design (connection point designations at their pins, the
/// texts of a black box inside it). The text drawn later is the one found (it lies on top).
pub fn findings(drawn: &Drawn) -> Vec<Finding> {
    let texts = &drawn.texts;
    let tree = RTree::bulk_load(texts.iter().enumerate().map(|(i, t)| Boxed { i, r: t.bounds() }).collect());
    let near = |r: R| -> Vec<usize> {
        let mut v: Vec<usize> = tree.locate_in_envelope_intersecting(&Boxed { i: 0, r }.envelope()).map(|b| b.i).collect();
        v.sort_unstable();
        v
    };
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for (j, b) in texts.iter().enumerate() {
        for i in near(b.bounds()).into_iter().take_while(|i| *i < j) {
            let a = &texts[i];
            let (ka, kb) = ((a.owner, a.symbol), (b.owner, b.symbol));
            if ka != kb && b.overlaps(a) && seen.insert((Clash::Text as u8, ka.min(kb), ka.max(kb))) {
                found.push(Finding { clash: Clash::Text, item: kb, other: ka, text: j, other_text: Some(i) });
            }
        }
    }
    for l in &drawn.lines {
        let clash = if l.symbol { Clash::Symbol } else { Clash::Line };
        for i in near(R::from_points(l.a, l.b)) {
            let t = &texts[i];
            let (kt, kl) = ((t.owner, t.symbol), (l.owner, l.symbol));
            if kt != kl && t.crossed_by(l.a, l.b) && seen.insert((clash as u8, kt, kl)) {
                found.push(Finding { clash, item: kt, other: kl, text: i, other_text: None });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
