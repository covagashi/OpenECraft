//! The changes of the project the menus of the layout space ask for: drawn on the project as it is, written by the
//! editor as one undo step ([`MenuWrite::write`]), then shown ([`PanelUi::menu_written`]).

use super::*;

/// A click in a menu of the layout space that changes the project.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuWrite {
    /// A 3D macro of the project deleted.
    RemoveMacro(String),
    /// An outlet, a switch or a manifold to place: its part into the project (with its accessories from a shipped
    /// catalog), then the tool that places it.
    Installation(Box<parts::Part>),
    /// An earth electrode of a kind added to building `building`.
    AddElectrode { building: usize, kind: panel::ElectrodeKind },
    /// Earth electrode `index` of building `building` deleted.
    RemoveElectrode { building: usize, index: usize },
    /// The lightning protection of building `building` as it is to be (none: switched off).
    Lightning { building: usize, lightning: Option<panel::Lightning> },
    /// Part `number` mounted in the highest free units of rack `rack`, from `face`.
    MountInRack { rack: usize, number: String, face: Face },
    /// A mounting plane of `kind` parallel to `base` added to cabinet `enclosure`.
    AddPlane { enclosure: usize, kind: panel::PlaneKind, base: Face },
    /// Mounting plane `id` (named `name`) of cabinet `enclosure` removed with what is mounted on it (`write` gives its
    /// id when it was there).
    RemovePlane { enclosure: usize, id: u64, name: String },
}

impl MenuWrite {
    /// The name of the undo step: the command of the command line that does the same where there is one
    /// (`remove_panel_macro` has none).
    pub fn command(&self) -> &'static str {
        match self {
            MenuWrite::RemoveMacro(_) => "remove_panel_macro",
            MenuWrite::Installation(_) => "place_installation",
            MenuWrite::AddElectrode { .. } => "add_earth_electrode",
            MenuWrite::RemoveElectrode { .. } => "set_earth_electrode",
            MenuWrite::Lightning { .. } => "set_lightning_protection",
            MenuWrite::MountInRack { .. } => "mount_in_rack",
            MenuWrite::AddPlane { .. } => "add_mounting_plane",
            MenuWrite::RemovePlane { .. } => "remove_mounting_plane",
        }
    }

    /// Writes the change into `prj`; the id of what was added. A failure may leave part of the change in `prj` (a part
    /// of a rack that does not fit stays in the project): write it on a copy, as the editor's `edit_copy` does.
    pub fn write(&self, prj: &mut Project, db: &PartsDb) -> Result<Option<u64>, String> {
        let enclosure = |prj: &Project, ei: usize| if ei < prj.layout.enclosures.len() { Ok(ei) } else { Err(tr("Choose a cabinet first: mounting planes divide its inside.").to_string()) };
        fn building(prj: &mut Project, bi: usize) -> Result<&mut panel::Building, String> {
            prj.layout.buildings.get_mut(bi).ok_or_else(|| tr("Choose the building.").to_string())
        }
        match self {
            MenuWrite::RemoveMacro(name) => panel::remove_macro(prj, name).map(|()| None),
            MenuWrite::Installation(p) => {
                if db.get(&p.number).is_some() {
                    parts::ensure_in_project(prj, db, &p.number);
                }
                let known = |prj: &Project, n: &str| prj.parts.iter().any(|x| x.number == n) || db.get(n).is_some() || parts::catalog().iter().any(|x| x.number == n);
                if !known(prj, &p.number) {
                    // From a shipped catalog: into the project with its accessories.
                    for a in &p.accessories {
                        if !known(prj, a) {
                            if let Some(acc) = bundled_parts().iter().find(|x| &x.number == a) {
                                prj.parts.push(acc.clone());
                            }
                        }
                    }
                    prj.parts.push(p.as_ref().clone());
                }
                Ok(None)
            }
            MenuWrite::AddElectrode { building: bi, kind } => {
                building(prj, *bi)?;
                panel::earthing::add_electrode(prj, *bi, *kind, None).map(Some)
            }
            MenuWrite::RemoveElectrode { building: bi, index } => {
                let b = building(prj, *bi)?;
                if *index < b.electrodes.len() {
                    b.electrodes.remove(*index);
                }
                Ok(None)
            }
            MenuWrite::Lightning { building: bi, lightning } => {
                building(prj, *bi)?.lightning = lightning.clone();
                Ok(None)
            }
            MenuWrite::MountInRack { rack, number, face } => {
                if *rack >= prj.layout.enclosures.len() || !panel::is_rack(&prj.layout.enclosures[*rack]) {
                    return Err(tr("Choose a 19-inch rack first: 19-inch parts go on its rails.").to_string());
                }
                if db.get(number).is_some() {
                    parts::ensure_in_project(prj, db, number);
                }
                panel::mount_in_rack_on(prj, *rack, number, None, *face).map(Some)
            }
            MenuWrite::AddPlane { enclosure: ei, kind, base } => {
                let ei = enclosure(prj, *ei)?;
                let plane = panel::default_plane(&prj.layout.enclosures[ei], *kind, *base);
                panel::add_plane(prj, ei, plane).map(Some)
            }
            MenuWrite::RemovePlane { enclosure: ei, id, .. } => {
                let ei = enclosure(prj, *ei)?;
                Ok(panel::remove_plane(&mut prj.layout.enclosures[ei], *id).then_some(*id))
            }
        }
    }
}

impl PanelUi {
    /// After [`MenuWrite::write`] gave `added`: what was written shown, the tool to go on with chosen.
    pub fn menu_written(&mut self, prj: &Project, write: MenuWrite, added: Option<u64>) {
        match write {
            MenuWrite::RemoveMacro(_) | MenuWrite::RemoveElectrode { .. } | MenuWrite::Lightning { .. } => {}
            MenuWrite::Installation(p) => {
                self.set_tool(Tool::Accessory(p.number));
                self.status = if self.view == View::ThreeD {
                    tr("Click on a wall or the ceiling of the room in the 3D view: the part goes there (on a wall at its mounting height) · Esc: stop").to_string()
                } else {
                    self.view = View::Front;
                    tr("Click on the wall: the part goes there at its mounting height").to_string()
                };
            }
            MenuWrite::AddElectrode { building, kind } => {
                if let Some(b) = prj.layout.buildings.get(building) {
                    self.status = tr_fmt!("{} added to building {}", tr(kind.title()), b.name);
                }
            }
            MenuWrite::MountInRack { number, face, .. } => {
                self.front_face(face, false);
                if let Some(id) = added {
                    self.select_item(id);
                }
                self.status = tr_fmt!("{} mounted in the rack", number);
            }
            MenuWrite::AddPlane { enclosure, .. } => {
                if let (Some(id), Some(e)) = (added, prj.layout.enclosures.get(enclosure)) {
                    self.front_face(Face::Plane(id, 0), false);
                    self.status = tr_fmt!("{} added", e.face_title(Face::Plane(id, 0)));
                }
            }
            MenuWrite::RemovePlane { enclosure, id, name } if added.is_some() => {
                if matches!(self.face, Face::Plane(shown, _) if shown == id) {
                    self.show_face(Face::Plate, false);
                }
                if let Some(e) = prj.layout.enclosures.get(enclosure) {
                    self.selection.retain(|s| e.item(*s).is_some());
                }
                self.status = tr_fmt!("{} removed", name);
            }
            MenuWrite::RemovePlane { .. } => {}
        }
    }
}
