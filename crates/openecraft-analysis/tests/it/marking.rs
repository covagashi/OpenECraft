use openecraft_core::marking::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::sample::demo_project;

use openecraft_core::model::Project;

/// The demo with numbered wires, its markers and its analysis.
fn demo() -> (Project, Analysis) {
    let mut prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    openecraft_core::wirenum::renumber(&mut prj, &an.open, &an.netlist, true);
    let an = openecraft_analysis::checked_analysis(&prj);
    (prj, an)
}

#[test]
fn marker_material_in_the_bill_of_materials_and_report() {
    let (prj, an) = demo();
    let markers = markers(&prj, &an.index, &an.connections);
    let bom = &an.report(&prj, openecraft_core::model::ReportKind::BillOfMaterials).unwrap();
    for (part, n) in material(&markers) {
        let row = bom.rows.iter().find(|r| r[3] == part).unwrap_or_else(|| panic!("{part} in the BOM"));
        assert_eq!(row[1], n.to_string(), "{part}");
    }
    assert_eq!(an.report(&prj, openecraft_core::model::ReportKind::Marking).unwrap().rows.len(), markers.len());
}
