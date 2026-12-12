#![allow(unused_imports)]
use openecraft_core::index::*;
// uses of the module
use openecraft_core::geom::P;
use openecraft_core::model::{natural_cmp, DeviceBoxRole, InterruptionMode, PageKind, Project, XrefPage, XrefStructure};
use openecraft_core::structure;
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, HashMap};
use openecraft_core::index::query::IndexDb;
use openecraft_core::geom::p;
use openecraft_core::model::{Page, SymbolInst};

#[test]
fn cross_references_name_the_document_kind_of_the_target_page() {
    let mut prj = project();
    let idx = Index::build(&prj);
    let loc = idx.interruption_targets(&prj, &prj.pages[0].symbols[0].interruption_key(), prj.pages[0].symbols[0].id)[0];
    let (target, other) = (loc.page, 1 - loc.page);
    for pg in &mut prj.pages {
        pg.function.clear();
    }
    let plain = loc.reference(&prj);
    prj.pages[target].designation.insert("document".into(), "EFS".into());
    assert_eq!(loc.reference(&prj), format!("&EFS{plain}"));
    // Shown in full only from a page of another designation.
    assert_eq!(loc.reference_from(&prj, other), format!("&EFS{plain}"));
    prj.pages[other].designation.insert("document".into(), "EFS".into());
    assert_eq!(loc.reference_from(&prj, other), plain);
}

/// Four interruption points named `A` on two pages, and a coil on page 2.
fn project() -> Project {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    prj.pages[1].function = "A2".into();
    for (page, x) in [(0, 300.0), (0, 60.0), (1, 60.0), (1, 200.0)] {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(x, 100.0), label: "A".into(), ..Default::default() });
    }
    prj
}

#[test]
fn reference_format_and_structure() {
    let mut prj = project();
    let idx = Index::build(&prj);
    let loc = idx.interruptions["A"].iter().find(|l| l.page == 1).copied().unwrap();
    assert!(loc.reference_from(&prj, 0).starts_with("=A2/2."), "another structure is shown");
    assert!(loc.reference_from(&prj, 1).starts_with("/2."));
    prj.xref.structure = XrefStructure::Never;
    assert!(loc.reference_from(&prj, 0).starts_with("/2."));
    prj.xref.structure = XrefStructure::Always;
    assert!(loc.reference_from(&prj, 1).starts_with("=A2/2."));

    prj.xref = openecraft_core::model::CrossRefs { prefix: String::new(), separator: "-".into(), row: true, ..Default::default() };
    let r = openecraft_core::frame::reference(&prj, 1, loc.pos);
    let frame = openecraft_core::frame::of_page(&prj, 1);
    assert_eq!(r, format!("2-{}-{}", frame.column_of(loc.pos), frame.row_of(loc.pos)));
    assert!(!prj.xref.is_default());
}

#[test]
fn references_within_a_section_name_the_page_by_its_number_in_the_section() {
    let mut prj = Project::default();
    let one = openecraft_core::sections::add(&mut prj, 0, "Supply");
    let two = openecraft_core::sections::add(&mut prj, 0, "Control");
    for (name, section) in [("1.14", one), ("1.19", one), ("2.2", two)] {
        let id = prj.new_id();
        let mut pg = Page::new(id, name, "", PageKind::Schematic);
        pg.section = section;
        let id = prj.new_id();
        pg.symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(60.0, 100.0), label: "A".into(), ..Default::default() });
        prj.pages.push(pg);
    }
    let idx = Index::build(&prj);
    let at = |page: usize| idx.interruptions["A"].iter().find(|l| l.page == page).copied().unwrap();
    let columns: Vec<String> = (0..prj.pages.len()).map(|page| openecraft_core::frame::of_page(&prj, page).column_of(p(60.0, 100.0)).to_string()).collect();
    let column = |page: usize| columns[page].clone();
    let (same, other) = (at(2), at(3));
    assert_eq!(prj.xref.page, XrefPage::Full);
    assert_eq!(same.reference_from(&prj, 1), format!("/1.19.{}", column(2)), "full name by default");

    prj.xref.page = XrefPage::LocalInSection;
    assert!(!prj.xref.is_default());
    assert_eq!(same.reference_from(&prj, 1), format!("/19.{}", column(2)), "same section");
    assert_eq!(other.reference_from(&prj, 1), format!("/2.2.{}", column(3)), "another section");
    assert_eq!(same.reference(&prj), format!("/1.19.{}", column(2)), "absolute locations keep the full name");
    // A top-level page of that number: the short name would mean it, so the full one stays.
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "19", "", PageKind::Schematic));
    assert_eq!(same.reference_from(&prj, 1), format!("/1.19.{}", column(2)), "ambiguous");
    let json = serde_json::to_string(&prj.xref).unwrap();
    assert!(json.contains("LocalInSection"), "{json}");
    assert!(!serde_json::to_string(&openecraft_core::model::CrossRefs::default()).unwrap().contains("page"));
}

#[test]
fn chained_interruption_points_refer_to_the_next_and_previous_page() {
    let mut prj = Project::default();
    for name in ["2", "3", "4"] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", PageKind::Schematic));
    }
    // rot 3: the arrow points right (outgoing), rot 1: left (incoming).
    let mut put = |page: usize, x: f32, y: f32, rot: u8| {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(x, y), rot, label: "+24V".into(), ..Default::default() });
        id
    };
    let out1 = put(0, 380.0, 100.0, 3);
    let in2 = put(1, 20.0, 100.0, 1);
    let out2 = put(1, 380.0, 100.0, 3);
    let in3a = put(2, 20.0, 100.0, 1);
    let in3b = put(2, 20.0, 200.0, 1);
    let out3 = put(2, 380.0, 100.0, 3);
    let in4 = put(3, 20.0, 100.0, 1);
    prj.xref.interruptions = InterruptionMode::Chain;
    let idx = Index::build(&prj);
    let ids = |me: u64| idx.interruption_targets(&prj, "+24V", me).iter().map(|l| l.sym_id).collect::<Vec<_>>();
    assert_eq!(ids(out1), [in2]);
    assert_eq!(ids(in2), [out1]);
    assert_eq!(ids(out2), [in3a, in3b], "both points the conductor comes in at");
    assert_eq!(ids(in3a), [out2]);
    assert_eq!(ids(in3b), [out2]);
    assert_eq!(ids(out3), [in4]);
    assert_eq!(ids(in4), [out3]);
    assert!(openecraft_core::analysis::Analysis::build(&prj).issues.iter().all(|i| !i.message().contains("no counterpart")));
}

#[test]
fn the_direction_property_makes_a_point_incoming_or_outgoing_whatever_its_arrow() {
    use openecraft_core::properties::Object;
    use openecraft_core::references::DIRECTION_PROPERTY;
    let mut prj = Project::default();
    for name in ["2", "3"] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", PageKind::Schematic));
    }
    // Power flowing left to right: the arrows point right (rot 3), also those of the
    // points the rows come in at; one points left (rot 1) and goes on all the same.
    let mut put = |page: usize, x: f32, rot: u8| {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(x, 100.0), rot, label: "L1".into(), ..Default::default() });
        id
    };
    let out1 = put(0, 380.0, 3);
    let in2 = put(1, 20.0, 3);
    let out2 = put(1, 380.0, 1);
    let in3 = put(2, 20.0, 3);
    prj.xref.interruptions = InterruptionMode::Chain;
    let targets = |prj: &Project, me: u64| Index::build(prj).interruption_targets(prj, "L1", me).iter().map(|l| l.sym_id).collect::<Vec<_>>();
    assert_eq!(targets(&prj, out1), [out2], "the arrow to the left counts as incoming");
    assert_eq!(targets(&prj, in2), [in3], "an arrow to the right counts as outgoing");
    for (id, value) in [(in2, "incoming"), (out2, "outgoing"), (in3, "Incoming")] {
        openecraft_core::tables::set_property(&mut prj, &Object::Function(id), DIRECTION_PROPERTY, value).unwrap();
    }
    let stored = |prj: &Project, id: u64| prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.id == id).unwrap().values[DIRECTION_PROPERTY].clone();
    assert_eq!(stored(&prj, in2), "Incoming", "the choice as the property lists it");
    assert_eq!(targets(&prj, out1), [in2]);
    assert_eq!(targets(&prj, in2), [out1]);
    assert_eq!(targets(&prj, out2), [in3]);
    assert_eq!(targets(&prj, in3), [out2]);
    assert!(openecraft_core::tables::set_property(&mut prj, &Object::Function(in2), DIRECTION_PROPERTY, "sideways").is_err());
    // Without a value the arrow decides again: both points of the page go on.
    openecraft_core::tables::set_property(&mut prj, &Object::Function(in2), DIRECTION_PROPERTY, "").unwrap();
    assert_eq!(targets(&prj, out1), [in2, out2]);
}

#[test]
fn a_chain_runs_on_from_the_first_page_and_back_from_the_last_whatever_the_arrows() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    let mut put = |page: usize, rot: u8| {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(200.0, 100.0), rot, label: "L+".into(), ..Default::default() });
        id
    };
    // The first page's point comes in, the last page's goes out: drawn the wrong way.
    let (first, last) = (put(0, 1), put(1, 3));
    prj.xref.interruptions = InterruptionMode::Chain;
    let idx = Index::build(&prj);
    let ids = |me: u64| idx.interruption_targets(&prj, "L+", me).iter().map(|l| l.sym_id).collect::<Vec<_>>();
    assert_eq!(ids(first), [last]);
    assert_eq!(ids(last), [first]);
}
