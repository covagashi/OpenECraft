use super::*;
use openecraft_core::graphics::Layer;

/// Runs the commands of one frame of the Layers pane on a project with layers B and A.
fn after_frame(rename: Option<(&str, &str)>, remove: Option<&str>, moved: Option<(usize, bool)>) -> Vec<String> {
    let mut prj = openecraft_core::sample::demo_project();
    prj.layers = ["B", "A"].map(Layer::new).to_vec();
    let names: Vec<String> = prj.layers.iter().map(|l| l.name.clone()).collect();
    let mut s = crate::session::Session::new(prj, None);
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    for (name, args) in layer_commands(&names, rename.map(|(a, b)| (a.into(), b.into())), remove.map(Into::into), moved) {
        super::super::plugins_ui::run_named(&mut s, &plugins, name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    s.prj.layers.iter().map(|l| l.name.clone()).collect()
}

/// #577 review: a click on a row's button also ends the editing of its name, so a rename
/// and a move or a delete come in one frame; the move and the delete took the old name.
#[test]
fn a_rename_and_a_move_or_delete_in_one_frame_both_happen() {
    assert_eq!(after_frame(Some(("A", "Walls")), None, Some((1, true))), ["Walls", "B"]);
    assert_eq!(after_frame(Some(("B", "Walls")), None, Some((1, true))), ["A", "Walls"]);
    assert_eq!(after_frame(Some(("A", "Walls")), Some("A"), None), ["B"]);
    assert_eq!(after_frame(None, None, Some((0, false))), ["A", "B"]);
}

/// #577 review: the cable navigator listed the wires of a designation the cable has twice
/// at both of its cores.
#[test]
fn the_wires_of_a_repeated_core_designation_are_listed_once() {
    let list: Vec<String> = ["BK", "BK", "GY", "BN"].map(String::from).to_vec();
    let used: Vec<(String, usize, u64)> = vec![("BK".to_string(), 0, 7), ("GY".to_string(), 1, 8), ("GY".to_string(), 1, 9)];
    let rows = core_wires(&list, &used);
    assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [1, 0, 2, 0]);
    assert_eq!(rows[0][0].2, 7);
}

// App level: what drawing the panes does to the project.

fn app() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    (ctx, app)
}

fn frame(ctx: &egui::Context, app: &mut App, mut f: impl FnMut(&mut App, &mut egui::Ui)) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 900.))), ..Default::default() }, |ui| f(app, ui)).drop_without_applying_deltas();
}

fn unchanged(app: &App, before: &Project, rev: u64, writes: u64) {
    assert_eq!(&*app.session.prj, before);
    assert_eq!((app.session.history.rev, app.session.has_open_ops(), app.session.prj.writes()), (rev, false, writes));
}

/// A wire across which a cable is defined, a point on it and a text on a layer no definition names.
fn with_objects(app: &mut App) -> (u64, u64, u64) {
    let page = app.session.page;
    let (wire_page, name, points, wire) = {
        let prj = &app.session.prj;
        prj.pages
            .iter()
            .enumerate()
            .find_map(|(p, pg)| {
                pg.wires.iter().find(|w| w.a.y == w.b.y && (w.a.x - w.b.x).abs() > 10.0 && w.cable.is_empty() && w.core.is_empty()).map(|w| {
                    let x = (w.a.x + w.b.x) / 2.0;
                    (p, pg.name.clone(), serde_json::json!([[x, w.a.y - 2.0], [x, w.a.y + 2.0]]), w.id)
                })
            })
            .expect("a horizontal wire")
    };
    app.session.page = wire_page;
    let Done::Id(point) = drawing_step(&mut app.session, &app.plugins, Step::NewConnDef(wire_page, wire)).unwrap() else { panic!("an id") };
    let Done::Tag(tag) = drawing_step(&mut app.session, &app.plugins, Step::NewCable(String::new())).unwrap() else { panic!("a tag") };
    let line = super::super::plugins_ui::run_named(&mut app.session, &app.plugins, "add_cable_definition", serde_json::json!({ "page": name, "points": points, "cable": tag })).unwrap();
    super::super::edit_copy(&mut app.session, "add_note", |prj| {
        prj.pages[page].texts.push(TextItem { id: 777_001, layer: "Notes".into(), text: "Note".into(), ..Default::default() });
        Ok(())
    })
    .unwrap();
    (point, line["id"].as_u64().unwrap(), 777_001)
}

#[test]
fn drawing_the_properties_twice_writes_nothing() {
    let (ctx, mut app) = app();
    let (point, line, text) = with_objects(&mut app);
    let (pi, si) = app.session.prj.pages.iter().enumerate().find_map(|(p, pg)| (!pg.symbols.is_empty()).then_some((p, 0))).unwrap();
    app.session.page = pi;
    let before = Project::clone(&app.session.prj);
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    for _ in 0..2 {
        frame(&ctx, &mut app, |app, ui| app.layers_tab(ui));
        unchanged(&app, &before, rev, writes);
        frame(&ctx, &mut app, |app, ui| app.connections_tab(ui));
        frame(&ctx, &mut app, |app, ui| app.cables_tab(ui));
        frame(&ctx, &mut app, |app, ui| app.placement_properties(ui, pi, si));
        frame(&ctx, &mut app, |app, ui| app.interruption_texts(ui, pi, &[0]));
        let idx = openecraft_core::index::Index::build(&app.session.prj);
        for id in [text, point, line] {
            let page = app.session.prj.pages.iter().position(|pg| pg.texts.iter().any(|t| t.id == id) || pg.conn_defs.iter().any(|c| c.id == id) || pg.cable_defs.iter().any(|c| c.id == id)).unwrap();
            app.session.page = page;
            frame(&ctx, &mut app, |app, ui| {
                assert!(app.graphic_properties(ui, &idx, id));
            });
            unchanged(&app, &before, rev, writes);
        }
        app.session.page = pi;
        unchanged(&app, &before, rev, writes);
    }
    assert!(app.session.prj.layers.iter().all(|l| l.name != "Notes"), "the layer only the text names stays undefined");
}

#[test]
fn a_run_of_steps_stops_at_the_first_that_fails_and_shows_why() {
    let (ctx, mut app) = app();
    let tags = app.session.prj.all_tags();
    let (rev, shown) = (app.session.history.rev, app.messages.len());
    let steps = vec![Step::RenameDevice("-NOT-THERE".into(), "-Q98".into()), Step::AddLayer];
    let made = app.drawing_steps(&ctx, steps);
    assert!(made.is_empty());
    assert_eq!((app.session.history.rev, app.messages.len()), (rev, shown + 1), "the second step did not run");
    assert!(matches!(app.messages.last().unwrap().level, crate::style::Level::Error));
    assert_eq!(app.session.prj.all_tags(), tags);
    // A step that works is one step of the history, which the run reports.
    let made = app.drawing_steps(&ctx, vec![Step::AddLayer]);
    assert_eq!(made, [Done::Nothing]);
    assert_eq!(app.session.history.rev, rev + 1);
}

#[test]
fn what_a_cable_definition_assigned_is_shown_as_a_message() {
    let (ctx, mut app) = app();
    let (_, line, _) = with_objects(&mut app);
    let page = app.session.prj.pages.iter().position(|pg| pg.cable_defs.iter().any(|c| c.id == line)).unwrap();
    let shown = app.messages.len();
    let made = app.drawing_steps(&ctx, vec![Step::NumberCores(page, line)]);
    assert!(made.is_empty(), "a message, not a result");
    assert_eq!(app.messages.len(), shown + 1);
}

fn plugin(app: &mut App, name: &str, args: serde_json::Value) {
    // Some commands refuse a symbol that has no such place: only what they make is drawn.
    _ = super::super::plugins_ui::run_named(&mut app.session, &app.plugins, name, args);
}

/// One of each graphic, structure box and connection symbol on the page; their ids.
fn with_graphics(app: &mut App) -> Vec<u64> {
    use openecraft_core::geom::p;
    let page = app.session.page;
    let mut ids = Vec::new();
    super::super::edit_copy(&mut app.session, "add_graphics", |prj| {
        let mut id = 880_000;
        let mut next = || {
            id += 1;
            ids.push(id);
            id
        };
        for kind in [ShapeKind::Line, ShapeKind::Rect, ShapeKind::Circle, ShapeKind::Ellipse, ShapeKind::Arc, ShapeKind::Polyline, ShapeKind::Polygon] {
            let pts = vec![p(10.0, 10.0), p(30.0, 12.0), p(20.0, 30.0)];
            prj.pages[page].graphics_mut().shapes_mut().push(Shape { id: next(), kind, a: p(10.0, 10.0), b: p(40.0, 30.0), pts, sweep: 90.0, ..Default::default() });
        }
        for kind in [DimKind::Aligned, DimKind::Horizontal, DimKind::Vertical] {
            prj.pages[page].graphics_mut().dimensions_mut().push(Dimension { id: next(), kind, a: p(10.0, 10.0), b: p(50.0, 40.0), ..Default::default() });
        }
        let file = openecraft_core::document::Document::new("x.png", &[1, 2, 3]);
        prj.pages[page].graphics_mut().images_mut().push(ImageItem { id: next(), a: p(10.0, 10.0), b: p(30.0, 20.0), file, px: [20, 10], ..Default::default() });
        for kind in [JunctionKind::Tee, JunctionKind::Corner, JunctionKind::Crossing, JunctionKind::Bridge] {
            prj.pages[page].junctions.push(Junction { id: next(), pos: p(60.0, 60.0), kind, ..Default::default() });
        }
        let b = openecraft_core::structure::StructureBox { id: next(), a: p(5.0, 5.0), b: p(90.0, 70.0), description: "Box".into(), ..Default::default() };
        prj.pages[page].structure_boxes.push(b);
        Ok(())
    })
    .unwrap();
    ids
}

fn page_of(app: &App, id: u64) -> usize {
    let has = |pg: &Page| pg.texts.iter().any(|t| t.id == id) || pg.graphics().shapes().iter().any(|t| t.id == id) || pg.graphics().dimensions().iter().any(|t| t.id == id) || pg.graphics().images().iter().any(|t| t.id == id) || pg.junctions.iter().any(|t| t.id == id) || pg.structure_boxes.iter().any(|t| t.id == id);
    app.session.prj.pages.iter().position(has).unwrap()
}

#[test]
fn drawing_every_kind_of_graphic_and_every_placement_writes_nothing() {
    let (ctx, mut app) = app();
    let ids = with_graphics(&mut app);
    // Properties, pin labels and a contact image placed at the symbols of the page.
    let page = app.session.page;
    let symbols: Vec<u64> = app.session.prj.pages[page].symbols.iter().map(|s| s.id).collect();
    let name = app.session.prj.pages[page].name.clone();
    for id in &symbols {
        plugin(&mut app, "place_property", serde_json::json!({ "id": id, "key": "device.rated_power" }));
        plugin(&mut app, "place_pin_label", serde_json::json!({ "page": name, "id": id, "pin": "1", "side": "left", "dx": 1.0 }));
        plugin(&mut app, "place_contact_image", serde_json::json!({ "page": name, "id": id, "place": "symbol" }));
    }
    let before = Project::clone(&app.session.prj);
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    let idx = openecraft_core::index::Index::build(&app.session.prj);
    for _ in 0..2 {
        for &id in &ids {
            let page = page_of(&app, id);
            app.session.page = page;
            frame(&ctx, &mut app, |app, ui| {
                assert!(app.graphic_properties(ui, &idx, id), "{id}");
            });
            unchanged(&app, &before, rev, writes);
        }
        for pi in 0..app.session.prj.pages.len() {
            app.session.page = pi;
            for si in 0..app.session.prj.pages[pi].symbols.len() {
                frame(&ctx, &mut app, |app, ui| app.placement_properties(ui, pi, si));
                unchanged(&app, &before, rev, writes);
            }
        }
    }
}

#[test]
fn drawing_the_interruption_points_of_an_example_writes_nothing() {
    let (ctx, mut app) = app();
    let project = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.build)()).find(|p| p.pages.iter().any(|pg| pg.symbols.iter().any(|s| s.sym == "intr"))).expect("an example with interruption points");
    app.replace_project(project, None);
    let before = Project::clone(&app.session.prj);
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    for pi in 0..app.session.prj.pages.len() {
        let rows: Vec<usize> = app.session.prj.pages[pi].symbols.iter().enumerate().filter(|(_, s)| s.sym == "intr").map(|(i, _)| i).collect();
        if rows.is_empty() {
            continue;
        }
        app.session.page = pi;
        for _ in 0..2 {
            frame(&ctx, &mut app, |app, ui| app.interruption_texts(ui, pi, &rows));
            frame(&ctx, &mut app, |app, ui| app.interruption_texts(ui, pi, &rows[..1]));
            unchanged(&app, &before, rev, writes);
        }
    }
}

#[test]
fn a_structure_box_and_a_junction_are_edited_as_one_step_when_the_gesture_ends() {
    let (ctx, mut app) = app();
    let ids = with_graphics(&mut app);
    let page = app.session.page;
    let start = Project::clone(&app.session.prj);
    let rev = app.session.history.rev;
    let (junction, boxed) = (ids[ids.len() - 5], ids[ids.len() - 1]);
    for text in ["B", "Box 2"] {
        let b = app.session.prj.pages[page].structure_boxes.iter().find(|b| b.id == boxed).unwrap().clone();
        let after = openecraft_core::structure::StructureBox { description: text.into(), ..b.clone() };
        app.open_object(&ctx, page, Object::StructureBox(Box::new(b)), Object::StructureBox(Box::new(after)));
        let j = app.session.prj.pages[page].junctions.iter().find(|j| j.id == junction).unwrap().clone();
        let after = Junction { dot: !j.dot, ..j.clone() };
        app.open_object(&ctx, page, Object::Junction(Box::new(j)), Object::Junction(Box::new(after)));
    }
    assert_eq!(app.session.history.rev, rev, "still open");
    app.session.commit(true);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(app.session.prj.pages[page].structure_boxes.iter().find(|b| b.id == boxed).unwrap().description, "Box 2");
    assert!(app.session.prj.pages[page].junctions.iter().find(|j| j.id == junction).is_some_and(|j| !j.dot));
    let after = Project::clone(&app.session.prj);
    app.session.undo();
    assert_eq!(*app.session.prj, start);
    app.session.redo();
    assert_eq!(*app.session.prj, after);
}

/// Regions review: the typed copy of a region's property value stayed in memory when the field
/// lost the focus in a frame without the panel, was shown again with the region and was stored
/// when the field was next left without typing.
#[test]
fn a_typed_region_value_left_without_the_panel_is_dropped_not_stored_later() {
    use openecraft_core::model::properties::{ObjectClass, PropDef};
    use openecraft_core::model::region::Region;
    let (ctx, mut app) = app();
    let page = app.session.page;
    let id = 987_654_000;
    super::super::edit_copy(&mut app.session, "add_region", |prj| {
        openecraft_core::properties::define(prj, PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, ..Default::default() }).unwrap();
        let polygon = vec![openecraft_core::geom::p(10.0, 10.0), openecraft_core::geom::p(60.0, 10.0), openecraft_core::geom::p(60.0, 50.0)];
        prj.pages[page].regions.push(Region { id, polygon, ..Default::default() });
        Ok(())
    })
    .unwrap();
    let typed = region_value_id(id, "user.zone");
    ctx.data_mut(|m| m.insert_temp(typed, "Z9".to_string()));
    let before = Project::clone(&app.session.prj);
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    let idx = openecraft_core::index::Index::build(&app.session.prj);
    for _ in 0..2 {
        frame(&ctx, &mut app, |app, ui| assert!(app.graphic_properties(ui, &idx, id)));
        assert_eq!(ctx.data(|m| m.get_temp::<String>(typed)), None);
        unchanged(&app, &before, rev, writes);
    }
}

/// Regression: a planned definition point names the connection it plans, also when an end is gone.
#[test]
fn a_planned_point_names_the_two_ends_of_its_connection() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 900, sym: "lamp".into(), tag: "-H1".into(), ..Default::default() });
    let cd = ConnDef { id: 901, from: Some(conndef::PinKey(900, 0)), to: Some(conndef::PinKey(77, 1)), ..Default::default() };
    let ends = planned_ends(&prj, &cd).unwrap();
    assert!(ends.contains("-H1") && ends.ends_with("– 77:1"), "{ends}");
    assert_eq!(planned_ends(&prj, &ConnDef { line: 5, ..cd }), None);
}
