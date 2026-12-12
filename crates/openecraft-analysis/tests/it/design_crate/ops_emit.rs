#![allow(unused_imports)]
use std::collections::BTreeSet;
use openecraft_core::ops::emit::*;
// uses of the parents
use openecraft_core::ops::*;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::geom::{on_segment_interior, P, R, GRID};
use openecraft_core::model::*;
use openecraft_core::model::released::Refusal;
use openecraft_core::model::structure::Aspect;
use openecraft_core::sections;
use openecraft_core::symlib::Symbols;
use openecraft_core::symbols::{ContactKind, Func, PinKind, SymbolDef};
use std::collections::BTreeMap;
use std::collections::HashMap;
use openecraft_core::model::ops::Clip;
use openecraft_core::ops::emit::{delete_ops, emit, move_ops, paste_ops, place_symbol_ops, rotate_ops};
// uses of the module
use openecraft_core::ops::*;
use openecraft_core::engine::{copy_objects, diff, page_ops, Op};
use openecraft_core::engine::TypedOp;
use openecraft_core::geom::p;
use openecraft_core::testkit::Kit;

fn kit() -> (Project, Vec<u64>) {
    let mut k = Kit::new();
    let a = k.sym("cb1", 100.0, 40.0, "-F1", "");
    let b = k.sym("cb1", 100.0, 80.0, "-F2", "");
    let c = k.sym("heater", 100.0, 120.0, "-E1", "");
    let w = k.wire((a, "2"), (b, "1"));
    k.wire((b, "2"), (c, "1"));
    (k.prj, vec![a, b, c, w])
}

fn run(prj: &mut Project, ops: &[Op]) {
    ops.iter().for_each(|o| o.apply(prj).unwrap());
}

/// The ops on objects (not a field of the project set whole).
fn typed(ops: &[Op]) -> usize {
    ops.iter().filter(|o| !matches!(o, Op::Typed(TypedOp::SetField { .. }))).count()
}

#[test]
fn delete_ops_do_what_delete_does_and_undo_it() {
    let (prj, ids) = kit();
    let sel: BTreeSet<u64> = ids.iter().copied().collect();
    let ops = delete_ops(&prj, 0, &sel).unwrap();
    // Nothing but objects goes: no legacy op.
    assert!(ops.iter().all(|o| matches!(o, Op::Typed(TypedOp::Delete { .. }))));
    let mut expected = prj.clone();
    delete(&mut expected.pages[0], &sel);
    let mut done = prj.clone();
    run(&mut done, &ops);
    assert_eq!(done, expected);
    ops.iter().rev().for_each(|o| o.inverse().apply(&mut done).unwrap());
    assert_eq!(done, prj);
}

#[test]
fn move_and_rotate_ops_do_what_the_functions_do() {
    let (prj, ids) = kit();
    let sel = BTreeSet::from([ids[0], ids[2]]);
    let moved = move_ops(&prj, 0, &sel, &[], p(20.0, 0.0)).unwrap();
    let mut expected = prj.clone();
    translate(&mut expected.pages[0], &sel, &[], p(20.0, 0.0));
    let mut done = prj.clone();
    run(&mut done, &moved);
    assert_eq!(done, expected);
    // Moving symbols is setting their position.
    assert!(moved.iter().any(|o| matches!(o, Op::Typed(TypedOp::SetProp { prop: openecraft_core::engine::PropRef::SymbolPos, .. }))));
    let turned = rotate_ops(&prj, 0, &sel).unwrap();
    let mut expected = prj.clone();
    rotate(&expected.symbol_table(), &mut expected.pages[0], &sel);
    let mut done = prj.clone();
    run(&mut done, &turned);
    assert_eq!(done, expected);
}

#[test]
fn placing_creates_the_symbol_and_counts_the_id_apart() {
    let (prj, _) = kit();
    let def = prj.symbol("cb1").unwrap();
    let (id, ops) = place_symbol_ops(&prj, 0, &PlaceCtx::default(), &def, p(60.0, 60.0), 1, false).unwrap();
    // The symbol and the mark of the tag it was given automatically.
    assert_eq!(typed(&ops), 2);
    assert!(ops.iter().any(|o| matches!(o, Op::Typed(TypedOp::Allocate { .. }))));
    let mut done = prj.clone();
    run(&mut done, &ops);
    let s = done.pages[0].symbols.last().unwrap();
    assert_eq!((s.id, s.rot), (id, 1));
    // The counter the id came from is the one field op.
    assert_eq!(done.next_id, prj.next_id + 1);
    assert_eq!(ops.len() - typed(&ops), 1);
}

#[test]
fn pasted_objects_keep_their_ids_through_undo_and_redo() {
    let (prj, ids) = kit();
    let clip = copy(&prj.pages[0], &BTreeSet::from([ids[0], ids[1], ids[3]]));
    let (pasted, ops) = paste_ops(&prj, 0, &clip, p(300.0, 40.0)).unwrap();
    assert_eq!(pasted.len(), 3);
    let mut expected = prj.clone();
    paste(&mut expected, 0, &clip, p(300.0, 40.0));
    let mut done = prj.clone();
    run(&mut done, &ops);
    assert_eq!(done.pages, expected.pages);
    let ids_after = |p: &Project| all_ids(&p.pages[0]);
    let with = ids_after(&done);
    pasted.iter().for_each(|id| assert!(with.contains(id)));
    ops.iter().rev().for_each(|o| o.inverse().apply(&mut done).unwrap());
    assert_eq!(done, prj);
    run(&mut done, &ops);
    assert_eq!(ids_after(&done), with);
}

/// #850: a pasted device brings its parts into another project, and undo takes them
/// away again exactly.
#[test]
fn pasted_parts_are_undone_exactly() {
    let (mut prj, ids) = kit();
    prj.parts.push(Part { number: "X.1".into(), ..Default::default() });
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false }];
    prj.devices.insert("-F1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    let clip = copy_with_data(&prj, 0, &BTreeSet::from([ids[0]]));
    let before = Project::default();
    let (_, ops) = paste_ops(&before, 0, &clip, p(300.0, 40.0)).unwrap();
    let mut done = before.clone();
    run(&mut done, &ops);
    assert_eq!(done.devices.get("-F1").map(|d| &d.parts), Some(&parts));
    assert!(done.parts.iter().any(|p| p.number == "X.1"));
    ops.iter().rev().for_each(|o| o.inverse().apply(&mut done).unwrap());
    assert_eq!(done, before);
}
