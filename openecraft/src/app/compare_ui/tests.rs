use super::*;
// uses of the module
use crate::session::Session;
use openecraft_core::compare::Item;
use openecraft_core::model::Project;
use openecraft_i18n::tr_fmt;

fn frame(session: &mut Session, st: &mut CompareUi) -> CompareOut {
    let ctx = egui::Context::default();
    let mut out = CompareOut::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = compare_pane(session, st, "tester", ui);
    })
    .drop_without_applying_deltas();
    out
}

#[test]
fn the_pane_diffs_the_session_with_its_source_without_writing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut other = session.prj.clone();
    other.pages.pop();
    let rev = session.history.rev;
    let mut st = CompareUi::default();
    assert_eq!(frame(&mut session, &mut st), CompareOut::default());
    assert!(st.diffs.is_empty());
    st.set_source("other".into(), other);
    assert_eq!(frame(&mut session, &mut st), CompareOut::default());
    assert!(!st.diffs.is_empty());
    assert_eq!(st.diff_rev, rev);
    assert_eq!(session.history.rev, rev);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// Runs `f`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let (before, rev) = (project(session), session.history.rev);
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

fn add(name: &str) -> Step {
    Step::AddBaseline { name: name.into(), date: "2026-12-07".into(), author: "tester".into(), description: "first".into() }
}

#[test]
fn drawing_twice_writes_nothing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut other = session.prj.clone();
    other.pages.pop();
    let (rev, before) = (session.history.rev, project(&session));
    let mut st = CompareUi::default();
    st.set_source("other".into(), other);
    frame(&mut session, &mut st);
    st.checked.insert(st.diffs[0].item.clone());
    frame(&mut session, &mut st);
    frame(&mut session, &mut st);
    assert_eq!((session.history.rev, session.prj.writes()), (rev, 0));
    assert_eq!(project(&session), before);
}

#[test]
fn a_baseline_is_created_and_deleted_in_one_step_each() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = CompareUi { baseline_name: "B1".into(), baseline_description: "first".into(), ..Default::default() };
    let notice = one_step(&mut session, |s| compare_step(s, &mut st, add("B1"))).unwrap();
    assert_eq!(notice, Some(tr_fmt!("Baseline {} created", "B1")));
    let b = &session.prj.baselines[0];
    assert_eq!((b.name.as_str(), b.date.as_str(), b.author.as_str(), b.description.as_str()), ("B1", "2026-12-07", "tester", "first"));
    assert!(st.baseline_name.is_empty() && st.baseline_description.is_empty());
    one_step(&mut session, |s| compare_step(s, &mut st, Step::DeleteBaseline(0, "B1".into(), "2026-12-07".into()))).unwrap();
    assert!(session.prj.baselines.is_empty());
}

#[test]
fn a_refused_baseline_step_changes_nothing_and_keeps_the_fields() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = CompareUi::default();
    compare_step(&mut session, &mut st, add("B1")).unwrap();
    (st.baseline_name, st.baseline_description) = (" ".into(), "first".into());
    let (before, rev) = (project(&session), session.history.rev);
    for step in [add(" "), Step::DeleteBaseline(0, "other".into(), "2026-12-07".into()), Step::DeleteBaseline(3, "B1".into(), "2026-12-07".into())] {
        assert!(compare_step(&mut session, &mut st, step).is_err());
        assert_eq!(project(&session), before);
        assert_eq!(session.history.rev, rev, "no step recorded");
    }
    assert_eq!((st.baseline_name.as_str(), st.baseline_description.as_str()), (" ", "first"));
}

#[test]
fn taking_differences_over_is_one_step_with_the_message_of_the_take_over() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut other = session.prj.clone();
    let page = other.pages.pop().unwrap();
    let mut st = CompareUi::default();
    st.set_source("other".into(), other);
    frame(&mut session, &mut st);
    let items: Vec<Item> = st.diffs.iter().map(|d| d.item.clone()).collect();
    assert!(items.contains(&Item::Page(page.id)));
    st.checked.insert(items[0].clone());
    let n = items.len();
    let rev = st.diff_rev;
    let notice = one_step(&mut session, |s| compare_step(s, &mut st, Step::TakeOver(rev, items))).unwrap();
    assert_eq!(notice, Some(tr_fmt!("{} differences taken over", n)));
    assert!(st.checked.is_empty());
    assert!(session.prj.pages.iter().all(|p| p.id != page.id));
}

#[test]
fn a_take_over_of_differences_found_before_another_change_is_refused() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut other = session.prj.clone();
    other.pages.pop();
    let mut st = CompareUi::default();
    st.set_source("other".into(), other);
    frame(&mut session, &mut st);
    let item = st.diffs[0].item.clone();
    st.checked.insert(item.clone());
    let (rev, items) = (st.diff_rev, vec![item]);
    compare_step(&mut session, &mut st, add("B1")).unwrap();
    let (before, now) = (project(&session), session.history.rev);
    assert!(compare_step(&mut session, &mut st, Step::TakeOver(rev, items.clone())).is_err());
    assert_eq!((project(&session), session.history.rev), (before, now));
    assert!(st.checked.contains(&items[0]), "the ticks stay");
    st.source = None;
    let rev = st.diff_rev;
    assert!(compare_step(&mut session, &mut st, Step::TakeOver(rev, items)).is_err());
}

#[test]
fn a_tick_follows_its_difference_and_goes_when_the_difference_does() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut other = session.prj.clone();
    other.pages.pop();
    other.pages.pop();
    let mut st = CompareUi::default();
    st.set_source("other".into(), other);
    frame(&mut session, &mut st);
    let items: Vec<Item> = st.diffs.iter().map(|d| d.item.clone()).filter(|i| matches!(i, Item::Page(_))).collect();
    assert!(items.len() >= 2, "two pages only here");
    // Two rows ticked; then the project changes so that the first difference is gone and the others move up.
    let (gone, kept) = (items[0].clone(), items[1].clone());
    st.checked.insert(gone.clone());
    st.checked.insert(kept.clone());
    let Item::Page(id) = gone else { panic!("a page") };
    openecraft_panes::app::edit_copy(&mut session, "remove_page", |prj| {
        prj.pages.retain(|p| p.id != id);
        Ok(())
    })
    .unwrap();
    frame(&mut session, &mut st);
    assert!(!st.diffs.iter().any(|d| d.item == gone));
    assert_eq!(st.checked.iter().collect::<Vec<_>>(), [&kept], "the tick of the gone difference is dropped, the other stays on its own");
    // A take-over built before the change still names the gone one: refused, nothing taken over.
    let (before, rev) = (project(&session), session.history.rev);
    let rev_now = st.diff_rev;
    assert!(compare_step(&mut session, &mut st, Step::TakeOver(rev_now, vec![gone])).is_err());
    assert_eq!((project(&session), session.history.rev), (before, rev));
}
