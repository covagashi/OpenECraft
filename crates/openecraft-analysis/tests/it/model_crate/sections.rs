#![allow(unused_imports)]
use openecraft_core::sections::*;
// uses of the module
use openecraft_core::model::structure::PageNumbers;
use openecraft_core::model::{Page, Project, Section};
use openecraft_i18n::tr_const;
use std::collections::{HashMap, HashSet};
use openecraft_core::model::PageKind;

fn names(prj: &Project) -> Vec<&str> {
    prj.pages.iter().map(|p| p.name.as_str()).collect()
}

/// Cover page 1, section 1 with pages 1.1 and 1.2 and subsection 1.1 with page 1.1.1.
fn project() -> (Project, u64, u64) {
    let mut prj = Project::default();
    prj.pages[0].kind = PageKind::Cover;
    let a = add(&mut prj, 0, "Supply");
    let b = add(&mut prj, a, "Main feed");
    for s in [b, a, a] {
        let id = prj.new_id();
        let mut pg = openecraft_core::model::Page::new(id, &next_page_name(&prj, s), "", PageKind::Schematic);
        pg.section = s;
        prj.pages.push(pg);
    }
    sort_pages(&mut prj);
    (prj, a, b)
}

#[test]
fn page_names_include_the_section_numbers() {
    let (prj, a, b) = project();
    assert_eq!(names(&prj), ["1", "1.1", "1.2", "1.1.1"]);
    assert_eq!(full_number(&prj, b), "1.1");
    assert_eq!(title(&prj, a), "1  Supply");
    assert_eq!(local_name(&prj, 3), "1");
    assert_eq!(tree(&prj), [(a, 0), (b, 1)]);
    assert_eq!(next_page_name(&prj, a), "1.3");
    assert_eq!(next_page_name(&prj, 0), "2");
}

#[test]
fn renumbering_a_section_renames_its_pages_and_subsections() {
    let (mut prj, a, b) = project();
    prj.pages[2].locked = true;
    set_number(&mut prj, a, "4").unwrap();
    assert_eq!(names(&prj), ["1", "4.1", "1.2", "4.1.1"]);
    assert!(set_number(&mut prj, b, "").is_err());
    assert!(set_number(&mut prj, b, "2.1").is_err());
    let c = add(&mut prj, a, "");
    assert_eq!(full_number(&prj, c), "4.2");
    assert!(set_number(&mut prj, c, "1").is_err());
}

#[test]
fn moving_pages_and_sections_keeps_the_tree_order() {
    let (mut prj, a, b) = project();
    let c = add(&mut prj, 0, "Controls");
    // Page 1.2 goes to section 2 and keeps its number there.
    let at = move_page(&mut prj, 2, c).unwrap();
    assert_eq!((at, names(&prj)), (3, vec!["1", "1.1", "1.1.1", "2.2"]));
    // Section 1.1 moves to the top level: number 1 is taken there, it becomes 3.
    set_parent(&mut prj, b, 0).unwrap();
    assert_eq!(names(&prj), ["1", "1.1", "2.2", "3.1"]);
    assert!(set_parent(&mut prj, a, a).is_err());
    // Section 3 moves up: it swaps place and number with section 2.
    assert!(move_section(&mut prj, b, true));
    assert_eq!(names(&prj), ["1", "1.1", "2.1", "3.2"]);
    assert!(!move_section(&mut prj, a, true));
}

#[test]
fn deleting_a_section_moves_its_content_to_the_parent() {
    let (mut prj, a, b) = project();
    let c = add(&mut prj, b, "");
    delete(&mut prj, b).unwrap();
    assert_eq!(names(&prj), ["1", "1.1", "1.2", "1.3"]);
    assert_eq!(get(&prj, c).map(|s| s.parent), Some(a));
    assert_eq!(full_number(&prj, c), "1.1");
    delete(&mut prj, a).unwrap();
    assert_eq!(names(&prj), ["1", "2", "3", "4"]);
    assert_eq!(full_number(&prj, c), "1");
    assert!(delete(&mut prj, a).is_err());
}

#[test]
fn renumber_counts_every_level_from_one() {
    let (mut prj, a, b) = project();
    let c = add(&mut prj, 0, "");
    set_number(&mut prj, a, "7").unwrap();
    set_number(&mut prj, b, "B").unwrap();
    set_number(&mut prj, c, "9").unwrap();
    assert_eq!(renumbered(&prj)[&b], "1.1");
    assert_eq!(renumber(&mut prj), 3);
    assert_eq!(names(&prj), ["1", "1.1", "1.2", "1.1.1"]);
    assert_eq!(full_number(&prj, c), "2");
}

#[test]
fn pages_of_unknown_sections_are_top_level_pages() {
    let (mut prj, _, _) = project();
    prj.pages[0].section = 999;
    assert_eq!(of_page(&prj, 0), 0);
    sort_pages(&mut prj);
    assert_eq!(names(&prj)[0], "1");
}

#[test]
fn section_numbers_are_letters_and_digits() {
    let mut prj = Project::new_default();
    let id = add(&mut prj, 0, "A");
    for bad in ["-1", "0", "01", "a b", "1/2"] {
        assert!(set_number(&mut prj, id, bad).is_err(), "{bad}");
    }
    assert!(set_number(&mut prj, id, "A").is_ok());
    assert!(set_number(&mut prj, id, "12").is_ok());
}

#[test]
fn a_page_moves_between_pages_of_a_section() {
    let (mut prj, a, b) = project();
    // Page 1.2 goes before page 1.1 of its own section: the order changes, the name stays.
    assert_eq!(moved_name(&prj, 2, a), "1.2");
    let at = move_page_to(&mut prj, 2, a, Some(1)).unwrap();
    assert_eq!((at, names(&prj)), (1, vec!["1", "1.2", "1.1", "1.1.1"]));
    // Page 1 goes into section 1.1 before its page 1.1.1: number 1 is taken there.
    assert_eq!(moved_name(&prj, 0, b), "1.1.2");
    let at = move_page_to(&mut prj, 0, b, Some(3)).unwrap();
    assert_eq!((at, names(&prj)), (2, vec!["1.2", "1.1", "1.1.2", "1.1.1"]));
    // A page of another section as `before` puts it after the section's pages.
    let at = move_page_to(&mut prj, 0, 0, Some(1)).unwrap();
    assert_eq!((at, names(&prj)), (0, vec!["2", "1.1", "1.1.2", "1.1.1"]));
    prj.pages[1].locked = true;
    assert!(move_page_to(&mut prj, 1, 0, None).is_err());
    assert!(move_page_to(&mut prj, 9, 0, None).is_err());
}

#[test]
fn pages_without_sections_are_reordered() {
    let mut prj = Project::default();
    for _ in 0..2 {
        let at = prj.pages.len();
        openecraft_core::ops::add_page(&mut prj, PageKind::Schematic, at);
    }
    assert_eq!(names(&prj), ["1", "2", "3"]);
    assert_eq!(move_page_to(&mut prj, 2, 0, Some(0)), Ok(0));
    assert_eq!(names(&prj), ["3", "1", "2"]);
    assert_eq!(move_page_to(&mut prj, 0, 0, None), Ok(2));
    assert_eq!(names(&prj), ["1", "2", "3"]);
}

#[test]
fn a_section_moves_before_a_sibling_and_into_another_section() {
    let (mut prj, a, b) = project();
    let c = add(&mut prj, 0, "Controls");
    let d = add(&mut prj, 0, "Field");
    // Section 3 goes before section 1: the numbers keep counting in tree order.
    assert_eq!(number_after_move(&prj, d, 0, Some(a)).as_deref(), Ok("1"));
    move_section_to(&mut prj, d, 0, Some(a)).unwrap();
    assert_eq!(children(&prj, 0), [d, a, c]);
    assert_eq!((full_number(&prj, a), full_number(&prj, b)), ("2".into(), "2.1".into()));
    assert_eq!(names(&prj), ["1", "2.1", "2.2", "2.1.1"]);
    // Section 2.1 goes into section 3 as its last subsection, then back before nothing.
    assert_eq!(number_after_move(&prj, b, c, None).as_deref(), Ok("3.1"));
    move_section_to(&mut prj, b, c, None).unwrap();
    assert_eq!(names(&prj), ["1", "2.1", "2.2", "3.1.1"]);
    // Moving a section onto its old place changes nothing; into itself fails.
    move_section_to(&mut prj, a, 0, Some(c)).unwrap();
    assert_eq!(children(&prj, 0), [d, a, c]);
    assert!(number_after_move(&prj, c, b, None).is_err());
    assert_eq!(full_number(&prj, b), "3.1");
}

#[test]
fn new_pages_continue_numeric_stems_of_imported_alphabetic_subpages() {
    let mut prj=Project::default();prj.pages[0].name="1.a".into();
    for name in ["2.b","20a","0009.c","Legend"] {
        let id=prj.new_id();prj.pages.push(openecraft_core::model::Page::new(id,name,"",PageKind::Schematic));
    }
    assert_eq!(next_page_name(&prj,0),"21");
    let before=prj.pages.clone();
    let added=openecraft_core::ops::add_page_in(&mut prj,PageKind::Schematic,0);
    assert_eq!(prj.pages[added].name,"21");assert_eq!(&prj.pages[..before.len()],&before);
    assert_eq!(next_page_name(&prj,0),"22");
}

#[test]
fn subpage_numbering_keeps_section_scope_and_global_name_collisions() {
    let (mut prj,a,b)=project();
    for page in prj.pages.iter_mut().filter(|p|p.section==a) {page.name.push_str(".a");}
    prj.pages[0].name="1.3".into();
    assert_eq!(next_page_name(&prj,a),"1.4");
    assert_eq!(next_page_name(&prj,b),"1.1.2");
    let at=openecraft_core::ops::add_page_in(&mut prj,PageKind::Schematic,a);
    assert_eq!(prj.pages[at].name,"1.4");assert_eq!(prj.pages[at].section,a);
}

#[test]
fn very_large_imported_page_numbers_do_not_overflow() {
    let mut prj=Project::default();prj.pages[0].name="18446744073709551615.a".into();
    assert_eq!(next_page_name(&prj,0),"1");
    prj.pages[0].name="4294967295.a".into();
    assert_eq!(next_page_name(&prj,0),"4294967296");
}

/// Issue #829: sections C and D, pages named without a dot (C1).
#[test]
fn pages_are_named_without_a_separator_when_the_project_sets_none() {
    let mut prj = Project::default();
    let c = add(&mut prj, 0, "");
    set_number(&mut prj, c, "C").unwrap();
    let d = add(&mut prj, 0, "");
    set_number(&mut prj, d, "D").unwrap();
    set_page_separator(&mut prj, "").unwrap();
    assert_eq!((page_separator(&prj), prefix(&prj, c)), ("", "C".to_string()));
    let first = openecraft_core::ops::add_page_in(&mut prj, PageKind::Schematic, c);
    assert_eq!(prj.pages[first].name, "C1");
    // A page of the top level named C3 keeps its name in section C …
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "C3", "", PageKind::Schematic));
    let last = prj.pages.len() - 1;
    let at = move_page(&mut prj, last, c).unwrap();
    assert_eq!((prj.pages[at].name.as_str(), local_name(&prj, at)), ("C3", "3"));
    // … and keeps its number in section D.
    let at = move_page(&mut prj, at, d).unwrap();
    assert_eq!(prj.pages[at].name, "D3");
    let at = move_page(&mut prj, at, c).unwrap();
    let all = openecraft_core::numbering::PageNumbering::default();
    openecraft_core::numbering::renumber_pages(&mut prj, &all);
    assert_eq!(names(&prj), ["1", "C1", "C2"]);
    assert_eq!(prj.pages[at].name, "C2");
    // Renumbering the section and the sections themselves keeps the form.
    set_number(&mut prj, c, "B").unwrap();
    assert_eq!(names(&prj), ["1", "B1", "B2"]);
    let all = openecraft_core::numbering::PageNumbering { sections: true, ..all };
    openecraft_core::numbering::renumber_pages(&mut prj, &all);
    assert_eq!(names(&prj), ["1", "11", "12"]);
}

#[test]
fn changing_the_separator_renames_the_pages_of_the_sections() {
    let (mut prj, a, b) = project();
    prj.pages[2].locked = true;
    set_page_separator(&mut prj, "-").unwrap();
    // Only between the section and the page number: the levels keep their dots.
    assert_eq!(names(&prj), ["1", "1-1", "1.2", "1.1-1"]);
    assert_eq!((prefix(&prj, a), prefix(&prj, b)), ("1-".to_string(), "1.1-".to_string()));
    assert_eq!(next_page_name(&prj, a), "1-2");
    set_page_separator(&mut prj, ".").unwrap();
    assert_eq!(names(&prj), ["1", "1.1", "1.2", "1.1.1"]);
    assert_eq!(prj.structures.page_separator, None);
    for bad in ["a", "1", " ", "/", "--"] {
        assert!(set_page_separator(&mut prj, bad).is_err(), "{bad}");
    }
    // Page 1.11 of section 1 and page 11.1 of section 11 would both be 111.
    let c = add(&mut prj, 0, "");
    set_number(&mut prj, c, "11").unwrap();
    for (name, section) in [("1.11", a), ("11.1", c)] {
        let mut pg = Page::new(prj.new_id(), name, "", PageKind::Schematic);
        pg.section = section;
        prj.pages.push(pg);
    }
    let before = prj.clone();
    assert!(set_page_separator(&mut prj, "").is_err());
    assert_eq!(prj, before);
    // Two pages of the top level that already share a name do not stop it.
    let (mut prj, a, _) = project();
    for _ in 0..2 {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, "9", "", PageKind::Schematic));
    }
    set_page_separator(&mut prj, "").unwrap();
    assert_eq!(names(&prj), ["1", "11", "12", "1.11", "9", "9"]);
    assert_eq!(prefix(&prj, a), "1");
}

#[test]
fn a_top_level_page_with_the_prefix_of_a_section_keeps_its_name_there() {
    let (mut prj, a, _) = project();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "1.7", "", PageKind::Schematic));
    let top = prj.pages.len() - 1;
    assert_eq!(moved_name(&prj, top, a), "1.7");
    // A name without the section's prefix gets it in front.
    prj.pages[top].name = "C3".into();
    assert_eq!(moved_name(&prj, top, a), "1.C3");
}

#[test]
fn the_separator_is_kept_in_the_project_file() {
    let mut prj = Project::default();
    set_page_separator(&mut prj, "").unwrap();
    let text = serde_json::to_string(&prj.structures).unwrap();
    assert!(text.contains("\"page_separator\":\"\""), "{text}");
    let back: openecraft_core::model::structure::Structures = serde_json::from_str(&text).unwrap();
    assert_eq!(back.page_separator.as_deref(), Some(""));
    assert!(!serde_json::to_string(&Project::default().structures).unwrap().contains("page_separator"));
}

#[test]
fn a_placed_section_keeps_its_number_at_the_front_and_at_the_end() {
    let (mut prj, a, b) = project();
    let c = add(&mut prj, 0, "Controls");
    let d = add(&mut prj, 0, "Field");
    place_section(&mut prj, d, 0, Some(a)).unwrap();
    assert_eq!(children(&prj, 0), [d, a, c]);
    assert_eq!([d, a, c].map(|s| full_number(&prj, s)), ["3", "1", "2"]);
    // To the end of the top level; its subsection and pages keep their names.
    place_section(&mut prj, a, 0, None).unwrap();
    assert_eq!(children(&prj, 0), [d, c, a]);
    assert_eq!(names(&prj), ["1", "1.1", "1.2", "1.1.1"]);
    // Into another section the number stays when it is free there.
    place_section(&mut prj, b, c, None).unwrap();
    assert_eq!(full_number(&prj, b), "2.1");
    assert_eq!(names(&prj), ["1", "2.1.1", "1.1", "1.2"]);
    assert!(place_section(&mut prj, c, b, None).is_err());
}
