use super::*;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use openecraft_core::installation;

const LAMP: &str = "GEN.LAMP-CEILING-LED";
const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1000.0, 700.0) };

/// A session with the room +R1 of 4 × 3 m and a ceiling light in its middle.
fn session() -> (Session, u64, u64) {
    let mut prj = Project::default();
    let room = panel::new_room(&mut prj, "+R1", 4000.0, 3000.0, 2800.0);
    let id = room.id;
    prj.layout.enclosures.push(room);
    let ri = prj.layout.enclosures.len() - 1;
    let q = panel::site_poses(&prj)[ri].apply([2000.0, 0.0, 1500.0]);
    let item = installation::place(&mut prj, ri, LAMP, [q[0], q[2]]).unwrap();
    (Session::new(prj, None), id, item)
}

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

/// One frame of a pane.
fn frame<T>(ctx: &egui::Context, events: Vec<Event>, mut pane: impl FnMut(&mut egui::Ui) -> T) -> T {
    let mut out = None;
    let mut full = ctx.run_ui(RawInput { screen_rect: Some(SCREEN), events, ..Default::default() }, |ui| out = Some(pane(ui)));
    full.textures_delta.clear();
    out.unwrap()
}

/// Frames of the view until the results of all rooms are of their present state.
fn settle(ctx: &egui::Context, s: &mut Session, st: &mut LightingPanes, id: u64) {
    let plugins = plugins();
    // Long enough for a machine whose cores are busy with the year of another test.
    for _ in 0..12000 {
        assert_eq!(frame(ctx, vec![], |ui| lighting_view_pane(s, &plugins, st, ui)), None);
        if st.results.running() == 0 && st.results.get(id).is_some_and(|r| r.current) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the room was not calculated");
}

fn place_of(s: &Session, item: u64) -> [f32; 2] {
    let prj: &Project = &s.prj;
    panel::rooms(&prj.layout).into_iter().flat_map(|ri| lighting::luminaires(prj, ri)).find(|l| l.item == item).map(|l| l.at).unwrap()
}

#[test]
fn the_panes_calculate_the_rooms_and_write_nothing() {
    let (mut s, id, _) = session();
    let rev = s.history.rev;
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    let shown = st.results.get(id).unwrap();
    assert!(shown.current && shown.result.average > 0.0 && shown.result.lights == 1);
    assert!(st.calculating());
    // The other panes show the same results and ask for nothing.
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins(), &mut st, ui)), None);
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins(), &mut st, ui)), None);
    assert_eq!(s.history.rev, rev);
    assert_eq!(st.edit, None);
    // A project without rooms shows its panes too.
    let mut empty = Session::new(Project::default(), None);
    let mut st = LightingPanes::default();
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut empty, &plugins(), &mut st, ui)), None);
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut empty, &mut st, ui)));
    assert!(st.results.get(id).is_none());
}

#[test]
fn a_luminaire_dragged_in_the_view_moves_in_the_project_as_one_step() {
    let (mut s, id, item) = session();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    let before = st.results.get(id).unwrap().result;
    assert_eq!(place_of(&s, item), [2000.0, 1500.0]);
    // From where the luminaire is drawn, to the left and down.
    let area = frame(&ctx, vec![], |ui| ui.available_rect_before_wrap());
    let prj: &Project = &s.prj;
    let ri = room_index(prj, id).unwrap();
    let (lo, _) = plan::extent(prj, &[ri]).unwrap();
    let q = panel::site_poses(prj)[ri].apply([2000.0, 0.0, 1500.0]);
    let map = openecraft_core::render::installation_plan::Map::new(lo, openecraft_core::geom::p(0.0, 0.0), 50.0);
    let (from, by) = (st.view.on_screen(area, map.at([q[0], q[2]])), vec2(-150.0, 60.0));
    let plugins = plugins();
    let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() };
    let mut events = vec![vec![Event::PointerMoved(from)], vec![button(from, true)]];
    events.extend((1..=5).map(|i| vec![Event::PointerMoved(from + by * (i as f32 / 5.0))]));
    events.extend([vec![button(from + by, false)], vec![]]);
    let rev = s.history.rev;
    for e in events {
        assert_eq!(frame(&ctx, e, |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    }
    let moved = place_of(&s, item);
    let mm = 50.0 / st.view.zoom;
    assert!((moved[0] - (2000.0 + by.x * mm)).abs() < 2.0 && (moved[1] - (1500.0 + by.y * mm)).abs() < 2.0, "{moved:?}");
    assert_eq!(st.view.picked, Some(Picked::Luminaire(id, item)));
    assert_ne!(s.history.rev, rev);
    // The map follows: the result of before is shown until the new one is there.
    settle(&ctx, &mut s, &mut st, id);
    let after = st.results.get(id).unwrap().result;
    assert_ne!(before.values, after.values);
    // One step back and the luminaire hangs where it was.
    s.undo();
    assert_eq!(place_of(&s, item), [2000.0, 1500.0]);
}

#[test]
fn a_room_is_told_only_what_changed() {
    let now = RoomLighting::default();
    let mut l = now.clone();
    l.usage = "office".into();
    l.required = 300.0;
    l.walls = 0.6;
    assert_eq!(room_args("+R1", &now, &l), json!({ "room": "+R1", "use": "office", "required": 300.0, "walls": 0.6 }));
    assert_eq!(room_args("+R1", &now, &now), json!({ "room": "+R1" }));
    assert_eq!(number(0.1), json!(0.1));
}

#[test]
fn the_table_says_whether_a_room_reaches_what_is_asked() {
    let (mut s, id, _) = session();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    let none = RoomLighting::default();
    assert_eq!(state(&none, None).0, "Calculating …");
    settle(&ctx, &mut s, &mut st, id);
    let shown = st.results.get(id).unwrap();
    assert_eq!(state(&none, Some(&shown)).0, "Nothing required");
    let low = RoomLighting { required: 1.0, ..Default::default() };
    assert_eq!(state(&low, Some(&shown)), ("Reached", Some(crate::style::ok())));
    let high = RoomLighting { required: 20_000.0, ..Default::default() };
    assert_eq!(state(&high, Some(&shown)), ("Not reached", Some(crate::style::error())));
    assert_eq!(state(&none, Some(&Shown { current: false, ..shown.clone() })).0, "Calculating …");
    // A click on a room in the table shows it in the view.
    st.view.picked = None;
    st.view.level = 99;
    let ri = room_index(&s.prj, id).unwrap();
    st.view.show_room(&s.prj, ri);
    assert_eq!((st.view.level, st.view.picked), (0, Some(Picked::Room(id))));
}

#[test]
fn stopping_and_starting_the_calculation() {
    let (mut s, id, _) = session();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    // Nothing runs: Calculate asks for the rooms again, and they are of their state.
    st.toggle_calculation();
    assert!(st.calculating());
    settle(&ctx, &mut s, &mut st, id);
    // Another project: nothing is left, what the view shows stays chosen.
    st.view.show.values = true;
    st.clear();
    assert!(st.results.get(id).is_none() && st.view.show.values && st.view.fit_pending);
}

#[test]
fn the_view_gets_the_results_of_all_levels_it_shows() {
    let (s, id, _) = session();
    // A second room, on a level of a building.
    let mut prj: Project = s.prj.clone();
    panel::buildings::add_building(&mut prj, "B1").unwrap();
    let level = prj.layout.buildings[0].levels[0].id;
    let mut room = panel::new_room(&mut prj, "+R2", 5000.0, 3000.0, 2800.0);
    room.level = level;
    let second = room.id;
    prj.layout.enclosures.push(room);
    let mut s = Session::new(prj, None);
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    settle(&ctx, &mut s, &mut st, second);
    let ids = |st: &LightingPanes| shown_rooms(&s.prj, st).iter().map(|(ri, _)| s.prj.layout.enclosures[*ri].id).collect::<Vec<u64>>();
    assert_eq!(ids(&st), vec![id]);
    st.view.set_all();
    let mut all = ids(&st);
    all.sort_unstable();
    assert_eq!(all, { let mut both = vec![id, second]; both.sort_unstable(); both });
    st.view.set_level(level);
    assert_eq!(ids(&st), vec![second]);
}

#[test]
fn a_field_of_luminaires_is_arranged_in_the_room_picked() {
    let (mut s, id, item) = session();
    let plugins = plugins();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    // Without a room picked there is nothing to arrange in.
    assert!(!st.can_arrange());
    assert!(st.arrange(&mut s, &plugins).is_some());
    st.view.picked = Some(Picked::Room(id));
    assert!(st.can_arrange());
    // The pane offers the luminaires for the ceiling, the first one chosen.
    frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui));
    assert!(st.field_parts(&s).iter().any(|p| p.0 == LAMP));
    assert!(st.field_part(&s).is_some());
    // A room that asks for nothing: the command says so, nothing is placed.
    let rev = s.history.rev;
    assert!(st.arrange(&mut s, &plugins).unwrap().contains("required illuminance"));
    assert_eq!((s.history.rev, st.field.done.is_none()), (rev, true));
    // An office: the field takes the place of the luminaire, in one step.
    run(&mut s, &plugins, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    st.field.part = LAMP.into();
    assert_eq!(st.arrange(&mut s, &plugins), None);
    let lights = lighting::luminaires(&s.prj, 0);
    assert!(lights.len() > 4 && lights.iter().all(|l| l.item != item && l.part == LAMP));
    assert!(lighting::calculate(&s.prj, 0).unwrap().meets(&lighting::target(&s.prj.layout.enclosures[0].lighting).unwrap()));
    let (room, text) = st.field.done.clone().unwrap();
    assert_eq!(room, id);
    assert!(text.starts_with(&format!("Luminaires: {} (", lights.len())) && text.contains(" lx on average, uniformity 0."), "{text}");
    // One step back and the luminaire of before hangs alone again.
    s.undo();
    assert_eq!(lighting::luminaires(&s.prj, 0).iter().map(|l| l.item).collect::<Vec<_>>(), vec![item]);
    s.redo();
    assert_eq!(lighting::luminaires(&s.prj, 0).len(), lights.len());
    // Kept, the luminaires stay when a field is arranged again.
    st.field.keep = true;
    assert_eq!(st.arrange(&mut s, &plugins), None);
    assert!(lighting::luminaires(&s.prj, 0).len() > lights.len());
    // Another project: what the last field gave is not told for it.
    st.follow_project();
    assert!(st.field.done.is_none());
}

#[test]
fn furniture_and_a_task_area_are_added_changed_and_deleted_from_the_panes() {
    let (mut s, id, _) = session();
    let plugins = plugins();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    // Nothing picked: there is no room to put them into.
    assert!(!st.can_furnish() && !st.can_delete());
    assert!(st.add_furniture(&mut s, &plugins, "desk").is_some() && st.add_task_area(&mut s, &plugins).is_some());
    assert_eq!(st.delete_picked(&mut s, &plugins), None);
    st.view.picked = Some(Picked::Room(id));
    assert!(st.can_furnish() && !st.can_delete());
    assert!(st.add_furniture(&mut s, &plugins, "throne").is_some());
    // A desk goes to a free place and is picked; a task area lies on what is picked.
    assert_eq!(st.add_furniture(&mut s, &plugins, "desk"), None);
    let desk = s.prj.layout.enclosures[0].obstructions[0].clone();
    assert_eq!(st.view.picked, Some(Picked::Furniture(id, desk.id)));
    assert_eq!(st.add_task_area(&mut s, &plugins), None);
    let task = s.prj.layout.enclosures[0].task_areas[0].clone();
    assert_eq!((st.view.picked, [task.x, task.z], task.height), (Some(Picked::TaskArea(id, task.id)), [desk.x, desk.z], 750.0));
    // With a task area picked the next one lies in the middle of the room, at the working plane:
    // here that is on the desk too.
    assert_eq!(st.add_task_area(&mut s, &plugins), None);
    let second = s.prj.layout.enclosures[0].task_areas[1].clone();
    assert_eq!(([second.x, second.z], st.view.picked), ([2000.0, 1500.0], Some(Picked::TaskArea(id, second.id))));

    // The panes show them and write nothing by themselves.
    settle(&ctx, &mut s, &mut st, id);
    let rev = s.history.rev;
    for picked in [Picked::Room(id), Picked::Furniture(id, desk.id), Picked::TaskArea(id, task.id)] {
        st.view.picked = Some(picked);
        assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
        assert_eq!((s.history.rev, &st.edit), (rev, &None));
    }
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    let shown = st.results.get(id).unwrap();
    assert_eq!(shown.result.tasks.len(), 2);
    assert_eq!(task_state(Some(&shown), &shown.result.tasks[0]).0, "Nothing required");
    assert_eq!(task_state(None, &shown.result.tasks[0]).0, "Calculating …");

    // The desk dragged in the view takes its task area with it, as one step.
    st.view.picked = Some(Picked::Furniture(id, desk.id));
    let area = frame(&ctx, vec![], |ui| ui.available_rect_before_wrap());
    let prj: &Project = &s.prj;
    let (lo, _) = plan::extent(prj, &[0]).unwrap();
    let q = panel::site_poses(prj)[0].apply([desk.x, 0.0, desk.z]);
    let map = openecraft_core::render::installation_plan::Map::new(lo, openecraft_core::geom::p(0.0, 0.0), 50.0);
    let (from, by) = (st.view.on_screen(area, map.at([q[0], q[2]])), vec2(60.0, -40.0));
    let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() };
    let mut events = vec![vec![Event::PointerMoved(from)], vec![button(from, true)]];
    events.extend((1..=5).map(|i| vec![Event::PointerMoved(from + by * (i as f32 / 5.0))]));
    events.extend([vec![button(from + by, false)], vec![]]);
    for e in events {
        assert_eq!(frame(&ctx, e, |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    }
    let mm = 50.0 / st.view.zoom;
    let (moved, with) = (s.prj.layout.enclosures[0].obstructions[0].clone(), s.prj.layout.enclosures[0].task_areas[0].clone());
    assert!((moved.x - (desk.x + by.x * mm)).abs() < 2.0 && (moved.z - (desk.z + by.y * mm)).abs() < 2.0, "{moved:?}");
    assert_eq!(([with.x, with.z], s.prj.layout.enclosures[0].task_areas[1].x), ([moved.x, moved.z], moved.x));
    s.undo();
    assert_eq!(s.prj.layout.enclosures[0].obstructions[0], desk);
    assert_eq!(s.prj.layout.enclosures[0].task_areas[0], task);

    // Only what changed is told; Delete takes what is picked and picks its room.
    let wide = Obstruction { width: 1800.0, x: 1200.0, name: "Bench".into(), ..desk.clone() };
    assert_eq!(furniture_args(&desk, &wide), json!({ "id": desk.id, "name": "Bench", "x": 1200.0, "z": desk.z, "width": 1800.0 }));
    let asks = TaskArea { usage: "office".into(), required: 750.0, ..task.clone() };
    assert_eq!(task_args(&task, &asks), json!({ "id": task.id, "use": "office", "required": 750.0 }));
    st.view.picked = Some(Picked::TaskArea(id, second.id));
    assert!(st.can_delete());
    assert_eq!(st.delete_picked(&mut s, &plugins), None);
    assert_eq!((st.view.picked, s.prj.layout.enclosures[0].task_areas.len()), (Some(Picked::Room(id)), 1));
    st.view.picked = Some(Picked::Furniture(id, desk.id));
    assert_eq!(st.delete_picked(&mut s, &plugins), None);
    assert!(s.prj.layout.enclosures[0].obstructions.is_empty() && s.prj.layout.enclosures[0].task_areas.len() == 1);
}

#[test]
fn an_observer_is_added_changed_moved_and_deleted_from_the_panes() {
    let (mut s, id, _) = session();
    let plugins = plugins();
    let ctx = egui::Context::default();
    let mut st = LightingPanes::default();
    // Nothing picked: there is no room to put it into.
    assert!(st.add_observer(&mut s, &plugins).is_some());
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(st.add_observer(&mut s, &plugins), None);
    let o = s.prj.layout.enclosures[0].observers[0].clone();
    assert_eq!((st.view.picked, [o.x, o.z], o.eye, o.angle), (Some(Picked::Observer(id, o.id)), [2000.0, 1500.0], glare::SEATED, 0.0));
    assert!(st.can_delete() && st.can_furnish());

    // The panes show it with its glare and write nothing by themselves.
    settle(&ctx, &mut s, &mut st, id);
    let rev = s.history.rev;
    for picked in [Picked::Room(id), Picked::Observer(id, o.id)] {
        st.view.picked = Some(picked);
        assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
        assert_eq!((s.history.rev, &st.edit), (rev, &None));
    }
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    let shown = st.results.get(id).unwrap();
    let rated = shown.result.glare.as_ref().unwrap();
    assert!(!rated.assumed && rated.of(o.id).is_some() && rated.seats.len() == 1);

    // Only what changed is told.
    let turned = Observer { angle: 90.0, eye: glare::STANDING, ..o.clone() };
    assert_eq!(observer_args(&o, &turned), json!({ "id": o.id, "eye": 1700.0, "angle": 90.0 }));
    let named = Observer { x: 500.0, name: "Desk".into(), ..o.clone() };
    assert_eq!(observer_args(&o, &named), json!({ "id": o.id, "name": "Desk", "x": 500.0, "z": o.z }));
    let now = s.prj.layout.enclosures[0].lighting.clone();
    assert_eq!(room_args("+R1", &now, &RoomLighting { glare: 16.0, ..now.clone() }), json!({ "room": "+R1", "ugr_limit": 16.0 }));

    // Picked it is what a drag takes, though it sits below the luminaire; one step.
    st.view.picked = Some(Picked::Observer(id, o.id));
    let area = frame(&ctx, vec![], |ui| ui.available_rect_before_wrap());
    let prj: &Project = &s.prj;
    let (lo, _) = plan::extent(prj, &[0]).unwrap();
    let q = panel::site_poses(prj)[0].apply([o.x, 0.0, o.z]);
    let map = openecraft_core::render::installation_plan::Map::new(lo, openecraft_core::geom::p(0.0, 0.0), 50.0);
    let (from, by) = (st.view.on_screen(area, map.at([q[0], q[2]])), vec2(-60.0, 40.0));
    let button = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() };
    let mut events = vec![vec![Event::PointerMoved(from)], vec![button(from, true)]];
    events.extend((1..=5).map(|i| vec![Event::PointerMoved(from + by * (i as f32 / 5.0))]));
    events.extend([vec![button(from + by, false)], vec![]]);
    for e in events {
        assert_eq!(frame(&ctx, e, |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    }
    let mm = 50.0 / st.view.zoom;
    let moved = s.prj.layout.enclosures[0].observers[0].clone();
    assert!((moved.x - (o.x + by.x * mm)).abs() < 2.0 && (moved.z - (o.z + by.y * mm)).abs() < 2.0, "{moved:?}");
    assert_eq!(st.view.picked, Some(Picked::Observer(id, o.id)));
    s.undo();
    assert_eq!(s.prj.layout.enclosures[0].observers[0], o);

    // Delete takes it and picks its room.
    assert_eq!(st.delete_picked(&mut s, &plugins), None);
    assert_eq!((st.view.picked, s.prj.layout.enclosures[0].observers.len()), (Some(Picked::Room(id)), 0));
}

/// A session with the building +B1 and on its level the room +R1 of 6 × 4 m with two
/// ceiling lights along its middle: the room and the lights.
fn floor_session() -> (Session, u64, [u64; 2]) {
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = panel::buildings::add_room(&mut prj, "+R1", Some(level)).unwrap();
    (prj.layout.enclosures[ri].width, prj.layout.enclosures[ri].depth) = (6000.0, 4000.0);
    let id = prj.layout.enclosures[ri].id;
    let items = [1500.0, 4500.0].map(|x| {
        let q = panel::site_poses(&prj)[ri].apply([x, 0.0, 2000.0]);
        installation::place(&mut prj, ri, LAMP, [q[0], q[2]]).unwrap()
    });
    (Session::new(prj, None), id, items)
}

/// Frames of the view until the room in emergency operation is of its present state.
fn settle_emergency(ctx: &egui::Context, s: &mut Session, st: &mut LightingPanes, id: u64) {
    let plugins = plugins();
    for _ in 0..12000 {
        assert_eq!(frame(ctx, vec![], |ui| lighting_view_pane(s, &plugins, st, ui)), None);
        if st.emergency.running() == 0 && st.emergency.get(id).is_some_and(|r| r.current) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the room was not calculated in emergency operation");
}

#[test]
fn an_escape_route_is_added_changed_and_deleted_from_the_panes() {
    let (mut s, id, items) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    assert!(st.routes.is_empty() && st.emergency.get(id).is_none(), "nothing is asked of the emergency lighting");
    // Nothing picked: no room to begin in.
    assert!(!st.can_furnish() && st.add_escape_route(&mut s, &plugins).is_some());
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(st.add_escape_route(&mut s, &plugins), None);
    let prj: &Project = &s.prj;
    let (level, route) = (prj.layout.buildings[0].levels[0].id, prj.layout.buildings[0].levels[0].escape_routes[0].clone());
    assert_eq!(st.view.picked, Some(Picked::Route(level, route.id)));
    assert!(st.can_delete() && !st.can_furnish());
    // The panes calculate it: dark without a luminaire that shines in emergency operation.
    settle(&ctx, &mut s, &mut st, id);
    assert!(st.routes.len() == 1 && st.routes[0].id == route.id && st.routes[0].maximum == 0.0 && !st.routes[0].meets());
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    assert_eq!((s.history.rev, &st.edit), (rev, &None));
    for item in items {
        run(&mut s, &plugins, "set_luminaire", json!({ "item": item, "emergency": 400 })).unwrap();
    }
    settle(&ctx, &mut s, &mut st, id);
    assert!(st.routes[0].meets() && st.routes[0].minimum >= 1.0, "{} lx", st.routes[0].minimum);
    // The form tells the command only what changed.
    let mut changed = route.clone();
    changed.name = "Main".into();
    changed.width = 1200.0;
    changed.points[1][0] += 500.0;
    assert_eq!(route_args(&changed, &changed), json!({ "id": route.id }));
    run(&mut s, &plugins, "set_escape_route", route_args(&route, &changed)).unwrap();
    let prj: &Project = &s.prj;
    assert_eq!(emergency::route(prj, route.id), Some(&changed));
    // A point dragged in the view and one added by a double click go the same way.
    run(&mut s, &plugins, "set_escape_route", json!({ "id": route.id, "insert": 1, "x": number(changed.points[0][0] + 1000.0), "z": number(changed.points[0][1] + 500.0) })).unwrap();
    let prj: &Project = &s.prj;
    assert_eq!(emergency::route(prj, route.id).map(|r| r.points.len()), Some(3));

    // The room as an open area: calculated in emergency operation beside its usual light.
    let (now, mut l) = (RoomLighting::default(), RoomLighting::default());
    l.open_area = true;
    assert_eq!(room_args("+R1", &now, &l), json!({ "room": "+R1", "open_area": true }));
    run(&mut s, &plugins, "set_room_lighting", room_args("+R1", &now, &l)).unwrap();
    settle(&ctx, &mut s, &mut st, id);
    settle_emergency(&ctx, &mut s, &mut st, id);
    let failed = st.emergency.get(id).unwrap();
    assert!(failed.result.emergency() && failed.result.lights == 2 && failed.result.minimum >= 0.5, "{} lx", failed.result.minimum);
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    // The view shows the usual light, and the emergency lighting when asked to.
    let prj: &Project = &s.prj;
    assert!(!shown_rooms(prj, &st)[0].1.result.emergency());
    st.toggle_scene(SceneKind::Emergency);
    settle_emergency(&ctx, &mut s, &mut st, id);
    let prj: &Project = &s.prj;
    assert!(shown_rooms(prj, &st)[0].1.result.emergency());
    st.toggle_scene(SceneKind::Emergency);
    assert_eq!(st.view.show.scene, SceneKind::Normal);
    // Stopping the calculation stops both.
    st.toggle_calculation();
    assert!(st.results.running() + st.emergency.running() == 0);

    // A high-risk task area is told to the command too.
    let (now, mut t) = (TaskArea { id: 7, ..TaskArea::default() }, TaskArea { id: 7, ..TaskArea::default() });
    t.high_risk = true;
    assert_eq!(task_args(&now, &t), json!({ "id": 7, "high_risk": true }));

    // Deleted from the pane, back with one step.
    st.view.picked = Some(Picked::Route(level, route.id));
    assert_eq!(st.delete_picked(&mut s, &plugins), None);
    let prj: &Project = &s.prj;
    assert!(st.view.picked.is_none() && prj.layout.buildings[0].levels[0].escape_routes.is_empty());
    s.undo();
    let prj: &Project = &s.prj;
    assert_eq!(prj.layout.buildings[0].levels[0].escape_routes.len(), 1);
}

/// Frames of the view until the room by day is of its present state.
fn settle_daylight(ctx: &egui::Context, s: &mut Session, st: &mut LightingPanes, id: u64) {
    let plugins = plugins();
    for _ in 0..12000 {
        assert_eq!(frame(ctx, vec![], |ui| lighting_view_pane(s, &plugins, st, ui)), None);
        if st.daylight.running() == 0 && st.daylight.get(id).is_some_and(|r| r.current) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the room was not calculated by day");
}

#[test]
fn the_panes_show_the_rooms_by_day_and_set_the_glass_of_their_windows() {
    let (mut s, id, _) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    settle(&ctx, &mut s, &mut st, id);
    assert!(st.daylight.get(id).is_none(), "no daylight factor is asked for");
    // An office asks for the daylight factor of its use: calculated by day beside its usual light.
    let (now, mut l) = (RoomLighting::default(), RoomLighting::default());
    (l.usage, l.daylight, l.glass_dirt) = ("office".into(), 1.5, 0.8);
    assert_eq!(room_args("+R1", &now, &l), json!({ "room": "+R1", "use": "office", "daylight_factor": 1.5, "glass_dirt": 0.8 }));
    run(&mut s, &plugins, "set_room_lighting", room_args("+R1", &now, &l)).unwrap();
    let window = run(&mut s, &plugins, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap()["id"].as_u64().unwrap();
    settle(&ctx, &mut s, &mut st, id);
    settle_daylight(&ctx, &mut s, &mut st, id);
    let day = st.daylight.get(id).unwrap();
    assert!(day.result.kind == SceneKind::Daylight && day.result.lights == 0 && day.result.median > 0.3, "{} %", day.result.median);
    // The panes of the room draw its daylight and its windows and ask for nothing.
    st.view.picked = Some(Picked::Room(id));
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(!frame(&ctx, vec![], |ui| lighting_results_pane(&mut s, &mut st, ui)));
    assert!(s.history.rev == rev && st.edit.is_none());
    // The view shows the usual light, and the daylight factor when asked to; one scene at a time.
    let prj: &Project = &s.prj;
    assert_eq!(shown_rooms(prj, &st)[0].1.result.kind, SceneKind::Normal);
    st.toggle_scene(SceneKind::Emergency);
    st.toggle_scene(SceneKind::Daylight);
    assert_eq!(st.view.show.scene, SceneKind::Daylight);
    settle_daylight(&ctx, &mut s, &mut st, id);
    let prj: &Project = &s.prj;
    assert_eq!(shown_rooms(prj, &st)[0].1.result.kind, SceneKind::Daylight);
    st.toggle_scene(SceneKind::Daylight);
    assert_eq!(st.view.show.scene, SceneKind::Normal);

    // What the form of a window tells the command: only what changed.
    let prj: &Project = &s.prj;
    let glass = daylight::panes(prj, room_index(prj, id).unwrap());
    let [p] = &glass[..] else { panic!("{} windows", glass.len()) };
    assert!(p.id == window && p.open && p.typed == [false; 2]);
    assert_eq!(glazing_args(p, [0.8, p.frame]), json!({ "id": window, "transmittance": 0.8 }));
    assert_eq!(glazing_args(p, [p.transmittance, 0.1]), json!({ "id": window, "frame": 0.1 }));
    // A value typed in the form is written once the pointer is free, and the room is calculated again.
    let before = st.daylight.get(id).unwrap().result.average;
    st.edit = Some(Edit::Glazing(window, [0.35, p.frame]));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    let now = daylight::panes(prj, room_index(prj, id).unwrap());
    assert!(st.edit.is_none() && (now[0].transmittance - 0.35).abs() < 1e-6 && now[0].typed == [true, false], "{:?}", now[0]);
    settle(&ctx, &mut s, &mut st, id);
    settle_daylight(&ctx, &mut s, &mut st, id);
    let after = st.daylight.get(id).unwrap().result.average;
    assert!((after / before - 0.5).abs() < 0.01, "{after} % after {before} %");
    // Nothing waits for Calculate: the rooms by day are calculated with the others.
    assert!(st.results.running() + st.emergency.running() + st.daylight.running() == 0 && st.calculating());
}

#[test]
fn the_panes_show_both_lights_and_set_the_daylight_of_the_plot() {
    let (mut s, id, _) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    run(&mut s, &plugins, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    settle(&ctx, &mut s, &mut st, id);
    // The usual light alone: no room is calculated by day, nothing is added up.
    assert!(st.daylight.get(id).is_none() && st.both.get(id).is_none());
    let night = st.results.get(id).unwrap().result;
    // With the daylight: every room is calculated by day too and shown as the sum.
    st.toggle_scene(SceneKind::WithDaylight);
    assert_eq!(st.view.show.scene, SceneKind::WithDaylight);
    settle_daylight(&ctx, &mut s, &mut st, id);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    let day = st.daylight.get(id).unwrap().result;
    let shown = shown_rooms(prj, &st);
    let both = &shown[0].1;
    assert!(both.current && both.result.kind == SceneKind::WithDaylight && day.average > 0.5, "{} %", day.average);
    assert!((both.result.average - (night.average + 100.0 * day.average)).abs() < 1e-6 * both.result.average, "{} lx", both.result.average);
    let before = both.result.average;

    // Nothing picked: the data pane has the daylight of the plot and asks for nothing.
    st.view.picked = None;
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(s.history.rev == rev && st.edit.is_none());
    // What is typed there is written once the pointer is free; the sum follows without
    // a room being calculated again.
    st.edit = Some(Edit::Daylight(Daylight { outside: 5000.0, median: 15_000.0, ..Daylight::default() }));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    assert!(st.edit.is_none() && prj.layout.daylight == Daylight { outside: 5000.0, median: 15_000.0, ..Daylight::default() });
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(st.results.running() + st.daylight.running() == 0);
    let dimmer = st.both.get(id).unwrap();
    assert!(dimmer.current && (dimmer.result.average - (night.average + 50.0 * day.average)).abs() < 1e-6 * before && dimmer.result.average < before);
    s.undo();
    let prj: &Project = &s.prj;
    assert_eq!(prj.layout.daylight, Daylight::default());

    // The room says how thick its outer walls are.
    let (now, mut l) = (RoomLighting::default(), RoomLighting::default());
    l.reveal = 240.0;
    assert_eq!(room_args("+R1", &now, &l), json!({ "room": "+R1", "wall_thickness": 240.0 }));
    // Back to the usual light: the sums are let go.
    st.toggle_scene(SceneKind::WithDaylight);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    assert!(st.view.show.scene == SceneKind::Normal && st.both.get(id).is_none() && shown_rooms(prj, &st)[0].1.result.kind == SceneKind::Normal);
}

fn settle_moment(ctx: &egui::Context, s: &mut Session, st: &mut LightingPanes, id: u64) {
    let plugins = plugins();
    for _ in 0..12000 {
        assert_eq!(frame(ctx, vec![], |ui| lighting_view_pane(s, &plugins, st, ui)), None);
        if st.moment.running() == 0 && st.moment.get(id).is_some_and(|r| r.current) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the room was not calculated at the moment of the plot");
}

#[test]
fn the_panes_show_the_rooms_at_a_moment_and_set_it() {
    use openecraft_core::model::lighting::Weather;
    let (mut s, id, _) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    run(&mut s, &plugins, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    settle(&ctx, &mut s, &mut st, id);
    assert!(st.moment.get(id).is_none());
    // The plot has no place: the scene of the moment shows no result, and the menu says why.
    st.toggle_scene(SceneKind::Moment);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_moment_menu(&mut s, &plugins, &mut st, ui)), None);
    assert!(st.moment.get(id).is_none() && st.moment.running() == 0 && s.history.rev == rev && shown_rooms(&s.prj, &st).is_empty());
    // With a place the rooms are calculated under the sun and the sky of the moment.
    run(&mut s, &plugins, "set_reference_point", json!({ "latitude": 52.5, "longitude": 13.4 })).unwrap();
    settle_moment(&ctx, &mut s, &mut st, id);
    let prj: &Project = &s.prj;
    let shown = shown_rooms(prj, &st);
    let noon = shown[0].1.result.clone();
    assert!(shown[0].1.current && noon.kind == SceneKind::Moment && noon.average > 100.0, "{} lx", noon.average);
    // The menu of the ribbon writes nothing by being looked at.
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_moment_menu(&mut s, &plugins, &mut st, ui)), None);
    assert!(s.history.rev == rev && st.moment_edit.is_none());
    // What is set there is written once the pointer is free, as one step.
    let evening = Moment { month: 6, day: 21, hour: 19.25, zone: Some(2.0), sky: Weather::Overcast };
    st.moment_edit = Some(evening);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_moment_menu(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    assert!(st.moment_edit.is_none() && prj.layout.daylight.moment == evening && s.history.rev > rev);
    settle_moment(&ctx, &mut s, &mut st, id);
    let grey = st.moment.get(id).unwrap().result;
    assert!(grey.sunlit.is_empty() && grey.average != noon.average, "{} lx after {} lx", grey.average, noon.average);
    // The room picked says how long the sun shines into it on that day.
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(matches!(st.sun_hours, Some(((_, room), Some(hours))) if room == id && hours >= 0.0), "{:?}", st.sun_hours);
    s.undo();
    let prj: &Project = &s.prj;
    assert_eq!(prj.layout.daylight.moment, Moment::default());
    // A day a month does not have is not kept.
    st.moment_edit = Some(Moment { month: 2, day: 31, ..Moment::default() });
    assert_eq!(frame(&ctx, vec![], |ui| lighting_moment_menu(&mut s, &plugins, &mut st, ui)), None);
    let prj: &Project = &s.prj;
    assert_eq!((prj.layout.daylight.moment.month, prj.layout.daylight.moment.day), (2, 28));
    // Nothing waits for Calculate; back to the usual light the results of the moment are let go.
    settle_moment(&ctx, &mut s, &mut st, id);
    assert!(st.calculating());
    st.toggle_scene(SceneKind::Moment);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(st.view.show.scene == SceneKind::Normal && st.moment.get(id).is_none());
}

#[test]
fn the_panes_give_the_windows_of_a_room_their_blinds() {
    use openecraft_core::model::lighting::Weather;
    let (mut s, id, _) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    run(&mut s, &plugins, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    run(&mut s, &plugins, "set_reference_point", json!({ "latitude": 52.5, "longitude": 13.4 })).unwrap();
    run(&mut s, &plugins, "set_daylight", json!({ "month": 6, "day": 21, "time": 12, "sky": "clear" })).unwrap();
    let prj: &Project = &s.prj;
    assert_eq!(prj.layout.daylight.moment.sky, Weather::Clear);
    let ri = room_index(prj, id).unwrap();
    let window = daylight::panes(prj, ri)[0].id;
    st.toggle_scene(SceneKind::Moment);
    settle_moment(&ctx, &mut s, &mut st, id);
    let bare = st.moment.get(id).unwrap().result;
    // The menu of the ribbon needs a room; looked at, it writes nothing.
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_blinds_menu(&mut s, &plugins, &mut st, ui)), None);
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_blinds_menu(&mut s, &plugins, &mut st, ui)), None);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(s.history.rev == rev && st.edit.is_none());
    // A blind from the commands is shown with its values, and the room follows it.
    run(&mut s, &plugins, "set_blind", json!({ "room": "+R1", "preset": "venetian_25" })).unwrap();
    settle_moment(&ctx, &mut s, &mut st, id);
    let shaded = st.moment.get(id).unwrap().result;
    assert!(shaded.blinds.len() == 1 && shaded.average < bare.average, "{} lx after {} lx", shaded.average, bare.average);
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(s.history.rev == rev && st.edit.is_none());
    // What the form changes is told as that alone.
    let prj: &Project = &s.prj;
    let now = blind::of_window(prj, window).unwrap();
    assert_eq!(blind_args(window, &now, &Blind { lowered: 0.5, ..now }), json!({ "id": window, "lowered": 0.5 }));
    assert_eq!(blind_args(window, &now, &Blind { kind: BlindKind::Fabric, angle: 10.0, ..now }), json!({ "id": window, "kind": "fabric", "angle": 10.0 }));
    assert_eq!(blind_args(window, &now, &now), json!({ "id": window }));
    run(&mut s, &plugins, "set_blind", blind_args(window, &now, &Blind { lowered: 0.25, width: 50.0, spacing: 40.0, ..now })).unwrap();
    let prj: &Project = &s.prj;
    let b = blind::of_window(prj, window).unwrap();
    assert_eq!((b.lowered, b.width, b.spacing, b.angle), (0.25, 50.0, 40.0, now.angle));
    // The form lists the windows to the sky only.
    let panes = daylight::panes(prj, ri);
    let (typed, ask) = frame(&ctx, vec![], |ui| blinds_form(ui, &panes, &None));
    assert!(typed.is_none() && ask.is_none());
    let (typed, ask) = frame(&ctx, vec![], |ui| blinds_form(ui, &panes, &Some(Edit::Blind(window, Blind { lowered: 0.75, ..b }))));
    assert!(typed.is_none() && ask == Some(json!({ "id": window, "lowered": 0.75 })), "{ask:?}");
    s.undo();
    s.undo();
    let prj: &Project = &s.prj;
    assert!(blind::of_window(prj, window).is_none());
}

/// Frames of the pane of the year until the year of the room is of its present state.
fn settle_year(ctx: &egui::Context, s: &mut Session, st: &mut LightingPanes, id: u64) {
    let plugins = plugins();
    for _ in 0..6000 {
        assert_eq!(frame(ctx, vec![], |ui| lighting_year_pane(s, &plugins, st, ui)), YearAsk::Nothing);
        if st.years.running() == 0 && st.years.get(id).is_some_and(|y| y.current) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the year of the room was not calculated");
}

#[test]
fn the_panes_show_the_daylight_of_the_rooms_over_a_year_of_weather() {
    let (mut s, id, _) = floor_session();
    let (ctx, plugins) = (egui::Context::default(), plugins());
    let mut st = LightingPanes::default();
    run(&mut s, &plugins, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    // Without a year of weather the pane says so and nothing is calculated; the scenes
    // of the year show no room.
    let rev = s.history.rev;
    assert_eq!(frame(&ctx, vec![], |ui| lighting_year_pane(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_weather_menu(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    st.toggle_scene(SceneKind::Autonomy);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    assert!(st.years.running() == 0 && st.years.get(id).is_none() && shown_rooms(&s.prj, &st).is_empty() && s.history.rev == rev);
    // A file that is no weather file is refused; a weather file becomes the year of the plot.
    assert!(weather_loaded(&mut s, &plugins, "notes.epw", "no weather").is_err() && s.history.rev == rev);
    let hours: Vec<weather::Hour> = (0..weather::HOURS).map(|h| if (10..16).contains(&(h % 24)) { weather::Hour { direct: 500.0, diffuse: 150.0, dew: 5.0 } } else { weather::Hour::default() }).collect();
    let mut text = String::from("LOCATION,Berlin,BE,DEU,Test,103840,52.50,13.40,1.0,34.0\nDATA PERIODS,1,1,Data,Sunday, 1/ 1,12/31\n");
    for (h, hour) in hours.iter().enumerate() {
        let (day, of_day) = weather::day_and_hour(h);
        let (mut month, mut of_month) = (1, day);
        for days in sun::DAYS.map(u32::from) {
            if of_month <= days {
                break;
            }
            (month, of_month) = (month + 1, of_month - days);
        }
        text += &format!("2001,{month},{of_month},{},0,?9,8.0,{},75,101000,0,0,300,0,{},{},0,0,0,0,180,2.0,5,5,20.0,77777,9,999999999,150,0.1,0,88,0.2,0.0,1.0\n", of_day + 1, hour.dew, hour.direct, hour.diffuse);
    }
    assert_eq!(weather_loaded(&mut s, &plugins, "Berlin.epw", &text).as_deref(), Ok("Year of weather of Berlin, DEU read"));
    assert_eq!(s.history.rev, rev + 1);
    // The pane has the year of the room calculated and shows it; looking writes nothing.
    settle_year(&ctx, &mut s, &mut st, id);
    let year = st.years.get(id).unwrap().year;
    assert!(year.autonomy > 0.0 && year.autonomy <= 60.0 && year.used == 2610, "{} % of {} h", year.autonomy, year.used);
    assert!(st.calculating() && s.history.rev == rev + 1);
    // The scenes of the year show its maps, the data of the room its figures.
    let shown = shown_rooms(&s.prj, &st);
    assert!(shown.len() == 1 && shown[0].1.current && shown[0].1.result.kind == SceneKind::Autonomy);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_view_pane(&mut s, &plugins, &mut st, ui)), None);
    st.toggle_scene(SceneKind::SunHours);
    assert_eq!(shown_rooms(&s.prj, &st)[0].1.result.kind, SceneKind::SunHours);
    st.view.picked = Some(Picked::Room(id));
    assert_eq!(frame(&ctx, vec![], |ui| lighting_data_pane(&mut s, &plugins, &mut st, ui)), None);
    assert_eq!(frame(&ctx, vec![], |ui| lighting_year_pane(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    assert_eq!(s.history.rev, rev + 1);
    // A darker ceiling changes the year: that of before stays to be seen until the new one is there.
    let before = st.years.get(id).unwrap().year;
    run(&mut s, &plugins, "set_room_lighting", json!({ "room": "+R1", "ceiling": 0.5 })).unwrap();
    assert_eq!(frame(&ctx, vec![], |ui| lighting_year_pane(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    assert!(!st.years.get(id).unwrap().current && st.years.running() == 1);
    // Stopped, it waits for Calculate.
    st.toggle_calculation();
    assert!(st.years.running() == 0 && !st.calculating());
    assert_eq!(frame(&ctx, vec![], |ui| lighting_year_pane(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    assert_eq!(st.years.running(), 0);
    st.toggle_calculation();
    settle_year(&ctx, &mut s, &mut st, id);
    assert!(st.years.get(id).unwrap().year.autonomy < before.autonomy);
    // The rule of the blinds is told as what changed of the room.
    let now = RoomLighting::default();
    assert_eq!(room_args("+R1", &now, &RoomLighting { blinds_fixed: true, ..now.clone() }), json!({ "room": "+R1", "blinds_fixed": true }));
    // The year is taken away again: its years go with it.
    run(&mut s, &plugins, "set_weather", json!({ "remove": true })).unwrap();
    assert_eq!(frame(&ctx, vec![], |ui| lighting_year_pane(&mut s, &plugins, &mut st, ui)), YearAsk::Nothing);
    assert!(st.years.get(id).is_none() && st.years.running() == 0);
}
