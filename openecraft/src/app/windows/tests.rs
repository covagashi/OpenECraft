use super::*;
// uses of the module

#[test]
fn property_fields_fill_the_row_and_keep_their_least_width() {
    // A wide dialog: the fields share the row (two fifths for the name).
    let (name, value) = property_widths(600.0, 20.0, 8.0);
    assert!((name + value + 20.0 + 2.0 * 8.0 - 600.0).abs() < 0.01);
    assert!((name - 0.4 * 564.0).abs() < 0.01);
    // A narrow one (or the first frame) never squeezes them to a few characters.
    let (name, value) = property_widths(40.0, 20.0, 8.0);
    assert_eq!((name, value), (PROPERTY_NAME_WIDTH, PROPERTY_VALUE_WIDTH));
    let (name, value) = property_widths(0.0, 20.0, 8.0);
    assert_eq!((name, value), (PROPERTY_NAME_WIDTH, PROPERTY_VALUE_WIDTH));
}

#[test]
fn project_property_renames_keep_the_value() {
    let mut props: std::collections::BTreeMap<String, String> =
        [("Drawing number", "Example drawing 12345"), ("Rated voltage", "400 V")].into_iter().map(|(k, v)| (k.into(), v.into())).collect();
    assert!(rename_property(&mut props, "Rated voltage", "Voltage".into()));
    assert_eq!(props.get("Voltage").map(String::as_str), Some("400 V"));
    assert!(!props.contains_key("Rated voltage"));
    // Empty and taken names are refused, the properties stay as they were.
    let before = props.clone();
    assert!(!rename_property(&mut props, "Voltage", String::new()));
    assert!(!rename_property(&mut props, "Voltage", "Drawing number".into()));
    assert!(!rename_property(&mut props, "Missing", "Other".into()));
    assert_eq!(props, before);
}

use crate::session::Session;
use openecraft_core::model::forms::Picture;
use report_page_ui::ReportAction;
use openecraft_core::model::report_blocks::ReportPart;

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn plugins() -> openecraft_api::Plugins {
    openecraft_api::Plugins::new(Vec::<String>::new())
}

/// The demo with a logo at a place of its own, a grid connection, a free property and pages of every kind the
/// page properties show options for: a model view, an installation plan and a document. With `nan` the place of
/// the logo and the scale of the last page are no number.
fn rich_project(nan: bool) -> Project {
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.logo = Some(Picture { file: openecraft_core::document::Document::new("logo.png", &[1, 2, 3]), px: [10, 10] });
    prj.info.cover_logo = Some(openecraft_core::model::CoverLogo { x: if nan { f32::NAN } else { 15.0 }, y: 20.0, width: 40.0, height: 20.0 });
    prj.info.properties.insert("Drawing number".into(), "12345".into());
    prj.grid.country = "DE".into();
    let enclosure = prj.layout.enclosures.first().map_or(1, |e| e.id);
    for kind in [PageKind::Model(enclosure), PageKind::InstallationPlan(77), PageKind::Graphic] {
        let end = prj.pages.len() - 1;
        let at = ops::add_page(&mut prj, kind, end);
        prj.pages[at].generated = true;
    }
    ops::add_document_page(&mut prj, 0, "manual.pdf", b"%PDF-1.4");
    if nan {
        let last = prj.pages.len() - 1;
        prj.pages[last].scale = f32::NAN;
    }
    prj
}

/// Builds the analysis of the project (in the background where threads are), as the editor's frames do.
fn analyse(session: &mut Session, plugins: &openecraft_api::Plugins) {
    let report = report_page(session).index;
    for _ in 0..1500 {
        session.refresh(plugins, false);
        session.opening_shown();
        if report_page_ui::report_info(&session.prj, &session.analysis, report).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("no analysis");
}

fn app_with(prj: Project) -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = Session::new(prj, None);
    analyse(&mut app.session, &app.plugins);
    (app, ctx)
}

/// One frame of the project properties and the page properties of the page shown.
fn draw(app: &mut App, ctx: &egui::Context) {
    // The pointer moves over the window: a frame with input, as the user makes them.
    let events = vec![egui::Event::PointerMoved(egui::pos2(100., 100.))];
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 900.))), events, ..Default::default() }, |ui| {
        app.dialogs.begin(false, &[]);
        app.project_properties_window(ui.ctx());
        egui::ScrollArea::vertical().show(ui, |ui| app.page_properties_pane(ui));
    })
    .drop_without_applying_deltas();
}

#[test]
fn drawing_the_project_and_page_properties_twice_writes_nothing() {
    let (mut app, ctx) = app_with(rich_project(true));
    app.show_project = true;
    let before = project(&app.session);
    let report = report_page(&app.session).index;
    assert!(report_page_ui::report_info(&app.session.prj, &app.session.analysis, report).is_some(), "the options of a report page are drawn");
    for page in 0..app.session.prj.pages.len() {
        app.session.page = page;
        // Twice: the second frame sees what the first one left behind.
        draw(&mut app, &ctx);
        draw(&mut app, &ctx);
        assert!(!app.session.has_open_ops(), "page {page}");
    }
    assert!(app.show_project);
    assert_eq!(serde_json::to_value(project(&app.session)).unwrap(), serde_json::to_value(&before).unwrap());
    assert!(!app.session.can_undo());
}

/// Runs `f`, checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> Result<(), String>) {
    let (before, rev) = (project(session), session.history.rev);
    f(session).unwrap();
    let after = project(session);
    assert_ne!(after, before, "{command} changed the project");
    assert_eq!(session.history.rev, rev + 1, "{command}: one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, command);
    session.undo();
    assert_eq!(project(session), before, "{command}: undo");
    session.redo();
    assert_eq!(project(session), after, "{command}: redo");
}

/// Runs `f`, which is refused: nothing changed and no step was made.
fn refused(session: &mut Session, f: impl FnOnce(&mut Session) -> Result<(), String>) -> String {
    let (before, rev) = (project(session), session.history.rev);
    let e = f(session).unwrap_err();
    assert_eq!(project(session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
    e
}

#[test]
fn project_property_actions_add_remove_and_rename_or_say_why_not() {
    let mut props: std::collections::BTreeMap<String, String> = [("Property1", "a"), ("Voltage", "400 V")].into_iter().map(|(k, v)| (k.into(), v.into())).collect();
    PropertyAction::Add.apply(&mut props).unwrap();
    assert_eq!(props.get("Property3").map(String::as_str), Some(""), "the next free name");
    PropertyAction::Rename("Voltage".into(), "Rated voltage".into()).apply(&mut props).unwrap();
    assert_eq!(props.get("Rated voltage").map(String::as_str), Some("400 V"));
    let before = props.clone();
    assert!(PropertyAction::Rename("Rated voltage".into(), "Property1".into()).apply(&mut props).unwrap_err().contains("Property1"));
    assert!(PropertyAction::Rename("Missing".into(), "Other".into()).apply(&mut props).unwrap_err().contains("Missing"));
    assert!(PropertyAction::Remove("Missing".into()).apply(&mut props).is_err());
    assert_eq!(props, before);
    PropertyAction::Remove("Property1".into()).apply(&mut props).unwrap();
    assert!(!props.contains_key("Property1"));
}

#[test]
fn every_click_and_choice_of_the_project_properties_is_one_named_step() {
    let mut session = Session::new(rich_project(false), None);
    let other = openecraft_core::forms::names(&session.prj).into_iter().find(|n| *n != session.prj.forms.default_title_block && n != openecraft_core::forms::STANDARD).unwrap();
    let place = openecraft_core::model::CoverLogo { x: 10.0, y: 10.0, width: 30.0, height: 15.0 };
    one_step(&mut session, "place_cover_logo", |s| project_step(s, ProjectStep::CoverLogo(None)));
    assert_eq!(session.prj.info.cover_logo, None);
    one_step(&mut session, "place_cover_logo", |s| project_step(s, ProjectStep::CoverLogo(Some(place))));
    assert_eq!(session.prj.info.cover_logo, Some(place));
    one_step(&mut session, "choose_default_title_block", |s| project_step(s, ProjectStep::TitleBlock(other.clone())));
    assert_eq!(session.prj.forms.default_title_block, other);
    one_step(&mut session, "choose_default_title_block", |s| project_step(s, ProjectStep::TitleBlock(openecraft_core::forms::STANDARD.into())));
    assert!(session.prj.forms.default_title_block.is_empty(), "the standard title block is the default");
    one_step(&mut session, "choose_default_title_block", |s| project_step(s, ProjectStep::TitleBlock(other.clone())));
    assert_eq!(session.prj.forms.default_title_block, other);
    let grid = openecraft_core::grid::Grid { country: "AT".into(), ..session.prj.grid.clone() };
    one_step(&mut session, "set_grid_connection", |s| project_step(s, ProjectStep::Grid(Box::new(grid.clone()))));
    assert_eq!(session.prj.grid, grid);
    one_step(&mut session, "add_project_property", |s| project_step(s, ProjectStep::Property(PropertyAction::Add)));
    one_step(&mut session, "rename_project_property", |s| project_step(s, ProjectStep::Property(PropertyAction::Rename("Drawing number".into(), "Drawing".into()))));
    assert_eq!(session.prj.info.properties.get("Drawing").map(String::as_str), Some("12345"));
    one_step(&mut session, "remove_project_property", |s| project_step(s, ProjectStep::Property(PropertyAction::Remove("Drawing".into()))));
    one_step(&mut session, "remove_project_logo", |s| project_step(s, ProjectStep::RemoveLogo));
    assert!(session.prj.info.logo.is_none());
    // A rename onto a name that is taken and a title block that is not there are refused.
    let taken = session.prj.info.properties.keys().next().unwrap().clone();
    session.prj.test_edit().info.properties.insert("Other".into(), String::new());
    session.commit(true);
    refused(&mut session, |s| project_step(s, ProjectStep::Property(PropertyAction::Rename("Other".into(), taken.clone()))));
    refused(&mut session, |s| project_step(s, ProjectStep::TitleBlock("No such title block".into())));
}

#[test]
fn typing_in_the_project_properties_is_one_undo_step_when_it_ends() {
    let mut session = Session::new(rich_project(false), None);
    let (before, rev) = (project(&session), session.history.rev);
    for name in ["C", "Co", "Conveyor"] {
        let info = openecraft_core::model::ProjectInfo { name: name.into(), ..session.prj.info.clone() };
        open_info(&mut session, info).unwrap();
        let grid = openecraft_core::grid::Grid { reserve: name.len() as f32, ..session.prj.grid.clone() };
        open_grid(&mut session, grid).unwrap();
    }
    assert_eq!(session.history.rev, rev, "nothing committed while typing");
    assert!(session.has_open_ops());
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let after = project(&session);
    assert_eq!((after.info.name.as_str(), after.grid.reserve), ("Conveyor", 8.0));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(project(&session), after);
    // The same value again opens nothing, a cover logo place that is no number too.
    let mut session = Session::new(rich_project(true), None);
    let (info, grid) = (session.prj.info.clone(), session.prj.grid.clone());
    open_info(&mut session, info).unwrap();
    open_grid(&mut session, grid).unwrap();
    assert!(!session.has_open_ops());
}

/// The report action `action` on `page`, its report part left as it is.
fn report(session: &Session, page: PageAt, action: ReportAction) -> PageStep {
    let part = session.prj.pages.get(page.index).and_then(|p| p.report.clone());
    PageStep::Report { action, before: Box::new(part.clone()), after: Box::new(part) }
}

fn report_page(session: &Session) -> PageAt {
    PageAt::of(&session.prj, session.prj.pages.iter().position(|p| matches!(p.kind, PageKind::Report(_))).unwrap())
}

#[test]
fn every_click_and_choice_of_the_page_properties_is_one_named_step() {
    let mut session = Session::new(rich_project(false), None);
    analyse(&mut session, &plugins());
    let page = PageAt::of(&session.prj, 1);
    let tb = openecraft_core::forms::names(&session.prj).into_iter().find(|n| *n != session.prj.pages[1].title_block).unwrap();
    let frame = openecraft_core::frame::names(&session.prj).into_iter().find(|n| *n != session.prj.pages[1].frame).unwrap();
    one_step(&mut session, "set_page_type", |s| page_step(s, page, PageStep::Kind(PageKind::Overview)));
    assert_eq!(session.prj.pages[1].kind, PageKind::Overview);
    one_step(&mut session, "set_page_title_block", |s| page_step(s, page, PageStep::TitleBlock(tb.clone())));
    assert_eq!(session.prj.pages[1].title_block, tb);
    one_step(&mut session, "set_page_frame", |s| page_step(s, page, PageStep::Frame(frame.clone())));
    assert_eq!(session.prj.pages[1].frame, frame);
    one_step(&mut session, "set_page_scale", |s| page_step(s, page, PageStep::Scale(50.0)));
    assert_eq!(session.prj.pages[1].scale, 50.0);
    let generated = PageAt::of(&session.prj, session.prj.pages.iter().position(|p| p.generated).unwrap());
    one_step(&mut session, "set_page_generated", |s| page_step(s, generated, PageStep::Generated(false)));
    assert!(!session.prj.pages[generated.index].generated);
    let dt = openecraft_core::structure::Dt { function: "A9".into(), location: "CAB2".into(), ..Default::default() };
    one_step(&mut session, "set_page_structure", |s| page_step(s, page, PageStep::Structure(dt.clone(), true)));
    assert_eq!(openecraft_core::structure::Dt::of_page(&session.prj.pages[1]), dt);
    let kind = &openecraft_core::structure::PAGE_ASPECTS[0];
    one_step(&mut session, "set_page_aspect", |s| page_step(s, page, PageStep::Aspect(kind, " &EFS ".into())));
    assert_eq!(kind.of(&session.prj.pages[1]), "EFS", "the code as checked");
    let rp = report_page(&session);
    let step = report(&session, rp, ReportAction::Continue(false));
    one_step(&mut session, "continue_report_on_pages", |s| page_step(s, rp, step));
    let step = report(&session, rp, ReportAction::Block { per_group: true, auto: true });
    one_step(&mut session, "set_report_block_pages", |s| page_step(s, rp, step));
    let step = report(&session, rp, ReportAction::Groups("-X1".into()));
    one_step(&mut session, "set_report_block_groups", |s| page_step(s, rp, step));
}

#[test]
fn a_failing_page_step_is_refused_and_changes_nothing() {
    let mut session = Session::new(rich_project(false), None);
    analyse(&mut session, &plugins());
    let page = PageAt::of(&session.prj, 1);
    // A code that is not valid, a report action on a page that is no report page.
    refused(&mut session, |s| page_step(s, page, PageStep::Aspect(&openecraft_core::structure::PAGE_ASPECTS[0], "E F!".into())));
    let step = report(&session, page, ReportAction::Continue(true));
    refused(&mut session, |s| page_step(s, page, step));
    let step = report(&session, page, ReportAction::Groups("-X1".into()));
    refused(&mut session, |s| page_step(s, page, step));
}

#[test]
fn a_stale_page_is_refused_and_changes_nothing() {
    let mut session = Session::new(rich_project(false), None);
    let page = PageAt::of(&session.prj, 1);
    // The row holds another page by now (the id of page 3 where page 2 was drawn, an id no page has), or no page.
    let other = PageAt::of(&session.prj, 2).id;
    for stale in [PageAt { index: 1, id: other }, PageAt { index: 1, id: 999_999 }, PageAt { index: 999, id: page.id }] {
        let steps = [
            PageStep::Kind(PageKind::Graphic),
            PageStep::TitleBlock(String::new()),
            PageStep::Frame(String::new()),
            PageStep::Scale(2.0),
            PageStep::Grid(8.0),
            PageStep::Generated(false),
            PageStep::Structure(openecraft_core::structure::Dt { function: "B1".into(), ..Default::default() }, true),
            PageStep::Aspect(&openecraft_core::structure::PAGE_ASPECTS[0], "EFS".into()),
            PageStep::Report { action: ReportAction::Continue(false), before: Box::new(None), after: Box::new(None) },
        ];
        for step in steps {
            let e = refused(&mut session, |s| page_step(s, stale, step));
            assert!(e.contains(&stale.id.to_string()), "{e}");
        }
        let before = PageFields::of(&session.prj.pages[1]);
        let after = PageFields { name: "99".into(), ..before.clone() };
        refused(&mut session, |s| open_page(s, stale, &before, &after));
    }
}

#[test]
fn typing_in_the_page_properties_is_one_undo_step_and_keeps_what_was_not_typed() {
    let mut session = Session::new(rich_project(false), None);
    let page = PageAt::of(&session.prj, 1);
    let (prj_before, rev) = (project(&session), session.history.rev);
    let drawn = PageFields::of(&session.prj.pages[1]);
    for text in ["M", "Mo", "Motor"] {
        let before = PageFields::of(&session.prj.pages[1]);
        let after = PageFields { description: text.into(), ..before.clone() };
        open_page(&mut session, page, &before, &after).unwrap();
    }
    assert_eq!(session.history.rev, rev, "nothing committed while typing");
    // A field the user did not touch keeps what the page has meanwhile: drawn before the scale changed.
    session.prj.test_edit().pages[1].scale = 20.0;
    let typed = PageFields { name: "2a".into(), ..drawn.clone() };
    open_page(&mut session, page, &drawn, &typed).unwrap();
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let pg = &session.prj.pages[1];
    assert_eq!((pg.description.as_str(), pg.name.as_str(), pg.scale), ("Motor", "2a", 20.0));
    let after = project(&session);
    session.undo();
    assert_eq!(project(&session), prj_before);
    session.redo();
    assert_eq!(project(&session), after);
    // Fields that are the same, a scale that is no number too, open nothing.
    let mut session = Session::new(rich_project(true), None);
    let last = PageAt::of(&session.prj, session.prj.pages.len() - 1);
    let fields = PageFields::of(&session.prj.pages[last.index]);
    open_page(&mut session, last, &fields, &fields.clone()).unwrap();
    assert!(!session.has_open_ops());
}

#[test]
fn typing_on_a_page_whose_id_another_page_repeats_changes_that_page_alone() {
    // Old files repeat page ids: the second page of the id is typed on, the first one has the same description.
    let mut prj = rich_project(false);
    prj.pages[2].id = prj.pages[1].id;
    prj.pages[1].description.clear();
    prj.pages[2].description.clear();
    let mut session = Session::new(prj, None);
    let page = PageAt::of(&session.prj, 2);
    let (prj_before, rev) = (project(&session), session.history.rev);
    for text in ["M", "Mo", "Motor"] {
        let before = PageFields::of(&session.prj.pages[2]);
        let after = PageFields { description: text.into(), ..before.clone() };
        open_page(&mut session, page, &before, &after).unwrap();
    }
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!((session.prj.pages[1].description.as_str(), session.prj.pages[2].description.as_str()), ("", "Motor"));
    session.undo();
    assert_eq!(project(&session), prj_before);
}

/// A session of the rich project whose report page is the first page of a report block.
fn block_page() -> (Session, PageAt) {
    let mut session = Session::new(rich_project(false), None);
    analyse(&mut session, &plugins());
    let page = report_page(&session);
    let step = report(&session, page, ReportAction::Continue(false));
    page_step(&mut session, page, step).unwrap();
    assert!(!session.prj.pages[page.index].report.as_ref().unwrap().block.is_empty());
    (session, page)
}

fn block_groups(session: &Session, page: PageAt) -> (String, String) {
    let part = session.prj.pages[page.index].report.clone().unwrap();
    let block = session.prj.report_blocks.iter().find(|b| b.name == part.block).unwrap();
    (part.groups, block.groups.clone())
}

#[test]
fn a_group_ticked_on_a_page_of_a_report_block_is_one_step_with_the_block() {
    let (mut session, page) = block_page();
    let before = session.prj.pages[page.index].report.clone();
    let after = before.clone().map(|r| ReportPart { groups: "-X1".into(), ..r });
    let step = PageStep::Report { action: ReportAction::Groups("-X1".into()), before: Box::new(before), after: Box::new(after) };
    // One undo takes back the page and the block together.
    one_step(&mut session, "set_report_block_groups", |s| page_step(s, page, step));
    assert_eq!(block_groups(&session, page), ("-X1".into(), "-X1".into()));
}

#[test]
fn groups_typed_on_a_page_of_a_report_block_are_one_step_with_the_block() {
    let (mut session, page) = block_page();
    let (prj_before, rev) = (project(&session), session.history.rev);
    for typed in ["-", "-X", "-X1"] {
        let before = PageFields::of(&session.prj.pages[page.index]);
        let after = PageFields { report: before.report.clone().map(|r| ReportPart { groups: typed.into(), ..r }), ..before.clone() };
        open_page(&mut session, page, &before, &after).unwrap();
    }
    // The field is left: the block takes the groups typed.
    let step = report(&session, page, ReportAction::Groups("-X1".into()));
    page_step(&mut session, page, step).unwrap();
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, "set_report_block_groups");
    assert_eq!(block_groups(&session, page), ("-X1".into(), "-X1".into()));
    let after = project(&session);
    session.undo();
    assert_eq!(project(&session), prj_before);
    session.redo();
    assert_eq!(project(&session), after);
}

/// Runs `f` on a project that holds numbers that are not numbers: it is refused, nothing changed (compared as JSON,
/// where such a number equals itself) and no step was made.
fn refused_with_nan(session: &mut Session, f: impl FnOnce(&mut Session) -> Result<(), String>) {
    let (before, rev) = (serde_json::to_value(project(session)).unwrap(), session.history.rev);
    assert!(f(session).is_err());
    session.commit(true);
    assert_eq!(serde_json::to_value(project(session)).unwrap(), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
}

#[test]
fn an_edit_of_a_project_with_numbers_that_are_not_numbers_is_refused_cleanly() {
    let mut session = Session::new(rich_project(true), None);
    let page = PageAt::of(&session.prj, 1);
    refused_with_nan(&mut session, |s| {
        let before = PageFields::of(&s.prj.pages[1]);
        open_page(s, page, &before, &PageFields { name: "2a".into(), ..before.clone() })
    });
    refused_with_nan(&mut session, |s| open_grid(s, openecraft_core::grid::Grid { reserve: 12.0, ..s.prj.grid.clone() }));
    refused_with_nan(&mut session, |s| open_info(s, openecraft_core::model::ProjectInfo { name: "Other".into(), ..s.prj.info.clone() }));
    refused_with_nan(&mut session, |s| page_step(s, page, PageStep::Scale(20.0)));
    refused_with_nan(&mut session, |s| project_step(s, ProjectStep::RemoveLogo));
}

/// F02.6: the Grid row follows the rule of the Grid size menu and `set_page --grid`: a released page cannot take a grid
/// size there.
#[test]
fn the_grid_row_cannot_change_a_released_page() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    for (locked, enabled) in [(true, false), (false, true)] {
        let mut prj = Project::default();
        prj.pages[0].locked = locked;
        app.session = Session::new(prj, None);
        app.session.page = 0;
        let editable = app.page_editable();
        let mut response = None;
        ctx.run_ui(egui::RawInput::default(), |ui| response = Some(page_grid_field(ui, None, editable))).drop_without_applying_deltas();
        let (response, chosen) = response.unwrap();
        assert_eq!(response.enabled(), enabled, "locked: {locked}");
        assert_eq!(chosen, None, "drawing the field chooses nothing");
    }
}

/// F02.6: the grid size chosen in the page properties is one named step, and a type that is no drawing takes the
/// page's grid size away in the step of the type, so it does not come back hidden with a drawing type.
#[test]
fn the_grid_size_of_the_page_is_one_step_and_goes_with_a_type_that_is_no_drawing() {
    let mut prj = rich_project(false);
    let end = prj.pages.len() - 1;
    let i = ops::add_page(&mut prj, PageKind::Schematic, end);
    let mut session = Session::new(prj, None);
    let page = PageAt::of(&session.prj, i);
    one_step(&mut session, "set_page_grid", |s| page_step(s, page, PageStep::Grid(8.0)));
    assert_eq!(session.prj.pages[i].own_grid(), Some(8.0));
    one_step(&mut session, "set_page_type", |s| page_step(s, page, PageStep::Kind(PageKind::Cover)));
    assert_eq!((session.prj.pages[i].kind, session.prj.pages[i].grid), (PageKind::Cover, 0.0));
    session.undo();
    assert_eq!(session.prj.pages[i].own_grid(), Some(8.0));
}

#[test]
fn a_part_chosen_in_the_part_selection_is_the_step_assign_part() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let db = openecraft_core::parts::PartsDb { parts: openecraft_core::parts::default_catalog() };
    let tag = session.prj.all_tags().into_iter().next().unwrap();
    let number = db.parts[0].number.clone();
    let had = session.prj.devices.get(&tag).map_or(0, |d| d.parts.len());
    one_step(&mut session, "assign_part", |s| assign_part(s, &db, &tag, &number));
    assert_eq!(session.prj.devices[&tag].parts.len(), had + 1);
    assert!(session.prj.devices[&tag].parts.iter().any(|r| r.number == number));
    // The device is gone by the time of the choice: nothing changes.
    let e = refused(&mut session, |s| assign_part(s, &db, "-GONE", &number));
    assert!(e.contains("-GONE"), "{e}");
}

#[test]
fn drawing_the_part_selection_and_the_parts_pane_writes_nothing() {
    let (mut app, ctx) = app_with(openecraft_core::sample::demo_project());
    let tag = app.session.prj.all_tags().into_iter().next().unwrap();
    app.parts_ui.select_for(&tag);
    let (before, rev, writes) = (project(&app.session), app.session.history.rev, app.session.prj.writes());
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() }, |ui| {
            app.parts_management_and_part_selection_window(ui.ctx());
            app.parts_pane(ui);
        })
        .drop_without_applying_deltas();
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes));
    assert!(!app.session.has_open_ops());
    assert_eq!(project(&app.session), before);
}
