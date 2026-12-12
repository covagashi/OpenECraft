use super::*;
use egui::{pos2, Event, Modifiers, RawInput};
use openecraft_core::installation;

const LAMP: &str = "GEN.LAMP-CEILING-LED";
const WALL_LAMP: &str = "GEN.LAMP-WALL-LED";
const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1000.0, 700.0) };

/// A project with the room +R1 of 4 × 3 m on no level and a ceiling light in its middle.
fn project() -> (Project, usize, u64) {
    let mut prj = Project::default();
    let room = panel::new_room(&mut prj, "+R1", 4000.0, 3000.0, 2800.0);
    prj.layout.enclosures.push(room);
    let ri = prj.layout.enclosures.len() - 1;
    let q = plant(&panel::site_poses(&prj)[ri], [2000.0, 1500.0]);
    let item = installation::place(&mut prj, ri, LAMP, q).unwrap();
    (prj, ri, item)
}

/// One frame of the view with the result of every room.
fn frame(ui: &mut LightingUi, ctx: &egui::Context, prj: &Project, events: Vec<Event>) -> Option<Action> {
    drawn(ui, ctx, prj, events).0
}

/// One frame: what the view asked for and what it drew.
fn drawn(ui: &mut LightingUi, ctx: &egui::Context, prj: &Project, events: Vec<Event>) -> (Option<Action>, Vec<egui::Shape>) {
    let rooms = (0..prj.layout.enclosures.len()).filter(|&ri| prj.layout.enclosures[ri].is_room());
    let results: Vec<(usize, lighting::Calculation)> = rooms.filter_map(|ri| Some((ri, lighting::calculate(prj, ri)?))).collect();
    let maps: Vec<RoomMap> = results.iter().map(|(ri, c)| RoomMap { room: *ri, result: c, current: true }).collect();
    let mut action = None;
    let mut out = ctx.run_ui(RawInput { screen_rect: Some(SCREEN), events, ..Default::default() }, |root| {
        action = ui.show(root, prj, &maps, &emergency::routes(prj));
    });
    out.textures_delta.clear();
    (action, out.shapes.into_iter().map(|s| s.shape).collect())
}

/// The project with a second room, +R2 of 5 × 3 m with a ceiling light, on a level of a building.
fn two_levels() -> (Project, usize, usize, u64) {
    let (mut prj, first, _) = project();
    panel::buildings::add_building(&mut prj, "B1").unwrap();
    let level = prj.layout.buildings[0].levels[0].id;
    let room = panel::new_room(&mut prj, "+R2", 5000.0, 3000.0, 2800.0);
    prj.layout.enclosures.push(room);
    let second = prj.layout.enclosures.len() - 1;
    prj.layout.enclosures[second].level = level;
    let q = plant(&panel::site_poses(&prj)[second], [2500.0, 1500.0]);
    let item = installation::place(&mut prj, second, LAMP, q).unwrap();
    (prj, first, second, item)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() }
}

fn click(ui: &mut LightingUi, ctx: &egui::Context, prj: &Project, at: Pos2) {
    frame(ui, ctx, prj, vec![Event::PointerMoved(at)]);
    frame(ui, ctx, prj, vec![button(at, true)]);
    frame(ui, ctx, prj, vec![button(at, false)]);
    frame(ui, ctx, prj, vec![]);
}

/// Drags from `a` to `b`; what the view asked for on the way.
fn drag(ui: &mut LightingUi, ctx: &egui::Context, prj: &Project, a: Pos2, b: Pos2) -> Vec<Action> {
    let mut asked = Vec::new();
    asked.extend(frame(ui, ctx, prj, vec![Event::PointerMoved(a)]));
    asked.extend(frame(ui, ctx, prj, vec![button(a, true)]));
    for i in 1..=5 {
        asked.extend(frame(ui, ctx, prj, vec![Event::PointerMoved(a + (b - a) * (i as f32 / 5.0))]));
    }
    asked.extend(frame(ui, ctx, prj, vec![button(b, false)]));
    asked.extend(frame(ui, ctx, prj, vec![]));
    asked
}

/// Where point `q` of the floor plan of room `ri` (mm) is on the screen.
fn screen(ui: &LightingUi, prj: &Project, ri: usize, q: [f32; 2]) -> Pos2 {
    let sheets = ui.sheets(prj);
    let sheet = sheets.iter().find(|s| s.rooms.contains(&ri)).unwrap();
    ui.on_screen(SCREEN, sheet.map.at(plant(&panel::site_poses(prj)[ri], q)))
}

#[test]
fn the_level_is_shown_whole() {
    let (prj, ri, _) = project();
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    assert_eq!(frame(&mut ui, &ctx, &prj, vec![]), None);
    assert!(!ui.fit_pending);
    // The corners of the room lie inside the view, the room fills most of one side.
    let (a, b) = (screen(&ui, &prj, ri, [0.0, 0.0]), screen(&ui, &prj, ri, [4000.0, 3000.0]));
    let area = SCREEN;
    assert!(area.contains(a) && area.contains(b), "{a:?} {b:?} {area:?}");
    assert!((b.x - a.x) > area.width() * 0.6 || (b.y - a.y) > area.height() * 0.6);
    // The legend in the lower right corner covers nothing of it.
    assert!(b.x < area.max.x - plan::legend_size(LEGEND_ROW).0 - 10.0, "{b:?}");
    // A project without rooms: nothing to show, nothing asked for.
    let mut empty = LightingUi::default();
    assert_eq!(frame(&mut empty, &ctx, &Project::default(), vec![]), None);
    assert!(empty.fit_pending);
}

#[test]
fn a_click_picks_the_luminaire_the_room_or_nothing() {
    let (prj, ri, item) = project();
    let id = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    let at = screen(&ui, &prj, ri, [2000.0, 1500.0]);
    click(&mut ui, &ctx, &prj, at);
    assert_eq!(ui.picked, Some(Picked::Luminaire(id, item)));
    let at = screen(&ui, &prj, ri, [500.0, 500.0]);
    click(&mut ui, &ctx, &prj, at);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
    let at = screen(&ui, &prj, ri, [4200.0, 1500.0]);
    click(&mut ui, &ctx, &prj, at);
    assert_eq!(ui.picked, None);
}

#[test]
fn the_pointer_reads_the_illuminance() {
    let (prj, ri, _) = project();
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    let at = screen(&ui, &prj, ri, [2000.0, 1500.0]);
    frame(&mut ui, &ctx, &prj, vec![Event::PointerMoved(at)]);
    frame(&mut ui, &ctx, &prj, vec![]);
    let c = lighting::calculate(&prj, ri).unwrap();
    let lux = isolines::value_at(&c, [2.0, 1.5]).unwrap();
    assert_eq!(ui.status, format!("+R1: {lux:.0} lx"));
    // Outside the rooms there is nothing to read.
    let outside = screen(&ui, &prj, ri, [4200.0, 1500.0]);
    frame(&mut ui, &ctx, &prj, vec![Event::PointerMoved(outside)]);
    frame(&mut ui, &ctx, &prj, vec![]);
    assert_eq!(ui.status, "");
}

#[test]
fn a_luminaire_on_the_ceiling_is_dragged_to_its_new_place() {
    let (prj, ri, item) = project();
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    // Pressed a little beside its middle: it keeps that distance to the pointer.
    let from = screen(&ui, &prj, ri, [2000.0, 1500.0]) + vec2(3.0, 2.0);
    let to = screen(&ui, &prj, ri, [1000.0, 2000.0]) + vec2(3.0, 2.0);
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let Action::Move { item: moved, x, z } = asked[0] else { panic!("{asked:?}") };
    assert_eq!(moved, item);
    assert!((x - 1000.0).abs() < 1.0 && (z - 2000.0).abs() < 1.0, "{x} {z}");
    assert_eq!(ui.picked, Some(Picked::Luminaire(prj.layout.enclosures[ri].id, item)));
    assert!(!ui.dragging());
    // A drag that begins on the floor moves nothing.
    let (from, to) = (screen(&ui, &prj, ri, [500.0, 500.0]), screen(&ui, &prj, ri, [900.0, 900.0]));
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    assert!(asked.is_empty(), "{asked:?}");
}

#[test]
fn a_luminaire_on_a_wall_is_picked_but_not_dragged() {
    let (mut prj, ri, _) = project();
    let q = plant(&panel::site_poses(&prj)[ri], [2000.0, 0.0]);
    let wall = installation::place(&mut prj, ri, WALL_LAMP, q).unwrap();
    let at = lighting::luminaires(&prj, ri).iter().find(|l| l.item == wall).map(|l| l.at).unwrap();
    assert!(lighting::luminaires(&prj, ri).iter().any(|l| l.item == wall && l.suspension.is_none()));
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    let (from, to) = (screen(&ui, &prj, ri, at), screen(&ui, &prj, ri, [1000.0, 1000.0]));
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!(ui.picked, Some(Picked::Luminaire(prj.layout.enclosures[ri].id, wall)));
}

#[test]
fn the_view_follows_the_levels_and_what_is_left() {
    let (mut prj, ri, item) = project();
    let id = prj.layout.enclosures[ri].id;
    let mut ui = LightingUi { level: 77, picked: Some(Picked::Luminaire(id, item)), fit_pending: false, ..Default::default() };
    // No such level: the first one with rooms, and nothing of the other picked.
    ui.settle(&prj);
    assert_eq!((ui.level, ui.picked, ui.fit_pending), (0, None, true));
    ui.picked = Some(Picked::Luminaire(id, item));
    ui.settle(&prj);
    assert_eq!(ui.picked, Some(Picked::Luminaire(id, item)));
    // The luminaire is deleted: no longer picked.
    prj.layout.enclosures[ri].items.retain(|i| i.id != item);
    ui.settle(&prj);
    assert_eq!(ui.picked, None);
    // A room on a level of a building is shown with its level.
    panel::buildings::add_building(&mut prj, "B1").unwrap();
    let level = prj.layout.buildings[0].levels[0].id;
    prj.layout.enclosures[ri].level = level;
    assert_eq!(level_of(&prj, ri), level);
    ui.fit_pending = false;
    ui.show_room(&prj, ri);
    assert_eq!((ui.level, ui.picked, ui.fit_pending), (level, Some(Picked::Room(id)), true));
}

#[test]
fn all_levels_lie_beside_each_other() {
    let (prj, first, second, item) = two_levels();
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    // A level alone: the room of the other one is not shown.
    assert_eq!(ui.sheets(&prj).iter().map(|s| s.rooms.clone()).collect::<Vec<_>>(), vec![vec![first]]);
    assert_eq!(ui.rooms(&prj), vec![first]);
    ui.set_all();
    assert!(ui.all && ui.fit_pending);
    assert_eq!({ let mut rooms = ui.rooms(&prj); rooms.sort_unstable(); rooms }, vec![first, second]);
    frame(&mut ui, &ctx, &prj, vec![]);
    let sheets = ui.sheets(&prj);
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), plan::levels(&prj).into_iter().map(|l| l.1).collect::<Vec<_>>());
    // Both rooms lie in the view, the one of the second level to the right of the first.
    let (left, right) = if sheets[0].rooms.contains(&first) { (first, second) } else { (second, first) };
    let size = |ri: usize| [prj.layout.enclosures[ri].width, prj.layout.enclosures[ri].depth];
    let corners = |ri: usize| (screen(&ui, &prj, ri, [0.0, 0.0]), screen(&ui, &prj, ri, size(ri)));
    let ((a0, a1), (b0, b1)) = (corners(left), corners(right));
    assert!([a0, a1, b0, b1].iter().all(|q| SCREEN.contains(*q)), "{a0:?} {a1:?} {b0:?} {b1:?}");
    assert!(a0.x.max(a1.x) + BETWEEN * ui.zoom * 0.9 < b0.x.min(b1.x), "{a0:?} {a1:?} {b0:?} {b1:?}");
    // The room of the second level is picked, read and worked in as the first.
    let id = prj.layout.enclosures[second].id;
    let at = screen(&ui, &prj, second, [600.0, 600.0]);
    click(&mut ui, &ctx, &prj, at);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
    let c = lighting::calculate(&prj, second).unwrap();
    assert_eq!(ui.status, format!("+R2: {:.0} lx", isolines::value_at(&c, [0.6, 0.6]).unwrap()));
    let (from, to) = (screen(&ui, &prj, second, [2500.0, 1500.0]), screen(&ui, &prj, second, [1500.0, 1000.0]));
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let Action::Move { item: moved, x, z } = asked[0] else { panic!("{asked:?}") };
    assert!(moved == item && (x - 1500.0).abs() < 1.0 && (z - 1000.0).abs() < 1.0, "{moved} {x} {z}");
    // Showing a room keeps all levels; choosing a level shows it alone again.
    ui.show_room(&prj, first);
    assert!(ui.all && ui.picked == Some(Picked::Room(prj.layout.enclosures[first].id)));
    ui.set_level(level_of(&prj, second));
    assert!(!ui.all && ui.picked.is_none());
    frame(&mut ui, &ctx, &prj, vec![]);
    assert_eq!(ui.sheets(&prj).iter().map(|s| s.rooms.clone()).collect::<Vec<_>>(), vec![vec![second]]);
}

#[test]
fn in_3d_the_surfaces_show_their_light() {
    let (prj, ri, item) = project();
    let id = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    ui.set_space(true);
    assert_eq!(frame(&mut ui, &ctx, &prj, vec![]), None);
    assert!(!ui.fit_pending);
    let c = lighting::calculate(&prj, ri).unwrap();
    let lit = ui.lit.as_ref().unwrap();
    assert_eq!((lit.faces.len(), lit.of.len()), (c.patches.len(), c.patches.len()));
    let key = lit.key;
    let seen = ui.camera.seen(SCREEN).unwrap();
    let pose = panel::site_poses(&prj)[ri];
    // The pointer on the floor reads the light of the piece under it.
    let at = seen.at(pose.apply([1000.0, 0.0, 1000.0])).unwrap();
    frame(&mut ui, &ctx, &prj, vec![Event::PointerMoved(at)]);
    frame(&mut ui, &ctx, &prj, vec![]);
    let inside = |patch: &lighting::result::Lit, k: usize| patch.corners.iter().any(|q| q[k] <= 1.0) && patch.corners.iter().any(|q| q[k] >= 1.0);
    let patch = c.patches.iter().find(|patch| patch.normal[2] > 0.5 && inside(patch, 0) && inside(patch, 1)).unwrap();
    assert_eq!(ui.status, format!("+R1: {:.0} lx", patch.lux));
    // A click there picks the room, one on the luminaire the luminaire, one beside nothing.
    click(&mut ui, &ctx, &prj, at);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
    let l = &lighting::luminaires(&prj, ri)[0];
    let lamp = seen.at(pose.apply([l.at[0], l.height, l.at[1]])).unwrap();
    click(&mut ui, &ctx, &prj, lamp);
    assert_eq!(ui.picked, Some(Picked::Luminaire(id, item)));
    click(&mut ui, &ctx, &prj, pos2(4.0, 4.0));
    assert_eq!(ui.picked, None);
    // Nothing changed: the surfaces are the ones made first.
    assert_eq!(ui.lit.as_ref().unwrap().key, key);
    // A drag turns the camera and moves nothing.
    let corner = pose.apply([4000.0, 0.0, 3000.0]);
    let before = seen.at(corner).unwrap();
    let asked = drag(&mut ui, &ctx, &prj, pos2(500.0, 350.0), pos2(640.0, 350.0));
    assert!(asked.is_empty() && !ui.dragging());
    assert!(ui.camera.seen(SCREEN).unwrap().at(corner).unwrap().distance(before) > 20.0);
    // Back from above the level is fitted again.
    ui.set_space(false);
    assert!(ui.fit_pending);
}

#[test]
fn the_legend_is_the_same_from_above_and_in_3d() {
    let (prj, ..) = project();
    let (w, h) = plan::legend_size(LEGEND_ROW);
    let area = Rect::from_min_max(SCREEN.max - vec2(w + 14.0, h + 14.0), SCREEN.max);
    let legend_of = |space: bool| {
        let ctx = egui::Context::default();
        let mut ui = LightingUi::default();
        ui.set_space(space);
        drawn(&mut ui, &ctx, &prj, vec![]);
        let shapes = drawn(&mut ui, &ctx, &prj, vec![]).1;
        // What is drawn where: the corners and the fill of an area, the place and the words of a text.
        let brief = |s: &egui::Shape| match s {
            egui::Shape::Path(path) => format!("{:?} {:?}", path.points, path.fill),
            egui::Shape::Text(text) => format!("{:?} {}", text.pos, text.galley.text()),
            other => format!("{other:?}"),
        };
        shapes.iter().filter(|s| area.contains_rect(s.visual_bounding_rect())).map(brief).collect::<Vec<_>>()
    };
    let (above, space) = (legend_of(false), legend_of(true));
    // A band and a limit for every colour of the scale.
    assert!(above.len() >= 2 * isolines::COLOURS.len() - 1, "{}", above.len());
    assert_eq!(above, space);
}

/// The project with a desk at 1000, 1000 of the room and a task area on it; their ids.
fn furnished() -> (Project, usize, u64, u64) {
    let (mut prj, ri, _) = project();
    let desk = furniture::add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap();
    let task = furniture::add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
    (prj, ri, desk, task)
}

#[test]
fn furniture_and_task_areas_are_picked_in_turn_and_dragged() {
    let (mut prj, ri, desk, task) = furnished();
    let id = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    // On the desk lies its task area: a click picks it, the next one the desk under it.
    let on = screen(&ui, &prj, ri, [1000.0, 1000.0]);
    click(&mut ui, &ctx, &prj, on);
    assert_eq!(ui.picked, Some(Picked::TaskArea(id, task)));
    click(&mut ui, &ctx, &prj, on);
    assert_eq!(ui.picked, Some(Picked::Furniture(id, desk)));
    assert_eq!((ui.picked.and_then(Picked::room), ui.picked.and_then(Picked::thing), Picked::Room(id).thing()), (Some(id), Some(desk), None));
    // What is picked is what a drag takes, by the point it was pressed at.
    let from = screen(&ui, &prj, ri, [1300.0, 1100.0]);
    let to = screen(&ui, &prj, ri, [2300.0, 2100.0]);
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    assert_eq!(asked.len(), 1, "{asked:?}");
    let Action::MoveFurniture { id: moved, x, z } = asked[0] else { panic!("{asked:?}") };
    assert!(moved == desk && (x - 2000.0).abs() < 1.0 && (z - 2000.0).abs() < 1.0, "{x} {z}");
    assert_eq!(ui.picked, Some(Picked::Furniture(id, desk)));
    // With the room picked a drag takes what lies on top: the task area.
    let floor = screen(&ui, &prj, ri, [3500.0, 500.0]);
    click(&mut ui, &ctx, &prj, floor);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
    let asked = drag(&mut ui, &ctx, &prj, from, to);
    let Action::MoveTaskArea { id: moved, x, z } = asked[0] else { panic!("{asked:?}") };
    assert!(moved == task && (x - 2000.0).abs() < 1.0 && (z - 2000.0).abs() < 1.0, "{x} {z}");
    assert_eq!(ui.picked, Some(Picked::TaskArea(id, task)));
    // A partition is thin: a click a little beside it still picks it.
    let wall = furniture::add_obstruction(&mut prj, ri, "partition", Some([3000.0, 2500.0])).unwrap();
    frame(&mut ui, &ctx, &prj, vec![]);
    let beside = screen(&ui, &prj, ri, [3000.0, 2530.0]) + vec2(0.0, 3.0);
    click(&mut ui, &ctx, &prj, beside);
    assert_eq!(ui.picked, Some(Picked::Furniture(id, wall)));
    // What is gone is not picked any more.
    furniture::remove(&mut prj, ri, wall).unwrap();
    ui.settle(&prj);
    assert_eq!(ui.picked, None);
    ui.picked = Some(Picked::TaskArea(id, task));
    ui.settle(&prj);
    assert_eq!(ui.picked, Some(Picked::TaskArea(id, task)));
}

#[test]
fn furniture_and_task_areas_are_drawn_and_picked_in_3d() {
    let (prj, ri, desk, task) = furnished();
    let id = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    ui.set_space(true);
    frame(&mut ui, &ctx, &prj, vec![]);
    // The sides and the top of the desk are surfaces of their own.
    let lit = ui.lit.as_ref().unwrap();
    let sides = lit.of.iter().filter(|f| f.2 == desk).count();
    assert!(sides >= 5 && sides < lit.of.len() / 2, "{sides} of {}", lit.of.len());
    let seen = ui.camera.seen(SCREEN).unwrap();
    let pose = panel::site_poses(&prj)[ri];
    // On its top lies the task area: a click picks it, the next one the desk.
    let top = seen.at(pose.apply([1000.0, 750.0, 1000.0])).unwrap();
    click(&mut ui, &ctx, &prj, top);
    assert_eq!(ui.picked, Some(Picked::TaskArea(id, task)));
    let dashes = |ui: &mut LightingUi| drawn(ui, &ctx, &prj, vec![]).1.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count();
    assert!(dashes(&mut ui) > 8, "the outline of the task area in dashes");
    click(&mut ui, &ctx, &prj, top);
    assert_eq!(ui.picked, Some(Picked::Furniture(id, desk)));
    let floor = seen.at(pose.apply([3500.0, 0.0, 2500.0])).unwrap();
    click(&mut ui, &ctx, &prj, floor);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
}

#[test]
fn a_point_is_in_a_shape_of_the_screen_or_some_way_from_it() {
    let c = [pos2(10.0, 10.0), pos2(30.0, 10.0), pos2(30.0, 20.0), pos2(10.0, 20.0)];
    assert_eq!(away(&c, pos2(20.0, 15.0)), 0.0);
    assert_eq!(away(&c, pos2(10.0, 10.0)), 0.0);
    assert!((away(&c, pos2(20.0, 23.0)) - 3.0).abs() < 1e-4 && (away(&c, pos2(34.0, 23.0)) - 5.0).abs() < 1e-4);
    // Turned the other way round it is the same shape.
    let back = [c[3], c[2], c[1], c[0]];
    assert_eq!(away(&back, pos2(20.0, 15.0)), 0.0);
    assert!((away(&back, pos2(6.0, 15.0)) - 4.0).abs() < 1e-4);
}

#[test]
fn the_delete_key_asks_to_delete_the_furniture_or_task_area_picked() {
    let (prj, ri, desk, task) = furnished();
    let id = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    let key = || vec![Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    frame(&mut ui, &ctx, &prj, vec![]);
    // A room or a luminaire is not deleted here.
    assert_eq!(frame(&mut ui, &ctx, &prj, key()), None);
    ui.picked = Some(Picked::Room(id));
    assert_eq!(frame(&mut ui, &ctx, &prj, key()), None);
    for (picked, space) in [(Picked::Furniture(id, desk), false), (Picked::TaskArea(id, task), false), (Picked::Furniture(id, desk), true)] {
        ui.picked = Some(picked);
        ui.space = space;
        assert_eq!(frame(&mut ui, &ctx, &prj, key()), Some(Action::Delete), "{picked:?} {space}");
        assert_eq!(frame(&mut ui, &ctx, &prj, vec![]), None);
        // The view is not the document in use: the key belongs to another.
        ui.keys_active = false;
        assert_eq!(frame(&mut ui, &ctx, &prj, key()), None);
        ui.keys_active = true;
    }
}

#[test]
fn an_observer_is_picked_dragged_deleted_and_shown_in_3d() {
    use lighting::glare;
    let (mut prj, ri, desk, task) = furnished();
    let id = prj.layout.enclosures[ri].id;
    // An observer in the middle of the desk: on top of its task area and of the desk.
    let who = glare::add_observer(&mut prj, ri, Some([1000.0, 1000.0])).unwrap();
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    let on = screen(&ui, &prj, ri, [1000.0, 1000.0]);
    for want in [Picked::Observer(id, who), Picked::TaskArea(id, task), Picked::Furniture(id, desk), Picked::Observer(id, who)] {
        click(&mut ui, &ctx, &prj, on);
        assert_eq!(ui.picked, Some(want));
    }
    assert_eq!((ui.picked.and_then(Picked::room), ui.picked.and_then(Picked::thing)), (Some(id), Some(who)));
    // Dragged it asks to be moved; a little beside its mark it is still taken.
    let to = screen(&ui, &prj, ri, [2500.0, 2200.0]);
    let asked = drag(&mut ui, &ctx, &prj, on + vec2(3.0, 2.0), to + vec2(3.0, 2.0));
    assert_eq!(asked.len(), 1, "{asked:?}");
    let Action::MoveObserver { id: moved, x, z } = asked[0] else { panic!("{asked:?}") };
    assert!(moved == who && (x - 2500.0).abs() < 1.0 && (z - 2200.0).abs() < 1.0, "{x} {z}");
    // The key of Delete asks to delete it, from above and in 3D.
    let key = || vec![Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    assert_eq!(frame(&mut ui, &ctx, &prj, key()), Some(Action::Delete));
    ui.set_space(true);
    frame(&mut ui, &ctx, &prj, vec![]);
    assert_eq!(frame(&mut ui, &ctx, &prj, key()), Some(Action::Delete));
    // In 3D it stands with its eyes at their height: a click there picks it.
    let seen = ui.camera.seen(SCREEN).unwrap();
    let pose = panel::site_poses(&prj)[ri];
    let floor = seen.at(pose.apply([3500.0, 0.0, 2500.0])).unwrap();
    click(&mut ui, &ctx, &prj, floor);
    assert_eq!(ui.picked, Some(Picked::Room(id)));
    let eyes = seen.at(pose.apply([1000.0, 1200.0, 1000.0])).unwrap();
    click(&mut ui, &ctx, &prj, eyes);
    assert_eq!(ui.picked, Some(Picked::Observer(id, who)));
    // Gone it is not picked any more.
    glare::remove_observer(&mut prj, ri, who).unwrap();
    ui.settle(&prj);
    assert_eq!(ui.picked, None);
}

/// A building with one level, the room +R1 of 6 × 4 m on it and an escape route along
/// its middle: the project, the room, the level and the route.
fn with_route() -> (Project, usize, u64, u64) {
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = panel::buildings::add_room(&mut prj, "+R1", Some(level)).unwrap();
    let e = &mut prj.layout.enclosures[ri];
    (e.width, e.depth) = (6000.0, 4000.0);
    let line = [[1000.0, 2000.0], [5000.0, 2000.0]].map(|q| emergency::in_building(&prj, ri, q).unwrap()).to_vec();
    let id = emergency::add_route(&mut prj, level, line, None).unwrap();
    (prj, ri, level, id)
}

#[test]
fn an_escape_route_is_picked_and_its_points_are_dragged_and_added() {
    let (prj, ri, level, id) = with_route();
    let room = prj.layout.enclosures[ri].id;
    let ctx = egui::Context::default();
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    assert_eq!(ui.one_level(&prj), Some(level));
    let at = |ui: &LightingUi, q: [f32; 2]| screen(ui, &prj, ri, q);
    let in_building = |q: [f32; 2]| emergency::in_building(&prj, ri, q).unwrap();
    // Not picked, its points are not taken.
    let (a, b) = (at(&ui, [5000.0, 2000.0]), at(&ui, [5000.0, 3000.0]));
    let asked = drag(&mut ui, &ctx, &prj, a, b);
    assert!(asked.is_empty() && !ui.dragging(), "{asked:?}");
    let mut ui = LightingUi::default();
    frame(&mut ui, &ctx, &prj, vec![]);
    // A click on its line picks it, a click beside it the room.
    let (beside, on) = (at(&ui, [500.0, 500.0]), at(&ui, [3000.0, 2000.0]));
    click(&mut ui, &ctx, &prj, beside);
    assert_eq!(ui.picked, Some(Picked::Room(room)));
    click(&mut ui, &ctx, &prj, on);
    assert_eq!(ui.picked, Some(Picked::Route(level, id)));
    assert_eq!((ui.picked.and_then(Picked::room), ui.picked.and_then(Picked::thing)), (None, Some(id)));
    // Its exit is dragged to a new place of the floor plan of the building.
    let (a, b) = (at(&ui, [5000.0, 2000.0]), at(&ui, [5000.0, 3000.0]));
    let asked = drag(&mut ui, &ctx, &prj, a, b);
    let want = in_building([5000.0, 3000.0]);
    assert!(matches!(asked[..], [Action::MoveRoutePoint { id: i, index: 1, x, z }] if i == id && (x - want[0]).abs() < 30.0 && (z - want[1]).abs() < 30.0), "{asked:?}");
    assert!(!ui.dragging() && ui.picked == Some(Picked::Route(level, id)));
    // Esc ends a move where it began.
    let (a, b) = (at(&ui, [1000.0, 2000.0]), at(&ui, [1000.0, 3000.0]));
    frame(&mut ui, &ctx, &prj, vec![Event::PointerMoved(a)]);
    frame(&mut ui, &ctx, &prj, vec![button(a, true)]);
    frame(&mut ui, &ctx, &prj, vec![Event::PointerMoved(b)]);
    assert!(ui.dragging());
    frame(&mut ui, &ctx, &prj, vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(!ui.dragging());
    assert_eq!(frame(&mut ui, &ctx, &prj, vec![button(b, false)]), None);
    // A double click on the line adds a point there, one on a point adds none.
    let twice = |ui: &mut LightingUi, s: Pos2| {
        (0..30).for_each(|_| {
            frame(ui, &ctx, &prj, vec![]);
        });
        let mut asked: Vec<Action> = frame(ui, &ctx, &prj, vec![Event::PointerMoved(s)]).into_iter().collect();
        for _ in 0..2 {
            asked.extend(frame(ui, &ctx, &prj, vec![button(s, true)]));
            asked.extend(frame(ui, &ctx, &prj, vec![button(s, false)]));
        }
        asked.extend(frame(ui, &ctx, &prj, vec![]));
        asked
    };
    let s = at(&ui, [2000.0, 2000.0]);
    let asked = twice(&mut ui, s);
    let want = in_building([2000.0, 2000.0]);
    assert!(matches!(asked[..], [Action::AddRoutePoint { id: i, after: 0, x, z }] if i == id && (x - want[0]).abs() < 30.0 && (z - want[1]).abs() < 30.0), "{asked:?}");
    let s = at(&ui, [1000.0, 2000.0]);
    assert!(twice(&mut ui, s).is_empty());
    assert_eq!(ui.picked, Some(Picked::Route(level, id)));
    // Delete asks to delete it.
    let key = vec![Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
    assert_eq!(frame(&mut ui, &ctx, &prj, key), Some(Action::Delete));
    // A route that is gone is picked no longer; one is shown by its id.
    let mut gone = prj.clone();
    emergency::remove_route(&mut gone, id).unwrap();
    frame(&mut ui, &ctx, &gone, vec![]);
    assert_eq!(ui.picked, None);
    let mut other = LightingUi { all: true, ..LightingUi::default() };
    assert_eq!(other.one_level(&prj), None);
    other.show_route(&prj, id);
    assert_eq!(other.picked, Some(Picked::Route(level, id)));
    other.show_route(&prj, id + 999);
    assert_eq!(other.picked, Some(Picked::Route(level, id)));
}

#[test]
fn a_point_is_some_way_from_a_piece_of_a_route() {
    let (a, b) = (pos2(10.0, 10.0), pos2(30.0, 10.0));
    assert_eq!((to_piece(a, b, pos2(20.0, 13.0)), to_piece(a, b, pos2(6.0, 13.0)), to_piece(a, b, pos2(34.0, 10.0)), to_piece(a, a, pos2(13.0, 14.0))), (3.0, 5.0, 4.0, 5.0));
}
