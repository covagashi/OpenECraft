//! The report definitions shipped with the program (roadmap 3.20): built-in reports that run
//! from a definition instead of a function.

use openecraft_core::forms::{ReportColumn, ReportDef, ReportRoot};
use openecraft_core::model::ReportKind;
use openecraft_i18n::tr_const;

fn col(header: &'static str, format: &str, width: f32) -> ReportColumn {
    ReportColumn { header: header.into(), format: format.into(), width, ..ReportColumn::default() }
}

/// The definition a built-in report runs from, none for one that keeps its function. The
/// potential list keeps its function: a long `connection_points` value would exceed the
/// formula's value limit (`MAX_SIZE`).
pub fn shipped(k: ReportKind) -> Option<ReportDef> {
    let (root, filter, columns) = match k {
        ReportKind::PlcAssignment => (
            ReportRoot::PlcChannel,
            "",
            vec![
                col(tr_const!("PLC card"), "card", 1.0),
                col(tr_const!("Address"), "address", 1.0),
                col(tr_const!("Type"), "type", 0.8),
                col(tr_const!("Function text"), "function_text", 2.5),
                col(tr_const!("Connected to"), "connected", 3.0),
                col(tr_const!("Location"), "location", 0.8),
            ],
        ),
        ReportKind::TubingList => (
            ReportRoot::Tubing,
            "",
            vec![
                col(tr_const!("Type"), "type", 0.6),
                col(tr_const!("Nominal size"), "size", 0.7),
                col(tr_const!("Medium"), "medium", 1.0),
                col(tr_const!("Part"), "part", 1.1),
                col(tr_const!("Pieces"), "pieces", 0.5),
                col(tr_const!("Total length (m)"), "length_text", 0.8),
                col(tr_const!("Bends"), "bends", 0.5),
                col(tr_const!("Fittings"), "fittings", 2.2),
            ],
        ),
        ReportKind::PctLoops => (
            ReportRoot::PctLoop,
            "",
            vec![
                col(tr_const!("PCT loop"), "name", 0.6),
                col(tr_const!("Description"), "description", 1.6),
                col(tr_const!("Functions"), "functions", 0.9),
                col(tr_const!("Measured variable"), "variable", 0.9),
                col(tr_const!("Range"), "range", 0.9),
                col(tr_const!("Devices"), "devices", 1.3),
                col(tr_const!("Status"), "status", 0.9),
            ],
        ),
        _ => return None,
    };
    Some(ReportDef { name: k.name().into(), root, filter: filter.into(), columns, ..ReportDef::default() })
}
