//! The contact image as a cross: a normally open and a normally closed contact above a
//! horizontal line (the main contacts left of them, if the device has any) and the cross
//! references of the contacts below it in their columns, divided by vertical lines.

use super::*;

/// Room above the horizontal line for the contacts that head the columns.
const HEAD: f32 = 3.2;
/// The narrowest column: the contact above it fits.
const MIN_COLUMN: f32 = 7.0;

/// A column of the cross: the contact drawn above it and the rows listed below it.
struct Column<'a> {
    kind: ContactKind,
    rows: Vec<&'a ContactRow>,
}

/// The columns of a cross and their sizes at one text size.
pub(super) struct Cross<'a> {
    columns: Vec<Column<'a>>,
    width: f32,
    pitch: f32,
}

impl<'a> Cross<'a> {
    /// Main contacts (only if there are any), normally open and normally closed contacts;
    /// a changeover contact is listed in both of the last two. Reserve contacts have no
    /// cross reference and are left out.
    pub(super) fn of(rows: &'a [ContactRow], size: f32) -> Cross<'a> {
        let placed = || rows.iter().filter(|r| r.reference.is_some());
        let column = |kind: ContactKind, of: &dyn Fn(ContactKind) -> bool| Column { kind, rows: placed().filter(|r| of(r.kind.base())).collect() };
        let main = column(ContactKind::MainNo, &|k| k == ContactKind::MainNo);
        let no = column(ContactKind::No, &|k| matches!(k, ContactKind::No | ContactKind::Changeover));
        let nc = column(ContactKind::Nc, &|k| matches!(k, ContactKind::Nc | ContactKind::Changeover));
        let columns = if main.rows.is_empty() { vec![no, nc] } else { vec![main, no, nc] };
        let scale = (size / SMALL_SIZE).max(1.0);
        let widest = placed().filter_map(|r| r.reference.as_ref()).map(|(t, ..)| text_width(t, size)).fold(0.0, f32::max);
        Cross { columns, width: (widest + 1.5 * scale).max(MIN_COLUMN), pitch: CONTACT_ROW * scale }
    }

    /// The columns left of the vertical line through the origin (between the normally
    /// open and the normally closed contacts).
    fn left(&self) -> f32 {
        (self.columns.len() - 1) as f32 * self.width
    }

    /// Length of the vertical lines below the horizontal one.
    fn depth(&self) -> f32 {
        self.pitch * self.columns.iter().map(|c| c.rows.len()).max().unwrap_or(0).max(1) as f32
    }

    /// Middle of the column `i` at the height of the horizontal line.
    fn column_at(&self, origin: P, i: usize) -> P {
        origin + p((i as f32 + 0.5) * self.width - self.left(), 0.0)
    }

    /// Area of the cross with its origin at `origin`.
    pub(super) fn bounds(&self, origin: P) -> R {
        R::from_points(origin + p(-self.left(), -HEAD), origin + p(self.width, self.depth()))
    }
}

/// Where the cross of a symbol is drawn when it is not placed by hand: below an upright
/// symbol, right of its connection points so that it stays clear of its conductors; below
/// the middle of a turned one; at the bottom of the page in the column of the symbol,
/// with the line between normally open and normally closed contacts below its middle.
pub(super) fn origin(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst, rows: &[ContactRow]) -> P {
    let cross = Cross::of(rows, SMALL_SIZE);
    let bounds = s.bounds(def);
    match s.contact_image_place.unwrap_or(prj.xref.contact_image_place) {
        ContactImagePlace::Symbol => {
            let x = if s.rot.is_multiple_of(2) { pins_right(def, s) + 1.5 + cross.left() } else { bounds.center().x };
            p(x, bounds.max.y + 1.5 + HEAD)
        }
        ContactImagePlace::PageBottom => {
            let bottom = crate::frame::of_page(prj, page_i).area().max.y;
            p(bounds.center().x, bottom - 1.0 - cross.depth())
        }
    }
}

/// Draws the cross with its origin at `o` (shifted by the arrangement entry `at` already)
/// at text size `size`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(d: &mut dyn Draw, prj: &Project, export: bool, at: Option<&ArrangedText>, o: P, rows: &[ContactRow], size: f32, ink: Ink) {
    let cross = Cross::of(rows, size);
    let layer = at.map(|a| a.text.layer.as_str()).filter(|l| !l.is_empty());
    let line_ink = if ink == Ink::Text { Ink::Line } else { ink };
    let w = 0.18;
    let (left, depth) = (o.x - cross.left(), cross.depth());
    d.layer(layer);
    d.line(p(left, o.y), p(o.x + cross.width, o.y), w, line_ink, false);
    for i in 1..cross.columns.len() {
        let x = left + i as f32 * cross.width;
        d.line(p(x, o.y - HEAD * 0.8), p(x, o.y + depth), w, line_ink, false);
    }
    for (i, column) in cross.columns.iter().enumerate() {
        mirror_glyph(d, cross.column_at(o, i) + p(0.0, -1.8), column.kind, line_ink);
    }
    d.layer(None);
    for (i, column) in cross.columns.iter().enumerate() {
        let c = cross.column_at(o, i);
        for (j, row) in column.rows.iter().enumerate() {
            let Some((r, page, id)) = &row.reference else { continue };
            let q = c + p(0.0, cross.pitch * (j as f32 + 0.6));
            arranged_text(d, prj, export, at, q, r, size, Anchor::Center, VAnchor::Middle, Ink::CrossRef);
            d.layer(layer);
            d.link_symbol(*id);
            link_text(d, q, r, size, Anchor::Center, *page);
            d.layer(None);
        }
    }
}

#[cfg(test)]
mod tests;
