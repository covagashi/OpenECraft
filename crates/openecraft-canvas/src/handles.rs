//! Grips and the turning handle of a selected item in a flat view, shared by the views
//! that draw: symbol editor, title blocks and report forms, field wiring, panel layout
//! and floor plan. The views give the grips of the item in their own coordinates
//! (`openecraft_core::grips`) and keep what a drag changes; this module draws them,
//! finds the one under the pointer and sets the pointer's shape.

use egui::{vec2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke};
use openecraft_core::geom::{p, P};
use openecraft_core::grips::Grip;

/// Length of the turning handle and how near the pointer has to be to take it, px.
const TURN_HANDLE: f32 = 24.0;
const TURN_HANDLE_HIT: f32 = 8.0;

/// A handle of the selected item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Grip(Grip),
    Turn,
}

/// The handles of the selected item on the screen.
#[derive(Clone, Debug, Default)]
pub struct Handles {
    pub grips: Vec<(Grip, Pos2)>,
    /// The middle the item turns about and the point the turning handle grows from.
    pub turn: Option<(Pos2, Pos2)>,
    /// Angle of the item's frame, counter-clockwise: the resize arrows follow it.
    pub angle: f32,
}

impl Handles {
    /// The handles of grips and a turning handle (`turn`: middle and the point the
    /// handle grows from) given in the coordinates of `to_screen`.
    pub fn new(grips: Vec<(Grip, P)>, turn: Option<(P, P)>, angle: f32, to_screen: impl Fn(P) -> Pos2) -> Handles {
        Handles { grips: grips.into_iter().map(|(g, q)| (g, to_screen(q))).collect(), turn: turn.map(|(c, b)| (to_screen(c), to_screen(b))), angle }
    }

    /// The line of the turning handle: where it grows from and its end; while turning
    /// (`turning`: the pointer) it points at the pointer.
    fn turn_line(&self, turning: Option<Pos2>) -> Option<(Pos2, Pos2)> {
        let (c, b) = self.turn?;
        let dir = turning.map_or(b - c, |s| s - c);
        let dir = if dir.length() < 0.5 { vec2(0.0, -1.0) } else { dir.normalized() };
        let base = if turning.is_some() { c + dir * (b - c).length() } else { b };
        Some((base, base + dir * TURN_HANDLE))
    }

    /// The handle under the pointer `s`: the turning handle first, then the nearest grip.
    pub fn hit(&self, s: Pos2) -> Option<Handle> {
        let hit = crate::env::grip_hit();
        if self.turn_line(None).is_some_and(|(_, h)| h.distance(s) <= TURN_HANDLE_HIT) {
            return Some(Handle::Turn);
        }
        self.grips.iter().map(|(g, q)| (q.distance(s), *g)).filter(|(d, _)| *d <= hit).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, g)| Handle::Grip(g))
    }

    /// Draws the handles in `color` on `background`; `active` (under the pointer or
    /// dragged) filled and larger; `turning`: the pointer and the angle turned by.
    pub fn draw(&self, painter: &Painter, (color, background): (Color32, Color32), active: Option<Handle>, turning: Option<(Pos2, f32)>) {
        if let Some((base, handle)) = self.turn_line(turning.map(|t| t.0)) {
            let on = active == Some(Handle::Turn) || turning.is_some();
            painter.line_segment([base, handle], Stroke::new(1.0, color));
            painter.circle(handle, if on { 6.5 } else { 5.0 }, if on { color } else { background }, Stroke::new(1.5, color));
            if let (Some((s, deg)), Some((c, _))) = (turning, self.turn) {
                painter.circle_stroke(c, 3.0, Stroke::new(1.0, color));
                let at = s + vec2(14.0, -18.0);
                let text = painter.layout_no_wrap(format!("{deg:.0}°"), FontId::proportional(12.0), color);
                painter.rect_filled(Rect::from_min_size(at, text.size()).expand(3.0), 3.0, background.gamma_multiply(0.85));
                painter.galley(at, text, color);
            }
        }
        let grip = crate::env::grip_size();
        for (g, q) in &self.grips {
            let on = active == Some(Handle::Grip(*g));
            let r = Rect::from_center_size(*q, vec2(grip, grip) * if on { 1.4 } else { 1.0 });
            painter.rect_filled(r, 0.0, if on { color } else { background });
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
        }
    }

    /// The pointer over the handle `hover` or while `dragging` one.
    pub fn cursor(&self, ctx: &egui::Context, hover: Option<Handle>, dragging: Option<Handle>) {
        let icon = match (dragging, hover) {
            (Some(Handle::Turn), _) => CursorIcon::Grabbing,
            (Some(Handle::Grip(g)), _) => grip_cursor(g, self.angle, true),
            (None, Some(Handle::Turn)) => CursorIcon::Grab,
            (None, Some(Handle::Grip(g))) => grip_cursor(g, self.angle, false),
            (None, None) => return,
        };
        ctx.set_cursor_icon(icon);
    }
}

/// The pointer over a grip (`dragging`: while it is dragged) of an item turned by
/// `angle`: the arrows of the direction it moves in, a hand for points.
pub fn grip_cursor(g: Grip, angle: f32, dragging: bool) -> CursorIcon {
    let along = match g {
        Grip::Frame(x, y) => p(x as f32, y as f32).turned(angle),
        Grip::Radius(i) => if i % 2 == 0 { p(1.0, 0.0) } else { p(0.0, 1.0) },
        Grip::Point(_) | Grip::ArcEnd if dragging => return CursorIcon::Grabbing,
        Grip::Point(_) | Grip::ArcEnd => return CursorIcon::Grab,
    };
    // The nearest of the four double arrows (0°, 45°, 90°, 135° on screen).
    match ((-along.y).atan2(along.x).to_degrees().rem_euclid(180.0) / 45.0).round() as i32 % 4 {
        0 => CursorIcon::ResizeHorizontal,
        1 => CursorIcon::ResizeNeSw,
        2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNwSe,
    }
}

/// Direction of `q` seen from `c` in degrees, counter-clockwise (y down).
pub fn direction(c: P, q: P) -> f32 {
    (-(q.y - c.y)).atan2(q.x - c.x).to_degrees()
}

/// A turn being dragged: the pointer's direction at the start and the angle turned by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub start: f32,
    pub deg: f32,
}

impl Turn {
    /// A turn about `pivot` started with the pointer at `q`.
    pub fn new(pivot: P, q: P) -> Turn {
        Turn { start: direction(pivot, q), deg: 0.0 }
    }

    /// The angle for the pointer at `q`, in steps of 15° (of 1° with `alt` held), from
    /// -180° to 180°; `Some` when it changed.
    pub fn to(&mut self, alt: bool, pivot: P, q: P) -> Option<f32> {
        let step = if alt { 1.0 } else { 15.0 };
        let deg = (((direction(pivot, q) - self.start + 180.0).rem_euclid(360.0) - 180.0) / step).round() * step;
        (deg != self.deg).then(|| {
            self.deg = deg;
            deg
        })
    }
}

#[cfg(test)]
mod tests;
