#![allow(unused_imports)]
use openecraft_core::engine::*;
// uses of the module
use std::collections::BTreeMap;
use openecraft_core::model::Project;
use openecraft_core::engine::ctx::{diff, diff_pages, project_ops, Ctx};
use openecraft_core::engine::tables::table_ops;
use openecraft_core::engine::object::{copy_objects, find, page_ops, page_props, ObjectKind, Object, Place, PropRef, TypedOp, Value, PROJECT};
use openecraft_core::engine::log::{Entry, Kind, Log};
use openecraft_core::engine::op::{Change, EngineError, FieldValue, Op, Patch};
use openecraft_core::engine::txn::{ClientId, Origin, Txn};

const A: ClientId = ClientId(1);
const B: ClientId = ClientId(2);

/// A transaction that sets `next_id` from `from` to `to`.
fn set_id(client: ClientId, from: u64, to: u64) -> Txn {
    let (mut a, mut b) = (Project::default(), Project::default());
    a.next_id = from;
    b.next_id = to;
    Txn::new(client, Origin::Editor, "set_id", 10, diff(&a, &b).into_iter().map(Op::Typed).collect())
}

fn engine() -> Engine {
    Engine::new(Project { next_id: 1, ..Project::default() })
}

#[test]
fn apply_then_inverse_restores() {
    let mut e = engine();
    let before = e.project().clone();
    let t = set_id(A, 1, 5);
    e.apply(t.clone()).unwrap();
    assert_eq!(e.project().next_id, 5);
    e.apply(t.inverse()).unwrap();
    assert_eq!(*e.project(), before);
}

#[test]
fn log_carries_client_origin_time_command() {
    let mut e = engine();
    let mut t = set_id(B, 1, 2);
    t.origin = Origin::Cli;
    t.time_ms = 777;
    assert_eq!(e.apply(t).unwrap(), Some(1));
    let entry = &e.log().entries()[0];
    assert_eq!(entry.seq, 1);
    assert_eq!((entry.txn.client, entry.txn.origin, entry.txn.time_ms, entry.txn.command.as_str()), (B, Origin::Cli, 777, "set_id"));
}

#[test]
fn undo_and_redo_are_per_client() {
    let mut e = engine();
    e.apply(set_id(A, 1, 2)).unwrap();
    e.apply(set_id(B, 2, 3)).unwrap();
    assert!(e.can_undo(A) && e.can_undo(B));
    // A's step is stale while B's change sits on the same field: refused, nothing changes.
    assert_eq!(e.undo(A, 20), Err(EngineError::Stale("next_id".into())));
    assert!(e.can_undo(A));
    assert_eq!(e.undo(B, 21).unwrap(), Some(3));
    assert_eq!(e.project().next_id, 2);
    assert!(e.can_redo(B) && !e.can_redo(A));
    assert_eq!(e.undo(A, 22).unwrap(), Some(4));
    assert_eq!(e.project().next_id, 1);
    assert_eq!(e.log().entries()[3].txn.time_ms, 22);
    e.redo(A, 23).unwrap();
    // A wrote the field again after B's undo: B's redo would overwrite it and is refused.
    assert_eq!(e.redo(B, 24), Err(EngineError::Stale("next_id".into())));
    assert_eq!(e.project().next_id, 2);
    assert_eq!(e.undo(ClientId(9), 25).unwrap(), None);
    assert_eq!(e.redo(ClientId(9), 25).unwrap(), None);
}

#[test]
fn apply_clears_redo_of_its_client_only() {
    let mut e = engine();
    e.apply(set_id(A, 1, 2)).unwrap();
    e.undo(A, 1).unwrap();
    assert!(e.can_redo(A));
    e.apply(set_id(A, 1, 4)).unwrap();
    assert!(!e.can_redo(A));
}

#[test]
fn empty_apply_is_not_logged_and_keeps_redo() {
    let mut e = engine();
    e.apply(set_id(A, 1, 2)).unwrap();
    e.undo(A, 1).unwrap();
    let n = e.log().len();
    assert_eq!(e.apply(Txn::new(A, Origin::Editor, "noop", 2, vec![])).unwrap(), None);
    assert_eq!(e.log().len(), n);
    assert!(e.can_redo(A));
}

#[test]
fn log_tells_undo_and_redo_from_a_command() {
    let mut e = engine();
    e.apply(set_id(A, 1, 2)).unwrap();
    e.undo(A, 5).unwrap();
    e.redo(A, 6).unwrap();
    let kinds: Vec<Kind> = e.log().entries().iter().map(|x| x.kind).collect();
    assert_eq!(kinds, [Kind::Do, Kind::Undo, Kind::Redo]);
}

#[test]
fn failed_second_op_puts_back_the_first() {
    let mut e = engine();
    let before = e.project().clone();
    let mut a = before.clone();
    a.wire_colors = true;
    a.info.name = "x".into();
    let mut ops = diff(&before, &a);
    // The second op does not match: the first one must be rolled back.
    let TypedOp::SetField { before: b, .. } = &mut ops[1] else { panic!("{ops:?}") };
    *b = std::sync::Arc::new(FieldValue::wire_colors(true));
    let t = Txn::new(A, Origin::Editor, "x", 1, ops.into_iter().map(Op::Typed).collect());
    assert_eq!(e.apply(t), Err(EngineError::Stale("wire_colors".into())));
    assert_eq!(*e.project(), before);
}

#[test]
fn bad_op_leaves_state_unchanged() {
    let mut e = engine();
    let before = e.project().clone();
    let mut t = set_id(A, 1, 2);
    t.ops.push(set_id(A, 99, 100).ops.remove(0)); // second op does not match the project
    assert_eq!(e.apply(t), Err(EngineError::Stale("next_id".into())));
    assert_eq!(*e.project(), before);
    assert!(e.log().is_empty());
    assert!(!e.can_undo(A));
}

#[test]
#[should_panic(expected = "typed but set the pages, devices or parts whole")]
fn a_typed_command_may_not_set_the_pages_whole() {
    let mut e = engine().with_typed(&["pages"]);
    let _ = e.apply(set_pages(A));
}

#[test]
fn a_command_not_marked_typed_may_set_the_pages_whole() {
    let mut e = engine().with_typed(&["other"]);
    assert!(e.apply(set_pages(A)).is_ok());
    assert!(e.apply(set_id(A, 1, 2)).is_ok());
    let mut f = engine().with_typed(&["set_id"]);
    assert!(f.apply(set_id(A, 1, 2)).is_ok(), "a field besides the objects is typed");
}

/// A transaction named `pages` that sets the pages whole (as `diff` does where ids repeat).
fn set_pages(client: ClientId) -> Txn {
    let before = engine().project().clone();
    let mut after = before.clone();
    after.pages.push(after.pages[0].clone());
    let op = TypedOp::SetField { before: std::sync::Arc::new(FieldValue::pages(before.pages)), after: std::sync::Arc::new(FieldValue::pages(after.pages)) };
    Txn::new(client, Origin::Editor, "pages", 10, vec![Op::Typed(op)])
}

/// The demo project, it with -K1 and -F1 swapped, and the ops of the swap (texts first, then the tables, as `diff` makes them).
fn swap() -> (Project, Project, Vec<Op>) {
    let mut before = openecraft_core::sample::demo_project();
    before.sync_device_ids();
    let mut after = before.clone();
    openecraft_core::ops::rename_device(&mut after, "-K1", "-TMP");
    openecraft_core::ops::rename_device(&mut after, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut after, "-TMP", "-F1");
    let ops = diff(&before, &after).into_iter().map(Op::Typed).collect();
    (before, after, ops)
}

fn tags(p: &Project) -> Vec<(u64, String, u64)> {
    p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect()
}

#[test]
fn an_undo_of_a_swap_that_fails_late_changes_nothing_and_leaves_every_symbol_on_its_device() {
    let (before, _, ops) = swap();
    let Some(Op::Typed(TypedOp::SetProp { object, .. })) = ops.first().cloned() else { panic!("the step starts with a text") };
    let mut e = Engine::new(before);
    let step = Txn::new(A, Origin::Editor, "swap", 1, ops);
    e.apply(step.clone()).unwrap();
    // Another client retags the symbol whose text the undo sets last.
    let mut theirs = e.project().clone();
    theirs.pages.iter_mut().flat_map(|pg| &mut pg.symbols).find(|s| s.id == object).unwrap().tag = "-X9".into();
    e.apply(Txn::new(B, Origin::Editor, "retag", 2, diff(e.project(), &theirs).into_iter().map(Op::Typed).collect())).unwrap();
    let now = (e.project().clone(), tags(e.project()));
    // The engine refuses the undo before it runs (the other client wrote what the step wrote) ...
    assert!(matches!(e.undo(A, 3), Err(EngineError::Stale(_))));
    assert!(*e.project() == now.0);
    // ... and the inverse ops on their own fail late and take back what they did.
    let mut p = e.project().clone();
    assert!(matches!(p.apply_step(&step.inverse().ops), Err(EngineError::Stale(_))));
    assert!(p == now.0);
    assert!(p.refs_agree().0);
    assert_eq!(tags(&p), now.1);
}

#[test]
fn a_rebase_keeps_a_swap_of_device_tags_undoable_and_redoable() {
    let (before, after, ops) = swap();
    let mut e = Engine::new(before.clone());
    e.apply(Txn::new(A, Origin::Editor, "swap", 1, ops)).unwrap();
    let remote = |p: &Project| Project { info: openecraft_core::model::ProjectInfo { company: "remote".into(), ..p.info.clone() }, ..p.clone() };
    e.rebase(A, Origin::Editor, 2, remote);
    assert_eq!(tags(e.project()), tags(&after));
    e.undo(A, 3).unwrap();
    assert_eq!(tags(e.project()), tags(&before));
    assert_eq!(e.project().info.company, "remote");
    e.redo(A, 4).unwrap();
    assert_eq!(tags(e.project()), tags(&after));
}
