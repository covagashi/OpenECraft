#![allow(unused_imports)]
use openecraft_core::engine::ctx::*;
// uses of the module
use std::collections::{BTreeSet, HashMap, HashSet};
use openecraft_core::model::{Page, Project};
use openecraft_core::engine::object::{copy_objects, page_ops, page_props, Object, Place, TypedOp, PROJECT};
use openecraft_core::engine::op::{changed_beside_objects, renamed, EngineError, FieldValue, Op};
use openecraft_core::engine::PropRef;
use openecraft_core::engine::Value;
use openecraft_core::engine::{diff, stats, ClientId, Engine, Origin, Txn};
use openecraft_core::model::PageKind;
use openecraft_core::testkit::Kit;

/// A project of three pages, the first with two symbols.
fn project() -> Project {
    let mut k = Kit::new();
    k.sym("cb1", 20.0, 40.0, "-F1", "");
    k.sym("cb1", 60.0, 40.0, "-F2", "");
    openecraft_core::ops::add_page(&mut k.prj, PageKind::Schematic, 1);
    openecraft_core::ops::add_page(&mut k.prj, PageKind::Schematic, 1);
    k.prj
}

fn apply_all(prj: &Project, ops: &[TypedOp]) -> Project {
    let mut p = prj.clone();
    ops.iter().for_each(|o| o.apply(&mut p).unwrap());
    p
}

#[test]
fn the_ops_of_a_page_list_change_turn_before_into_after() {
    let before = project();
    let mut after = before.clone();
    after.pages.swap(0, 2);
    after.pages[1].name = "Middle".into();
    after.pages[1].section = 7;
    let gone = after.pages.remove(2);
    let ops = project_ops(&before, &after).unwrap();
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Delete { object: Object::Page(p), .. } if p.id == gone.id)));
    assert!(ops.iter().any(|o| matches!(o, TypedOp::SetProp { prop: PropRef::PageName, .. })));
    assert_eq!(apply_all(&before, &ops), after);
    // The inverse ops bring everything back.
    let back: Vec<TypedOp> = ops.iter().rev().map(TypedOp::inverse).collect();
    assert_eq!(apply_all(&after, &back), before);
}

#[test]
fn a_new_page_and_a_reorder_become_creates_and_reorders() {
    let before = project();
    let mut after = before.clone();
    after.pages.reverse();
    // The counter of ids is a field besides the pages, so it stays.
    let id = before.next_id + 500;
    after.pages.insert(1, Page::new(id, "New", "", PageKind::Schematic));
    let ops = project_ops(&before, &after).unwrap();
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Reorder { .. })));
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Create { object: Object::Page(p), .. } if p.id == id)));
    assert_eq!(apply_all(&before, &ops), after);
}

#[test]
fn a_change_besides_the_pages_is_not_expressed_by_project_ops() {
    let before = project();
    let mut after = before.clone();
    after.next_id += 1;
    assert!(project_ops(&before, &after).is_none());
}

#[test]
fn a_page_field_without_a_property_updates_the_page_after_its_objects() {
    let before = project();
    let mut after = before.clone();
    after.pages[0].kind = PageKind::Cover;
    after.pages[0].name = "Cover".into();
    after.pages[0].symbols.swap(0, 1);
    after.pages[0].symbols[0].label = "moved".into();
    let ops = project_ops(&before, &after).unwrap();
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Reorder { .. })), "{ops:?}");
    assert!(matches!(ops.last(), Some(TypedOp::Update { after: Object::Page(_), .. })), "{ops:?}");
    assert!(!ops.iter().any(|o| matches!(o, TypedOp::SetProp { prop: PropRef::PageName, .. })), "the page is set whole");
    assert_eq!(apply_all(&before, &ops), after);
    let back: Vec<TypedOp> = ops.iter().rev().map(TypedOp::inverse).collect();
    assert_eq!(apply_all(&after, &back), before);
}

#[test]
fn diff_sets_every_other_field_and_the_objects_whole_only_where_ids_repeat() {
    let before = project();
    let mut after = before.clone();
    after.format += 1;
    after.wire_colors = !after.wire_colors;
    after.pages[1].description = "d".into();
    let ops = diff(&before, &after);
    assert!(ops.iter().all(|o| !o.is_whole_objects()), "{ops:?}");
    assert_eq!(ops.iter().filter(|o| matches!(o, TypedOp::SetField { .. })).count(), 2);
    assert_eq!(apply_all(&before, &ops), after);
    assert!(diff(&before, &before).is_empty());
    // Two symbols with one id cannot be told apart: the pages are set whole.
    let mut twins = before.clone();
    let copy = twins.pages[0].symbols[0].clone();
    twins.pages[0].symbols.push(copy);
    let ops = diff(&before, &twins);
    assert!(ops.len() == 1 && ops[0].is_whole_objects(), "{ops:?}");
    assert_eq!(apply_all(&before, &ops), twins);
}

#[test]
fn edit_records_typed_ops_for_every_change() {
    let mut prj = project();
    let before = prj.clone();
    let mut ctx = Ctx::new(&mut prj);
    ctx.edit(|p| {
        p.pages[1].description = "d".into();
        Ok(())
    })
    .unwrap();
    ctx.edit(|p| {
        p.format += 1;
        Ok(())
    })
    .unwrap();
    assert!(ctx.edit(|p| -> Result<(), String> { p.pages.clear(); Err("no".into()) }).is_err());
    // Two symbols with one id: refused, nothing changes.
    assert!(ctx
        .edit(|p| {
            let twin = p.pages[0].symbols[0].clone();
            p.pages[0].symbols.push(twin);
            Ok(())
        })
        .is_err());
    let ops = ctx.into_ops();
    assert_eq!(ops.len(), 2);
    assert!(matches!(&ops[0], Op::Typed(TypedOp::SetProp { prop: PropRef::PageDescription, .. })));
    assert!(matches!(&ops[1], Op::Typed(TypedOp::SetField { .. })));
    assert_eq!(prj.pages[1].description, "d");
    assert_eq!(prj.pages.len(), before.pages.len(), "a failing edit leaves the project as it was");
    // The engine applies them to the old project and gets the new one, and undoes them.
    let mut e = Engine::new(before.clone());
    e.apply(Txn::new(ClientId::default(), Origin::Cli, "x", 0, ops)).unwrap();
    assert_eq!(*e.project(), prj);
    e.undo(ClientId::default(), 1).unwrap();
    assert_eq!(*e.project(), before);
}

#[test]
fn apply_over_adds_the_fixups_as_typed_ops() {
    let mut prj = project();
    let before = prj.clone();
    let mut ctx = Ctx::new(&mut prj);
    ctx.edit(|p| {
        p.pages[0].name = "A".into();
        Ok(())
    })
    .unwrap();
    let txn = Txn::new(ClientId::default(), Origin::Cli, "typed_one", 0, ctx.into_ops());
    // A fixup after the command, as `structure_boxes::follow` makes.
    prj.next_id += 3;
    let mut e = Engine::new(before.clone()).with_typed(&["typed_one"]);
    e.apply_over(txn, &prj).unwrap();
    assert_eq!(*e.project(), prj);
    assert!(e.log().entries().iter().flat_map(|en| &en.txn.ops).all(|o| matches!(o, Op::Typed(_))));
    e.undo(ClientId::default(), 1).unwrap();
    assert_eq!(*e.project(), before);
}

#[test]
fn apply_over_refuses_a_working_copy_with_a_value_that_is_not_equal_to_itself() {
    // What `Session::edit_typed` does with the copy a tool made: the ops of its diff, then `apply_over`.
    let before = project();
    let mut working = before.clone();
    working.parts.push(openecraft_core::model::Part { number: "X".into(), price: f32::NAN, ..Default::default() });
    let ops = diff(&before, &working).into_iter().map(Op::Typed).collect();
    let txn = Txn::new(ClientId::default(), Origin::Cli, "import", 0, ops);
    let mut e = Engine::new(before.clone());
    assert!(e.apply_over(txn, &working).is_err(), "refused, not a panic");
    assert_eq!(*e.project(), before, "the ops that ran are taken back");
    assert!(e.log().entries().is_empty());
}

#[test]
fn set_create_and_delete_apply_to_the_project_and_record_ops() {
    let mut prj = project();
    let (page, other) = (prj.pages[0].id, prj.pages[1].id);
    let mut ctx = Ctx::new(&mut prj);
    ctx.set(page, PropRef::PageName, Value::Text("N".into())).unwrap();
    // The same value again makes no op.
    ctx.set(page, PropRef::PageName, Value::Text("N".into())).unwrap();
    assert_eq!(ctx.ops().len(), 1);
    ctx.delete(other).unwrap();
    assert!(ctx.delete(other).is_err());
    assert!(ctx.set(other, PropRef::PageName, Value::Text("x".into())).is_err());
    let id = ctx.project().next_id + 1000;
    ctx.create(PROJECT, Object::Page(Box::new(Page::new(id, "1", "", PageKind::Schematic)))).unwrap();
    assert_eq!(ctx.ops().len(), 3);
    assert_eq!((prj.pages[0].name.as_str(), prj.pages.len(), prj.pages.last().unwrap().id), ("N", 3, id));
}

#[test]
fn a_field_op_sets_the_field_checks_the_old_value_and_inverts() {
    use openecraft_core::engine::FieldValue;
    use std::sync::Arc;
    let before = project();
    let mut after = before.clone();
    after.xref.prefix = "#".into();
    let op = TypedOp::SetField { before: Arc::new(FieldValue::xref(before.xref.clone())), after: Arc::new(FieldValue::xref(after.xref.clone())) };
    let mut p = before.clone();
    op.apply(&mut p).unwrap();
    assert_eq!(p, after);
    assert!(op.apply(&mut p).is_err(), "the old value is not there any more");
    op.inverse().apply(&mut p).unwrap();
    assert_eq!(p, before);
    let mismatch = TypedOp::SetField { before: Arc::new(FieldValue::xref(before.xref.clone())), after: Arc::new(FieldValue::wire_colors(true)) };
    assert!(mismatch.apply(&mut p).is_err());
}

#[test]
fn edit_turns_the_fields_into_field_ops() {
    let mut prj = project();
    let mut ctx = Ctx::new(&mut prj);
    ctx.edit(|p| {
        p.xref.prefix = "#".into();
        p.pages[0].name = "First".into();
        Ok(())
    })
    .unwrap();
    assert!(ctx.ops().iter().all(|o| matches!(o, Op::Typed(_))));
    assert!(ctx.ops().iter().any(|o| matches!(o, Op::Typed(TypedOp::SetField { .. }))));
    assert_eq!(ctx.project().xref.prefix, "#");
}

#[test]
fn redo_of_a_whole_table_keeps_the_rows_under_the_ids_of_their_devices() {
    let mut before = project();
    before.sync_device_ids();
    assert!(before.strips.is_empty() && before.names.contains_key("-F1"));
    let mut prj = before.clone();
    let mut ctx = Ctx::new(&mut prj);
    ctx.edit(|p| {
        // A row for a device that already has an id: nothing but the row changes, so no op sets an id.
        p.strips.entry("-F1".into()).or_default();
        Ok(())
    })
    .unwrap();
    let ops = ctx.into_ops();
    assert!(ops.iter().all(|o| !matches!(o, Op::Typed(TypedOp::DeviceId { .. }))), "{ops:?}");
    let mut e = Engine::new(before.clone());
    e.apply(Txn::new(ClientId::default(), Origin::Cli, "x", 0, ops)).unwrap();
    assert!(e.project().device_tables_agree());
    e.undo(ClientId::default(), 1).unwrap();
    assert_eq!(*e.project(), before);
    e.redo(ClientId::default(), 2).unwrap();
    assert_eq!(*e.project(), prj);
    assert!(e.project().device_tables_agree(), "the redone row sits under the id of its device");
    assert_eq!(e.project().strips.id_of("-F1"), e.project().names.get("-F1").copied());
}

/// A project of many pages with symbols, and the index of a page in the middle with a symbol on it.
fn large() -> (Project, usize) {
    let prj = openecraft_core::sample::bench_project(80, 1);
    let at = (prj.pages.len() / 2..).find(|&i| !prj.pages[i].symbols.is_empty()).unwrap();
    (prj, at)
}

#[test]
fn the_ops_of_named_pages_compare_those_pages_only() {
    let (before, at) = large();
    let mut after = before.clone();
    after.pages[at].symbols[0].pos.x += 5.0;
    after.pages[at].name = "Renamed".into();
    let id = after.pages[at].id;
    stats::reset();
    let ops = diff_pages(&before, &after, &[id]);
    let counts = stats::counts();
    assert_eq!((counts.pages_compared, counts.projects_cloned), (1, 0));
    assert_eq!(apply_all(&before, &ops), after);
    // Whole-project comparison finds the same change, at the cost of every page.
    stats::reset();
    assert_eq!(apply_all(&before, &diff(&before, &after)), after);
    assert!(stats::counts().pages_compared >= before.pages.len());
}

#[test]
fn named_pages_that_cannot_be_compared_alone_fall_back_to_the_whole_project() {
    let (before, at) = large();
    let mut after = before.clone();
    let gone = after.pages.remove(at).id;
    let ops = diff_pages(&before, &after, &[gone]);
    assert_eq!(apply_all(&before, &ops), after);
}

#[test]
fn a_step_on_named_pages_copies_those_pages_and_no_project() {
    let (mut prj, at) = large();
    let before = prj.clone();
    let id = prj.pages[at].id;
    stats::reset();
    let mut ctx = Ctx::new(&mut prj);
    let n = ctx
        .on_pages(&[id])
        .edit(|p| {
            p.pages[at].symbols[0].pos.x += 5.0;
            let new = p.new_id();
            p.pages[at].texts.push(openecraft_core::model::TextItem { id: new, text: "x".into(), ..Default::default() });
            Ok(2)
        })
        .unwrap();
    assert_eq!(n, 2);
    let counts = stats::counts();
    assert_eq!((counts.projects_cloned, counts.pages_compared), (0, 1));
    assert!(counts.pages_cloned <= 2, "{counts:?}");
    let ops = ctx.into_ops();
    // The ops are the step: they turn the project before into the one after, and back.
    let mut again = before.clone();
    ops.iter().for_each(|o| o.apply(&mut again).unwrap());
    assert_eq!(again, prj);
    ops.iter().rev().for_each(|o| o.inverse().apply(&mut again).unwrap());
    assert_eq!(again, before);
    // `edit` copies the project to find the same.
    stats::reset();
    let mut other = before.clone();
    let mut ctx = Ctx::new(&mut other);
    ctx.edit(|p| {
        p.pages[at].symbols[0].pos.x += 5.0;
        Ok(())
    })
    .unwrap();
    assert!(stats::counts().projects_cloned >= 1);
}

#[test]
fn a_failing_step_on_named_pages_changes_nothing() {
    let (mut prj, at) = large();
    let before = prj.clone();
    let id = prj.pages[at].id;
    let mut ctx = Ctx::new(&mut prj);
    let r: Result<(), String> = ctx.on_pages(&[id])
        .edit(|p| {
        p.pages[at].symbols[0].pos.x += 5.0;
        p.new_id();
        Err("no".into())
    });
    assert_eq!(r, Err("no".to_string()));
    assert!(ctx.ops().is_empty());
    drop(ctx);
    assert_eq!(prj, before);
}

#[test]
fn a_step_beside_the_objects_copies_no_pages() {
    let (mut prj, _) = large();
    let before = prj.clone();
    let mut ctx = Ctx::new(&mut prj);
    stats::reset();
    ctx.beside_pages().edit(|p| {
        p.info.name = "Other".into();
        Ok(())
    })
    .unwrap();
    assert_eq!((stats::counts().projects_cloned, stats::counts().pages_compared), (0, 0));
    assert_eq!(ctx.ops().len(), 1);
    let failed: Result<(), String> = ctx.beside_pages().edit(|p| {
        p.info.name = "Third".into();
        Err("no".into())
    });
    assert!(failed.is_err());
    assert_eq!(ctx.project().info.name, "Other");
    ctx.rollback();
    drop(ctx);
    assert_eq!(prj, before);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "added or removed pages")]
fn a_step_on_named_pages_that_adds_a_page_breaks_its_scope() {
    let (mut prj, at) = large();
    let id = prj.pages[at].id;
    let mut ctx = Ctx::new(&mut prj);
    let _: Result<(), String> = ctx.on_pages(&[id]).edit(|p| {
        let extra = p.pages[0].clone();
        p.pages.push(extra);
        Ok(())
    });
}

#[test]
fn a_swap_through_ctx_apply_binds_every_symbol_and_a_rollback_restores_the_bindings() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.sync_device_ids();
    let before = prj.clone();
    let mut swapped = prj.clone();
    openecraft_core::ops::rename_device(&mut swapped, "-K1", "-TMP");
    openecraft_core::ops::rename_device(&mut swapped, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut swapped, "-TMP", "-F1");
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    let (k1, f1) = (prj.names["-K1"], prj.names["-F1"]);
    let texts: Vec<(u64, &str)> = prj.pages.iter().flat_map(|pg| &pg.symbols).filter_map(|s| match s.tag.as_str() {
        "-K1" => Some((s.id, "-F1")),
        "-F1" => Some((s.id, "-K1")),
        _ => None,
    }).collect();
    let rename = |id: u64, b: &str, a: &str| TypedOp::RenameDevice { id, before: b.into(), after: a.into() };
    // The texts between the renames: taken back, they come back while -K1 has no device.
    let mut ctx = Ctx::new(&mut prj);
    ctx.apply(rename(k1, "-K1", "-TMP")).unwrap();
    for (id, tag) in texts {
        ctx.set(id, PropRef::SymbolTag, Value::Text(tag.into())).unwrap();
    }
    ctx.apply(rename(f1, "-F1", "-K1")).unwrap();
    ctx.apply(rename(k1, "-TMP", "-F1")).unwrap();
    assert_eq!(tags(ctx.project()), tags(&swapped));
    ctx.rollback();
    assert!(prj.refs_agree().0);
    assert_eq!(tags(&prj), tags(&before));
}

#[test]
fn foreign_keys_changed_by_an_edit_become_key_ops() {
    let mut prj = project();
    let (a, b) = (prj.pages[0].id, prj.pages[1].id);
    prj.foreign_keys.put("eplan", "P1", Some(a));
    prj.foreign_keys.put("eplan", "P2", Some(b));
    let before = prj.clone();
    let mut ctx = Ctx::new(&mut prj);
    // The two keys change hands and a key of another system is added, in one step.
    ctx.edit(|p| {
        p.foreign_keys.put("eplan", "P1", Some(b));
        p.foreign_keys.put("eplan", "P2", Some(a));
        p.foreign_keys.put("erp", "4711", Some(a));
        Ok(())
    })
    .unwrap();
    let ops: Vec<TypedOp> = ctx.into_ops().into_iter().map(|o| match o {
        Op::Typed(t) => t,
        o => panic!("{o:?}"),
    }).collect();
    assert!(ops.iter().all(|o| matches!(o, TypedOp::ForeignKey { .. })), "{ops:?}");
    assert_eq!(apply_all(&before, &ops).foreign_keys, prj.foreign_keys);
    let mut back = prj.clone();
    ops.iter().rev().for_each(|o| o.inverse().apply(&mut back).unwrap());
    assert_eq!(back, before);
}
