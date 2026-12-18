use super::*;
use crate::projects::MAIN;

/// The demo project in the main window and an empty project in a window of its own.
fn two_projects() -> (App, egui::Context, u32) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.own_windows = true;
    *app.session.prj.test_edit() = openecraft_core::sample::demo_project();
    let mut prj = Project::new_default();
    prj.info.name = "Target".into();
    app.open_project_window(prj, None);
    let n = *app.projects.ids().last().unwrap();
    (app, ctx, n)
}

#[test]
fn copy_to_project_offers_the_other_open_projects() {
    let (mut app, _ctx, n) = two_projects();
    assert_eq!(app.copy_targets().iter().map(|(p, _)| *p).collect::<Vec<_>>(), vec![n]);
    assert!(app.cmd_enabled(Cmd::CopyToProject));
    app.activate(n);
    assert_eq!(app.copy_targets().iter().map(|(p, _)| *p).collect::<Vec<_>>(), vec![MAIN]);
    app.activate(MAIN);
    app.projects.close(n);
    app.parked.retain(|p| p.project != n);
    assert!(!app.cmd_enabled(Cmd::CopyToProject));
}

#[test]
fn a_page_copied_to_another_window_arrives_there_and_the_source_stays() {
    let (mut app, ctx, n) = two_projects();
    let before = app.session.prj.clone();
    let page = app.session.prj.pages.iter().find(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap().clone();
    let first_free = app.session_of(n).unwrap().prj.next_id;
    app.copy_pages_to(&ctx, &[page.id], n);
    assert_eq!(app.session.prj, before, "the source is unchanged");
    let target = app.session_of(n).unwrap();
    assert_eq!(target.prj.pages.len(), 2);
    let copy = &target.prj.pages[1];
    assert_eq!(copy.symbols.len(), page.symbols.len());
    assert!(copy.id >= first_free && copy.symbols.iter().all(|s| s.id >= first_free), "ids of the target");
    assert_eq!(target.page, 1, "the copy is shown there");
    assert!(target.dirty() && target.history.can_undo(), "one step to undo in the target");

    // The selection goes onto the current page of the other project, selected there.
    let i = app.session.prj.pages.iter().position(|p| p.id == page.id).unwrap();
    let one: BTreeSet<u64> = [page.symbols[0].id].into();
    app.copy_objects_to(&ctx, page.id, &one, n);
    let target = app.parked.iter().find(|p| p.project == n).unwrap();
    assert_eq!(target.editor.selection.len(), 1);
    assert!(target.session.prj.pages[1].symbols.iter().any(|s| target.editor.selection.contains(&s.id)));
    assert_eq!(app.session.prj.pages[i], before.pages[i]);
}

/// The last note shown and whether it is an error.
fn last_note(app: &App) -> (String, bool) {
    let m = app.messages.last().unwrap();
    (m.text.clone(), m.level == crate::style::Level::Error)
}

#[test]
fn a_copy_shows_the_copy_in_the_other_window_as_a_change_of_its_page_does() {
    let (mut app, ctx, n) = two_projects();
    let target = app.parked.iter_mut().find(|p| p.project == n).unwrap();
    target.editor.selection.insert(424242);
    let page = app.session.prj.pages.iter().find(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap().id;
    app.copy_pages_to(&ctx, &[page], n);
    let target = app.parked.iter().find(|p| p.project == n).unwrap();
    assert!(target.editor.selection.is_empty(), "the selection of the page before is gone");
    assert!(!target.editor.busy());
    // The note names the project without the mark of unsaved changes.
    let (note, error) = last_note(&app);
    assert!(!error && note.contains("Target") && !note.contains('*'), "{note}");
}

#[test]
fn objects_go_onto_an_editable_drawing_page_of_the_other_project_only() {
    let (mut app, ctx, n) = two_projects();
    let page = app.session.prj.pages.iter().find(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap().clone();
    let one: BTreeSet<u64> = [page.symbols[0].id].into();
    // The page shown there is a report: nothing is pasted onto it.
    let target = app.parked.iter_mut().find(|p| p.project == n).unwrap();
    let report = Page::new(9001, "R1", "", PageKind::Report(openecraft_core::model::ReportKind::BillOfMaterials.into()));
    target.session.edit(openecraft_core::engine::Origin::Editor, "test", |prj| prj.pages.push(report));
    target.session.page = target.session.prj.pages.len() - 1;
    let before = target.session.prj.clone();
    app.copy_objects_to(&ctx, page.id, &one, n);
    assert_eq!(app.session_of(n).unwrap().prj, before);
    assert!(last_note(&app).1);
    // A project without pages says so.
    let target = app.parked.iter_mut().find(|p| p.project == n).unwrap();
    target.session.edit(openecraft_core::engine::Origin::Editor, "test", |prj| prj.pages.clear());
    let count = app.messages.len();
    app.copy_objects_to(&ctx, page.id, &one, n);
    assert_eq!(app.messages.len(), count + 1);
    assert!(last_note(&app).1);
}

#[test]
fn nothing_is_copied_into_a_shared_main_project_the_user_may_only_view_or_onto_a_page_another_user_holds() {
    use openecraft_core::collab::{Lock, Opened, ProjectRight, Session as User, Shared, Target};
    let (mut app, ctx, n) = two_projects();
    let demo = openecraft_core::sample::demo_project();
    let page = demo.pages.iter().find(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap().clone();
    // The target is the main project, shared on a project server; the source the other one.
    let opened = Opened { session: User { user: "anna".into(), session: "s1".into() }, rights: vec![ProjectRight::View], ..Default::default() };
    app.remote.shared = Some(Shared::open("plant", opened).0);
    app.remote.rights = vec![ProjectRight::View];
    app.activate(n);
    app.session.edit(openecraft_core::engine::Origin::Editor, "test", |prj| *prj = demo.clone());
    assert!(app.remote.viewer());
    let main = app.session_of(MAIN).unwrap().prj.clone();
    app.copy_pages_to(&ctx, &[page.id], MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, main, "a viewer adds no pages");
    assert!(last_note(&app).1);
    let one: BTreeSet<u64> = [page.symbols[0].id].into();
    app.copy_objects_to(&ctx, page.id, &one, MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, main);

    // An editor may, but not onto the page another user holds.
    app.remote.rights = vec![ProjectRight::View, ProjectRight::EditPages, ProjectRight::EditProject];
    let shown = app.session_of(MAIN).unwrap();
    let held = shown.prj.pages[shown.page].id;
    app.remote.shared.as_mut().unwrap().locks.push(Lock { target: Target::Page(held), user: "ben".into(), session: "s2".into() });
    app.copy_objects_to(&ctx, page.id, &one, MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, main);
    let (note, error) = last_note(&app);
    assert!(error && note.contains("ben"), "{note}");
    app.copy_pages_to(&ctx, &[page.id], MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj.pages.len(), main.pages.len() + 1, "new pages are no page held");
    // The project data held by another user: neither pages nor objects come in.
    let main = app.session_of(MAIN).unwrap().prj.clone();
    app.remote.shared.as_mut().unwrap().locks.push(Lock { target: Target::Project, user: "carl".into(), session: "s3".into() });
    app.copy_pages_to(&ctx, &[page.id], MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, main);
    let (note, error) = last_note(&app);
    assert!(error && note.contains("carl"), "{note}");
    assert!(app.describe_copy(page_dnd::Dragged::Page(app.session.prj.pages.iter().position(|p| p.id == page.id).unwrap()), MAIN).is_err(), "the drag shows it");
    app.remote.shared.as_mut().unwrap().locks.retain(|l| l.target != Target::Page(held));
    app.copy_objects_to(&ctx, page.id, &one, MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, main);
}

#[test]
fn nothing_is_copied_into_the_main_project_while_it_is_closed() {
    let (mut app, ctx, n) = two_projects();
    app.close_project();
    app.activate(n);
    app.session.edit(openecraft_core::engine::Origin::Editor, "test", |prj| *prj = openecraft_core::sample::demo_project());
    assert!(app.copy_targets().is_empty(), "the main window shows the welcome page");
    let i = app.session.prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap();
    assert!(app.describe_copy(page_dnd::Dragged::Page(i), MAIN).is_err());
    let before = app.session_of(MAIN).unwrap().prj.clone();
    let id = app.session.prj.pages[i].id;
    app.copy_pages_to(&ctx, &[id], MAIN);
    assert_eq!(app.session_of(MAIN).unwrap().prj, before);
    assert!(last_note(&app).1);
}

#[test]
fn copy_to_project_is_off_in_the_panel_layout_like_copy() {
    let (mut app, _ctx, _n) = two_projects();
    assert!(app.cmd_enabled(Cmd::CopyToProject));
    app.active_doc = Pane::LayoutView;
    assert!(!app.cmd_enabled(Cmd::CopyToProject));
}


#[test]
fn a_page_held_over_another_projects_window_is_described_as_a_copy() {
    let (mut app, _ctx, n) = two_projects();
    let i = app.session.prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    // Released in the main project: it cannot be moved there, but it can be copied.
    app.session.edit(openecraft_core::engine::Origin::Editor, "test", |prj| prj.pages[i].locked = true);
    let text = app.describe_copy(page_dnd::Dragged::Page(i), n).unwrap().unwrap();
    assert!(text.contains("Target"), "{text}");
    assert!(app.describe_drop(page_dnd::Dragged::Page(i), None).is_err(), "a move it is not");
    // A page of the panel layout stays in its project.
    let mounting = app.session.prj.pages.iter().position(|p| matches!(p.kind, PageKind::Mounting(_))).unwrap();
    assert!(app.describe_copy(page_dnd::Dragged::Page(mounting), n).is_err());
}

#[test]
fn copy_to_project_is_not_offered_for_a_page_of_the_panel_layout() {
    let (mut app, _ctx, _n) = two_projects();
    let mounting = app.session.prj.pages.iter().position(|p| matches!(p.kind, PageKind::Mounting(_))).unwrap();
    app.session.page = mounting;
    app.editor.selection.clear();
    assert!(!app.copy_source_ok());
    assert!(!app.cmd_enabled(Cmd::CopyToProject));
    app.session.page = app.session.prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    assert!(app.copy_source_ok());
}

#[test]
fn the_note_of_a_copy_names_the_tags_that_were_taken() {
    let (mut app, ctx, n) = two_projects();
    let page = app.session.prj.pages.iter().find(|p| p.kind == PageKind::Schematic && p.symbols.iter().any(|s| !s.tag.is_empty())).unwrap().id;
    app.copy_pages_to(&ctx, &[page], n);
    assert!(!last_note(&app).0.contains("taken"));
    app.copy_pages_to(&ctx, &[page], n);
    let (note, error) = last_note(&app);
    assert!(!error && note.contains("taken"), "{note}");
}

#[test]
fn minimized_and_hidden_windows_take_no_page() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let info = |minimized: Option<bool>, occluded: Option<bool>| egui::ViewportInfo { inner_rect: Some(rect), native_pixels_per_point: Some(1.0), minimized, occluded, ..Default::default() };
    let mut viewports = egui::ViewportIdMap::default();
    viewports.insert(egui::ViewportId::ROOT, info(Some(false), None));
    viewports.insert(egui::ViewportId::from_hash_of("minimized"), info(Some(true), None));
    viewports.insert(egui::ViewportId::from_hash_of("covered"), info(None, Some(true)));
    assert_eq!(drop_rects(&viewports, 1.0).iter().map(|(id, _)| *id).collect::<Vec<_>>(), [egui::ViewportId::ROOT]);
}

fn target(app: &mut App, n: u32) -> &mut Session {
    &mut app.parked.iter_mut().find(|p| p.project == n).unwrap().session
}

#[test]
fn a_copy_is_one_named_step_of_the_other_project_and_a_refused_one_changes_nothing() {
    use super::super::test_steps::{last_step, project};
    let (mut app, ctx, n) = two_projects();
    let schematic = |prj: &Project| prj.pages.iter().find(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap().clone();
    let page = schematic(&app.session.prj);
    let (before, rev) = (project(target(&mut app, n)), target(&mut app, n).history.rev);
    app.copy_pages_to(&ctx, &[page.id], n);
    let t = target(&mut app, n);
    assert_eq!((t.history.rev, last_step(t)), (rev + 1, "copy_pages_from_project".to_string()));
    let after = project(t);
    t.undo();
    assert_eq!(project(t), before);
    t.redo();
    assert_eq!(project(t), after);

    let one: BTreeSet<u64> = [page.symbols[0].id].into();
    let rev = t.history.rev;
    app.copy_objects_to(&ctx, page.id, &one, n);
    let t = target(&mut app, n);
    assert_eq!((t.history.rev, last_step(t)), (rev + 1, "copy_objects_to_project".to_string()));
    t.undo();
    assert_eq!(project(t), after);
    t.redo();

    // Nothing chosen: refused, the other project stays as it is.
    let (now, rev, writes) = (project(target(&mut app, n)), target(&mut app, n).history.rev, target(&mut app, n).prj.writes());
    app.copy_pages_to(&ctx, &[], n);
    app.copy_objects_to(&ctx, page.id, &BTreeSet::new(), n);
    let t = target(&mut app, n);
    assert_eq!((project(t), t.history.rev, t.prj.writes()), (now, rev, writes));
    assert!(last_note(&app).1, "the refusal is told");
}
