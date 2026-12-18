use super::*;
use crate::engine::object::{Object, Place, PropRef, Value, PROJECT};
use crate::engine::{diff, ClientId, FieldValue, Origin, Txn};
use crate::geom::P;
use crate::model::{Page, SymbolInst, TextItem};

const PAGE: u64 = 100;

fn line(seq: u64, ops: Vec<TypedOp>) -> Line {
    let txn = Txn::new(ClientId(1), Origin::Editor, "test", 0, ops.into_iter().map(Op::Typed).collect());
    Line::at(seq, 1, "a1b2", &txn, 0)
}

fn symbol(id: u64, x: f32) -> SymbolInst {
    SymbolInst { id, pos: P { x, y: 0.0 }, ..Default::default() }
}

fn text(id: u64, text: &str, size: f32) -> TextItem {
    TextItem { id, text: text.into(), size, ..Default::default() }
}

fn project() -> Project {
    let mut page = Page::default();
    page.id = PAGE;
    page.symbols = vec![symbol(11, 10.0), symbol(12, 20.0), symbol(13, 30.0)];
    page.texts = vec![text(17, "Pump", 3.5)];
    Project { pages: vec![page], ..Default::default() }
}

/// Replays `lines` over `p` and gives the report.
fn replay_all(p: &mut Project, lines: &[Line]) -> Report {
    let mut report = Report::default();
    lines.iter().for_each(|l| replay(p, l, &mut report));
    report
}

/// The line of the ops that make `after` of `before` (as the engine records an edit).
fn line_between(seq: u64, before: &Project, after: &Project) -> Line {
    line(seq, diff(before, after))
}

#[test]
fn a_line_replayed_twice_gives_the_same_project() {
    let before = project();
    let mut after = before.clone();
    after.pages[0].symbols[1].pos = P { x: 25.0, y: 5.0 };
    after.pages[0].texts[0].text = "Pump 2".into();
    let line = line_between(1, &before, &after);
    let mut p = before.clone();
    let first = replay_all(&mut p, std::slice::from_ref(&line));
    assert_eq!(p, after);
    assert_eq!((first.applied, first.already, first.conflicts.len()), (2, 0, 0));
    let again = replay_all(&mut p, &[line]);
    assert_eq!(p, after, "the second replay changes nothing");
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 2, 0));
    assert!(!again.changed());
}

#[test]
fn a_create_delete_and_reorder_replayed_twice_give_the_same_project() {
    let before = project();
    let created = TypedOp::Create { at: Place { parent: PAGE, index: 3 }, object: Object::Symbol(Box::new(symbol(14, 40.0))) };
    let deleted = TypedOp::Delete { at: Place { parent: PAGE, index: 0 }, object: Object::Symbol(Box::new(symbol(11, 10.0))) };
    // After the delete: 12, 13, 14; 14 to the front.
    let reordered = TypedOp::Reorder { object: 14, parent: PAGE, from: 2, to: 0 };
    let lines = [line(1, vec![created]), line(2, vec![deleted]), line(3, vec![reordered])];
    let mut p = before.clone();
    let first = replay_all(&mut p, &lines);
    let ids: Vec<u64> = p.pages[0].symbols.iter().map(|s| s.id).collect();
    assert_eq!(ids, [14, 12, 13]);
    assert_eq!(first.applied, 3);
    let once = p.clone();
    let again = replay_all(&mut p, &lines);
    assert_eq!(p, once);
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 3, 0));
}

#[test]
fn a_page_created_with_its_objects_is_applied_once() {
    let before = Project::default();
    let mut after = before.clone();
    after.pages.push(project().pages.remove(0));
    let line = line_between(1, &before, &after);
    let mut p = before;
    replay_all(&mut p, std::slice::from_ref(&line));
    replay_all(&mut p, &[line]);
    assert_eq!(p, after);
}

#[test]
fn a_property_changed_by_both_is_a_conflict_and_keeps_the_project_value() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].symbols[0].pos = P { x: 11.0, y: 0.0 };
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    // Another program moved the same symbol elsewhere.
    p.pages[0].symbols[0].pos = P { x: 50.0, y: 0.0 };
    let theirs = p.clone();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(p, theirs, "the files' value stays");
    assert_eq!(report.conflicts.len(), 1);
    let conflict = &report.conflicts[0];
    assert_eq!((conflict.seq, conflict.target.as_str(), conflict.property.as_str()), (1, "11", "SymbolPos"));
    // The user takes the line's value.
    conflict.ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].symbols[0].pos, P { x: 11.0, y: 0.0 });
}

#[test]
fn different_properties_of_an_object_are_merged() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].texts[0].text = "Pump 2".into();
    let line = line_between(1, &before, &ours);
    assert!(matches!(&line.ops[..], [LineOp::Typed(TypedOp::Update { .. })]), "{:?}", line.ops);
    let mut p = before.clone();
    p.pages[0].texts[0].size = 5.0;
    let report = replay_all(&mut p, std::slice::from_ref(&line));
    assert_eq!((report.merged, report.conflicts.len()), (1, 0), "{:?}", report.conflicts);
    assert_eq!(p.pages[0].texts[0], text(17, "Pump 2", 5.0));
    // Replayed again: applied already.
    let again = replay_all(&mut p, &[line]);
    assert_eq!((again.already, again.merged), (1, 0));
}

#[test]
fn the_same_property_of_an_object_is_a_conflict_with_the_line_value_to_take() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].texts[0].text = "Pump 2".into();
    ours.pages[0].texts[0].size = 4.0;
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    p.pages[0].texts[0].text = "Valve".into();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(p.pages[0].texts[0], text(17, "Valve", 3.5), "nothing of a conflicting op is put");
    assert_eq!(report.conflicts[0].property, "/text/text", "the kind of the object, then the property");
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].texts[0], text(17, "Pump 2", 4.0));
}

#[test]
fn an_object_another_program_deleted_is_a_conflict_without_an_op() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].symbols[2].pos = P { x: 31.0, y: 0.0 };
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    p.pages[0].symbols.pop();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(report.conflicts.len(), 1);
    assert!(report.conflicts[0].ours.is_none());
}

#[test]
fn a_setting_is_merged_by_its_properties() {
    let mut before = project();
    before.pages[0].name = "1".into();
    let rename = TypedOp::SetProp { object: PAGE, page: PROJECT, prop: PropRef::PageName, before: Value::Text("1".into()), after: Value::Text("2".into()) };
    let colors = TypedOp::set_field(FieldValue::wire_colors(false), FieldValue::wire_colors(true));
    let mut p = before.clone();
    let report = replay_all(&mut p, &[line(1, vec![rename, colors])]);
    assert_eq!((report.applied, p.pages[0].name.as_str(), p.wire_colors), (2, "2", true));
}

#[test]
fn whole_fields_without_values_are_counted_lost() {
    let mut l = line(1, Vec::new());
    l.ops = vec![LineOp::Fields(vec!["pages".into()]), LineOp::ReplaceProject];
    let mut p = project();
    let report = replay_all(&mut p, &[l]);
    assert_eq!((report.lost, report.applied), (1, 0));
    assert_eq!(p, project());
}

#[test]
fn merge_takes_the_change_of_each_side() {
    let base = text(7, "a", 1.0);
    assert_eq!(merge(&base, &text(7, "b", 1.0), &text(7, "a", 2.0)), Ok(text(7, "b", 2.0)));
    assert_eq!(merge(&base, &text(7, "b", 1.0), &text(7, "b", 2.0)), Ok(text(7, "b", 2.0)), "the same change on both sides");
    let Err((paths, ours)) = merge(&base, &text(7, "b", 1.0), &text(7, "c", 2.0)) else { panic!("a conflict") };
    assert_eq!(paths, ["/text"]);
    assert_eq!(ours, Some(text(7, "b", 2.0)));
}

#[test]
fn a_counter_is_raised_once_and_never_taken_back() {
    let allocate = |before, after| TypedOp::Allocate { group: "device".into(), scope: "K".into(), value: "-K3".into(), before, after };
    let counter = |p: &Project| p.numbering.counter("device", "K");
    let mut p = project();
    p.numbering.set_counter("device", "K", Some(2));
    let first = replay_all(&mut p, &[line(1, vec![allocate(Some(2), Some(3))])]);
    assert_eq!((counter(&p), first.applied), (Some(3), 1));
    let again = replay_all(&mut p, &[line(1, vec![allocate(Some(2), Some(3))])]);
    assert_eq!((counter(&p), again.already), (Some(3), 1), "replayed twice: raised once");
    // The files gave further numbers meanwhile: the counter stays where they left it.
    p.numbering.set_counter("device", "K", Some(5));
    let past = replay_all(&mut p, &[line(2, vec![allocate(Some(3), Some(4))])]);
    assert_eq!((counter(&p), past.already, past.conflicts.len()), (Some(5), 1, 0));
    // Behind the line's value: raised to it, from where the files have it.
    p.numbering.set_counter("device", "K", Some(1));
    let behind = replay_all(&mut p, &[line(3, vec![allocate(Some(3), Some(4))])]);
    assert_eq!((counter(&p), behind.merged), (Some(4), 1));
}
