use super::*;
use crate::engine::{diff, Op, TypedOp};
use crate::geom::p;
use crate::history::History;
use crate::model::{Page, PageKind, SymbolInst};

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
    Counter { group: DEVICE.into(), prefix: "-K".into(), suffix: String::new(), digits: 0, start: 1, step: 1, reuse }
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
