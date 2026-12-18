#![allow(unused_imports)]
use openecraft_core::index::query::*;
// uses of the module
use openecraft_core::changes::ChangeSet;
use openecraft_core::index::{DeviceEntry, Index, Loc};
use openecraft_core::model::{DeviceBoxRole, Page, PageKind, Project};
use openecraft_core::symbols::Func;
use openecraft_core::symlib::Symbols;
use openecraft_query::{Db, Durability, Error, Query};
use std::collections::BTreeMap;
use std::sync::Arc;
use openecraft_core::sample;

fn assert_same(prj: &Project, idx: &Index, what: &str) {
    let old = Index::build(prj);
    assert_eq!(old, *idx, "{what}: merged index differs from Index::build");
    // Same order too, not only the same content.
    assert_eq!(format!("{old:?}"), format!("{idx:?}"), "{what}");
}

#[test]
fn merged_index_equals_the_legacy_build_on_all_samples() {
    let mut projects: Vec<(String, Project)> = sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    projects.push(("demo".into(), sample::demo_project()));
    for (name, prj) in projects {
        assert_same(&prj, &IndexDb::default().build(&prj), &name);
    }
}

#[test]
fn a_page_with_a_missing_id_still_gets_an_index() {
    let mut prj = sample::demo_project();
    for p in &mut prj.pages {
        p.id = 0;
    }
    let mut db = IndexDb::default();
    assert_same(&prj, &db.build(&prj), "ids missing");
    prj.pages.swap(0, 1);
    assert_same(&prj, &db.build(&prj), "pages swapped");
}

#[test]
fn an_unchanged_project_recomputes_nothing_and_an_unrelated_edit_too() {
    let mut prj = sample::bench_project(20, 1);
    let mut db = IndexDb::default();
    db.build(&prj);
    let (pages, merged) = (db.recomputed("page_index"), db.recomputed("project_index"));
    assert_eq!(pages, prj.pages.len());
    prj.info.name = "Renamed".into();
    db.build(&prj);
    assert_eq!((db.recomputed("page_index"), db.recomputed("project_index")), (pages, merged));
}

#[test]
fn an_edit_recomputes_its_page_and_early_cut_off_spares_the_merge() {
    let mut prj = sample::bench_project(20, 1);
    let mut db = IndexDb::default();
    db.build(&prj);
    let (pages, merged) = (db.recomputed("page_index"), db.recomputed("project_index"));
    // The title is not part of the index: the page is read again, its result is equal.
    prj.pages[5].description = "other".into();
    db.build(&prj);
    assert_eq!(db.recomputed("page_index"), pages + 1);
    assert_eq!(db.recomputed("project_index"), merged);
}

#[test]
fn renaming_a_device_tag_recomputes_the_pages_holding_it_only() {
    let mut prj = sample::demo_project();
    let mut db = IndexDb::default();
    db.build(&prj);
    let tag = Index::build(&prj).devices.iter().max_by_key(|(_, d)| d.mains.iter().chain(&d.auxs).map(|l| l.page).collect::<std::collections::BTreeSet<_>>().len()).map(|(t, _)| t.clone()).unwrap();
    let mut held = 0;
    for page in &mut prj.pages {
        let mut here = false;
        for s in page.symbols.iter_mut().filter(|s| s.tag == tag) {
            s.tag = "ZZ99".into();
            here = true;
        }
        held += usize::from(here);
    }
    assert!(held >= 1 && held < prj.pages.len());
    let (pages, merged) = (db.recomputed("page_index"), db.recomputed("project_index"));
    let idx = db.build(&prj);
    assert_eq!(db.recomputed("page_index") - pages, held);
    assert_eq!(db.recomputed("project_index") - merged, 1);
    assert!(idx.devices.contains_key("ZZ99") && !idx.devices.contains_key(&tag));
    assert_same(&prj, &idx, "renamed");
}

#[test]
fn edits_keep_the_result_equal_to_a_full_build() {
    let mut prj = sample::bench_project(12, 3);
    let mut db = IndexDb::default();
    db.build(&prj);
    prj.pages.remove(4);
    assert_same(&prj, &db.build(&prj), "page removed");
    let moved = prj.pages.remove(2);
    prj.pages.push(moved);
    assert_same(&prj, &db.build(&prj), "page moved");
    let s = prj.pages[3].symbols.iter().position(|s| !s.tag.is_empty()).unwrap();
    prj.pages[3].symbols.remove(s);
    assert_same(&prj, &db.build(&prj), "symbol removed");
    // A cloned database is a snapshot: same results, nothing computed again.
    let (pages, merged) = (db.recomputed("page_index"), db.recomputed("project_index"));
    let mut copy = db.clone();
    assert_same(&prj, &copy.build(&prj), "clone");
    assert_eq!((copy.recomputed("page_index"), copy.recomputed("project_index")), (pages, merged));
}

#[test]
fn the_analysis_takes_its_index_from_the_queries() {
    let prj = sample::demo_project();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let an = cache.analyse(&prj);
    assert_same(&prj, &an.index, "analysis");
    let again = cache.analyse(&prj);
    assert_same(&prj, &again.index, "second analysis");
}

fn fresh_entries(prj: &Project) -> (usize, usize) {
    let mut db = IndexDb::default();
    db.build(prj);
    db.entries()
}

#[test]
fn removed_pages_take_their_inputs_and_results_along() {
    let mut prj = sample::bench_project(30, 1);
    let mut db = IndexDb::default();
    db.build(&prj);
    let before = db.entries();
    assert_eq!(before, (32, 31), "symbols, page keys and a page each; a result per page and the merge");
    prj.pages.drain(3..13);
    assert_same(&prj, &db.build(&prj), "removed");
    assert_eq!(db.entries(), (22, 21));
    assert_eq!(db.entries(), fresh_entries(&prj));
    // Keys by position (ids missing) replace the keys by id: none of those stays.
    for p in &mut prj.pages {
        p.id = 0;
    }
    assert_same(&prj, &db.build(&prj), "ids missing");
    assert_eq!(db.entries(), fresh_entries(&prj));
    prj.pages.truncate(5);
    assert_same(&prj, &db.build(&prj), "fewer by position");
    assert_eq!(db.entries(), (7, 6));
}

#[test]
fn a_page_that_comes_back_under_its_key_is_indexed_from_its_new_content() {
    let mut prj = sample::bench_project(12, 3);
    let mut db = IndexDb::default();
    db.build(&prj);
    let page = prj.pages.remove(4);
    assert_same(&prj, &db.build(&prj), "removed");
    let mut back = prj.pages[6].clone();
    back.id = page.id;
    for s in &mut back.symbols {
        if !s.tag.is_empty() {
            s.tag.push_str("-NEW");
        }
    }
    prj.pages.insert(4, back);
    let ran = db.recomputed("page_index");
    assert_same(&prj, &db.build(&prj), "back with other content");
    assert_eq!(db.recomputed("page_index"), ran + 1);
}

#[test]
fn a_project_replaced_by_a_smaller_one_keeps_nothing_of_the_old_pages() {
    let mut db = IndexDb::default();
    db.build(&sample::demo_project());
    db.build(&sample::bench_project(40, 1));
    let small = sample::bench_project(6, 2);
    assert_same(&small, &db.build(&small), "small");
    assert_eq!(db.entries(), fresh_entries(&small));
}

#[test]
fn a_flag_of_a_page_type_reaches_the_index_without_a_page_edit() {
    use openecraft_core::engine::Patch;
    use openecraft_core::model::page_types::PageType;
    let mut prj = sample::demo_project();
    let i = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic && pg.symbols.iter().any(|s| !s.tag.is_empty())).unwrap();
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), analysed: true, ..Default::default() });
    prj.pages[i].type_key = "draft".into();
    let mut db = IndexDb::default();
    let before = db.build(&prj);
    let on_page = |idx: &Index| idx.devices.values().flat_map(|d| d.mains.iter().chain(&d.auxs).chain(&d.others)).filter(|l| l.page == i).count();
    assert!(on_page(&before) > 0);
    let mut off = prj.clone();
    off.page_types[0].analysed = false;
    let ran = db.recomputed("page_index");
    let changes = ChangeSet::of_patch(&Patch::between(&prj, &off).unwrap());
    let idx = db.build_changed(&off, Some(&changes));
    assert_eq!(on_page(&idx), 0, "the page left the index");
    assert_same(&off, &idx, "flag cleared");
    assert_eq!(db.recomputed("page_index"), ran + 1, "only its page is read again");
    // Back again, as an undo does.
    let changes = ChangeSet::of_patch(&Patch::between(&off, &prj).unwrap());
    assert_eq!(db.build_changed(&prj, Some(&changes)), before);
}
