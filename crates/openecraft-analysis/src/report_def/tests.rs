use super::*;
use crate::reports::table;
use openecraft_core::block_format::evaluate_text;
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
/// in German (headers as shown, so that one the catalog would translate is translated);
/// returns the number of rows they have in all.
fn assert_same(def: &ReportDef, kind: ReportKind) -> usize {
    assert_same_with(def, kind, |t| t)
}

/// [`assert_same`] against the table of the report function as `old` leaves it.
fn assert_same_with(def: &ReportDef, kind: ReportKind, old: impl Fn(Table) -> Table) -> usize {
    use openecraft_core::params::text;
    use openecraft_i18n::{with_lang, Lang};
    let projects: Vec<(&str, Project, Analysis)> = std::iter::once(("demo", demo_project())).chain(EXAMPLES.iter().map(|e| (e.key, (e.build)()))).map(|(n, p)| {
        let an = Analysis::build(&p);
        (n, p, an)
    }).collect();
    let mut rows = 0;
    for lang in [Lang::En, Lang::De] {
        with_lang(lang, || {
            for (name, prj, an) in &projects {
                let old = old(table(prj, an, kind));
                let new = run(prj, an, def).unwrap();
                let shown = |t: &Table| t.headers.iter().map(|h| text(h).to_string()).collect::<Vec<_>>();
                assert_eq!(shown(&new), shown(&old), "{name} {lang:?}: headers");
                assert_eq!(new.widths, old.widths, "{name}: widths");
                for (i, (a, b)) in new.rows.iter().zip(&old.rows).enumerate() {
                    assert_eq!(a, b, "{name} {lang:?}: row {i}");
                }
                assert_eq!(new.rows.len(), old.rows.len(), "{name}: rows");
                rows += new.rows.len();
                assert_eq!(new.targets, old.targets, "{name}: targets");
                assert_eq!((&new.tag_columns, &new.device_link_columns, new.sum_rows), (&old.tag_columns, &old.device_link_columns, old.sum_rows), "{name}: tag and link columns, sum rows");
            }
        });
    }
    rows
}

#[test]
fn the_table_of_contents_runs_from_a_definition_equal_to_its_function() {
    assert!(assert_same(&table_of_contents(), ReportKind::TableOfContents) > 0);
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
    let t = run_alone(&prj, &def).unwrap();
    let counts: Vec<usize> = t.rows.iter().map(|r| r[1].parse().unwrap()).collect();
    assert!(!counts.is_empty() && counts.iter().all(|&n| n > 0));
    assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{counts:?}");
    assert_eq!(counts.len(), prj.pages.iter().filter(|p| !p.symbols.is_empty()).count());
}

#[test]
fn a_format_that_does_not_parse_is_refused_and_an_empty_optional_column_left_out() {
    let prj = demo_project();
    let bad = ReportDef { columns: vec![col("Page", "page.name &", 1.0)], ..ReportDef::default() };
    assert!(run_alone(&prj, &bad).is_err());
    let def = ReportDef { columns: vec![col("Page", "page.name", 0.0), ReportColumn { optional: true, ..col("Nothing", "\"\"", 1.0) }], ..ReportDef::default() };
    let t = run_alone(&prj, &def).unwrap();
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
    let t = run_alone(&prj, &def).unwrap();
    let mut types: Vec<String> = Vec::new();
    for p in &prj.pages {
        let ty = run_alone(&prj, &ReportDef { columns: vec![col("Type", "page.type", 1.0)], filter: format!("page.name = \"{}\"", p.name), ..ReportDef::default() }).unwrap().rows[0][0].clone();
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
    let t = run_alone(&prj, &def).unwrap();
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
    let cables = run_alone(&prj, &ReportDef { root: ReportRoot::Cable, columns: vec![col("Cable", "cable.tag", 1.0)], ..ReportDef::default() }).unwrap();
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
    let t = run_alone(&prj, &def).unwrap();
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
    let t = run_alone(&prj, &pe).unwrap();
    assert!(!t.rows.is_empty());
    for row in &t.rows {
        let n = evaluate_text(&prj, &Object::Device(row[0].clone()), "count(connection_points[kind = \"PE\"])").unwrap().value.text();
        assert_eq!(row[1], n, "{}", row[0]);
    }
    assert!(run_alone(&prj, &ReportDef { each: "connection_points[".into(), ..def }).is_err(), "a set that does not parse is refused");
}

#[test]
fn each_part_of_a_device_is_a_row() {
    let prj = demo_project();
    let def = ReportDef { root: ReportRoot::Device, each: "device_parts".into(), columns: vec![col("Device", "tag", 1.0), col("Part", "part.number", 1.0)], ..ReportDef::default() };
    let t = run_alone(&prj, &def).unwrap();
    let expected: Vec<Vec<String>> = prj.all_tags().into_iter().flat_map(|tag| prj.devices.get(&tag).map(|d| d.parts.iter().map(|r| vec![tag.clone(), r.number.clone()]).collect::<Vec<_>>()).unwrap_or_default()).collect();
    assert!(!expected.is_empty());
    assert_eq!(t.rows, expected);
    // A relation the element has itself is read there: `device` of a part is no device.
    let at_part = run_alone(&prj, &ReportDef { columns: vec![col("Device", "device.tag", 1.0)], ..def }).unwrap();
    assert!(at_part.rows.iter().all(|r| r[0].is_empty()));
}

/// The potential list as a definition over the nets of the analysis (not shipped: a long
/// `connection_points` value would exceed the formula's value limit).
fn potential_list() -> ReportDef {
    ReportDef {
        name: "potential_list".into(),
        root: ReportRoot::Net,
        filter: "named".into(),
        columns: vec![
            col("Potential", "name", 1.0),
            col("Type", "type", 1.2),
            col("Voltage", "voltage", 0.9),
            col("Colour", "color", 0.6),
            col("Cross-section", "cross_section", 0.9),
            col("Connection points", "connection_points", 4.0),
            col("Pages", "pages", 1.5),
        ],
        ..ReportDef::default()
    }
}

#[test]
fn the_potential_list_runs_from_a_definition_equal_to_its_function() {
    assert!(shipped(ReportKind::PotentialList).is_none(), "the potential list keeps its function");
    assert!(assert_same(&potential_list(), ReportKind::PotentialList) > 0, "some project has a potential");
}

#[test]
fn a_net_root_runs_alone_as_with_its_analysis_and_refuses_unknown_names() {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    let def = ReportDef { columns: vec![col("Net", "net.name", 1.0), col("Points", "connection_points", 1.0)], ..potential_list() };
    let alone = run_alone(&prj, &def).unwrap();
    assert!(!alone.rows.is_empty(), "the demo has potentials");
    assert_eq!(alone.rows, run(&prj, &an, &def).unwrap().rows);
    let all = run(&prj, &an, &ReportDef { filter: String::new(), ..def.clone() }).unwrap();
    assert_eq!(all.rows.len(), an.netlist.nets.len(), "without the filter a row per net");
    let rows = DerivedRows::nets(&prj, &an.netlist);
    let net = Object::Derived(DerivedKind::Net, 0);
    let read = |obj: &Object, text: &str| evaluate_text_in(&prj, Some(&rows), obj, text).unwrap().value;
    assert_eq!(read(&net, "net.name"), read(&net, "name"));
    assert!(matches!(read(&net, "nonsense"), Value::Error(_)), "an unknown name is refused");
    let nonsense = run_alone(&prj, &ReportDef { columns: vec![col("X", "nonsense", 1.0)], ..def.clone() }).unwrap();
    assert_eq!(nonsense.rows[0][0], read(&net, "nonsense").text());
    let tag = prj.all_tags().into_iter().next().unwrap();
    assert!(matches!(read(&Object::Device(tag), "net.voltage"), Value::Error(_)), "a device has no net");
    let on_device = run_alone(&prj, &ReportDef { root: ReportRoot::Device, filter: String::new(), columns: vec![col("Voltage", "net.voltage", 1.0)], ..def }).unwrap();
    assert!(!on_device.rows.is_empty() && on_device.rows.iter().all(|r| !r[0].is_empty()), "every row an error message");
}

/// The guard of the shipped definitions, which run instead of their report functions: each is named
/// as its report, runs on the demo and every example (a format that does not parse would leave the
/// report empty), has rows on some project and declares its reads in the built-in reports.
#[test]
fn every_shipped_definition_runs_on_every_project_and_declares_its_reads() {
    let projects: Vec<(Project, Analysis)> = std::iter::once(demo_project()).chain(EXAMPLES.iter().map(|e| (e.build)())).map(|p| {
        let an = Analysis::build(&p);
        (p, an)
    }).collect();
    let builtin = crate::reports::builtin();
    let mut shipped_kinds = 0;
    for k in ReportKind::ALL {
        let Some(def) = shipped(k) else { continue };
        shipped_kinds += 1;
        assert_eq!(def.name, k.name());
        let mut rows = 0;
        for (prj, an) in &projects {
            rows += run(prj, an, &def).unwrap_or_else(|e| panic!("{}: {e}", k.name())).rows.len();
        }
        assert!(rows > 0, "{}: some project has rows", k.name());
        let r = builtin.iter().find(|r| r.name == k.name()).unwrap();
        assert!(r.reads.is_some() && r.key.is_some(), "{}", k.name());
        assert_eq!(r.areas, areas(&def), "{}", k.name());
    }
    assert!(shipped_kinds >= 3);
}

#[test]
fn a_plc_root_runs_alone_as_with_its_analysis_and_refuses_unknown_names() {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    let def = ReportDef { columns: vec![col("Address", "plc.address", 1.0), col("Symbolic", "symbolic", 1.0)], ..shipped(ReportKind::PlcAssignment).unwrap() };
    let alone = run_alone(&prj, &def).unwrap();
    assert!(!alone.rows.is_empty(), "the demo has PLC channels");
    assert_eq!(alone.rows, run(&prj, &an, &def).unwrap().rows);
    assert_eq!(alone.targets, table(&prj, &an, ReportKind::PlcAssignment).targets, "a row leads to its symbol");
    let rows = DerivedRows::plc(&prj, &an.netlist);
    let channel = Object::Derived(DerivedKind::PlcChannel, 0);
    let read = |obj: &Object, text: &str| evaluate_text_in(&prj, Some(&rows), obj, text).unwrap().value;
    assert_eq!(read(&channel, "plc.address"), read(&channel, "address"));
    assert!(matches!(read(&channel, "nonsense"), Value::Error(_)), "an unknown name is refused");
    assert!(matches!(read(&channel, "net.address"), Value::Error(_)), "a channel is no net");
    assert!(matches!(read(&Object::Derived(DerivedKind::Net, 0), "address"), Value::Error(_)), "a net is no channel");
    let on_device = run_alone(&prj, &ReportDef { root: ReportRoot::Device, columns: vec![col("Address", "plc.address", 1.0)], ..def }).unwrap();
    assert!(!on_device.rows.is_empty() && on_device.rows.iter().all(|r| !r[0].is_empty()), "every row an error message");
}

/// The hose list as a definition over the hoses of the analysis, without its total.
fn hose_list() -> ReportDef {
    ReportDef {
        name: "hose_list".into(),
        root: ReportRoot::Hose,
        columns: vec![
            col("Hose no.", "number", 0.7),
            col("From", "from", 1.4),
            col("To", "to", 1.4),
            col("Medium", "medium", 1.1),
            col("Nominal size", "size", 0.8),
            col("Colour", "color", 0.6),
            col("Length (m)", "default(format(length, \"0.00\"), \"–\")", 0.7),
            col("Page", "page", 0.6),
        ],
        ..ReportDef::default()
    }
}

/// The hose list without its total row (`Total` in the colour column, the sum in the length
/// column), which a definition writes in its own way: as the sum of its length column.
fn without_total(mut t: Table) -> Table {
    if t.targets.last() == Some(&None) {
        t.rows.pop();
        t.targets.pop();
    }
    t
}

#[test]
fn the_hose_list_runs_from_a_definition_equal_to_its_function() {
    assert!(assert_same_with(&hose_list(), ReportKind::HoseList, without_total) > 0, "some project has a hose");
}

#[test]
fn the_total_of_a_hose_definition_is_the_total_of_the_hose_list() {
    let def = ReportDef { columns: vec![ReportColumn { aggregate: Some(Aggregate::Sum), ..col("Length (m)", "length", 1.0) }], total: true, ..hose_list() };
    let mut totals = 0;
    for prj in std::iter::once(demo_project()).chain(EXAMPLES.iter().map(|e| (e.build)())) {
        let an = Analysis::build(&prj);
        let old = table(&prj, &an, ReportKind::HoseList);
        let Some(last) = old.rows.last().filter(|_| old.targets.last() == Some(&None)) else { continue };
        let new = run(&prj, &an, &def).unwrap();
        let sum: f64 = new.rows.last().unwrap()[0].parse().unwrap();
        assert!((sum - last[6].parse::<f64>().unwrap()).abs() < 0.006, "{sum} against {}", last[6]);
        totals += 1;
    }
    assert!(totals > 0, "some project has hoses with lengths");
}

#[test]
fn a_tubing_length_on_a_rounding_tie_shows_as_its_function_shows_it() {
    let mut prj = EXAMPLES.iter().map(|e| (e.build)()).find(|p| !openecraft_core::fluid::hoses(p, &Analysis::build(p).open).is_empty()).expect("an example with hoses");
    prj.fluid.allowance = 0.0;
    // 3/32 m, exact in binary: the twelve hoses of a row give 1.125 m.
    for w in prj.pages.iter_mut().flat_map(|p| p.wires.iter_mut()) {
        w.length = 0.093_75;
    }
    let an = Analysis::build(&prj);
    let def = shipped(ReportKind::TubingList).unwrap();
    let new = run(&prj, &an, &def).unwrap();
    let mut shown: Vec<String> = new.rows.iter().map(|r| r[5].clone()).collect();
    let mut function: Vec<String> = openecraft_core::fluid::tubing(&prj, &openecraft_core::fluid::hoses(&prj, &an.open)).iter().map(|m| openecraft_core::fluid::length_text(m.length)).collect();
    shown.sort();
    function.sort();
    assert_eq!(shown, function);
    let rounded = run(&prj, &an, &ReportDef { columns: vec![col("Total length (m)", "default(format(length, \"0.00\"), \"–\")", 0.8)], ..def }).unwrap();
    assert!(new.rows.iter().zip(&rounded.rows).any(|(a, b)| a[5] != b[0]), "some row is on a tie, which the format rounds the other way: {:?}", new.rows);
}

#[test]
fn a_hose_root_runs_alone_as_with_its_analysis_and_refuses_unknown_names() {
    let prj = EXAMPLES.iter().map(|e| (e.build)()).find(|p| !openecraft_core::fluid::hoses(p, &Analysis::build(p).open).is_empty()).expect("an example with hoses");
    let an = Analysis::build(&prj);
    let def = ReportDef { columns: vec![col("Hose", "hose.number", 1.0), col("Page", "page", 1.0)], ..hose_list() };
    let alone = run_alone(&prj, &def).unwrap();
    assert!(!alone.rows.is_empty());
    assert_eq!(alone.rows, run(&prj, &an, &def).unwrap().rows);
    assert_eq!(alone.targets, without_total(table(&prj, &an, ReportKind::HoseList)).targets, "a row leads to the symbol at its first end");
    let rows = DerivedRows::hoses(&prj, &an.open);
    let hose = Object::Derived(DerivedKind::Hose, 0);
    let read = |obj: &Object, text: &str| evaluate_text_in(&prj, Some(&rows), obj, text).unwrap().value;
    assert_eq!(read(&hose, "hose.number"), read(&hose, "number"));
    assert!(!read(&hose, "page").text().is_empty(), "page is the hose's, not a page's");
    assert!(matches!(read(&hose, "length"), Value::Num(_) | Value::Empty));
    assert!(matches!(read(&hose, "nonsense"), Value::Error(_)), "an unknown name is refused");
    assert!(matches!(read(&hose, "plc.number"), Value::Error(_)), "a hose is no channel");
    assert!(matches!(read(&Object::Derived(DerivedKind::Tubing, 0), "number"), Value::Error(_)), "a tubing row is no hose");
    let tubing = DerivedRows::tubing(&prj, &an.open);
    let row = Object::Derived(DerivedKind::Tubing, 0);
    let pieces = evaluate_text_in(&prj, Some(&tubing), &row, "tubing.pieces").unwrap().value;
    assert!(pieces.num().unwrap() >= 1.0, "{pieces:?}");
    let on_device = run_alone(&prj, &ReportDef { root: ReportRoot::Device, columns: vec![col("Hose", "hose.number", 1.0)], ..def }).unwrap();
    assert!(!on_device.rows.is_empty() && on_device.rows.iter().all(|r| !r[0].is_empty()), "every row an error message");
}

#[test]
fn a_loop_root_runs_alone_as_with_its_analysis_and_refuses_unknown_names() {
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let an = Analysis::build(&prj);
    let def = ReportDef { columns: vec![col("Loop", "loop.name", 1.0), col("Status", "status", 1.0)], ..shipped(ReportKind::PctLoops).unwrap() };
    let alone = run_alone(&prj, &def).unwrap();
    assert!(!alone.rows.is_empty());
    assert_eq!(alone.rows, run(&prj, &an, &def).unwrap().rows);
    assert_eq!(alone.targets, table(&prj, &an, ReportKind::PctLoops).targets, "a row leads to the first instrument of its loop");
    assert!(alone.targets.iter().any(Option::is_some));
    let rows = DerivedRows::loops(&prj, &an.index);
    let lp = Object::Derived(DerivedKind::Loop, 0);
    let read = |obj: &Object, text: &str| evaluate_text_in(&prj, Some(&rows), obj, text).unwrap().value;
    assert_eq!(read(&lp, "loop.name"), read(&lp, "name"));
    assert!(!read(&lp, "status").text().is_empty());
    assert!(matches!(read(&lp, "nonsense"), Value::Error(_)), "an unknown name is refused");
    assert!(matches!(read(&lp, "plc.number"), Value::Error(_)), "a loop is no channel");
    assert!(matches!(read(&lp, "hose.number"), Value::Error(_)), "a loop is no hose");
    assert!(matches!(read(&Object::Derived(DerivedKind::Hose, 0), "name"), Value::Error(_)), "a hose is no loop");
    let on_device = run_alone(&prj, &ReportDef { root: ReportRoot::Device, columns: vec![col("Loop", "loop.name", 1.0)], ..def }).unwrap();
    assert!(!on_device.rows.is_empty() && on_device.rows.iter().all(|r| !r[0].is_empty()), "every row an error message");
}

/// The marking report as a definition over the markers of the analysis.
fn marking_list() -> ReportDef {
    ReportDef {
        name: "marking_list".into(),
        root: ReportRoot::Marker,
        columns: vec![
            col("Material", "material", 1.2),
            col("Category", "category", 1.0),
            col("Text", "text", 1.6),
            col("Count", "count", 0.5),
            col("Enclosure", "enclosure", 0.8),
            col("Belongs to", "group", 1.6),
        ],
        ..ReportDef::default()
    }
}

#[test]
fn the_marking_report_runs_from_a_definition_equal_to_its_function() {
    assert!(assert_same(&marking_list(), ReportKind::Marking) > 0, "some project has markers");
}

#[test]
fn a_marker_root_runs_alone_as_with_its_analysis_and_refuses_unknown_names() {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    let def = ReportDef { columns: vec![col("Text", "marker.text", 1.0), col("Count", "count", 0.5)], ..marking_list() };
    let alone = run_alone(&prj, &def).unwrap();
    assert!(!alone.rows.is_empty());
    assert_eq!(alone.rows, run(&prj, &an, &def).unwrap().rows);
    assert_eq!(alone.targets, table(&prj, &an, ReportKind::Marking).targets, "a marker leads nowhere, as in the marking report");
    let rows = DerivedRows::markers(&prj, &an.index, &an.connections);
    let m = Object::Derived(DerivedKind::Marker, 0);
    let read = |obj: &Object, text: &str| evaluate_text_in(&prj, Some(&rows), obj, text).unwrap().value;
    assert_eq!(read(&m, "marker.text"), read(&m, "text"));
    assert!(matches!(read(&m, "count"), Value::Num(n) if n >= 1.0), "a count is a number");
    assert!(matches!(read(&m, "nonsense"), Value::Error(_)), "an unknown name is refused");
    assert!(matches!(read(&m, "loop.name"), Value::Error(_)), "a marker is no loop");
    assert!(matches!(read(&Object::Derived(DerivedKind::Loop, 0), "text"), Value::Error(_)), "a loop is no marker");
    let total = ReportDef { groups: vec!["material".into()], columns: vec![col("Material", "material", 1.0), ReportColumn { aggregate: Some(Aggregate::Sum), ..col("Count", "count", 0.5) }], ..def.clone() };
    let pieces = run(&prj, &an, &total).unwrap();
    let material = openecraft_core::marking::material(&openecraft_core::marking::markers(&prj, &an.index, &an.connections));
    assert_eq!(pieces.rows.iter().filter(|r| !r[0].is_empty()).map(|r| (r[0].clone(), r[1].clone())).collect::<Vec<_>>(), material.iter().map(|(p, n)| (p.clone(), n.to_string())).collect::<Vec<_>>(), "the sum of count is the marker material");
    let on_device = run_alone(&prj, &ReportDef { root: ReportRoot::Device, columns: vec![col("Text", "marker.text", 1.0)], ..def }).unwrap();
    assert!(!on_device.rows.is_empty() && on_device.rows.iter().all(|r| !r[0].is_empty()), "every row an error message");
}

#[test]
fn every_definition_without_a_code_step_declares_its_reads() {
    const ROOTS: [ReportRoot; 11] = [
        ReportRoot::Page,
        ReportRoot::Device,
        ReportRoot::Function,
        ReportRoot::Cable,
        ReportRoot::Part,
        ReportRoot::Net,
        ReportRoot::PlcChannel,
        ReportRoot::Hose,
        ReportRoot::Tubing,
        ReportRoot::PctLoop,
        ReportRoot::Marker,
    ];
    let mut prj = demo_project();
    let def = |i: usize, root: ReportRoot| ReportDef { name: format!("def_{i}"), root, columns: vec![col("Name", "name", 1.0)], ..ReportDef::default() };
    prj.forms.report_defs = ROOTS.iter().enumerate().map(|(i, r)| def(i, *r)).collect();
    prj.forms.report_defs.push(ReportDef { name: "stepped".into(), code: "step".into(), ..def(99, ReportRoot::Device) });
    let mut reg = openecraft_core::ext::Registry::default();
    reg.report_step("step", "Step", |_, _, t| Ok(t));
    let steps = steps_of(&reg);
    let reports = reports(&prj, &steps);
    assert_eq!(reports.len(), ROOTS.len() + 1);
    for (r, d) in reports.iter().zip(&prj.forms.report_defs) {
        if d.code.is_empty() {
            assert!(r.reads.is_some() && r.key.is_some(), "{:?}", d.root);
            assert_eq!(r.areas, areas(d), "{:?}", d.root);
            assert!(r.areas.starts_with(&PROJECT) && r.areas.ends_with(root_areas(d.root)));
        } else {
            assert!(r.reads.is_none() && r.key.is_none() && r.areas.is_empty(), "a code step reads everything");
        }
    }

    // The same definitions give the same keys; a changed column gives another.
    let again = super::reports(&prj, &steps);
    assert!(reports.iter().zip(&again).all(|(a, b)| a.key == b.key));
    prj.forms.report_defs[0].columns[0].format = "page.name".into();
    assert_ne!(super::reports(&prj, &steps)[0].key, reports[0].key);
    assert_eq!(super::reports(&prj, &steps)[1].key, reports[1].key);
}

/// The steps of `reg` by name, as `Plugins` gives them to a report source.
fn steps_of(reg: &openecraft_core::ext::Registry) -> ReportSteps {
    reg.report_steps.iter().map(|s| (s.name.clone(), s.clone())).collect()
}

#[test]
fn a_definition_with_a_declared_step_reads_its_areas_and_those_of_the_step() {
    let mut prj = demo_project();
    prj.forms.report_defs = vec![ReportDef { name: "nets".into(), root: ReportRoot::Net, code: "step".into(), columns: vec![col("Name", "name", 1.0)], ..ReportDef::default() }];
    let declared = |reg: &mut openecraft_core::ext::Registry| {
        reg.report_step_reads("step", "Step", &[Area::Layout, Area::Netlist], |rd, mut t| {
            t.push(vec![rd.view(&[Area::Layout]).layout.enclosures.len().to_string()], None);
            Ok(t)
        });
    };
    let mut reg = openecraft_core::ext::Registry::default();
    declared(&mut reg);
    let steps = steps_of(&reg);
    let r = &reports(&prj, &steps)[0];
    assert!(r.reads.is_some());
    let mut wanted = areas(&prj.forms.report_defs[0]);
    wanted.push(Area::Layout);
    assert_eq!(r.areas, wanted, "the union, each area once");
    assert_eq!(reports(&prj, &steps)[0].key, r.key, "the same step and definition give the same key");

    // The step registered again (a plugin loaded again) is another: its definitions get another key.
    let mut again = openecraft_core::ext::Registry::default();
    declared(&mut again);
    assert_ne!(reports(&prj, &steps_of(&again))[0].key, r.key);

    // The step runs through the reader and through `run` alike.
    let an = Analysis::build(&prj);
    let through = (r.reads.as_ref().unwrap())(&Reader::plain(&prj, &an)).unwrap();
    assert_eq!(through, (r.run)(&prj, &an).unwrap());
    assert_eq!(through.rows.last().unwrap(), &vec![prj.layout.enclosures.len().to_string()]);
}
