//! Level 19: the lighting of an office floor. Three rooms on the ground level of an
//! office building – the open-plan office +OF1, the corridor +CO1 and the meeting room
//! +MR1 – say what they are used for, and each has the field of luminaires *Arrange*
//! gives it: LED panels of the project with a light distribution of their own in the
//! offices, generic downlights in the corridor. The office is furnished with two blocks
//! of desks and a shelf, the meeting room with its table; every desk and the table is a
//! task area, and at every desk sits an observer who looks across it. The calculation
//! finds what the uses ask for, in the rooms and on the task areas, and the glare of the
//! luminaires stays below its limit – at the observers of the office and at the assumed
//! seats of the other rooms; the report *Lighting of the rooms* lists it and the installation plan of the
//! level shows the luminaires. When the mains fail, emergency units keep every second
//! panel of the office and the downlights of the corridor alight: the office is an open
//! area, and an escape route leads from it through its door and along the corridor to
//! the entrance. By day the windows give the offices their daylight factor, a year
//! made up of typical days gives their daylight autonomy and hours of sun, and the
//! plot has a place and a moment – a clear morning in March – at which the sun shines
//! into the office from the south, where venetian blinds are half lowered: they take
//! the sun off the upper half of the windows and send some of it to the ceiling.

use super::*;
use crate::lighting::{arrange, emergency, furniture, glare};
use crate::model::lighting::Weather;
use crate::model::panel::{GeoReference, Opening, SitePlace};
use crate::panel::{self, buildings as bld, EnclosureExt, Face};
use crate::parts::photometry::{LuminousArea, Photometry};

/// The LED panel of the offices (a project part with its light distribution).
pub(super) const PANEL: &str = "PRJ.PANEL-LED-600";
/// The downlight of the corridor.
pub(super) const DOWNLIGHT: &str = "GEN.LAMP-DOWNLIGHT-LED";
/// Luminous flux, lm, and power, W, of the panel.
pub(super) const PANEL_FLUX: f32 = 3600.0;
const PANEL_POWER: f32 = 30.0;
/// How tight the beam of the panel is: its intensity falls with the cosine of the angle
/// to this power (1: a matt cover; 2: a cover of prisms that keeps the light off the eyes).
pub(super) const PANEL_BEAM: f32 = 2.0;
/// Width and height of a window of the office, mm: bands of glass from the sill up.
const WINDOW: (f32, f32) = (2400.0, 1700.0);
/// The illuminance under the open sky that half of the daylight hours of a year reach
/// where the building stands, lx: the rooms ask for the daylight factor that gives
/// 300 lx at it, 2.2 %.
pub(super) const MEDIAN_OUTSIDE: f32 = 13_900.0;
/// Where the building stands, degrees north and east, and the hour of 21 March its
/// daylight is shown at.
pub(super) const LATITUDE: f64 = 52.52;
pub(super) const LONGITUDE: f64 = 13.405;
pub(super) const MORNING: f32 = 10.0;
/// How far the blinds of the office are lowered.
pub(super) const BLINDS: f32 = 0.5;
/// How far in front of the middle of a desk its observer sits, mm.
pub(super) const SEAT: f32 = 700.0;
/// Luminous flux of the emergency units, lm: of a panel of the office and of a
/// downlight of the corridor.
pub(super) const PANEL_UNIT: f32 = 300.0;
pub(super) const DOWNLIGHT_UNIT: f32 = 150.0;
/// Where the escape route begins: in front of the desks (floor plan of the office, mm).
/// It turns to the door of the office and follows the corridor to the entrance.
pub(super) const ROUTE_START: [f32; 2] = [4500.0, 4700.0];

/// A room of the example.
pub(super) struct Room {
    pub name: &'static str,
    pub description: &'static str,
    /// What it is used for: a key of the uses of the lighting calculation.
    pub usage: &'static str,
    /// Width and depth, mm.
    pub size: (f32, f32),
    /// The part of its luminaires and their field: columns and rows.
    pub luminaire: &'static str,
    pub field: (usize, usize),
}

pub(super) const ROOMS: [Room; 3] = [
    Room { name: "+OF1", description: "Open-plan office", usage: "office", size: (9000.0, 6000.0), luminaire: PANEL, field: (4, 3) },
    Room { name: "+CO1", description: "Corridor", usage: "corridor", size: (9000.0, 1800.0), luminaire: DOWNLIGHT, field: (4, 1) },
    Room { name: "+MR1", description: "Meeting room", usage: "meeting", size: (5000.0, 4000.0), luminaire: PANEL, field: (2, 2) },
];

/// The desks of the open-plan office, two blocks of two back to back: their middles in
/// the floor plan of the room, mm.
pub(super) const DESKS: [[f32; 2]; 4] = [[3000.0, 2600.0], [3000.0, 3400.0], [6000.0, 2600.0], [6000.0, 3400.0]];

pub(super) fn project() -> Project {
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    prj.info = ProjectInfo {
        name: "Office lighting".into(),
        description: "Lighting of an office floor\nwith fields of luminaires and their report".into(),
        company: "OpenECraft".into(),
        creator: "OpenECraft".into(),
        date: "2026-12-10".into(),
        revision: "A".into(),
        ..Default::default()
    };
    add_page(&mut prj, "1", "Cover sheet", PageKind::Cover);

    // The panel: the generic ceiling light as a square of 600 mm with more light and a
    // cover of prisms against glare, its light distribution in the part.
    let mut part = crate::parts::catalog().iter().find(|p| p.number == "GEN.LAMP-CEILING-LED").cloned().expect("office lighting");
    part.number = PANEL.into();
    part.order_number = "PANEL-LED-600".into();
    part.type_number = part.order_number.clone();
    part.description = "LED panel 30 W, 3600 lm, 4000 K, IP20, 600 x 600 mm, surface-mounted, low glare".into();
    (part.width, part.height, part.depth) = (600.0, 600.0, 40.0);
    part.power = format!("{PANEL_POWER:.0} W");
    part.price = 79.0;
    part.tech_data = format!("Ceiling mounting: yes\nLuminous flux: {PANEL_FLUX:.0} lm");
    let mut light = Photometry::beam(PANEL_FLUX, PANEL_BEAM);
    light.name = "LED panel 30 W".into();
    light.power = PANEL_POWER;
    light.luminous = LuminousArea { c0: 600.0, c90: 600.0, heights: [0.0; 4], round: false };
    part.photometry = Some(light.into());
    prj.parts.push(part);

    // The office building with one level; the rooms behind each other, wall to wall:
    // the office at the rear, the corridor along it, the meeting room in front.
    let b = bld::add_building(&mut prj, "+B1").expect("office lighting");
    prj.layout.buildings[b].description = "Office building".into();
    let level = prj.layout.buildings[b].levels[0].id;
    let mut z = 0.0;
    for room in ROOMS {
        prj.structures.define(crate::structure::Aspect::Location, room.name, room.description);
        let ri = bld::add_room(&mut prj, room.name, Some(level)).expect("office lighting");
        let e = &mut prj.layout.enclosures[ri];
        (e.width, e.depth) = room.size;
        e.site = Some(SitePlace { x: 0.0, z, angle: 0.0 });
        e.lighting.usage = room.usage.into();
        z += room.size.1 + 2.0 * e.wall();
        let places = arrange::places(&prj.layout.enclosures[ri], room.field.0, room.field.1);
        // The luminaires are devices of their room: +OF1-EA1 …
        let code = crate::installation::code(&prj, crate::installation::Kind::Light);
        for (n, item) in arrange::put(&mut prj, ri, room.luminaire, &places).expect("office lighting").into_iter().enumerate() {
            crate::installation::name_item(&mut prj, item, &format!("{}-{}{}", room.name, code, n + 1)).expect("office lighting");
        }
    }
    // Walls: 0 rear, 1 right, 2 front, 3 left. Windows in the outer walls of the
    // offices (the office has one in its side wall too: its walls are 300 mm thick and
    // hide part of the sky), their doors to the corridor, the entrance at the corridor's end.
    prj.layout.daylight.median = MEDIAN_OUTSIDE;
    // The building stands in Berlin, the windows of the office to the south: on a
    // clear morning in March the sun shines in.
    let place = GeoReference { north: 180.0, latitude: Some(LATITUDE), longitude: Some(LONGITUDE), ..GeoReference::default() };
    panel::plot::set_reference(&mut prj, Some(place)).expect("office lighting");
    crate::lighting::sun::set_moment(&mut prj, Some([3, 21]), Some(MORNING), None, Some(Weather::Clear)).expect("office lighting");
    // A year for the daylight of the rooms over it, made up of typical days at this
    // place: no weather of Berlin, so what half of its daylight hours reach stays as
    // stated above.
    prj.layout.weather = Some(crate::lighting::weather::synthetic("Berlin", LATITUDE as f32, LONGITUDE as f32));
    let room = |prj: &Project, name: &str| prj.layout.enclosures.iter().position(|e| e.name == name).expect("office lighting");
    let (office, corridor, meeting) = (room(&prj, "+OF1"), room(&prj, "+CO1"), room(&prj, "+MR1"));
    for x in [600.0, 3300.0, 6000.0] {
        panel::add_opening(&mut prj, office, Opening::Window, Face::Wall(0), Some(x), Some(WINDOW), None).expect("office lighting");
    }
    // Venetian blinds before the windows to the south, half lowered.
    let south: Vec<u64> = crate::lighting::daylight::panes(&prj, office).iter().map(|p| p.id).collect();
    for id in south {
        crate::lighting::blind::set(&mut prj, id, Some("venetian_25"), &crate::lighting::blind::Change { lowered: Some(BLINDS), ..Default::default() }).expect("office lighting");
    }
    panel::add_opening(&mut prj, office, Opening::Window, Face::Wall(3), Some(1800.0), Some(WINDOW), None).expect("office lighting");
    panel::add_opening(&mut prj, office, Opening::Door, Face::Wall(2), Some(1500.0), None, None).expect("office lighting");
    panel::add_opening(&mut prj, corridor, Opening::Door, Face::Wall(1), None, None, None).expect("office lighting");
    panel::add_opening(&mut prj, meeting, Opening::Door, Face::Wall(0), Some(1500.0), None, None).expect("office lighting");
    panel::add_opening(&mut prj, meeting, Opening::Window, Face::Wall(2), Some(1000.0), Some((3000.0, WINDOW.1)), None).expect("office lighting");

    // The furniture: the desks of the office and a shelf at its right wall, the table of
    // the meeting room. Every desk and the table is a task area.
    for (i, at) in DESKS.iter().enumerate() {
        let desk = furniture::add_obstruction(&mut prj, office, "desk", Some(*at)).expect("office lighting");
        furniture::set_obstruction(&mut prj, office, desk, |o| o.name = format!("Desk {}", i + 1)).expect("office lighting");
        furniture::add_task_area(&mut prj, office, None, Some(desk)).expect("office lighting");
        // Who works at it looks across it at the desk it stands back to back with.
        let behind = i % 2 == 0;
        let seat = glare::add_observer(&mut prj, office, Some([at[0], at[1] + if behind { -SEAT } else { SEAT }])).expect("office lighting");
        glare::set_observer(&mut prj, office, seat, |o| o.angle = if behind { 90.0 } else { 270.0 }).expect("office lighting");
    }
    let shelf = furniture::add_obstruction(&mut prj, office, "shelf", Some([8750.0, 3000.0])).expect("office lighting");
    furniture::set_obstruction(&mut prj, office, shelf, |o| {
        o.name = "Shelf".into();
        o.angle = 90.0;
    })
    .expect("office lighting");
    let table = furniture::add_obstruction(&mut prj, meeting, "desk", Some([2500.0, 2000.0])).expect("office lighting");
    furniture::set_obstruction(&mut prj, meeting, table, |o| {
        o.name = "Table".into();
        (o.width, o.depth) = (2400.0, 1200.0);
    })
    .expect("office lighting");
    furniture::add_task_area(&mut prj, meeting, None, Some(table)).expect("office lighting");

    // The emergency lighting: units in every second panel of the office, which people
    // cross between the desks, and in the downlights of the corridor; the escape route
    // from the office to the entrance.
    prj.layout.enclosures[office].lighting.open_area = true;
    let lights = |prj: &Project, ri: usize| crate::lighting::luminaires(prj, ri);
    // Every second panel of the field, like the fields of a chessboard.
    let (columns, rows) = (ROOMS[0].size.0 / ROOMS[0].field.0 as f32, ROOMS[0].size.1 / ROOMS[0].field.1 as f32);
    for l in lights(&prj, office).into_iter().filter(|l| ((l.at[0] / columns) as usize + (l.at[1] / rows) as usize) % 2 == 1) {
        emergency::set_unit(&mut prj, office, l.item, PANEL_UNIT).expect("office lighting");
    }
    for l in lights(&prj, corridor) {
        emergency::set_unit(&mut prj, corridor, l.item, DOWNLIGHT_UNIT).expect("office lighting");
    }
    let door = emergency::first_line(&prj.layout.enclosures[office])[1];
    let along = ROOMS[1].size.1 / 2.0;
    let line: Vec<[f32; 2]> = [(office, ROUTE_START), (office, [door[0], ROUTE_START[1]]), (office, door), (corridor, [door[0], along]), (corridor, [ROOMS[1].size.0, along])]
        .into_iter()
        .map(|(ri, q)| emergency::in_building(&prj, ri, q).expect("office lighting"))
        .collect();
    emergency::add_route(&mut prj, level, line, None).expect("office lighting");

    let plan = crate::ops::add_page(&mut prj, PageKind::InstallationPlan(level), 1);
    prj.pages[plan].name = "2".into();
    prj.pages[plan].description = "Installation plan, ground level".into();
    add_page(&mut prj, "3", "Lighting of the rooms", PageKind::Report(ReportKind::Lighting.into()));
    prj
}
