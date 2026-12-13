#![allow(unused_imports)]
use openecraft_core::changes::*;
// uses of the module
use std::collections::{BTreeSet, HashMap};
use openecraft_query::Key;
use openecraft_core::engine::{Change, FieldValue, Object, Op, Patch, TypedOp, PROJECT};
use openecraft_core::model::options::Item;
use openecraft_core::model::structure::{Aspect, Dt};
use openecraft_core::model::structure_levels::at_or_below;
use openecraft_core::model::{Layout, Page, Project};
use openecraft_core::history::History;
use openecraft_core::sample::demo_project;

fn set(inputs: &[Input]) -> ChangeSet {
    ChangeSet(inputs.iter().copied().collect())
}

/// The demo project with a history, and the id of a page with symbols.
fn setup() -> (Project, History, u64) {
    let prj = demo_project();
    let page = prj.pages.iter().find(|p| !p.symbols.is_empty()).map(|p| p.id).unwrap();
    let h = History::new(&prj);
    (prj, h, page)
}

fn index(prj: &Project, page: u64) -> usize {
    prj.pages.iter().position(|p| p.id == page).unwrap()
}

#[test]
fn each_kind_of_edit_gives_its_exact_keys() {
    let (mut prj, mut h, page) = setup();
    let i = index(&prj, page);
    let mut edit = |prj: &mut Project, f: &dyn Fn(&mut Project)| {
        let rev = h.rev;
        f(prj);
        assert!(super::commit(&mut h, prj));
        h.changes_since(rev)
    };
    assert_eq!(edit(&mut prj, &|p| p.pages[i].symbols[0].pos.x += 10.0), set(&[Input::Page(page)]));
    assert_eq!(edit(&mut prj, &|p| p.pages[i].description.push('x')), set(&[Input::Page(page)]));
    assert_eq!(edit(&mut prj, &|p| p.parts.push(openecraft_parts::Part::default())), set(&[Input::Area("parts")]));
    assert_eq!(edit(&mut prj, &|p| p.wire_colors = !p.wire_colors), set(&[Input::Area("wire_colors")]));
}

#[test]
fn undo_and_redo_give_the_same_set() {
    let (mut prj, mut h, page) = setup();
    let before = h.rev;
    let i = index(&prj, page);
    prj.pages[i].name.push('x');
    super::commit(&mut h, &prj);
    let edited = h.rev;
    let done = h.changes_since(before);
    assert_eq!(done, set(&[Input::Page(page)]));
    h.undo(&mut prj);
    assert_eq!(h.changes_since(edited), done);
    let undone = h.rev;
    h.redo(&mut prj);
    assert_eq!(h.changes_since(undone), done);
    assert_eq!(h.changes_since(before), done);
}

#[test]
fn no_change_gives_an_empty_set() {
    let (prj, mut h, _) = setup();
    let rev = h.rev;
    assert!(!super::commit(&mut h, &prj));
    assert!(h.changes_since(rev).is_empty());
    assert!(h.changes_since(h.rev).is_empty());
}

#[test]
fn removed_and_moved_pages_and_the_layout() {
    let (mut prj, mut h, page) = setup();
    let rev = h.rev;
    let gone = prj.pages.remove(index(&prj, page));
    super::commit(&mut h, &prj);
    assert_eq!(h.changes_since(rev), set(&[Input::Page(gone.id), Input::Pages]));
    let rev = h.rev;
    prj.pages.reverse();
    super::commit(&mut h, &prj);
    // Reorders of pages: the list of pages, and the pages moved.
    let moved = h.changes_since(rev);
    assert!(moved.contains(Input::Pages) && !moved.beyond_pages(), "{moved:?}");
    let rev = h.rev;
    prj.layout.ferrules = !prj.layout.ferrules;
    super::commit(&mut h, &prj);
    assert_eq!(h.changes_since(rev), set(&[Input::Layout]));
}

#[test]
fn a_revision_the_history_forgot_changes_everything() {
    let (mut prj, mut h, _) = setup();
    for n in 0..520 {
        prj.info.name = format!("n{n}");
        super::commit(&mut h, &prj);
    }
    assert_eq!(h.changes_since(1), ChangeSet::all());
    assert_eq!(h.changes_since(h.rev - 1), set(&[Input::Area("info")]));
}

#[test]
fn keys_differ_by_input_and_are_stable() {
    assert_ne!(Input::Page(1).key(), Input::Page(2).key());
    assert_ne!(Input::Page(1).key(), Input::Enclosure(1).key());
    assert_eq!(Input::Area("parts").key(), Input::Area("parts").key());
    assert_ne!(Input::Area("parts").key(), Input::Area("symbols").key());
}

#[test]
fn enclosures_and_pages_without_ids_still_report_an_edit() {
    let (mut prj, mut h, _) = setup();
    prj.layout.enclosures = vec![Default::default(), Default::default()];
    super::commit(&mut h, &prj);
    let rev = h.rev;
    prj.layout.enclosures[0].name = "+A".into();
    super::commit(&mut h, &prj);
    assert_eq!(h.changes_since(rev), set(&[Input::Layout]));
    prj.pages[0].id = 0;
    prj.pages[1].id = 0;
    super::commit(&mut h, &prj);
    let rev = h.rev;
    prj.pages[0].description = "x".into();
    super::commit(&mut h, &prj);
    assert_eq!(h.changes_since(rev), set(&[Input::Pages]));
}

#[test]
fn a_change_set_tells_which_inputs_may_differ() {
    let page = set(&[Input::Page(7)]);
    assert!(page.page_may_differ(7) && !page.page_may_differ(8));
    assert!(!page.beyond_pages() && !page.enclosure_may_differ(7));
    assert!(set(&[Input::Pages]).page_may_differ(8) && !set(&[Input::Pages]).beyond_pages());
    assert!(set(&[Input::Enclosure(3)]).enclosure_may_differ(3) && set(&[Input::Enclosure(3)]).beyond_pages());
    assert!(set(&[Input::Area("strips")]).beyond_pages() && !set(&[Input::Area("strips")]).page_may_differ(7));
    let all = ChangeSet::all();
    assert!(all.page_may_differ(1) && all.enclosure_may_differ(1) && all.beyond_pages());
    assert!(!ChangeSet::default().page_may_differ(1) && !ChangeSet::default().beyond_pages());
}

#[test]
fn replacing_the_project_changes_everything() {
    let mut h = History::new(&demo_project());
    let rev = h.rev;
    h.replace(&Project::default(), "open");
    assert_eq!(h.changes_since(rev), ChangeSet::all());
    assert!(h.changes_since(h.rev).is_empty());
}

#[test]
fn typed_ops_give_the_keys_of_the_objects_they_touch() {
    use openecraft_core::engine::{Object, Op, Place, PropRef, TypedOp, Value, PROJECT};
    let (prj, _, page) = setup();
    let i = index(&prj, page);
    let other = prj.pages.iter().find(|p| p.id != page).map(|p| p.id).unwrap();
    let sym = prj.pages[i].symbols[0].id;
    let of = |op: TypedOp| ChangeSet::of_ops(&[Op::Typed(op)]);
    let new_sym = Object::Symbol(Box::new(openecraft_core::model::SymbolInst { id: 9_000_001, ..Default::default() }));
    let mut new_page = openecraft_core::model::Page::default();
    new_page.id = 9_000_002;
    let new_page = Object::Page(Box::new(new_page));
    assert_eq!(of(TypedOp::Create { at: Place { parent: page, index: 0 }, object: new_sym.clone() }), set(&[Input::Page(page)]));
    assert_eq!(of(TypedOp::Delete { at: Place { parent: page, index: 0 }, object: new_sym }), set(&[Input::Page(page)]));
    assert_eq!(of(TypedOp::Create { at: Place { parent: PROJECT, index: 0 }, object: new_page }), set(&[Input::Pages, Input::Page(9_000_002)]));
    let moved = TypedOp::set(&prj, sym, PropRef::SymbolPos, Value::Pos(openecraft_core::geom::p(1.0, 2.0))).unwrap();
    assert_eq!(of(moved), set(&[Input::Page(page)]));
    let renamed = TypedOp::set(&prj, page, PropRef::PageName, Value::Text("zz".into())).unwrap();
    assert_eq!(of(renamed), set(&[Input::Page(page)]));
    let (from, _) = openecraft_core::engine::find(&prj, sym).unwrap();
    assert_eq!(of(TypedOp::Move { object: sym, from, to: Place { parent: other, index: 0 } }), set(&[Input::Page(page), Input::Page(other)]));
    assert_eq!(of(TypedOp::Reorder { object: sym, parent: page, from: 0, to: 1 }), set(&[Input::Page(page)]));
    assert_eq!(of(TypedOp::Reorder { object: page, parent: PROJECT, from: 0, to: 1 }), set(&[Input::Pages, Input::Page(page)]));
    let obj = openecraft_core::engine::find(&prj, sym).unwrap().1;
    assert_eq!(of(TypedOp::Update { object: sym, page, before: obj.clone(), after: obj }), set(&[Input::Page(page)]));
}

#[test]
fn a_typed_step_in_the_history_reports_its_keys_and_undo_the_same() {
    use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
    let (mut prj, mut h, page) = setup();
    let sym = prj.pages[index(&prj, page)].symbols[0].id;
    let rev = h.rev;
    let op = Op::Typed(TypedOp::set(&prj, sym, PropRef::SymbolRot, Value::Quarters(3)).unwrap());
    op.apply(&mut prj).unwrap();
    assert!(h.track_ops(&prj, vec![op], "rotate"));
    assert_eq!(h.changes_since(rev), set(&[Input::Page(page)]));
    let rev = h.rev;
    h.undo(&mut prj);
    assert_eq!(h.changes_since(rev), set(&[Input::Page(page)]));
}

#[test]
fn a_set_field_of_the_layout_gives_the_keys_of_the_layout_patch() {
    use openecraft_core::engine::{FieldValue, Op, TypedOp};
    let (prj, _, _) = setup();
    let mut layout = prj.layout.clone();
    layout.ferrules = !layout.ferrules;
    let op = TypedOp::SetField { before: std::sync::Arc::new(FieldValue::layout(prj.layout.clone())), after: std::sync::Arc::new(FieldValue::layout(layout)) };
    assert_eq!(ChangeSet::of_ops(&[Op::Typed(op)]), set(&[Input::Layout]));
}
