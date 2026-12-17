use super::*;
use crate::model::page_types::PageType;
use crate::model::{Page, PageKind};

#[test]
fn the_view_of_a_component_keeps_which_pages_are_analysed() {
    let mut prj = Project::default();
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    prj.pages = vec![Page::new(1, "1", "", PageKind::Schematic), Page::new(2, "2", "", PageKind::Schematic)];
    prj.pages[1].type_key = "draft".into();
    let v = view(&prj, 0, &[], &BTreeSet::new());
    assert_eq!(v.pages.iter().map(|p| v.analysed(p)).collect::<Vec<_>>(), [true, false]);
}
