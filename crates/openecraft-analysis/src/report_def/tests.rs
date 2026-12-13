use super::*;
use crate::reports::table;
use openecraft_core::analysis::Analysis;
use openecraft_core::forms::{ReportColumn, ReportSort};
use openecraft_core::model::ReportKind;
use openecraft_core::sample::{demo_project, EXAMPLES};

fn col(header: &'static str, format: &str, width: f32) -> ReportColumn {
    ReportColumn { header: header.into(), format: format.into(), width, ..ReportColumn::default() }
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
                assert_eq!((&new.tag_columns, &new.device_link_columns, new.sum_rows), (&old.tag_columns, &old.device_link_columns, old.sum_rows), "{name}: tag and link columns, sum rows");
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

#[test]
fn device_and_cable_rows_lead_to_their_main_function_and_definition_line_and_columns_mark_tags() {
    let prj = demo_project();
    let def = ReportDef {
        root: ReportRoot::Device,
        columns: vec![ReportColumn { tags: true, device_links: true, ..col("Device", "device.tag", 1.0) }, col("Text", "device.description", 1.0)],
        ..ReportDef::default()
    };
    let t = run(&prj, &def).unwrap();
    assert_eq!((t.tag_columns.clone(), t.device_link_columns.clone()), (vec![0], vec![0]));
    for (row, target) in t.rows.iter().zip(&t.targets) {
        let (page, id) = target.unwrap_or_else(|| panic!("{} has a target", row[0]));
        let s = prj.pages[page].symbols.iter().find(|s| s.id == id).expect("a symbol");
        assert_eq!(s.tag, row[0]);
        let main = |s: &openecraft_core::model::SymbolInst| matches!(prj.symbol(&s.sym).map(|d| d.func), Some(openecraft_core::symbols::Func::Main { .. }));
        let has_main = prj.pages.iter().flat_map(|p| &p.symbols).any(|x| x.tag == row[0] && main(x));
        assert_eq!(main(s), has_main, "{}: the main function when there is one", row[0]);
    }
    let mut prj = prj;
    let tag = prj.cables[0].tag.clone();
    let (id, last) = (prj.new_id(), prj.pages.len() - 1);
    let mut line = openecraft_core::model::CableDef { id, ..Default::default() };
    line.set_cable(tag);
    prj.pages[last].cable_defs.push(line);
    let cables = run(&prj, &ReportDef { root: ReportRoot::Cable, columns: vec![col("Cable", "cable.tag", 1.0)], ..ReportDef::default() }).unwrap();
    assert!(!cables.rows.is_empty());
    for (row, target) in cables.rows.iter().zip(&cables.targets) {
        let defined = prj.pages.iter().enumerate().find_map(|(i, p)| p.cable_defs.iter().find(|d| d.cable == row[0]).map(|d| (i, d.id)));
        assert_eq!(*target, defined, "{}", row[0]);
    }
    assert!(cables.targets.contains(&Some((last, id))));
}

#[test]
fn each_gives_a_row_per_element_of_a_set_read_at_the_element_then_at_the_object() {
    let prj = demo_project();
    let def = ReportDef {
        root: ReportRoot::Device,
        each: "connection_points".into(),
        columns: vec![col("Device", "tag", 1.0), col("Point", "name", 1.0), col("Number", "number", 1.0)],
        ..ReportDef::default()
    };
    let t = run(&prj, &def).unwrap();
    let mut expected = Vec::new();
    for tag in prj.all_tags() {
        let obj = Object::Device(tag.clone());
        let names = match evaluate_text(&prj, &obj, "map(connection_points, name)").unwrap().value {
            Value::List(v) => v.into_iter().map(|v| v.text()).collect::<Vec<_>>(),
            v => vec![v.text()],
        };
        let numbers = match evaluate_text(&prj, &obj, "map(connection_points, number)").unwrap().value {
            Value::List(v) => v.into_iter().map(|v| v.text()).collect::<Vec<_>>(),
            v => vec![v.text()],
        };
        expected.extend(names.into_iter().zip(numbers).map(|(n, k)| vec![tag.clone(), n, k]));
    }
    assert!(expected.len() > prj.all_tags().len(), "devices have several connection points");
    assert_eq!(t.rows, expected);
    // A filter on the set, and a group over the elements with a count.
    let pe = ReportDef { each: "connection_points[kind = \"PE\"]".into(), groups: vec!["tag".into()], columns: vec![col("Device", "tag", 1.0), ReportColumn { aggregate: Some(Aggregate::Count), ..col("PE", "name", 1.0) }], ..def.clone() };
    let t = run(&prj, &pe).unwrap();
    assert!(!t.rows.is_empty());
    for row in &t.rows {
        let n = evaluate_text(&prj, &Object::Device(row[0].clone()), "count(connection_points[kind = \"PE\"])").unwrap().value.text();
        assert_eq!(row[1], n, "{}", row[0]);
    }
    assert!(run(&prj, &ReportDef { each: "connection_points[".into(), ..def }).is_err(), "a set that does not parse is refused");
}

#[test]
fn each_part_of_a_device_is_a_row() {
    let prj = demo_project();
    let def = ReportDef { root: ReportRoot::Device, each: "device_parts".into(), columns: vec![col("Device", "tag", 1.0), col("Part", "part.number", 1.0)], ..ReportDef::default() };
    let t = run(&prj, &def).unwrap();
    let expected: Vec<Vec<String>> = prj.all_tags().into_iter().flat_map(|tag| prj.devices.get(&tag).map(|d| d.parts.iter().map(|r| vec![tag.clone(), r.number.clone()]).collect::<Vec<_>>()).unwrap_or_default()).collect();
    assert!(!expected.is_empty());
    assert_eq!(t.rows, expected);
    // A relation the element has itself is read there: `device` of a part is no device.
    let at_part = run(&prj, &ReportDef { columns: vec![col("Device", "device.tag", 1.0)], ..def }).unwrap();
    assert!(at_part.rows.iter().all(|r| r[0].is_empty()));
}
