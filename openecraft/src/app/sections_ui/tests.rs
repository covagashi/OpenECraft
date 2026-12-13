use super::*;
// uses of the module
use crate::session::Session;

fn snapshot(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// The demo with two sections at the top level, A (with the first page) and B, and a subsection C in A.
fn with_sections() -> (Session, [u64; 3]) {
    let mut prj = openecraft_core::sample::demo_project();
    let a = sections::add(&mut prj, 0, "A");
    let b = sections::add(&mut prj, 0, "B");
    let c = sections::add(&mut prj, a, "C");
    sections::move_page(&mut prj, 0, a).unwrap();
    (Session::new(prj, None), [a, b, c])
}

/// Runs `f`, checks that it made one undo step named `command` whose undo and redo are exact, and gives its answer.
fn section_named_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let (before, rev) = (snapshot(session), session.history.rev);
    let r = f(session);
    let after = snapshot(session);
    assert_ne!(after, before, "{command} changed the project");
    assert_eq!(session.history.rev, rev + 1, "{command}: one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, command);
    session.undo();
    assert_eq!(snapshot(session), before, "{command}: undo");
    session.redo();
    assert_eq!(snapshot(session), after, "{command}: redo");
    r
}

#[test]
fn every_section_action_is_one_named_step_with_exact_undo_and_redo() {
    let (mut session, [a, b, c]) = with_sections();
    let pages = session.prj.pages.len();
    let made = section_named_step(&mut session, "add_page_in_section", |s| section_step(s, &SectionAction::NewPage(b)).unwrap());
    let at = made.page.unwrap();
    assert_eq!((session.prj.pages.len(), session.prj.pages[at].section), (pages + 1, b));
    let made = section_named_step(&mut session, "add_subsection", |s| section_step(s, &SectionAction::NewSubsection(b)).unwrap());
    assert_eq!(sections::get(&session.prj, made.section.unwrap()).unwrap().parent, b);
    section_named_step(&mut session, "move_section", |s| section_step(s, &SectionAction::Move(b, true)).unwrap());
    assert_eq!(sections::children(&session.prj, 0), [b, a]);
    section_named_step(&mut session, "number_section", |s| section_step(s, &SectionAction::Number(b, "7".into())).unwrap());
    assert_eq!(sections::get(&session.prj, b).unwrap().number, "7");
    section_named_step(&mut session, "set_section_parent", |s| section_step(s, &SectionAction::Parent(c, b)).unwrap());
    assert_eq!(sections::get(&session.prj, c).unwrap().parent, b);
    section_named_step(&mut session, "move_section", |s| section_step(s, &SectionAction::MoveSectionTo(c, a, None)).unwrap());
    assert_eq!(sections::get(&session.prj, c).unwrap().parent, a);
    let top = session.prj.pages.iter().position(|p| p.section == 0).unwrap();
    section_named_step(&mut session, "move_page_to_section", |s| section_step(s, &SectionAction::MovePage(top, a)).unwrap());
    assert!(session.prj.pages.iter().filter(|p| p.section == a).count() >= 2);
    let page = session.prj.pages.iter().position(|p| p.section == a).unwrap();
    section_named_step(&mut session, "move_page_to_section", |s| section_step(s, &SectionAction::MovePageTo(page, b, None)).unwrap());
    section_named_step(&mut session, "set_section_separator", |s| section_step(s, &SectionAction::Separator(String::new())).unwrap());
    assert_eq!(sections::prefix(&session.prj, b), "7");
    assert!(section_step(&mut session, &SectionAction::Separator("x".into())).is_err());
    section_named_step(&mut session, "remove_section", |s| section_step(s, &SectionAction::Delete(c)).unwrap());
    assert!(sections::get(&session.prj, c).is_none());
    let made = section_named_step(&mut session, "new_section", |s| new_section_step(s, 0).unwrap());
    let (page, id) = (made.page.unwrap(), made.section.unwrap());
    assert_eq!(session.prj.pages[page].section, id);
}

#[test]
fn a_refused_action_changes_nothing_and_makes_no_step() {
    let (mut session, [a, b, c]) = with_sections();
    let (before, rev, writes) = (snapshot(&session), session.history.rev, session.prj.writes());
    for action in [
        SectionAction::Number(b, "".into()),
        SectionAction::Number(b, "1.2".into()),
        SectionAction::Number(b, sections::get(&session.prj, a).unwrap().number.clone()),
        SectionAction::Parent(a, c),
        SectionAction::MoveSectionTo(a, c, None),
    ] {
        assert!(section_step(&mut session, &action).is_err());
    }
    assert!(section_step(&mut session, &SectionAction::Properties(a)).is_ok());
    assert_eq!((snapshot(&session), session.history.rev, session.prj.writes()), (before, rev, writes));
}

#[test]
fn a_section_or_page_that_is_gone_is_refused() {
    let (mut session, [a, ..]) = with_sections();
    let (before, rev, writes) = (snapshot(&session), session.history.rev, session.prj.writes());
    let pages = session.prj.pages.len();
    let gone = 9_999_999;
    for action in [
        SectionAction::NewPage(gone),
        SectionAction::NewSubsection(gone),
        SectionAction::Move(gone, true),
        SectionAction::Delete(gone),
        SectionAction::Number(gone, "5".into()),
        SectionAction::Parent(a, gone),
        SectionAction::MoveSectionTo(gone, 0, None),
        SectionAction::MovePage(0, gone),
    ] {
        assert_eq!(section_step(&mut session, &action), Err("No such section".to_string()));
    }
    for action in [SectionAction::MovePage(pages, a), SectionAction::MovePageTo(pages, a, None), SectionAction::MovePageTo(0, a, Some(pages + 1))] {
        assert_eq!(section_step(&mut session, &action), Err("No such page".to_string()));
    }
    assert_eq!((snapshot(&session), session.history.rev, session.prj.writes()), (before, rev, writes));
}

#[test]
fn typing_a_description_is_one_step_when_it_is_committed() {
    let (mut session, [a, ..]) = with_sections();
    let (before, rev) = (snapshot(&session), session.history.rev);
    for text in ["F", "Fe", "Feeders"] {
        open_section_description(&mut session, a, text.into()).unwrap();
    }
    assert_eq!(session.history.rev, rev, "open while typing");
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(sections::get(&session.prj, a).unwrap().description, "Feeders");
    let after = snapshot(&session);
    session.undo();
    assert_eq!(snapshot(&session), before);
    session.redo();
    assert_eq!(snapshot(&session), after);
    // The same text again writes nothing; a section that is gone is refused.
    let writes = session.prj.writes();
    open_section_description(&mut session, a, "Feeders".into()).unwrap();
    assert!(open_section_description(&mut session, 9_999_999, "x".into()).is_err());
    assert_eq!(session.prj.writes(), writes);
}

#[test]
fn the_section_properties_draw_twice_without_writing() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let (session, [a, ..]) = with_sections();
    app.replace_project(Project::clone(&session.prj), None);
    app.section_props = Some(a);
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 700.))), ..Default::default() };
        ctx.run_ui(input, |ui| app.section_properties_window(ui.ctx())).drop_without_applying_deltas();
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes));
    assert_eq!(app.section_props, Some(a));
}

#[test]
fn a_new_section_without_a_page_to_go_beside_is_one_at_the_top_level() {
    let mut session = Session::new(Project::default(), None);
    let made = section_named_step(&mut session, "new_section", |s| new_section_step(s, 0).unwrap());
    let id = made.section.unwrap();
    assert_eq!(sections::get(&session.prj, id).unwrap().parent, 0);
    assert_eq!(session.prj.pages[made.page.unwrap()].section, id);
}

#[test]
fn undoing_a_new_section_from_the_ribbon_keeps_the_current_page_inside_the_project() {
    // Issue 785: the demo, New section, Undo: the new page was the current one, one past the last after the undo.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    let pages = app.session.prj.pages.len();
    app.new_section(&ctx);
    assert_eq!((app.session.prj.pages.len(), app.session.page), (pages + 1, pages), "the new page is shown");
    app.run(&ctx, Cmd::Undo);
    assert_eq!(app.session.prj.pages.len(), pages);
    assert!(app.session.page < pages);
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 700.))), ..Default::default() };
    ctx.run_ui(input, |ui| app.section_properties_window(ui.ctx())).drop_without_applying_deltas();
    assert_eq!(app.section_props, None, "the properties of the section that is gone close");
    app.run(&ctx, Cmd::Redo);
    assert_eq!(app.session.prj.pages.len(), pages + 1);
}
