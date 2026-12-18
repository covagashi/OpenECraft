use super::*;
use crate::engine::{diff, Op, TypedOp};
use crate::geom::p;
use crate::history::History;
use crate::model::{Page, PageKind, SymbolInst};
use std::collections::BTreeMap;

fn project(page: &str) -> Project {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages = vec![Page::new(id, page, "", PageKind::Schematic)];
    prj
}

/// The middle of column `column` and row `row` (1-based) of the first page's frame.
fn cell(prj: &Project, column: usize, row: usize) -> P {
    let f = crate::frame::of_page(prj, 0);
    let a = f.area();
    p(a.min.x + f.column_width() * (column as f32 - 0.5), a.min.y + f.row_height() * (row as f32 - 0.5))
}

fn place(prj: &mut Project, tag: &str) {
    let id = prj.new_id();
    let mut s = SymbolInst { id, ..Default::default() };
    s.set_tag(tag);
    prj.pages[0].symbols.push(s);
}

fn counter(reuse: Reuse) -> Counter {
    Counter { group: DEVICE.into(), prefix: "-K".into(), suffix: String::new(), digits: 0, start: 1, step: 1, reuse, key: None }
}

#[test]
fn a_counter_previews_its_next_value_and_starts_after_the_highest_in_use() {
    let n = Numbering::default();
    assert_eq!(n.preview(&counter(Reuse::Never), ["-K1", "-K4", "-X7", "-K2.1"]), 5);
    assert_eq!(n.preview(&counter(Reuse::Never), []), 1);
    assert_eq!(n.preview(&Counter { start: 10, step: 5, ..counter(Reuse::Never) }, []), 10);
    // The preview changes nothing.
    assert!(n.counters.is_empty() && n.given.is_empty());
}

#[test]
fn a_freed_value_is_given_again_only_when_the_counter_fills_gaps() {
    let mut never = Numbering::default();
    assert_eq!(never.allocate(&counter(Reuse::Never), ["-K1", "-K2"]), "-K3");
    // `-K3` was deleted again: the counter does not go back.
    assert_eq!(never.preview(&counter(Reuse::Never), ["-K1", "-K2"]), 4);
    let mut gaps = Numbering::default();
    assert_eq!(gaps.allocate(&counter(Reuse::FillGaps), ["-K1", "-K3"]), "-K2");
    assert_eq!(gaps.preview(&counter(Reuse::FillGaps), ["-K1", "-K3"]), 4);
    assert_eq!(gaps.preview(&counter(Reuse::FillGaps), ["-K3"]), 1);
}

#[test]
fn two_allocations_never_collide() {
    let mut n = Numbering::default();
    // Nothing placed in between: the values given in the step count as used.
    let a = n.allocate(&counter(Reuse::FillGaps), ["-K2"]);
    let b = n.allocate(&counter(Reuse::FillGaps), ["-K2"]);
    assert_eq!((a.as_str(), b.as_str()), ("-K1", "-K3"));
    // A typed value above the counter is skipped.
    let mut n = Numbering::default();
    n.set_counter(DEVICE, "-K{n}", Some(5));
    assert_eq!(n.allocate(&counter(Reuse::Never), ["-K5", "-K6"]), "-K7");
    assert_eq!(n.counter(DEVICE, "-K{n}"), Some(8));
    assert_eq!(n.given.iter().map(|g| g.value.as_str()).collect::<Vec<_>>(), ["-K7"]);
}

#[test]
fn formats_are_read_with_their_widths_and_refused_with_a_reason() {
    let f = TagFormat::parse("{letter}{page:2}.{column}{row}").unwrap();
    assert!(f.by_place() && !f.has(Field::N));
    assert_eq!(f.fill("Q", "9", "2", "B"), Filled { head: "Q09.2B".into(), counter: None });
    assert_eq!(f.fill("Q", "135", "2", "B").head, "Q135.2B");
    assert_eq!(f.fill("Q", "3.a", "2", "B").head, "Q03.a.2B");
    let f = TagFormat::parse("{page}{column}{letter}{n:2}x").unwrap();
    assert_eq!(f.fill("K", "3", "4", ""), Filled { head: "34K".into(), counter: Some((2, "x".into())) });
    assert!(!TagFormat::parse("{letter}{n}").unwrap().by_place());
    for bad in ["{page}.{n}", "{letter}{lettr}", "{letter}{n}{n}", "{letter}{page", "{letter}}", "{letter}-{n}", "{letter} {n}", "{letter}{n:0}", "{letter}{n:x}"] {
        assert!(TagFormat::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn settings_are_checked_and_default_to_letters_and_counter() {
    let mut s = DeviceTags::default();
    assert!(s.is_default() && s.check().is_ok());
    assert_eq!(s.format_of("Q"), PLAIN);
    s.by_format = true;
    s.letters.insert("Q".into(), "{letter}{page:2}.{column}{row}".into());
    assert_eq!(s.format_of("q"), "{letter}{page:2}.{column}{row}");
    assert_eq!(s.format_of("K"), s.format);
    s.letters.insert("K".into(), "{page}".into());
    assert!(s.check().is_err());
    s.letters.remove("K");
    s.letters.insert("1".into(), "{letter}{n}".into());
    assert!(s.check().is_err());
    s.letters.remove("1");
    s.step = 0;
    assert!(s.check().is_err());
}

#[test]
fn a_device_placed_by_format_is_tagged_by_page_column_and_row() {
    let mut prj = project("9");
    prj.device_tags.by_format = true;
    prj.device_tags.letters.insert("Q".into(), "{letter}{page:2}.{column}{row}".into());
    let at = Some((0, cell(&prj, 2, 2)));
    assert_eq!(prj.preview_device_tag(at, "", "Q", &BTreeSet::new()), "-Q09.2B");
    let q = prj.allocate_device_tag(at, "", "Q");
    assert_eq!(q, "-Q09.2B");
    place(&mut prj, &q);
    // A second breaker in the same place: a suffix, never the same tag.
    let second = prj.allocate_device_tag(at, "", "Q");
    assert_eq!(second, "-Q09.2B.2");
    // Not yet placed, given in the same step: no clash either.
    assert_eq!(prj.allocate_device_tag(at, "", "Q"), "-Q09.2B.3");
    // Other letters follow the project's format, with the structure of the place.
    assert_eq!(prj.allocate_device_tag(Some((0, cell(&prj, 1, 4))), "=A1", "K"), "=A1-K9.1D");
    // Without a place: letters and counter.
    assert_eq!(prj.allocate_device_tag(None, "", "Q"), "-Q1");
}

#[test]
fn a_format_with_a_counter_counts_per_place() {
    let mut prj = project("35");
    prj.device_tags = DeviceTags { by_format: true, format: "{letter}{page}.{n:2}".into(), ..DeviceTags::default() };
    let at = Some((0, cell(&prj, 1, 1)));
    let a = prj.allocate_device_tag(at, "", "A");
    place(&mut prj, &a);
    assert_eq!((a.as_str(), prj.allocate_device_tag(at, "", "A").as_str()), ("-A35.01", "-A35.02"));
    assert_eq!(prj.numbering.counter(DEVICE, "-A35.{n}"), Some(3));
}

#[test]
fn without_the_format_tags_are_letters_and_counter_as_before() {
    let mut prj = project("9");
    place(&mut prj, "-K1");
    place(&mut prj, "-K2");
    let at = Some((0, cell(&prj, 2, 2)));
    assert_eq!(prj.next_tag("", "K"), "-K3");
    assert_eq!(prj.allocate_device_tag(at, "", "K"), "-K3");
    assert_eq!(prj.next_tag("", "K"), "-K4");
    // Cables are counted by letters alone, whatever the format of devices.
    prj.device_tags = DeviceTags { by_format: true, format: "{letter}{n:3}".into(), ..DeviceTags::default() };
    assert_eq!(prj.allocate_tag("", "W"), "-W1");
    assert_eq!(prj.allocate_device_tag(at, "", "K"), "-K004");
}

#[test]
fn every_value_given_is_an_allocate_op_that_undo_takes_back() {
    let prj = project("9");
    let mut after = prj.clone();
    let a = after.allocate_device_tag(None, "", "K");
    place(&mut after, &a);
    let b = after.allocate_device_tag(None, "", "K");
    place(&mut after, &b);
    let ops = diff(&prj, &after);
    let marks: Vec<_> = ops.iter().filter_map(|op| match op {
        TypedOp::Allocate { group, scope, value, before, after } => Some((group.as_str(), scope.as_str(), value.as_str(), *before, *after)),
        _ => None,
    }).collect();
    assert_eq!(marks, [(DEVICE, "-K{n}", "-K1", None, Some(2)), (DEVICE, "-K{n}", "-K2", Some(2), Some(3))]);
    let mut done = prj.clone();
    ops.iter().try_for_each(|op| op.apply(&mut done)).unwrap();
    assert_eq!(done.numbering, after.numbering);
    assert!(done.numbering.given.is_empty());
    ops.iter().rev().try_for_each(|op| op.inverse().apply(&mut done)).unwrap();
    assert_eq!(done, prj);
    // An op whose counter moved meanwhile is stale.
    let mut moved = prj.clone();
    moved.numbering.set_counter(DEVICE, "-K{n}", Some(7));
    assert!(ops.iter().find(|op| matches!(op, TypedOp::Allocate { .. })).unwrap().apply(&mut moved).is_err());
}

#[test]
fn values_given_automatically_are_marked_in_the_history() {
    let prj = project("9");
    let mut history = History::new(&prj);
    let mut working = prj.clone();
    let tag = working.allocate_device_tag(None, "", "K");
    place(&mut working, &tag);
    assert!(history.track_ops(&working, Vec::new(), "place"));
    let txn = &history.log().entries().last().unwrap().txn;
    assert!(txn.ops.iter().any(|op| matches!(op, Op::Typed(TypedOp::Allocate { value, .. }) if *value == "-K1")));
    // A tag typed by hand is no allocation.
    working.numbering.given.clear();
    place(&mut working, "-K7");
    assert!(history.track_ops(&working, Vec::new(), "place"));
    let txn = &history.log().entries().last().unwrap().txn;
    assert!(!txn.ops.iter().any(|op| matches!(op, Op::Typed(TypedOp::Allocate { .. }))));
}

/// A project whose first page is in `=A1` with the contactors `=A1-K1` … `=A1-K7` given by the counter.
fn seven_in_a1() -> Project {
    let mut prj = project("1");
    prj.pages[0].function = "A1".into();
    prj.sync_device_ids();
    for _ in 0..7 {
        let tag = prj.allocate_tag("=A1", "K");
        place(&mut prj, &tag);
    }
    prj.numbering.given.clear();
    prj.sync_device_ids();
    prj
}

fn row(prj: &Project, aspect: crate::model::structure::Aspect, id: &str) -> u64 {
    prj.structures.segment(aspect, id).unwrap().id
}

#[test]
fn a_counter_is_kept_under_the_ids_of_the_structure_and_a_rename_keeps_it() {
    use crate::model::structure::Aspect;
    let mut prj = seven_in_a1();
    let a1 = row(&prj, Aspect::Function, "A1");
    assert_eq!(prj.numbering.counters[DEVICE], BTreeMap::from([(format!("@={a1}-K{{n}}"), 8)]));
    // `=A1-K7` is deleted and `=A1` renamed `=PUMP`: the next contactor is `-K8`, never `-K7` again.
    prj.pages[0].symbols.retain(|s| s.tag != "=A1-K7");
    prj.rename_level(a1, "A1", "PUMP").unwrap();
    for s in &mut prj.pages[0].symbols {
        let tag = s.tag.replace("=A1-", "=PUMP-");
        s.set_tag(&tag);
    }
    prj.sync_device_ids();
    assert_eq!(row(&prj, Aspect::Function, "PUMP"), a1);
    assert_eq!(prj.next_tag("=PUMP", "K"), "=PUMP-K8");
    assert_eq!(prj.allocate_tag("=PUMP", "K"), "=PUMP-K8");
    // A structure of several aspects is kept under the ids of all of them.
    prj.pages[0].location = "CAB1".into();
    prj.sync_device_ids();
    let cab = row(&prj, Aspect::Location, "CAB1");
    prj.allocate_tag("=PUMP+CAB1", "K");
    assert_eq!(prj.numbering.counter(DEVICE, &format!("@={a1}+{cab}-K{{n}}")), Some(2));
}

#[test]
fn a_counter_given_before_its_structure_has_rows_moves_to_their_ids() {
    use crate::model::structure::Aspect;
    let mut prj = project("1");
    // `=NEW` has no row yet: the counter is kept under the text.
    let tag = prj.allocate_tag("=NEW", "K");
    assert_eq!(tag, "=NEW-K1");
    assert_eq!(prj.numbering.counter(DEVICE, "=NEW-K{n}"), Some(2));
    place(&mut prj, &tag);
    prj.sync_device_ids();
    let new = row(&prj, Aspect::Function, "NEW");
    assert_eq!(prj.numbering.counters[DEVICE], BTreeMap::from([(format!("@={new}-K{{n}}"), 2)]));
    // A row that came without the counter moving yet: the counter under the text still counts.
    let mut late = project("1");
    late.pages[0].function = "A1".into();
    late.sync_structure_ids();
    late.numbering.set_counter(DEVICE, "=A1-K{n}", Some(9));
    assert_eq!(late.next_tag("=A1", "K"), "=A1-K9");
}

#[test]
fn a_project_with_counters_under_the_text_of_a_structure_is_converted_when_read() {
    use crate::model::structure::Aspect;
    let prj = seven_in_a1();
    let a1 = row(&prj, Aspect::Function, "A1");
    // The file as versions before the counters were kept by ids wrote it.
    let mut file: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    file["numbering"] = serde_json::json!({ "counters": { "device": { "=A1-K{n}": 8, "=GONE-K{n}": 3, "-K{n}": 4 } } });
    let mut read = Project::from_json(&file.to_string()).unwrap();
    let want = BTreeMap::from([(format!("@={a1}-K{{n}}"), 8), ("=GONE-K{n}".to_string(), 3), ("-K{n}".to_string(), 4)]);
    assert_eq!(read.numbering.counters[DEVICE], want);
    read.pages[0].symbols.retain(|s| s.tag != "=A1-K7");
    assert_eq!(read.next_tag("=A1", "K"), "=A1-K8");
    // Written and read again, the counters stay as they are.
    let again = Project::from_json(&read.to_json()).unwrap();
    assert_eq!(again.numbering.counters[DEVICE], want);
}

#[test]
fn undo_takes_back_a_value_of_a_counter_kept_by_ids_also_by_an_op_of_its_text() {
    use crate::model::structure::Aspect;
    let prj = seven_in_a1();
    let a1 = row(&prj, Aspect::Function, "A1");
    let mut after = prj.clone();
    let tag = after.allocate_tag("=A1", "K");
    place(&mut after, &tag);
    let ops = diff(&prj, &after);
    assert!(ops.iter().any(|op| matches!(op, TypedOp::Allocate { scope, value, .. } if *scope == format!("@={a1}-K{{n}}") && value == "=A1-K8")));
    let mut done = prj.clone();
    ops.iter().try_for_each(|op| op.apply(&mut done)).unwrap();
    assert_eq!(done.numbering, after.numbering);
    ops.iter().rev().try_for_each(|op| op.inverse().apply(&mut done)).unwrap();
    assert_eq!(done, prj);
    // An op written when the counter was kept under the text undoes the counter now under the ids.
    let old = TypedOp::Allocate { group: DEVICE.into(), scope: "=A1-K{n}".into(), value: "=A1-K8".into(), before: Some(8), after: Some(9) };
    old.apply(&mut done).unwrap();
    assert_eq!(done.numbering.counter(DEVICE, &format!("@={a1}-K{{n}}")), Some(9));
    old.inverse().apply(&mut done).unwrap();
    assert_eq!(done.numbering, prj.numbering);
}

#[test]
fn an_identifier_no_longer_used_keeps_its_counter_when_it_comes_back() {
    use crate::model::structure::Aspect;
    let mut prj = seven_in_a1();
    let a1 = row(&prj, Aspect::Function, "A1");
    // Every device of `=A1` is deleted and its page moves away: the row stays for the counter.
    prj.pages[0].symbols.clear();
    prj.pages[0].function = "B1".into();
    prj.sync_device_ids();
    assert!(prj.structure_ids_current());
    assert_eq!(row(&prj, Aspect::Function, "A1"), a1);
    // Back in `=A1`, the next contactor is `-K8`: the numbers on old labels are not given again.
    prj.pages[0].function = "A1".into();
    prj.sync_device_ids();
    assert_eq!(row(&prj, Aspect::Function, "A1"), a1);
    assert_eq!(prj.allocate_tag("=A1", "K"), "=A1-K8");
    // Without a counter the row goes as before.
    prj.numbering.counters.clear();
    prj.pages[0].function = String::new();
    prj.sync_device_ids();
    assert!(prj.structures.segment(Aspect::Function, "A1").is_none());
}

#[test]
fn rows_joined_by_a_rename_bring_their_counters_along() {
    let mut n = Numbering::default();
    n.set_counter(DEVICE, "@=5-K{n}", Some(8));
    n.set_counter(DEVICE, "@=6-K{n}", Some(3));
    n.set_counter(DEVICE, "@=5+9-Q{n}", Some(2));
    n.set_counter(DEVICE, "-K{n}", Some(4));
    n.join_rows(&[(5, 6)]);
    let want = BTreeMap::from([("@=6-K{n}".to_string(), 8), ("@=6+9-Q{n}".to_string(), 2), ("-K{n}".to_string(), 4)]);
    assert_eq!(n.counters[DEVICE], want);
    assert_eq!(n.row_ids(), BTreeSet::from([6, 9]));
}
