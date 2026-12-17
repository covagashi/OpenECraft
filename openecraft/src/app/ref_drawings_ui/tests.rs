use super::*;
use openecraft_core::model::Project;

/// A floor plan of another trade: one wall on the layer WALLS, 10 m long.
fn plan() -> String {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0\n20\n0\n11\n10000\n21\n0\n0\nENDSEC\n0\nEOF\n".into()
}

fn demo_app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    (app, ctx)
}

fn read(target: Target, file: &str) -> Reading {
    Reading { target, file: file.into(), modified: 10, size: 20, dxf: Ok(plan()) }
}

#[test]
fn a_drawing_read_is_put_under_the_page_changed_by_the_section_and_removed() {
    let (mut app, ctx) = demo_app();
    let page = app.session.page;
    app.ref_drawings_read(&ctx, vec![read(Target::New(Owner::Page(page)), "../architect/plan.dxf")]);
    let r = ref_drawing::of(&app.session.prj, Owner::Page(page)).first().cloned().expect("placed");
    assert_eq!((r.name.as_str(), r.path.as_str(), r.modified, r.size), ("plan", "../architect/plan.dxf", 10, 20));
    assert!(app.messages.last().is_some_and(|m| m.level != crate::style::Level::Error));

    app.ref_drawing_action(&ctx, RefAction::Set(r.id, json!({ "x": 12.5, "hide": "walls" })));
    let moved = &ref_drawing::of(&app.session.prj, Owner::Page(page))[0];
    assert_eq!(moved.at.x, 12.5);
    assert!(!moved.layer("WALLS").unwrap().visible);

    // A new revision from another file links that file and keeps the placement.
    app.ref_drawings_read(&ctx, vec![Reading { modified: 11, ..read(Target::Revision(r.id), "plan-b.dxf") }]);
    let again = &ref_drawing::of(&app.session.prj, Owner::Page(page))[0];
    assert_eq!((again.path.as_str(), again.at.x, again.modified), ("plan-b.dxf", 12.5, 11));

    app.ref_drawing_action(&ctx, RefAction::Delete(r.id));
    assert!(ref_drawing::all(&app.session.prj).is_empty());
}

#[test]
fn a_file_that_cannot_be_read_is_reported() {
    let (mut app, ctx) = demo_app();
    app.ref_drawings_read(&ctx, vec![Reading { dxf: Err("broken".into()), ..read(Target::New(Owner::Page(0)), "x.dwg") }]);
    assert!(ref_drawing::all(&app.session.prj).is_empty());
    assert!(app.messages.last().is_some_and(|m| m.level == crate::style::Level::Error && m.text.contains("broken")));
}

#[test]
fn the_commands_name_a_level_by_its_building_and_number() {
    use openecraft_core::model::panel::{Building, Level};
    let mut prj = Project::default();
    let levels = vec![Level { id: 7, name: "B".into(), ..Default::default() }, Level { id: 8, name: "GF".into(), ..Default::default() }];
    prj.layout.buildings.push(Building { name: "+H1".into(), levels, ..Default::default() });
    let args = owner_args(&prj, Owner::Level(8)).unwrap();
    assert_eq!((args["building"].as_str(), args["level"].as_str()), (Some("+H1"), Some("2")));
    assert!(owner_args(&prj, Owner::Level(9)).is_none());
}

/// Reads a drawing with one reference drawing and counts the reads.
#[derive(Default)]
struct Counted(std::sync::atomic::AtomicUsize);

impl openecraft_core::model::page_graphics::GraphicsSource for Counted {
    fn load(&self, _page: u64, hash: &str) -> Result<(openecraft_core::model::page_graphics::Drawing, String), String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok((openecraft_core::model::page_graphics::Drawing { ref_drawings: vec![RefDrawing { id: 1, ..Default::default() }], ..Default::default() }, hash.to_string()))
    }
}

#[test]
fn the_reload_command_is_offered_without_reading_the_drawings_of_the_pages() {
    use openecraft_core::model::page_graphics::Summary;
    let source = std::sync::Arc::new(Counted::default());
    let mut prj = openecraft_core::sample::demo_project();
    for (i, pg) in prj.pages.iter_mut().enumerate() {
        let summary = Summary { ids: if i == 1 { vec![1] } else { Vec::new() }, counts: [0, 0, 0, usize::from(i == 1)], ..Default::default() };
        pg.put_on_disk(source.clone(), "h".into(), summary);
    }
    let (mut app, _ctx) = demo_app();
    app.session = crate::session::Session::new(prj, None);
    let read = source.0.load(std::sync::atomic::Ordering::SeqCst);
    assert!(app.cmd_enabled(crate::commands::Cmd::ReloadRefDrawings));
    assert_eq!(source.0.load(std::sync::atomic::Ordering::SeqCst), read, "asked every frame: no graphics file is read");
}
