use super::*;
use openecraft_core::model::{DeviceData, Page};
use openecraft_core::structure::Aspect;

fn project() -> Project {
    let mut prj = Project::default();
    let page = |name: &str, function: &str, location: &str, document: &str| {
        let mut pg = Page::default();
        (pg.name, pg.function, pg.location) = (name.into(), function.into(), location.into());
        if !document.is_empty() {
            pg.designation.insert("document".into(), document.into());
        }
        pg
    };
    prj.pages = vec![page("1", "POWER", "CAB1", "EFS"), page("2", "POWER", "CAB1", "EFS"), page("3", "CONTROL", "CAB1", "LPS")];
    prj.structures.define(Aspect::Function, "POWER", "Power supply");
    prj.structures.define(Aspect::Function, "POWER.1", "");
    prj.structures.define(Aspect::Location, "CAB1", "Control cabinet");
    prj.structures.define_code("document", "LPS", "Parts lists", None);
    prj.structures.define_code("document", "EFS", "Circuit diagrams", None);
    for tag in ["=POWER+CAB1-Q1", "=POWER+CAB1-F1", "=CONTROL+CAB1-K1"] {
        prj.devices.insert(tag.into(), DeviceData::default());
    }
    prj
}

#[test]
fn every_identifier_and_code_with_its_description_and_use() {
    let prj = project();
    let t = structure_overview(&prj);
    assert_eq!(t.header_texts(), ["Aspect", "Identifier", "Description", "Pages", "Devices"]);
    let rows: Vec<Vec<&str>> = t.rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    assert_eq!(
        rows,
        [
            ["Function", "=CONTROL", "", "1", "1"],
            ["Function", "=POWER", "Power supply", "2", "2"],
            ["Function", "=POWER.1", "Power supply", "0", "0"],
            ["Location", "+CAB1", "Control cabinet", "3", "3"],
            ["Document kind", "&LPS", "Parts lists", "1", ""],
            ["Document kind", "&EFS", "Circuit diagrams", "2", ""],
        ]
    );
    // Rows jump to the first page with the identifier.
    assert_eq!(t.targets[0], Some((2, 0)));
    assert_eq!(t.targets[2], None);
    assert_eq!(t.targets[5], Some((0, 0)));
}

#[test]
fn the_levels_of_the_page_tree_come_first() {
    let mut prj = project();
    prj.structures.page_tree = vec!["document".into(), "location".into()];
    let t = structure_overview(&prj);
    let ids: Vec<&str> = t.rows.iter().map(|r| r[1].as_str()).collect();
    assert_eq!(ids, ["&LPS", "&EFS", "+CAB1", "=CONTROL", "=POWER", "=POWER.1"]);
}

#[test]
fn a_project_without_structure_has_no_rows() {
    assert!(structure_overview(&Project::default()).rows.is_empty());
}
