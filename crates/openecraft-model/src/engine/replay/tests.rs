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
    let page = Page { id: PAGE, symbols: vec![symbol(11, 10.0), symbol(12, 20.0), symbol(13, 30.0)], texts: vec![text(17, "Pump", 3.5)], ..Default::default() };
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
fn an_object_placed_elsewhere_meanwhile_is_a_conflict_with_the_op_that_takes_it_to_the_lines_place() {
    // The line puts 13 first; the project moved it to the middle meanwhile.
    let mut p = project();
    let s = p.pages[0].symbols.remove(2);
    p.pages[0].symbols.insert(1, s);
    let report = replay_all(&mut p, &[line(1, vec![TypedOp::Reorder { object: 13, parent: PAGE, from: 2, to: 0 }])]);
    assert_eq!(p.pages[0].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), [11, 13, 12], "the project keeps its own");
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), [13, 11, 12]);
    // The line moves 11 to another page; the project moved it to a third one meanwhile.
    let mut p = project();
    p.pages.extend([Page { id: 200, ..Default::default() }, Page { id: 300, ..Default::default() }]);
    let s = p.pages[0].symbols.remove(0);
    p.pages[2].symbols.push(s);
    let moved = TypedOp::Move { object: 11, from: Place { parent: PAGE, index: 0 }, to: Place { parent: 200, index: 0 } };
    let report = replay_all(&mut p, &[line(1, vec![moved])]);
    assert_eq!(report.conflicts.len(), 1);
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!((p.pages[1].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), p.pages[2].symbols.len()), (vec![11], 0));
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
fn a_move_or_reorder_to_a_place_that_is_not_there_is_a_conflict_without_an_op() {
    // The line moves 11 to the fourth place of page 200, which holds one symbol; 11 is on page 300 meanwhile.
    let mut p = project();
    p.pages.extend([Page { id: 200, symbols: vec![symbol(21, 0.0)], ..Default::default() }, Page { id: 300, ..Default::default() }]);
    let s = p.pages[0].symbols.remove(0);
    p.pages[2].symbols.push(s);
    let moved = TypedOp::Move { object: 11, from: Place { parent: PAGE, index: 0 }, to: Place { parent: 200, index: 3 } };
    let report = replay_all(&mut p, &[line(1, vec![moved])]);
    assert_eq!(report.conflicts.len(), 1);
    assert!(report.conflicts[0].ours.is_none(), "no op that cannot be put");
    // The line moves 11 to a page that is gone.
    let gone = TypedOp::Move { object: 11, from: Place { parent: PAGE, index: 0 }, to: Place { parent: 400, index: 0 } };
    let report = replay_all(&mut p, &[line(2, vec![gone])]);
    assert!(report.conflicts[0].ours.is_none());
    // The line reorders 13 to the fifth place of a list of three.
    let mut p = project();
    let s = p.pages[0].symbols.remove(2);
    p.pages[0].symbols.insert(1, s);
    let report = replay_all(&mut p, &[line(3, vec![TypedOp::Reorder { object: 13, parent: PAGE, from: 2, to: 4 }])]);
    assert!(report.conflicts[0].ours.is_none());
    assert_eq!(p.pages[0].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), [11, 13, 12], "the project is as it was");
}

#[test]
fn a_create_past_the_end_of_a_shorter_list_is_a_conflict_with_the_create_at_its_end() {
    let mut p = project();
    let created = TypedOp::Create { at: Place { parent: PAGE, index: 5 }, object: Object::Symbol(Box::new(symbol(14, 40.0))) };
    let report = replay_all(&mut p, &[line(1, vec![created])]);
    assert_eq!(p.pages[0].symbols.len(), 3, "the project keeps its own");
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), [11, 12, 13, 14]);
}

#[test]
fn replayed_as_theirs_a_conflict_takes_the_lines_value_before_the_next_op_of_the_line() {
    // The line: 13 first, then 12 second (11, 12, 13 -> 13, 11, 12 -> 13, 12, 11); the project has 11, 13, 12.
    let mut p = project();
    let s = p.pages[0].symbols.remove(2);
    p.pages[0].symbols.insert(1, s);
    let ops = vec![TypedOp::Reorder { object: 13, parent: PAGE, from: 2, to: 0 }, TypedOp::Reorder { object: 12, parent: PAGE, from: 2, to: 1 }];
    let mut report = Report::default();
    replay_theirs(&mut p, &line(1, ops), &mut report);
    assert_eq!(p.pages[0].symbols.iter().map(|s| s.id).collect::<Vec<_>>(), [13, 12, 11]);
    assert!(report.changed());
}

#[test]
fn a_conflict_gives_the_files_value_and_the_journals_value_of_its_property() {
    use serde_json::json;
    // A property of its own: the values as they are.
    let mut p = project();
    let rename = TypedOp::SetProp { object: PAGE, page: PROJECT, prop: PropRef::PageName, before: Value::Text("1".into()), after: Value::Text("Ours".into()) };
    p.pages[0].name = "Theirs".into();
    let report = replay_all(&mut p, &[line(1, vec![rename])]);
    assert_eq!(report.conflicts[0].values(&p), (Some(json!("Theirs")), Some(json!("Ours"))));
    // An object changed whole: the values of the paths that differ.
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].texts[0].text = "Pump 2".into();
    ours.pages[0].texts[0].size = 4.0;
    let mut p = before.clone();
    p.pages[0].texts[0].text = "Valve".into();
    let report = replay_all(&mut p, &[line_between(1, &before, &ours)]);
    assert_eq!(report.conflicts[0].values(&p), (Some(json!("Valve")), Some(json!("Pump 2"))));
    // An object another program deleted: no value of the files, and no op to take the journal's.
    let mut ours = before.clone();
    ours.pages[0].symbols[2].pos = P { x: 31.0, y: 0.0 };
    let mut p = before.clone();
    p.pages[0].symbols.pop();
    let report = replay_all(&mut p, &[line_between(1, &before, &ours)]);
    let (files, journal) = report.conflicts[0].values(&p);
    assert!(files.is_none() && report.conflicts[0].ours.is_none());
    assert_eq!(journal.and_then(|j| j.pointer("/x").cloned()), Some(json!(31.0)));
    // A delete of an object changed meanwhile: the journal's value is none.
    let mut p = project();
    let deleted = TypedOp::delete(&p, 17).unwrap();
    p.pages[0].texts[0].text = "Valve".into();
    let report = replay_all(&mut p, &[line(1, vec![deleted])]);
    let (files, journal) = report.conflicts[0].values(&p);
    assert!(files.is_some() && journal.is_none(), "{files:?} {journal:?}");
}

#[test]
fn settled_conflicts_are_one_per_property_with_ops_over_the_project_after_the_replay() {
    // Two lines rename the page, a pull renamed it otherwise: one conflict, the last line's value.
    let mut p = project();
    let rename = |before: &str, after: &str| TypedOp::SetProp { object: PAGE, page: PROJECT, prop: PropRef::PageName, before: Value::Text(before.into()), after: Value::Text(after.into()) };
    p.pages[0].name = "T".into();
    let mut report = replay_all(&mut p, &[line(1, vec![rename("", "A")]), line(2, vec![rename("A", "B")])]);
    report.settle(&p);
    assert_eq!(report.conflicts.len(), 1, "{:?}", report.conflicts);
    assert_eq!(report.conflicts[0].seq, 2);
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p.clone()).unwrap();
    // A line conflicts on the text, a later one changes the size of the same text: the op of the first fits the project after both.
    let before = project();
    let mut first = before.clone();
    first.pages[0].texts[0].text = "A".into();
    let mut second = first.clone();
    second.pages[0].texts[0].size = 4.0;
    let mut p = before.clone();
    p.pages[0].texts[0].text = "Valve".into();
    let mut report = replay_all(&mut p, &[line_between(1, &before, &first), line_between(2, &first, &second)]);
    assert_eq!(p.pages[0].texts[0], text(17, "Valve", 4.0));
    report.settle(&p);
    assert_eq!(report.conflicts.len(), 1);
    let mut taken = p.clone();
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut taken).unwrap();
    assert_eq!(taken.pages[0].texts[0], text(17, "A", 4.0));
}

#[test]
fn a_conflict_taken_after_another_of_its_object_is_built_over_the_project_then() {
    let before = project();
    let mut first = before.clone();
    first.pages[0].texts[0].text = "A".into();
    let mut second = first.clone();
    second.pages[0].texts[0].size = 4.0;
    let mut p = before.clone();
    p.pages[0].texts[0].text = "Valve".into();
    p.pages[0].texts[0].size = 5.0;
    let mut report = replay_all(&mut p, &[line_between(1, &before, &first), line_between(2, &first, &second)]);
    report.settle(&p);
    assert_eq!(report.conflicts.len(), 2, "{:?}", report.conflicts);
    let mut taken = p.clone();
    for c in &report.conflicts {
        assert!(matches!(c.take(&mut taken), Retaken::Put(_)));
    }
    assert_eq!(taken.pages[0].texts[0], text(17, "A", 4.0));
    assert!(matches!(report.conflicts[0].take(&mut taken), Retaken::Already));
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
