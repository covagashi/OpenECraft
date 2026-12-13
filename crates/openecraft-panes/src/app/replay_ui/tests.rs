use super::*;
use openecraft_core::engine::journal::Line;
use openecraft_core::engine::{ClientId, Op, Origin, PropRef, Txn, TypedOp, Value, PROJECT};
use openecraft_core::model::Project;
use openecraft_core::store::{journal, layout, ProjectFolder};
use std::path::PathBuf;

/// A project folder whose journal holds, from a program that ended before its fold, a
/// rename of page 0 from a name it no longer has and of page 1 as it is, and a change of a
/// page that is gone; returns the folder and the session that opened it.
fn opened_with_conflicts(tag: &str) -> (PathBuf, Session) {
    let dir = std::env::temp_dir().join(format!("openecraft-panes-replay-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &openecraft_core::sample::demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let prj = ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    let rename = |object: u64, before: &str, after: &str| TypedOp::SetProp { object, page: PROJECT, prop: PropRef::PageName, before: Value::Text(before.into()), after: Value::Text(after.into()) };
    let ops = vec![
        rename(prj.pages[0].id, "Before", "Ours 0"),
        rename(prj.pages[1].id, "Before", "Ours 1"),
        rename(999_999, "Before", "Gone"),
    ];
    let txn = Txn::new(ClientId(1), Origin::Editor, "rename_page", 0, ops.into_iter().map(Op::Typed).collect());
    let folder = manifest.parent().unwrap();
    std::fs::create_dir_all(folder.join(journal::DIR)).unwrap();
    std::fs::write(folder.join(journal::DIR).join("1-2026-12-03-dead.jsonl"), Line::at(5, 1, "dead", &txn, 0).to_json()).unwrap();
    let mut s = Session::new(Project::default(), None);
    s.replace(prj, Some(manifest.display().to_string()), None);
    (dir, s)
}

fn en<R>(f: impl FnOnce() -> R) -> R {
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, f)
}

#[test]
fn the_dialog_opens_once_for_the_conflicts_of_an_opening() {
    let (_dir, s) = opened_with_conflicts("notice");
    assert_eq!(s.replay_conflicts().len(), 3);
    let mut st = ReplayUi::default();
    assert!(st.notice(&s) && st.open);
    st.open = false;
    assert!(!st.notice(&s), "closed with Later: the command opens it again");
    assert!(!st.open);
    assert!(!ReplayUi::default().notice(&Session::new(Project::default(), None)), "no conflicts: no dialog");
}

#[test]
fn rows_show_both_values_and_a_row_without_an_op_cannot_take_the_journals() {
    let (_dir, s) = opened_with_conflicts("rows");
    let rows = en(|| rows(&s));
    assert_eq!(rows.len(), 3);
    assert_eq!((rows[0].journal.as_str(), rows[0].takes, rows[0].reason), ("Ours 0", true, None));
    assert_eq!(rows[0].files, s.prj.pages[0].name);
    assert!(rows[0].subject.starts_with("Page "), "{}", rows[0].subject);
    assert_eq!((rows[2].files.as_str(), rows[2].journal.as_str(), rows[2].takes), ("(none)", "Gone", false));
    assert!(rows[2].reason.is_some());
    let long = "x".repeat(200);
    assert_eq!(shown(Some(&long)).chars().count(), MAX_CHARS);
}

#[test]
fn all_picks_only_the_rows_that_can_take_the_journals_value() {
    let (_dir, s) = opened_with_conflicts("all");
    let mut st = ReplayUi::default();
    st.notice(&s);
    assert!(st.picked.is_empty(), "the files' values are kept unless the user picks");
    st.select_all(&s);
    assert_eq!(st.picked, BTreeSet::from([0, 1]));
    st.pick(&s, 2, true);
    assert_eq!(st.picked.len(), 2, "a row without an op cannot be picked");
    st.pick(&s, 0, false);
    assert_eq!(st.picked, BTreeSet::from([1]));
    st.select_none();
    assert!(st.picked.is_empty());
}

#[test]
fn apply_takes_the_picked_values_as_one_undo_step_and_closes() {
    let (_dir, mut s) = opened_with_conflicts("apply");
    let kept = s.prj.pages[0].name.clone();
    let mut st = ReplayUi::default();
    st.notice(&s);
    st.pick(&s, 1, true);
    let rev = s.history.rev;
    let msg = en(|| st.apply(&mut s)).unwrap();
    assert!(msg.contains('1'), "{msg}");
    assert_eq!((s.prj.pages[0].name.as_str(), s.prj.pages[1].name.as_str()), (kept.as_str(), "Ours 1"));
    assert_eq!(s.history.rev, rev + 1, "one undo step");
    assert_eq!(s.history.log().entries().last().unwrap().txn.command, "replay_conflicts");
    assert!(s.replay_conflicts().is_empty() && !st.open && st.picked.is_empty());
    assert!(!st.notice(&s));
}

#[test]
fn apply_with_nothing_picked_keeps_the_files_values() {
    let (_dir, mut s) = opened_with_conflicts("keep");
    let before = s.prj.clone();
    let mut st = ReplayUi::default();
    st.notice(&s);
    en(|| st.apply(&mut s)).unwrap();
    assert!(s.prj == before && s.replay_conflicts().is_empty() && !st.open);
}

#[test]
fn a_row_the_user_changed_since_cannot_take_the_journals_value_and_says_why() {
    let (_dir, mut s) = opened_with_conflicts("edited");
    let op = TypedOp::set(&s.prj, s.prj.pages[1].id, PropRef::PageName, Value::Text("X".into())).unwrap();
    s.edit_ops(Origin::Editor, "rename_page", vec![Op::Typed(op)]).unwrap();
    let mut st = ReplayUi::default();
    st.notice(&s);
    let rows = en(|| rows(&s));
    assert_eq!((rows[1].files.as_str(), rows[1].takes), ("X", false));
    assert!(rows[1].reason.is_some());
    st.select_all(&s);
    assert_eq!(st.picked, BTreeSet::from([0]), "All picks only what still fits");
    en(|| st.apply(&mut s)).unwrap();
    assert_eq!((s.prj.pages[0].name.as_str(), s.prj.pages[1].name.as_str()), ("Ours 0", "X"));
}

#[test]
fn rows_are_built_again_only_when_the_project_or_the_list_changes() {
    let (_dir, mut s) = opened_with_conflicts("cache");
    let mut st = ReplayUi::default();
    st.notice(&s);
    st.rows(&s);
    st.rows(&s);
    assert_eq!(st.builds, 1);
    let op = TypedOp::set(&s.prj, s.prj.pages[2].id, PropRef::PageName, Value::Text("Y".into())).unwrap();
    s.edit_ops(Origin::Editor, "rename_page", vec![Op::Typed(op)]).unwrap();
    st.rows(&s);
    assert_eq!(st.builds, 2);
}

#[test]
fn the_whole_value_on_hover_is_capped() {
    let long = "x".repeat(10 * MAX_HOVER);
    assert_eq!(hover(Some(&long)).map(|h| h.chars().count()), Some(MAX_HOVER));
    assert_eq!(hover(Some("short")), None, "a value shown whole needs no hover");
}

#[test]
fn rows_follow_an_undo_while_the_dialog_is_open() {
    let (_dir, mut s) = opened_with_conflicts("undo");
    let kept = s.prj.pages[1].name.clone();
    let mut st = ReplayUi::default();
    st.notice(&s);
    let op = TypedOp::set(&s.prj, s.prj.pages[1].id, PropRef::PageName, Value::Text("X".into())).unwrap();
    s.edit_ops(Origin::Editor, "rename_page", vec![Op::Typed(op)]).unwrap();
    assert_eq!({ let r = st.rows(&s)[1].clone(); (r.files, r.takes) }, ("X".to_string(), false));
    s.undo();
    assert_eq!({ let r = st.rows(&s)[1].clone(); (r.files, r.takes) }, (kept, true), "undo brings the files' value back");
    st.pick(&s, 1, true);
    assert_eq!(st.picked, BTreeSet::from([1]));
    s.redo();
    assert!(!st.rows(&s)[1].takes);
    assert!(st.picked.is_empty(), "a pick that no longer fits after redo is dropped");
}

#[test]
fn rows_follow_the_language() {
    let (_dir, s) = opened_with_conflicts("lang");
    let mut st = ReplayUi::default();
    st.notice(&s);
    let english = en(|| st.rows(&s)[0].subject.clone());
    let german = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || st.rows(&s)[0].subject.clone());
    assert!(english.starts_with("Page ") && german.starts_with("Seite "), "{english} / {german}");
}

#[test]
fn a_row_that_cannot_take_the_journals_value_shows_why_and_the_whole_value() {
    let long = "y".repeat(3 * MAX_CHARS);
    let row = Row { index: 0, subject: String::new(), property: String::new(), files: shown(None), journal: shown(Some(&long)), files_full: None, journal_full: hover(Some(&long)), takes: false, reason: Some("why") };
    let text = journal_hover(&row).unwrap();
    assert!(text.starts_with("why") && text.contains(&long), "{text}");
    let short = Row { journal_full: None, ..row.clone() };
    assert_eq!(journal_hover(&short).as_deref(), Some("why"));
    let takes = Row { takes: true, reason: None, ..row };
    assert_eq!(journal_hover(&takes), Some(long));
}

#[test]
fn later_says_the_conflicts_wait_only_while_the_project_stays_open() {
    // The first fold writes the replayed project and drops the journal's segments: the undecided conflicts live in memory.
    assert!(LATER.contains("while the project stays open"), "{LATER}");
}
