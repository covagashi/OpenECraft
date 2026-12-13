use super::*;
use crate::reports::table;
use openecraft_core::analysis::Analysis;
use openecraft_core::forms::{ReportColumn, ReportSort};
use openecraft_core::model::ReportKind;
use openecraft_core::sample::{demo_project, EXAMPLES};

fn col(header: &'static str, format: &str, width: f32) -> ReportColumn {
    ReportColumn { header: header.into(), format: format.into(), width, optional: false, aggregate: None }
}

/// The table of contents as a definition.
fn table_of_contents() -> ReportDef {
    ReportDef {
        name: "table_of_contents".into(),
        root: ReportRoot::Page,
        columns: vec![
            col("Page", "page.name", 1.0),
            ReportColumn { optional: true, ..col("Document kind", "page.document", 1.0) },
            col("Description", "page.description", 4.0),
            col("Type", "page.type", 2.0),
            col("Devices", "page.symbols", 1.0),
        ],
        ..ReportDef::default()
    }
}

/// The equality harness of the plan (decision 5): a definition gives the table of the
/// report function, cell by cell, on the demo and on every example project, in English and
/// in German (headers as shown, so that one the catalog would translate is translated).
fn assert_same(def: &ReportDef, kind: ReportKind) {
    use openecraft_core::params::text;
    use openecraft_i18n::{with_lang, Lang};
    let projects: Vec<(&str, Project)> = std::iter::once(("demo", demo_project())).chain(EXAMPLES.iter().map(|e| (e.key, (e.build)()))).collect();
    for lang in [Lang::En, Lang::De] {
        with_lang(lang, || {
            for (name, prj) in &projects {
                let old = table(prj, &Analysis::build(prj), kind);
                let new = run(prj, def).unwrap();
                let shown = |t: &Table| t.headers.iter().map(|h| text(h).to_string()).collect::<Vec<_>>();
                assert_eq!(shown(&new), shown(&old), "{name} {lang:?}: headers");
                assert_eq!(new.widths, old.widths, "{name}: widths");
                for (i, (a, b)) in new.rows.iter().zip(&old.rows).enumerate() {
                    assert_eq!(a, b, "{name} {lang:?}: row {i}");
                }
                assert_eq!(new.rows.len(), old.rows.len(), "{name}: rows");
                assert_eq!(new.targets, old.targets, "{name}: targets");
            }
        });
    }
}

#[test]
fn the_table_of_contents_runs_from_a_definition_equal_to_its_function() {
    assert_same(&table_of_contents(), ReportKind::TableOfContents);
}

#[test]
fn a_filter_and_sorts_choose_and_order_the_rows() {
    let prj = demo_project();
    let def = ReportDef {
        filter: "page.symbols > 0".into(),
        sorts: vec![ReportSort { format: "page.symbols".into(), descending: true }],
        columns: vec![col("Page", "page.name", 1.0), col("Devices", "page.symbols", 1.0)],
        ..ReportDef::default()
    };
    let t = run(&prj, &def).unwrap();
    let counts: Vec<usize> = t.rows.iter().map(|r| r[1].parse().unwrap()).collect();
    assert!(!counts.is_empty() && counts.iter().all(|&n| n > 0));
    assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{counts:?}");
    assert_eq!(counts.len(), prj.pages.iter().filter(|p| !p.symbols.is_empty()).count());
}

#[test]
fn a_format_that_does_not_parse_is_refused_and_an_empty_optional_column_left_out() {
    let prj = demo_project();
    let bad = ReportDef { columns: vec![col("Page", "page.name &", 1.0)], ..ReportDef::default() };
    assert!(run(&prj, &bad).is_err());
    let def = ReportDef { columns: vec![col("Page", "page.name", 0.0), ReportColumn { optional: true, ..col("Nothing", "\"\"", 1.0) }], ..ReportDef::default() };
    let t = run(&prj, &def).unwrap();
    assert_eq!(t.headers.len(), 1);
    assert_eq!(t.widths, vec![1.0]);
}

#[test]
fn group_formats_make_one_row_of_equal_objects_with_their_aggregates_and_a_total() {
    let prj = demo_project();
    let agg = |header: &'static str, format: &str, a: Aggregate| ReportColumn { aggregate: Some(a), ..col(header, format, 1.0) };
    let def = ReportDef {
        groups: vec!["page.type".into()],
        columns: vec![
            col("Type", "page.type", 1.0),
            agg("Pages", "page.name", Aggregate::Count),
            agg("Devices", "page.symbols", Aggregate::Sum),
            agg("Most", "page.symbols", Aggregate::Max),
            agg("Names", "page.name", Aggregate::List),
        ],
        total: true,
        ..ReportDef::default()
    };
    let t = run(&prj, &def).unwrap();
    let mut types: Vec<String> = Vec::new();
    for p in &prj.pages {
        let ty = run(&prj, &ReportDef { columns: vec![col("Type", "page.type", 1.0)], filter: format!("page.name = \"{}\"", p.name), ..ReportDef::default() }).unwrap().rows[0][0].clone();
        if !types.contains(&ty) {
            types.push(ty);
        }
    }
    assert_eq!(t.sum_rows, 1);
    assert_eq!(t.rows.len(), types.len() + 1, "a row per page type and the total");
    let (groups, total) = t.rows.split_at(types.len());
    assert_eq!(groups.iter().map(|r| r[0].clone()).collect::<Vec<_>>(), types, "in the order of their first page");
    let n = |r: &Vec<String>, i: usize| r[i].parse::<usize>().unwrap();
    assert_eq!(groups.iter().map(|r| n(r, 1)).sum::<usize>(), prj.pages.len());
    let symbols: usize = prj.pages.iter().map(|p| p.symbols.len()).sum();
    assert_eq!(groups.iter().map(|r| n(r, 2)).sum::<usize>(), symbols);
    assert!(groups.iter().all(|r| n(r, 3) <= n(r, 2)));
    assert!(groups.iter().all(|r| r[4].split(", ").count() <= n(r, 1)));
    assert_eq!(total[0], vec![String::new(), prj.pages.len().to_string(), symbols.to_string(), prj.pages.iter().map(|p| p.symbols.len()).max().unwrap().to_string(), all_names(&prj)]);
    assert_eq!(t.targets.first(), Some(&Some((0, 0))), "a group row jumps to its first page");
    assert_eq!(t.targets.last(), Some(&None));
}

/// The different page names, as a list column gives them.
fn all_names(prj: &Project) -> String {
    let mut names: Vec<&str> = Vec::new();
    for p in prj.pages.iter().map(|p| p.name.as_str()).filter(|n| !n.is_empty()) {
        if !names.contains(&p) {
            names.push(p);
        }
    }
    names.join(", ")
}

#[test]
fn quantities_add_up_in_the_unit_of_the_first_and_other_texts_are_errors() {
    let q = |x: f64, u: &str| Value::quantity(x, openecraft_core::format_lang::find_unit(u).unwrap());
    let a = combine(Aggregate::Sum, vec![q(2.0, "m"), q(50.0, "cm")]);
    assert_eq!(a.text(), "2.5 m");
    assert_eq!(combine(Aggregate::Avg, vec![Value::Num(1.0), Value::Num(2.0)]).text(), "1.5");
    assert_eq!(combine(Aggregate::Min, Vec::new()), Value::Empty);
    assert!(matches!(combine(Aggregate::Sum, vec![Value::Num(1.0), Value::Text("x".into())]), Value::Error(_)));
}

#[test]
fn the_built_in_analysis_has_the_definitions_of_the_project_but_none_named_as_a_built_in_report() {
    use openecraft_core::model::ReportId;
    let mut prj = demo_project();
    let def = |name: &str| ReportDef { name: name.into(), columns: vec![col("Page", "page.name", 1.0)], ..ReportDef::default() };
    prj.forms.report_defs = vec![def("page_names"), def("device_list")];
    let an = crate::builtin_analysis(&prj);
    let table = an.report(&prj, ReportId::new("page_names")).expect("the project's report");
    assert_eq!(table.rows.len(), prj.pages.len());
    assert_eq!(an.reports().iter().filter(|r| r.name == "device_list").count(), 1, "the built-in report stays the only one of its name");
    assert_ne!(an.report(&prj, ReportId::new("device_list")).unwrap().headers, table.headers);
}
