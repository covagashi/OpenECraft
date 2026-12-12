//! Grips in the front view: the one selected cutout or opening of the face shown, the
//! routing reservation or path selected over the mounting plate. Dragging a grip
//! changes the size of a cutout or reservation, the corner of a path.

use openecraft_core::engine::CopyOnWrite;
use openecraft_core::routing3d::RoutingPathExt;
use openecraft_core::panel::EnclosureExt;
use super::PanelUi;
use crate::editor::Palette;
use crate::handles::{Handle, Handles};
use egui::{PointerButton, Pos2, Rect};
use openecraft_core::geom::{p, P};
use openecraft_core::grips::{panel as panel_grips, Grip};
use openecraft_core::model::Project;
use openecraft_core::panel::{self, Face, ItemKind, PanelItem};
use openecraft_core::routing3d::Reservation;

/// A grip being dragged.
pub(super) enum GripDrag {
    /// A cutout as it was at the start.
    Item { from: Box<PanelItem>, grip: Grip },
    /// A reservation as it was at the start.
    Reservation { from: Reservation, grip: Grip },
    /// The corner of a routing path.
    Path { id: u64, corner: usize },
}

/// What the grips shown belong to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Item(u64),
    Reservation(u64),
    Path(u64),
}

impl PanelUi {
    /// Screen ↔ face coordinates of the front view in `rect`.
    fn face_transforms(&self, prj: &Project, ei: usize, rect: Rect) -> (impl Fn(Pos2) -> P + Copy, impl Fn(P) -> Pos2 + Copy) {
        let (offset, zoom) = (self.offset, self.zoom);
        let fm = prj.layout.enclosures[ei].face_offset(self.face);
        let mirror = self.mirror(&prj.layout.enclosures[ei]);
        let to_face = move |s: Pos2| {
            let x = (s.x - rect.min.x - offset.x) / zoom;
            p(mirror.map(|m| m - x).unwrap_or(x) - fm.x, (s.y - rect.min.y - offset.y) / zoom - fm.y)
        };
        let to_screen = move |q: P| {
            let x = q.x + fm.x;
            Pos2::new(rect.min.x + offset.x + mirror.map(|m| m - x).unwrap_or(x) * zoom, rect.min.y + offset.y + (q.y + fm.y) * zoom)
        };
        (to_face, to_screen)
    }

    /// The grips shown with what they belong to: of the reservation or routing path
    /// selected over the plate, else of the one selected cutout of the face shown.
    fn grip_handles(&self, prj: &Project, ei: usize, to_screen: impl Fn(P) -> Pos2) -> Option<(Handles, Target)> {
        if self.tool != super::Tool::Select {
            return None;
        }
        let e = &prj.layout.enclosures[ei];
        let margin = e.face_offset(Face::Plate);
        let over_plate = |q: P| to_screen(q - margin);
        if let Some(id) = self.selected_object.filter(|_| self.face == Face::Plate) {
            if let Some(r) = e.reservations.iter().find(|r| r.id == id) {
                return Some((Handles::new(panel_grips::reservation_grips(r), None, 0.0, over_plate), Target::Reservation(id)));
            }
            if let Some(path) = e.paths.iter().find(|x| x.id == id && x.face.is_none()) {
                return Some((Handles::new(panel_grips::path_grips(path), None, 0.0, over_plate), Target::Path(id)));
            }
        }
        let mut sel = self.selection.iter().filter_map(|id| e.item(*id));
        let it = sel.next().filter(|it| it.kind == ItemKind::Cutout && it.face == self.face && !self.hidden(it))?;
        sel.next().is_none().then(|| (Handles::new(panel_grips::item_grips(it), None, 0.0, to_screen), Target::Item(it.id)))
    }

    /// Takes a drag that starts on a grip and moves the grip while it runs. True where
    /// that took the input.
    pub(super) fn grips_2d(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect) -> bool {
        let (to_face, to_screen) = self.face_transforms(prj, ei, rect);
        if resp.drag_started_by(PointerButton::Primary) && self.drag.is_none() {
            let hit = ui.input(|i| i.pointer.press_origin()).and_then(|s| {
                let (h, target) = self.grip_handles(prj, ei, to_screen)?;
                match h.hit(s)? {
                    Handle::Grip(g) => Some((g, target)),
                    Handle::Turn => None,
                }
            });
            let e = &prj.layout.enclosures[ei];
            self.grip_drag = match hit {
                Some((grip, Target::Item(id))) => e.item(id).map(|from| GripDrag::Item { from: Box::new(from.clone()), grip }),
                Some((grip, Target::Reservation(id))) => e.reservations.iter().find(|r| r.id == id).map(|from| GripDrag::Reservation { from: from.clone(), grip }),
                Some((Grip::Point(corner), Target::Path(id))) => Some(GripDrag::Path { id, corner }),
                _ => None,
            };
        }
        let Some(drag) = &self.grip_drag else { return false };
        let ptr = ui.input(|i| i.pointer.hover_pos()).or_else(|| resp.interact_pointer_pos());
        // The grip goes where the pointer is: a frame it did not move in writes nothing.
        if let Some(s) = ptr.filter(|_| ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO)) {
            let q = to_face(s);
            let q = p(panel::snap(q.x), panel::snap(q.y));
            let e = &mut prj.write().layout.enclosures[ei];
            let margin = e.face_offset(Face::Plate);
            match drag {
                GripDrag::Item { from, grip } => {
                    if let Some(it) = e.items.iter_mut().find(|i| i.id == from.id) {
                        panel_grips::drag_item(it, from, *grip, q);
                        self.status = format!("{:.0} × {:.0} mm", it.w, it.h);
                    }
                }
                GripDrag::Reservation { from, grip } => {
                    if let Some(r) = e.reservations.iter_mut().find(|r| r.id == from.id) {
                        panel_grips::drag_reservation(r, from, *grip, q + margin);
                        self.status = format!("{:.0} × {:.0} mm", r.max[0] - r.min[0], r.max[1] - r.min[1]);
                    }
                }
                GripDrag::Path { id, corner } => {
                    if let Some(path) = e.paths.iter_mut().find(|x| x.id == *id) {
                        panel_grips::drag_path_corner(path, *corner, q + margin);
                        self.status = format!("{:.0} mm", path.length());
                    }
                }
            }
        }
        if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            if let Some(GripDrag::Item { from, .. }) = self.grip_drag.take() {
                panel::capture_anchors(&mut prj.write().layout.enclosures[ei], &[from.id]);
            }
        }
        true
    }

    /// Draws the grips shown in the view `resp`, the one under the pointer or dragged
    /// filled, and sets the pointer.
    pub(super) fn draw_grips_2d(&self, resp: &egui::Response, painter: &egui::Painter, pal: &Palette, prj: &Project, ei: usize) {
        let (_, to_screen) = self.face_transforms(prj, ei, resp.rect);
        let Some((h, _)) = self.grip_handles(prj, ei, to_screen) else { return };
        let dragging = match &self.grip_drag {
            Some(GripDrag::Item { grip, .. } | GripDrag::Reservation { grip, .. }) => Some(Handle::Grip(*grip)),
            Some(GripDrag::Path { corner, .. }) => Some(Handle::Grip(Grip::Point(*corner))),
            None => None,
        };
        let hover = resp.hover_pos().filter(|_| dragging.is_none() && self.drag.is_none()).and_then(|s| h.hit(s));
        h.cursor(&resp.ctx, hover, dragging);
        h.draw(painter, (pal.selected, pal.canvas), dragging.or(hover), None);
    }
}
