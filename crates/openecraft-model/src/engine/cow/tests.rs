use super::*;
use crate::model::{Page, PageKind};

fn two_pages() -> Project {
    Project { pages: vec![Page::new(1, "1", "Supply", PageKind::Schematic), Page::new(2, "2", "Motors", PageKind::Schematic)], ..Default::default() }
}

#[test]
fn reading_copies_nothing_and_gives_no_ops() {
    let prj = two_pages();
    let cow = CopyOnWrite::new(&prj);
    assert_eq!(cow.pages.len(), 2);
    assert!(!cow.written());
    assert!(cow.ops().is_empty());
}

#[test]
fn a_write_goes_to_a_copy_whose_ops_turn_the_project_into_it() {
    let prj = two_pages();
    let mut cow = CopyOnWrite::new(&prj);
    cow.write().pages[1].description = "Pumps".into();
    assert!(cow.written());
    assert_eq!(cow.pages[1].description, "Pumps", "reads see the write");
    assert_eq!(prj.pages[1].description, "Motors", "the project read is not written");
    let ops = cow.ops();
    assert!(!ops.is_empty());
    let mut applied = prj.clone();
    for op in &ops {
        op.apply(&mut applied).unwrap();
    }
    assert_eq!(applied, *cow);
}

#[test]
fn a_write_that_changes_nothing_gives_no_ops() {
    let prj = two_pages();
    let mut cow = CopyOnWrite::new(&prj);
    cow.write().pages[0].name = "1".into();
    assert!(cow.written() && cow.ops().is_empty());
}

#[test]
fn repeated_page_ids_are_set_whole_and_still_apply() {
    let mut prj = two_pages();
    for pg in &mut prj.pages {
        (pg.id, pg.name) = (0, "1".into());
    }
    let mut cow = CopyOnWrite::new(&prj);
    cow.write().pages[1].description = "Pumps".into();
    let mut applied = prj.clone();
    for op in cow.ops() {
        op.apply(&mut applied).unwrap();
    }
    assert_eq!(applied.pages[1].description, "Pumps");
    assert_eq!(applied.pages[0].description, "Supply");
}

#[test]
fn a_direct_one_writes_in_place() {
    let mut prj = two_pages();
    let mut cow = CopyOnWrite::direct(&mut prj);
    cow.write().pages[0].description = "Here".into();
    assert!(!cow.written() && cow.ops().is_empty());
    assert_eq!(prj.pages[0].description, "Here");
}

#[test]
fn a_write_of_one_page_gives_the_ops_of_that_page() {
    let prj = two_pages();
    let mut cow = CopyOnWrite::new(&prj);
    cow.write_page(1).pages[1].description = "Pumps".into();
    cow.write_page(1).next_id += 1;
    let ops = cow.ops();
    assert_eq!(ops, diff(&prj, &cow), "as the whole project compared");
    let mut applied = prj.clone();
    for op in &ops {
        op.apply(&mut applied).unwrap();
    }
    assert_eq!(applied, *cow);
}

#[test]
fn a_write_of_one_page_with_a_repeated_id_compares_the_project_whole() {
    let mut prj = two_pages();
    prj.pages[0].id = 2;
    let mut cow = CopyOnWrite::new(&prj);
    cow.write_page(1).pages[1].description = "Pumps".into();
    let mut applied = prj.clone();
    for op in cow.ops() {
        op.apply(&mut applied).unwrap();
    }
    assert_eq!((applied.pages[0].description.as_str(), applied.pages[1].description.as_str()), ("Supply", "Pumps"));
}

#[test]
fn a_kept_copy_is_read_until_written_and_copied_no_more() {
    let prj = two_pages();
    let mut cow = CopyOnWrite::with_copy(&prj, Some(Box::new(prj.clone())));
    assert!(!cow.written() && cow.ops().is_empty(), "a copy kept is no write");
    cow.write_page(0).pages[0].description = "Mains".into();
    assert!(cow.written());
    assert_eq!(cow.ops(), diff(&prj, &cow));
    assert_eq!(cow.into_copy().unwrap().pages[0].description, "Mains");
}
