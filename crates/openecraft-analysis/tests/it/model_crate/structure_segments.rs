#![allow(unused_imports)]
use openecraft_core::structure::segments::*;
// uses of the module
use openecraft_core::structure::{is_designation, Aspect, Dt, FURTHER_DESIGNATIONS};
use openecraft_core::model::options::Item;
use openecraft_core::model::structure::{split_level, StructureSegment, Structures};
use openecraft_core::model::{natural_cmp, Page, Project};
use std::collections::{HashMap, HashSet};
use openecraft_core::collab::{changes, merge, Owned, Target};
use openecraft_core::model::structure::Aspect::{Function as F, Location as L, Product as P};
use openecraft_core::model::PageKind;
use openecraft_core::structure;
use openecraft_core::ops::rename_level as rename;
use std::collections::BTreeSet;

fn page(prj: &mut Project, function: &str, location: &str) -> usize {
    let id = prj.new_id();
    let mut pg = Page::new(id, "9", "Test", PageKind::Schematic);
    pg.function = function.into();
    pg.location = location.into();
    prj.pages.push(pg);
    prj.pages.len() - 1
}

/// A project with identifiers of several levels, defined and in use.
fn project() -> Project {
    let mut prj = Project::default();
    prj.pages[0].function = "A1.P2".into();
    prj.pages[0].location = "CAB1".into();
    page(&mut prj, "A1.P3.M", "FIELD");
    prj.structures.define(F, "A1", "Conveyor");
    prj.structures.define(F, "UNUSED", "Not used");
    prj.structures.define(P, "U1-A3", "Drive");
    prj.normalize();
    prj
}

fn row(prj: &Project, aspect: Aspect, id: &str) -> StructureSegment {
    prj.structures.segment(aspect, id).unwrap_or_else(|| panic!("no row for {id}")).clone()
}

fn rows_of(prj: &Project) -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    v["structures"]["segments"].as_array().cloned().unwrap_or_default()
}

/// Deterministic pseudo random numbers.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn random_identifier(rng: &mut Lcg, aspect: Aspect) -> String {
    let pieces = ["A", "B1", "", "x", "7", "CAB", "-", ".", "--", ".."];
    let n = 1 + rng.next(5);
    let mut s = String::new();
    for _ in 0..n {
        s.push_str(pieces[rng.next(pieces.len())]);
    }
    if aspect != Aspect::Product {
        s = s.replace('-', "");
    }
    s
}

#[test]
fn every_level_in_use_or_defined_has_a_row_with_an_id() {
    let prj = project();
    let found: BTreeSet<(Aspect, String)> = prj.structures.segments.iter().map(|s| (s.aspect, s.identifier.clone())).collect();
    for (aspect, id) in [(F, "A1"), (F, "A1.P2"), (F, "A1.P3"), (F, "A1.P3.M"), (F, "UNUSED"), (L, "CAB1"), (L, "FIELD"), (P, "U1"), (P, "U1-A3")] {
        assert!(found.contains(&(aspect, id.to_string())), "{id}");
    }
    assert_eq!(found.len(), prj.structures.segments.len());
    assert!(prj.structures.segments.iter().all(|s| s.id != 0));
    let defined: Vec<&str> = prj.structures.entries().map(|e| e.identifier.as_str()).collect();
    assert_eq!(defined, ["A1", "UNUSED", "U1-A3"], "only the identifiers of the management are defined");
    assert!(!row(&prj, F, "A1.P2").defined && !row(&prj, P, "U1").defined);
    let ids = prj.object_ids();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len(), "ids are unique");
    for s in &prj.structures.segments {
        assert!(ids.contains(&s.id));
    }
}

#[test]
fn syncing_a_current_project_changes_nothing() {
    let mut prj = project();
    assert!(prj.structure_ids_current() && prj.device_ids_current());
    let before = prj.clone();
    prj.sync_device_ids();
    assert_eq!(prj, before);
    assert!(std::ptr::eq(&*prj.complete(), &prj), "writing a current project copies nothing");
}

#[test]
fn undefined_rows_nobody_needs_are_dropped_but_not_a_level_above_a_used_one() {
    let mut prj = project();
    let (a1, p2) = (row(&prj, F, "A1").id, row(&prj, F, "A1.P2").id);
    // A1 stays as the level above A1.P2 even without its definition.
    assert!(prj.structures.remove(F, "A1"));
    prj.sync_device_ids();
    assert!(!row(&prj, F, "A1").defined);
    assert_eq!((row(&prj, F, "A1").id, row(&prj, F, "A1.P2").id), (a1, p2));
    // The page goes: the rows of its levels that nothing else needs go too.
    prj.pages[1].function.clear();
    prj.pages[0].function = "ZZ".into();
    prj.sync_device_ids();
    for gone in ["A1", "A1.P2", "A1.P3", "A1.P3.M"] {
        assert!(prj.structures.segment(F, gone).is_none(), "{gone}");
    }
    assert!(prj.structures.segment(F, "ZZ").is_some());
    // A definition nothing uses stays.
    assert!(prj.structures.entry(F, "UNUSED").is_some());
}

#[test]
fn removing_a_definition_in_use_keeps_the_row_and_defining_a_used_one_keeps_its_id() {
    let mut prj = project();
    prj.structures.define(F, "A1.P2", "Pump 2");
    let id = row(&prj, F, "A1.P2").id;
    assert!(prj.structures.remove(F, "A1.P2"));
    prj.sync_device_ids();
    let kept = row(&prj, F, "A1.P2");
    assert_eq!((kept.id, kept.defined, kept.description.as_str()), (id, false, ""));
    prj.structures.define(F, "A1.P2", "Pump again");
    prj.sync_device_ids();
    assert_eq!((row(&prj, F, "A1.P2").id, row(&prj, F, "A1.P2").defined), (id, true));
    // No definition and no use: the row goes with the next sync.
    assert!(prj.structures.remove(F, "UNUSED"));
    prj.sync_device_ids();
    assert!(prj.structures.segment(F, "UNUSED").is_none());
}

#[test]
fn a_rename_keeps_the_ids_of_the_levels_and_those_below() {
    let mut prj = project();
    let before: Vec<(String, u64)> = ["A1", "A1.P2", "A1.P3", "A1.P3.M"].iter().map(|id| (id.to_string(), row(&prj, F, id).id)).collect();
    rename(&mut prj, F, "A1", "B1").unwrap();
    prj.sync_device_ids();
    for (old, id) in before {
        let new = old.replacen("A1", "B1", 1);
        assert_eq!(row(&prj, F, &new).id, id, "{old} -> {new}");
        assert!(prj.structures.segment(F, &old).is_none());
    }
    assert!(row(&prj, F, "B1").defined && row(&prj, F, "B1").description == "Conveyor");
    assert!(prj.structure_ids_current());
}

#[test]
fn renaming_a_level_in_the_middle_changes_the_ids_of_no_other_row() {
    let mut prj = project();
    let all: Vec<(String, u64)> = prj.structures.segments.iter().map(|s| (s.identifier.clone(), s.id)).collect();
    rename(&mut prj, F, "A1.P3", "A1.Q3").unwrap();
    prj.sync_device_ids();
    let after: BTreeSet<u64> = prj.structures.segments.iter().map(|s| s.id).collect();
    assert_eq!(after, all.iter().map(|(_, id)| *id).collect());
    assert_eq!(row(&prj, F, "A1.Q3.M").id, all.iter().find(|(i, _)| i == "A1.P3.M").unwrap().1);
}

#[test]
fn renaming_to_an_existing_identifier_merges_into_the_existing_row() {
    let mut prj = project();
    page(&mut prj, "B1", "CAB1");
    prj.structures.define(F, "B1", "Existing");
    prj.normalize();
    let (a1, b1) = (row(&prj, F, "A1"), row(&prj, F, "B1"));
    rename(&mut prj, F, "A1", "B1").unwrap();
    prj.sync_device_ids();
    let kept = row(&prj, F, "B1");
    assert_eq!((kept.id, kept.description.as_str(), kept.defined), (b1.id, "Existing", true));
    assert!(prj.structures.segments.iter().all(|s| s.id != a1.id), "the renamed row is gone");
    assert_eq!(prj.structures.segments.iter().filter(|s| s.identifier == "B1").count(), 1);
    // A defined row moved onto an undefined one makes it defined.
    let mut prj = project();
    page(&mut prj, "C1", "");
    prj.normalize();
    let c1 = row(&prj, F, "C1");
    assert!(!c1.defined);
    rename(&mut prj, F, "A1", "C1").unwrap();
    prj.sync_device_ids();
    let kept = row(&prj, F, "C1");
    assert_eq!((kept.id, kept.defined, kept.description.as_str()), (c1.id, true, "Conveyor"));
}

#[test]
fn a_rename_changes_exactly_one_row_of_the_stored_structures() {
    // Also a name that sorts elsewhere: the rows stay in their places.
    for (aspect, old, new, text) in [(F, "A1", "B1", "A1"), (F, "A1", "Z9", "A1"), (F, "A1.P3", "A1.Q3", "P3"), (P, "U1", "V1", "U1"), (L, "CAB1", "AAA", "CAB1")] {
        let mut prj = project();
        let before = rows_of(&prj);
        rename(&mut prj, aspect, old, new).unwrap();
        let after = rows_of(&prj);
        assert_eq!(before.len(), after.len(), "{old} -> {new}");
        let changed: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
        assert_eq!(changed.len(), 1, "{old} -> {new}: {changed:?}");
        let (was, now) = changed[0];
        assert_eq!(was["text"], text, "{old} -> {new}");
        assert_eq!(now["text"], new.rsplit(['.', '-']).next().unwrap());
        assert_eq!(was["id"], now["id"]);
        // By id: the same rows, one of them with another text.
        let by_id = |rows: &[serde_json::Value]| rows.iter().map(|r| (r["id"].as_u64().unwrap(), r["text"].clone())).collect::<std::collections::BTreeMap<_, _>>();
        let (a, b) = (by_id(&before), by_id(&after));
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        assert_eq!(a.iter().filter(|(id, text)| b[*id] != **text).count(), 1);
        // Syncing afterwards moves nothing.
        prj.sync_device_ids();
        assert_eq!(rows_of(&prj), after);
    }
}

#[test]
fn the_definitions_stay_sorted_after_a_rename_and_later_edits_move_no_stored_row() {
    let mut prj = project();
    rename(&mut prj, F, "A1", "Z9").unwrap();
    let defined: Vec<String> = prj.structures.entries().filter(|e| e.aspect == F).map(|e| e.identifier.clone()).collect();
    assert_eq!(defined, ["UNUSED", "Z9"]);
    let before = rows_of(&prj);
    prj.structures.define(F, "B5", "New");
    prj.sync_device_ids();
    let after = rows_of(&prj);
    assert_eq!(after.len(), before.len() + 1);
    assert!(before.iter().all(|r| after.contains(r)), "the rows already there are unchanged");
    // The same rows come back, in the same file order, after a save and a reload.
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(rows_of(&back), after);
    assert_eq!(back.structures, prj.structures);
}

#[test]
fn the_ids_of_the_aspects_in_the_file_are_fixed() {
    let ids: Vec<u64> = Aspect::ALL.into_iter().map(Aspect::reserved_id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
    assert_eq!(Aspect::from_reserved_id(5), Some(Aspect::Other));
    assert_eq!(Aspect::from_reserved_id(0), None);
    assert_eq!(Aspect::from_reserved_id(7), None);
    assert_eq!([Aspect::Assignment.key(), Aspect::Product.key()], ["assignment", "product"]);
}

#[test]
fn a_structure_section_taken_from_another_project_gets_no_id_another_object_has() {
    use openecraft_core::compare::{self, Item, Section};
    let mut to = project();
    let mut from = Project::default();
    // The id of a page of `to`, one of a symbol, and one at the counter of `to` are rows of the other project.
    from.structures.segments.push(StructureSegment { id: to.pages[0].id, aspect: F, identifier: "X1".into(), description: "x".into(), defined: true, sort_key: String::new() });
    from.structures.segments.push(StructureSegment { id: 5_000_000, aspect: F, identifier: "X2".into(), description: String::new(), defined: true, sort_key: String::new() });
    from.structures.segments.push(StructureSegment { id: to.next_id, aspect: F, identifier: "X3".into(), description: String::new(), defined: true, sort_key: String::new() });
    compare::take(&mut to, &from, &Item::Section(Section::Structures));
    assert!(["X1", "X2", "X3"].iter().all(|x| to.structures.entry(F, x).is_some()));
    // Later ids are new ones, whatever the other project had.
    let next = to.new_id();
    let ids = to.object_ids();
    assert!(!ids.contains(&next));
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len(), "{ids:?}");
    assert!(to.structure_ids_current());
}

#[test]
fn taking_back_a_structure_section_keeps_the_ids_of_the_identifiers_in_use() {
    use openecraft_core::compare::{self, Item, Section};
    let mut to = project();
    let before = to.clone();
    // An older version of the same project: another definition, one identifier less in use.
    let mut from = before.clone();
    from.structures.define(F, "A1", "Older text");
    from.structures.remove(F, "UNUSED");
    let used = [(F, "A1"), (F, "A1.P2"), (F, "A1.P3"), (F, "A1.P3.M"), (L, "CAB1"), (L, "FIELD"), (P, "U1-A3")];
    // The ids of `from` are not those of `to`.
    for s in &mut from.structures.segments {
        s.id += 1000;
    }
    compare::take(&mut to, &from, &Item::Section(Section::Structures));
    for (aspect, id) in used {
        assert_eq!(row(&to, aspect, id).id, row(&before, aspect, id).id, "{id}");
    }
    assert_eq!(row(&to, F, "A1").description, "Older text");
    assert!(to.structures.entry(F, "UNUSED").is_none() && to.structures.segment(F, "UNUSED").is_none(), "nothing needs it");
    assert!(to.structure_ids_current());
}

#[test]
fn the_file_has_a_row_per_level_with_the_text_of_that_level() {
    let prj = project();
    let rows = rows_of(&prj);
    let id_of = |aspect: u64, text: &str| rows.iter().find(|r| r["aspect"] == aspect && r["text"] == text).unwrap()["id"].clone();
    let p2 = rows.iter().find(|r| r["text"] == "P2").unwrap();
    assert_eq!((p2["parent"].clone(), p2["aspect"].clone()), (id_of(2, "A1"), serde_json::json!(2)));
    assert!(p2.get("join").is_none() && p2.get("defined").is_none(), "defaults are left out");
    let a3 = rows.iter().find(|r| r["text"] == "A3").unwrap();
    assert_eq!((a3["join"].clone(), a3["parent"].clone(), a3["defined"].clone()), (serde_json::json!("-"), id_of(6, "U1"), serde_json::json!(true)));
    let top = rows.iter().find(|r| r["text"] == "A1").unwrap();
    assert!(top.get("parent").is_none(), "{top}");
    let text = prj.to_json();
    assert!(!text.contains("\"entries\"") && !text.contains("more_entries") && !text.contains("more_aspects"));
}

#[test]
fn ids_survive_saving_and_loading_in_every_form() {
    let mut prj = project();
    rename(&mut prj, F, "A1", "B1").unwrap();
    prj.normalize();
    let ids: Vec<(Aspect, String, u64)> = prj.structures.segments.iter().map(|s| (s.aspect, s.identifier.clone(), s.id)).collect();
    let same = |other: &Project, what: &str| {
        let got: Vec<(Aspect, String, u64)> = other.structures.segments.iter().map(|s| (s.aspect, s.identifier.clone(), s.id)).collect();
        assert_eq!(got, ids, "{what}");
        assert_eq!(other.structures, prj.structures, "{what}");
    };
    same(&Project::from_json(&prj.to_json()).unwrap(), "project file");
    let (restored, _, conv) = openecraft_core::archive::restore(&openecraft_core::archive::archive_with(&prj, &Default::default(), Vec::new()).unwrap()).unwrap();
    assert!(!conv.converted());
    same(&restored, "archive");
    let files = openecraft_core::storage::split(&prj).unwrap();
    let (joined, conv) = openecraft_core::storage::join(&files).unwrap();
    assert!(!conv.converted());
    same(&joined, "split folder");
}

#[test]
fn ids_survive_undo_and_redo() {
    use openecraft_core::history::History;
    let mut prj = project();
    let mut h = History::new(&prj);
    let before = prj.clone();
    page(&mut prj, "NEW.1", "HALL");
    rename(&mut prj, F, "A1", "B1").unwrap();
    prj.sync_device_ids();
    super::commit(&mut h, &prj);
    let after = prj.clone();
    let (new, renamed) = (row(&after, F, "NEW.1").id, row(&after, F, "B1.P2").id);
    assert_eq!(renamed, row(&before, F, "A1.P2").id);
    h.undo(&mut prj);
    assert_eq!(prj, before, "the rows of the step are undone with it");
    assert!(prj.structures.segment(F, "NEW.1").is_none());
    h.redo(&mut prj);
    assert_eq!(prj, after);
    assert_eq!((row(&prj, F, "NEW.1").id, row(&prj, F, "B1.P2").id), (new, renamed));
}

#[test]
fn random_identifiers_are_written_and_read_back_equal() {
    let mut rng = Lcg(2026);
    for round in 0..200 {
        let mut s = Structures::default();
        let n = 1 + rng.next(8);
        for i in 0..n {
            let aspect = Aspect::ALL[rng.next(6)];
            let identifier = random_identifier(&mut rng, aspect);
            // Ids for some rows only: the others are written with the whole text.
            let id = if rng.next(3) == 0 { 0 } else { 1000 + (round * 10 + i) as u64 };
            s.segments.push(StructureSegment { id, aspect, identifier, description: ["", "d"][rng.next(2)].into(), defined: rng.next(2) == 0, sort_key: String::new() });
        }
        // The levels above get rows now and then: then the rows refer to each other.
        let extra: Vec<StructureSegment> = s
            .segments
            .iter()
            .filter(|x| x.id != 0)
            .filter_map(|x| split_level(x.aspect, &x.identifier).map(|(up, _, _)| (x.aspect, up.to_string())))
            .enumerate()
            .map(|(i, (aspect, identifier))| StructureSegment { id: 5000 + (round * 10 + i) as u64, aspect, identifier, description: String::new(), defined: false, sort_key: String::new() })
            .collect();
        s.segments.extend(extra);
        s.sort();
        let text = serde_json::to_string(&s).unwrap();
        let back: Structures = serde_json::from_str(&text).unwrap();
        assert_eq!(back, s, "round {round}: {text}");
        // The template form is the text form without ids and keeps the defined identifiers.
        let template = Structures::from_json(&s.to_json()).unwrap();
        let defined = |s: &Structures| s.entries().map(|e| (e.aspect, e.identifier.clone())).collect::<BTreeSet<_>>();
        assert_eq!(defined(&template), defined(&s), "round {round}");
        assert!(template.segments.iter().all(|x| x.id == 0));
    }
}

#[test]
fn odd_identifiers_are_written_without_loss() {
    for (aspect, id) in [(F, "A1..B"), (F, "A1."), (F, ".A"), (F, ""), (F, "."), (F, "a-b"), (P, "U1--A"), (P, "-U1"), (P, "U1-.-A")] {
        for with_levels in [false, true] {
            let mut s = Structures::default();
            s.segments.push(StructureSegment { id: 7, aspect, identifier: id.into(), description: String::new(), defined: true, sort_key: String::new() });
            if with_levels {
                // Every level above it with an id: the identifier is rebuilt from the rows.
                let mut up = id;
                let mut n = 100;
                while let Some((above, _, _)) = split_level(aspect, up) {
                    s.segments.push(StructureSegment { id: n, aspect, identifier: above.into(), description: String::new(), defined: false, sort_key: String::new() });
                    up = above;
                    n += 1;
                }
            }
            s.sort();
            let back: Structures = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
            assert_eq!(back, s, "{id:?} with levels: {with_levels}");
        }
    }
}

#[test]
fn rows_are_read_in_any_order_and_a_missing_parent_or_a_cycle_does_not_hang() {
    use serde_json::json;
    let read = |rows: serde_json::Value| -> Vec<(u64, String)> {
        let s: Structures = serde_json::from_value(json!({ "segments": rows })).unwrap();
        let mut got: Vec<(u64, String)> = s.segments.iter().map(|x| (x.id, x.identifier.clone())).collect();
        // Read in the order of the structure management, not that of the rows: compared by id.
        got.sort();
        got
    };
    // Children before parents.
    let got = read(json!([{ "id": 3, "aspect": 2, "parent": 2, "text": "M" }, { "id": 2, "aspect": 2, "parent": 1, "text": "P2" }, { "id": 1, "aspect": 2, "text": "A1" }]));
    assert_eq!(got, [(1, "A1".into()), (2, "A1.P2".into()), (3, "A1.P2.M".into())]);
    // A parent that is not there, one of another aspect, itself and a loop: top levels.
    let got = read(json!([
        { "id": 1, "aspect": "function", "parent": 99, "text": "X" },
        { "id": 2, "aspect": 4, "text": "L" },
        { "id": 3, "aspect": 2, "parent": 2, "text": "Y" },
        { "id": 4, "aspect": 2, "parent": 4, "text": "Z" },
        { "id": 5, "aspect": 2, "parent": 6, "text": "C5" },
        { "id": 6, "aspect": 2, "parent": 5, "text": "C6", "join": "-" },
        { "id": 8, "aspect": 6, "parent": 9, "text": "A", "join": "-" },
        { "id": 9, "aspect": 6, "text": "U" },
        { "id": 10, "aspect": 77, "text": "unknown aspect" },
    ]));
    let ids: Vec<&str> = got.iter().map(|(_, i)| i.as_str()).collect();
    assert_eq!(ids[..4], ["X", "L", "Y", "Z"]);
    // The loop is cut at one place: both rows are read, one of them a top level.
    assert_eq!(ids[4..], ["C6.C5", "C6", "U-A", "U"]);
    assert_eq!(got.len(), 8, "a row of an unknown aspect is dropped");
    // Duplicate ids: the first one is the parent.
    let got = read(json!([{ "id": 1, "aspect": 2, "text": "A" }, { "id": 1, "aspect": 2, "text": "B" }, { "id": 2, "aspect": 2, "parent": 1, "text": "C" }]));
    assert_eq!(got[2].1, "A.C");
}

#[test]
fn rows_of_older_files_become_defined_rows_without_ids() {
    let old = serde_json::json!({
        "aspects": ["Function"], "more_aspects": ["assignment"],
        "entries": [{ "aspect": "Function", "id": "A1", "description": "Conveyor" }],
        "more_entries": [{ "aspect": "assignment", "id": "PRD", "description": "Production" }, { "aspect": "unknown", "id": "X" }],
    });
    let s: Structures = serde_json::from_value(old).unwrap();
    assert_eq!(s.aspects, [Aspect::Assignment, Aspect::Function]);
    let rows: Vec<(Aspect, &str, &str, u64, bool)> = s.segments.iter().map(|e| (e.aspect, e.identifier.as_str(), e.description.as_str(), e.id, e.defined)).collect();
    assert_eq!(rows, [(Aspect::Assignment, "PRD", "Production", 0, true), (F, "A1", "Conveyor", 0, true)]);
}

#[test]
fn a_template_file_keeps_the_text_form_and_reads_both() {
    let prj = project();
    let text = prj.structures.to_json();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.get("segments").is_none(), "a template holds no ids");
    assert_eq!(v["entries"].as_array().unwrap().len(), 3);
    assert_eq!(v["entries"][0], serde_json::json!({ "aspect": "Function", "id": "A1", "description": "Conveyor" }));
    let back = Structures::from_json(&text).unwrap();
    assert_eq!(back.entries().count(), 3);
    assert!(back.segments.iter().all(|s| s.id == 0 && s.defined));
    // The project's own form reads as a template too.
    let own = serde_json::to_string(&prj.structures).unwrap();
    assert_eq!(Structures::from_json(&own).unwrap(), prj.structures);
    // Applying it to another project defines the identifiers there.
    let mut other = Project::default();
    other.structures.merge(&back);
    other.normalize();
    assert!(other.structures.entry(F, "A1").is_some() && other.structures.segments.iter().all(|s| s.id != 0));
}

#[test]
fn the_structure_of_a_tag_is_found_without_parsing_every_tag() {
    let mut rng = Lcg(81346);
    let pieces = ["==", "=", "++", "+", "#", "-", "-", "A1", "B2.3", "CAB", "K1", "U1-A2", "", ".", "X"];
    for _ in 0..3000 {
        let n = 1 + rng.next(7);
        let tag: String = (0..n).map(|_| pieces[rng.next(pieces.len())]).collect();
        let (whole, prefix) = (Dt::parse(&tag), Dt::parse(structure_prefix(&tag)));
        for a in Aspect::ALL {
            assert_eq!(whole.get(a), prefix.get(a), "{tag:?} {a:?}");
        }
    }
}

#[test]
fn device_tags_and_further_designations_need_rows() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), tag: "==PRD=A1.P2++HALL+CAB1#S1-U1-A3-K1".into(), ..Default::default() });
    prj.devices.entry("=B2+CAB2-M1".into()).or_default().values.insert(structure::FURTHER_DESIGNATIONS.into(), "=C3.1-M1\nnot a designation".into());
    let cable = prj.new_id();
    prj.cables.push(openecraft_core::model::Cable { id: cable, tag: "+FIELD-W1".into(), ..Default::default() });
    prj.report_blocks.push(openecraft_core::report_blocks::ReportBlock { function: "R.1".into(), location: "RL".into(), ..Default::default() });
    prj.normalize();
    for (aspect, id) in [
        (Aspect::Assignment, "PRD"),
        (F, "A1"),
        (F, "A1.P2"),
        (Aspect::Installation, "HALL"),
        (L, "CAB1"),
        (Aspect::Other, "S1"),
        (P, "U1"),
        (P, "U1-A3"),
        (F, "B2"),
        (L, "CAB2"),
        (F, "C3"),
        (F, "C3.1"),
        (L, "FIELD"),
        (F, "R"),
        (F, "R.1"),
        (L, "RL"),
    ] {
        assert!(prj.structures.segment(aspect, id).is_some(), "{id}");
    }
    assert!(prj.structure_ids_current());
}

#[test]
fn the_rows_of_a_command_are_part_of_its_undo_step_like_the_device_ids() {
    use openecraft_core::history::History;
    let mut prj = project();
    let mut h = History::new(&prj);
    let before = prj.clone();
    page(&mut prj, "FRESH", "NOWHERE");
    prj.sync_device_ids();
    assert!(super::commit(&mut h, &prj));
    assert!(prj.structures.segment(F, "FRESH").is_some());
    assert!(!super::commit(&mut h, &prj), "nothing is left over for a second step");
    h.undo(&mut prj);
    assert_eq!(prj, before);
}

#[test]
fn two_clients_adding_one_identifier_offline_end_with_one_row() {
    let base = project();
    let page_id = base.pages[0].id;
    let mut theirs = base.clone();
    theirs.use_client(1);
    let tp = theirs.new_id();
    let mut pg = Page::new(tp, "5", "theirs", PageKind::Schematic);
    pg.function = "NEW.7".into();
    theirs.pages.push(pg);
    theirs.sync_device_ids();
    let mut mine = base.clone();
    mine.use_client(2);
    mine.pages[0].function = "NEW.7".into();
    mine.pages[0].location = "ONLY.MINE".into();
    mine.sync_device_ids();
    let (theirs_row, mine_row) = (row(&theirs, F, "NEW.7"), row(&mine, F, "NEW.7"));
    assert_ne!(theirs_row.id, mine_row.id, "each client gave its own id");
    // I hold the lock of my page only; the server has the page of the other client.
    let out = merge(&theirs, &mine, &Owned { project: false, pages: [page_id].into() });
    let rows: Vec<&StructureSegment> = out.structures.segments.iter().filter(|s| s.identifier == "NEW.7").collect();
    assert_eq!(rows.len(), 1, "one row for the identifier");
    assert_eq!(rows[0].id, theirs_row.id, "theirs keeps its id");
    assert_eq!(row(&out, F, "NEW").id, row(&theirs, F, "NEW").id);
    assert_eq!(out.pages[0].function, "NEW.7");
    // The identifier only my page has comes over with the id I gave it.
    assert_eq!(row(&out, L, "ONLY.MINE").id, row(&mine, L, "ONLY.MINE").id);
    assert!(out.structure_ids_current());
    let ids = out.object_ids();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    // With the project lock the rows of the server are joined too.
    let out = merge(&theirs, &mine, &Owned { project: true, pages: [page_id].into() });
    assert_eq!(out.structures.segments.iter().filter(|s| s.identifier == "NEW.7").count(), 1);
    assert_eq!(row(&out, F, "NEW.7").id, theirs_row.id);
    assert!(out.structure_ids_current());
}

/// The server's project and mine from one base, merged with `owned`.
fn merged(base: &Project, theirs: impl FnOnce(&mut Project), mine: impl FnOnce(&mut Project), owned: &Owned) -> Project {
    let (mut t, mut m) = (base.clone(), base.clone());
    t.use_client(1);
    m.use_client(2);
    theirs(&mut t);
    mine(&mut m);
    t.sync_device_ids();
    m.sync_device_ids();
    merge(&t, &m, owned)
}

#[test]
fn a_renamed_level_keeps_its_id_when_its_old_name_is_used_again_in_a_merge() {
    let mut base = project();
    base.pages[1].location = "RENAMED".into();
    base.sync_device_ids();
    let old = row(&base, L, "RENAMED").id;
    let owned = Owned { project: true, pages: [base.pages[0].id, base.pages[1].id].into() };
    // With the project lock I rename RENAMED and use the old name for another level.
    let out = merged(&base, |_| {}, |m| {
        rename(m, L, "RENAMED", "MOVED").unwrap();
        m.pages[0].location = "RENAMED".into();
    }, &owned);
    assert_eq!(row(&out, L, "MOVED").id, old, "the rename kept its id");
    assert_ne!(row(&out, L, "RENAMED").id, old);
    assert!(out.structure_ids_current());
}

#[test]
fn a_rename_of_an_undefined_identifier_without_the_project_lock_keeps_its_id() {
    let mut base = project();
    base.pages[1].location = "RENAMED".into();
    base.sync_device_ids();
    let old = row(&base, L, "RENAMED").id;
    // Only my page uses it; I hold its lock, not the project's.
    let owned = Owned { project: false, pages: [base.pages[1].id].into() };
    let out = merged(&base, |_| {}, |m| {
        rename(m, L, "RENAMED", "MOVED").unwrap();
    }, &owned);
    assert_eq!(row(&out, L, "MOVED").id, old);
    assert!(out.structures.segment(L, "RENAMED").is_none());
    assert!(out.structure_ids_current());
    let ids = out.object_ids();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
}

#[test]
fn a_definition_removed_by_the_lock_holder_keeps_the_id_of_the_page_that_uses_it() {
    let mut base = project();
    base.structures.define(L, "LATER", "Defined");
    base.sync_device_ids();
    let old = row(&base, L, "LATER").id;
    // The server's side removed the unused definition; I start using it on my page.
    let owned = Owned { project: false, pages: [base.pages[1].id].into() };
    let out = merged(&base, |t| {
        t.structures.remove(L, "LATER");
    }, |m| m.pages[1].location = "LATER".into(), &owned);
    assert_eq!(row(&out, L, "LATER").id, old);
    assert!(out.structures.entry(L, "LATER").is_none(), "the definition stays removed");
    // And the other way round: a definition only I have, nobody uses, is gone.
    let out = merged(&base, |_| {}, |m| {
        m.structures.define(L, "ONLYMINE", "x");
    }, &Owned { project: false, pages: BTreeSet::new() });
    assert!(out.structures.segment(L, "ONLYMINE").is_none());
    assert!(out.structure_ids_current());
}

#[test]
fn a_page_with_a_new_location_needs_no_project_lock() {
    let base = project();
    let mut mine = base.clone();
    mine.pages[1].location = "BRAND.NEW".into();
    mine.sync_device_ids();
    assert!(mine.structures.segment(L, "BRAND.NEW").is_some());
    assert_eq!(changes(&base, &mine), BTreeSet::from([Target::Page(mine.pages[1].id)]));
    // A definition is project-wide data.
    let mut defined = base.clone();
    defined.structures.define(L, "CAB1", "Cabinet 1");
    assert!(changes(&base, &defined).contains(&Target::Project));
    // The same content with other ids is equal.
    let mut other = base.clone();
    for s in &mut other.structures.segments {
        s.id += 1_000_000;
    }
    assert!(other.structures.same_content(&base.structures));
    assert!(!defined.structures.same_content(&base.structures));
}

#[test]
fn a_page_edit_that_drops_a_keyed_row_stays_a_change_of_the_page() {
    let mut prj = Project::default();
    prj.pages[0].function = "A".into();
    let p = page(&mut prj, "B", "");
    page(&mut prj, "C", "");
    prj.normalize();
    prj.structures.move_segment(F, "C", Some("A")).unwrap();
    assert!(!row(&prj, F, "B").sort_key.is_empty(), "the undefined rows of the level have keys");
    let mut after = prj.clone();
    after.pages[p].function = "C".into();
    after.sync_device_ids();
    assert!(after.structures.segment(F, "B").is_none(), "the sync dropped the keyed row");
    assert_eq!(changes(&prj, &after), BTreeSet::from([Target::Page(after.pages[p].id)]));
    // A move of an undefined identifier is a change of the project.
    let mut moved = prj.clone();
    moved.structures.move_segment(F, "A", None).unwrap();
    assert!(changes(&prj, &moved).contains(&Target::Project));
}

#[test]
fn joining_two_rows_of_one_identifier_keeps_the_key_of_either() {
    let mut prj = Project::default();
    prj.pages[0].function = "A".into();
    page(&mut prj, "B", "");
    prj.normalize();
    prj.structures.move_segment(F, "B", Some("A")).unwrap();
    let key = row(&prj, F, "B").sort_key;
    assert!(!key.is_empty());
    // A second row of B without a key comes first, as two joined files may give it.
    let mut twin = row(&prj, F, "B");
    twin.id = 0;
    twin.sort_key.clear();
    prj.structures.segments.insert(0, twin);
    prj.sync_structure_ids();
    assert_eq!(prj.structures.segments.iter().filter(|s| s.identifier == "B").count(), 1);
    assert_eq!(row(&prj, F, "B").sort_key, key);
}
