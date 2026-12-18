//! The analysis of a project with the built-in checks and reports, and the exports
//! that need it. Core takes the analysis and the reports from its callers; this crate
//! holds the built-in registries ([`checks::builtin`], [`reports::builtin`]) and puts
//! the analysis together with them.

pub mod checks;
pub mod incoming;
pub mod report_def;
pub mod reports;

use openecraft_core::analysis::Analysis;
use openecraft_core::archive::ArchiveOptions;
use openecraft_core::model::Project;
use openecraft_core::verify::Verification;

/// The analysis with the built-in reports and the report definitions of the project.
pub fn builtin_analysis(prj: &Project) -> Analysis {
    let mut an = Analysis::build(prj);
    an.set_reports(builtin_reports(prj));
    an
}

/// The built-in reports and, after them, the report definitions of the project, but one
/// that has the name of a built-in report. Without plugins there are no code steps: the
/// table of a definition that names one says so.
pub fn builtin_reports(prj: &Project) -> Vec<openecraft_core::ext::Report> {
    let mut out = reports::builtin();
    for r in report_def::reports(prj, &Default::default()) {
        if !out.iter().any(|o| o.name == r.name) {
            out.push(r);
        }
    }
    out
}

/// The analysis with the built-in reports and the issues of the built-in checks.
pub fn checked_analysis(prj: &Project) -> Analysis {
    let mut an = builtin_analysis(prj);
    an.issues = checks::run_builtin(prj, &an);
    an
}

/// One page as SVG, drawn with the built-in analysis.
pub fn page_svg(prj: &Project, page_i: usize) -> String {
    openecraft_core::svg::page_svg_with(prj, &builtin_analysis(prj), page_i)
}

/// Pages as one DXF drawing, drawn with the built-in analysis.
pub fn pages_dxf(prj: &Project, pages: &[usize]) -> String {
    openecraft_core::dxf::pages_dxf_with(prj, &builtin_analysis(prj), pages, true)
}

/// The archive of a project with the PDF drawn with the built-in reports.
pub fn archive(prj: &Project, opts: &ArchiveOptions) -> Result<Vec<u8>, String> {
    openecraft_core::archive::archive_with(prj, opts, builtin_reports(prj))
}

/// Checks a project against the analysis with the built-in checks.
pub fn verify(prj: &Project) -> Verification {
    openecraft_core::verify::verify_with(prj, &checked_analysis(prj))
}
