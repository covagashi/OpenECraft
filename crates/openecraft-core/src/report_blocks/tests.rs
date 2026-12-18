use super::*;
use crate::forms::ReportScheme;
use crate::sample::demo_project;

#[test]
fn wildcards() {
    assert!(matches("", "-X1"));
    assert!(matches("-X*", "-X12"));
    assert!(matches("-x?", "-X1"));
    assert!(!matches("-X?", "-X12"));
    assert!(matches("-A1, -X*", "-X3"));
    assert!(!matches("-A1; -B*", "-X3"));
}

#[test]
fn named_schemes_are_found_by_report_and_name() {
    let mut prj = Project::default();
    prj.forms.reports.insert(ReportKind::DeviceList.into(), ReportForm { title: "Default".into(), ..Default::default() });
    let form = ReportForm { title: "Workshop".into(), ..Default::default() };
    prj.forms.schemes.push(ReportScheme { name: "Workshop".into(), kind: ReportKind::DeviceList.into(), form });
    assert_eq!(forms::report_form(&prj, ReportKind::DeviceList, "Workshop").unwrap().title, "Workshop");
    assert_eq!(forms::report_form(&prj, ReportKind::DeviceList, "").unwrap().title, "Default");
    assert_eq!(forms::report_form(&prj, ReportKind::DeviceList, "Other").unwrap().title, "Default");
    assert!(forms::report_form(&prj, ReportKind::BillOfMaterials, "Workshop").is_none());
    assert_eq!(forms::scheme_names(&prj, ReportKind::DeviceList), vec!["Workshop".to_string()]);
}

#[test]
fn totals_sum_numbers_with_their_unit() {
    assert_eq!(cell_number(" 2,5 m"), Some((2.5, "m")));
    assert_eq!(cell_number("-3"), Some((-3.0, "")));
    assert_eq!(cell_number("m 2"), None);
    let table = Table {
        headers: ["Tag", "Length", "Note"].map(crate::params::Text::Borrowed).to_vec(),
        widths: vec![1.0; 3],
        rows: vec![vec!["-W1".into(), "1.5 m".into(), "x".into()], vec!["-W2".into(), "2,25 m".into(), "".into()], vec!["-W3".into(), "".into(), "".into()]],
        targets: vec![None; 3],
        ..Default::default()
    };
    let totals = total_row(&table, &[0, 1, 2], &[0, 1, 2], &["Length".into()]);
    assert_eq!(totals, vec!["Total", "3.75 m", ""]);
    // Only the rows given (e.g. those of one group).
    assert_eq!(total_row(&table, &[1], &[1], &["Length".into()]), vec!["2.25 m"]);
    assert_eq!(total_row(&table, &[0], &[0], &["Nothing".into()]), vec![""]);
}

#[test]
fn totals_keep_units_and_unknown_values_apart() {
    let cells = |rows: &[[&str; 3]]| rows.iter().map(|r| r.map(String::from).to_vec()).collect::<Vec<_>>();
    let mut table = Table {
        headers: ["Unit price", "Total", "Length"].map(crate::params::Text::Borrowed).to_vec(),
        widths: vec![1.0; 3],
        rows: cells(&[["8.70 EUR", "8.70", "1 m"], ["0.08/100 EUR", "0.16 + ?", "?"], ["", "incl.", "200 mm"], ["10.00 USD", "10.00", "2.5 m"]]),
        targets: vec![None; 4],
        units: vec![(1, 0)],
        ..Default::default()
    };
    let summed = ["Total".to_string(), "Length".to_string()];
    // Prices in their currencies, named only when there are several.
    assert_eq!(total_row(&table, &[0, 1, 2, 3], &[1, 2], &summed), vec!["8.86 EUR + ?, 10.00 USD", "3.5 m, 200 mm + ?"]);
    assert_eq!(total_row(&table, &[0, 2], &[0, 1], &summed), vec!["Total", "8.70"]);
    assert_eq!(total_row(&table, &[1], &[2], &summed), vec!["?"]);
    // The report's own total rows give way to those of a form.
    table.rows.push(vec![String::new(), "18.86".into(), String::new()]);
    table.targets.push(None);
    table.sum_rows = 1;
    assert_eq!(scheme_table(&table, None).rows.len(), 5);
    let t = scheme_table(&table, Some(&ReportForm::default()));
    assert_eq!((t.rows.len(), t.targets.len(), t.sum_rows, t.units.as_slice()), (4, 4, 0, [(1, 0)].as_slice()));
    // A column whose value in the total row is no sum is added up only when the form asks for it.
    assert_eq!(form_totals(&table, &ReportForm::default()), ["Total"]);
    table.not_summed = vec![1];
    assert!(form_totals(&table, &ReportForm::default()).is_empty());
    assert_eq!(form_totals(&table, &ReportForm { totals: vec!["Total".into()], ..Default::default() }), ["Total"]);
}

#[test]
fn frozen_tables_keep_where_their_rows_lead() {
    let mut prj = demo_project();
    let (cover, last) = (prj.pages[0].id, prj.pages.last().unwrap().id);
    let id = prj.new_id();
    let mut page = Page::new(id, "99", "Contents", PageKind::Report(ReportId::new("plugin_contents")));
    let table = PageTable { title: "Contents".into(), headers: vec!["Page".into()], rows: vec![vec!["1".into()], vec!["2".into()], vec!["3".into()]], links: vec![Some([cover, 0]), None, Some([last, 5])], ..Default::default() };
    page.report = Some(ReportPart { frozen: Some(table), ..Default::default() });
    prj.pages.push(page);
    // Saved with the project and led to by page id: moving the pages keeps the links.
    let mut back = Project::from_json(&prj.to_json()).unwrap();
    back.pages.rotate_right(1);
    let at = back.pages.iter().position(|p| p.id == id).unwrap();
    let t = page_table(&back, &Analysis::default(), at).unwrap();
    let pos = |id: u64| back.pages.iter().position(|p| p.id == id).unwrap();
    assert_eq!(t.targets, [Some((pos(cover), 0)), None, Some((pos(last), 5))]);
    // A page that was deleted leads nowhere.
    back.pages.retain(|p| p.id != cover);
    let at = back.pages.iter().position(|p| p.id == id).unwrap();
    assert_eq!(page_table(&back, &Analysis::default(), at).unwrap().targets[0], None);
    // Output into another project, the rows lead nowhere.
    let mut target = Project::default();
    output_to_project(&prj, &Analysis::default(), &[prj.pages.len() - 1], &mut target).unwrap();
    assert!(target.pages[1].report.as_ref().and_then(|r| r.frozen.as_ref()).is_some_and(|f| f.links.is_empty()));
}

#[test]
fn a_failed_report_keeps_the_pages_of_its_block_and_shows_why_on_each() {
    let reports = |failed: bool| {
        let mut reg = crate::ext::Registry::default();
        reg.report("of_plugin", "Of a plugin", move |_: &Project, _: &Analysis| {
            let mut t = Table::new([if failed { "Error" } else { "Name" }]);
            if failed {
                t.push(vec!["no answer".into()], None);
            } else {
                (0..25).for_each(|i| t.push(vec![format!("row {i}")], None));
            }
            t.failed = failed;
            Ok(t)
        });
        reg.reports
    };
    let mut prj = demo_project();
    let kind = ReportId::new("of_plugin");
    prj.forms.reports.insert(kind, ReportForm { rows: 10, columns: vec!["Name".into()], ..Default::default() });
    prj.report_blocks.push(ReportBlock { name: "Names".into(), kind, auto: true, ..Default::default() });
    let ids = |prj: &Project| report_pages(prj, Some("Names")).into_iter().map(|i| prj.pages[i].id).collect::<Vec<_>>();
    generate_all_with(&mut prj, reports(false)).unwrap();
    let pages = ids(&prj);
    assert!(pages.len() > 1);

    let mut an = Analysis::build(&prj);
    an.set_reports(reports(true));
    assert!(!outdated(&prj, &an), "a block that follows the project does not follow a failure");
    for i in report_pages(&prj, Some("Names")) {
        assert_eq!(page_table(&prj, &an, i).unwrap().rows, [["no answer"]], "every page says why");
    }
    let done = generate_blocks(&mut prj, &an, &["Names".to_string()]).unwrap();
    assert_eq!((done.blocks.len(), done.skipped), (0, vec!["Names".to_string()]));
    generate_all_with(&mut prj, reports(true)).unwrap();
    assert_eq!(ids(&prj), pages);
}

#[test]
fn a_level_holds_the_blocks_at_and_below_it() {
    let block = |function: &str, location: &str| ReportBlock { function: function.into(), location: location.into(), ..Default::default() };
    let a1 = BlockLevel::new("=A1", "");
    assert!(a1.holds(&block("A1", "")) && a1.holds(&block("A1.P2", "CAB1")));
    assert!(!a1.holds(&block("A10", "")) && !a1.holds(&block("", "")));
    let cab = BlockLevel::new("A1", "+CAB1");
    assert!(cab.holds(&block("A1", "CAB1.F1")) && !cab.holds(&block("A1", "CAB2")));
    assert!(BlockLevel::default().holds(&block("", "")));
    assert_eq!((cab.designation(), BlockLevel::default().designation()), ("=A1+CAB1".to_string(), String::new()));
}

#[test]
fn the_tree_nests_function_then_location_levels() {
    let mut prj = Project::default();
    for (name, function, location) in [("C", "A1.P2", ""), ("D", "A1", "CAB1"), ("A", "", ""), ("B", "A1", "")] {
        prj.report_blocks.push(ReportBlock { name: name.into(), function: function.into(), location: location.into(), ..Default::default() });
    }
    let tree = block_tree(&prj, &BlockLevel::default());
    assert_eq!(tree.blocks, vec![2]);
    let a1 = &tree.children[0];
    assert_eq!((a1.level.designation(), a1.blocks.clone()), ("=A1".to_string(), vec![3]));
    let below: Vec<String> = a1.children.iter().map(|c| c.level.designation()).collect();
    assert_eq!(below, ["=A1.P2", "=A1+CAB1"]);
}

#[test]
fn deleting_a_level_keeps_fixed_pages_and_refuses_to_leave_no_page() {
    let mut prj = Project::default();
    prj.report_blocks.push(ReportBlock { name: "B".into(), function: "A1".into(), ..Default::default() });
    let page = |id: u64, frozen: bool| {
        let mut p = Page::new(id, &id.to_string(), "", PageKind::Report(ReportKind::TerminalDiagram.into()));
        p.report = Some(ReportPart { block: "B".into(), frozen: frozen.then(PageTable::default), ..Default::default() });
        p
    };
    prj.pages = vec![page(1, false), page(2, false)];
    let before = prj.clone();
    assert!(delete_at(&mut prj, &BlockLevel::new("A1", "")).is_err());
    assert_eq!(prj, before);
    prj.pages.push(page(3, true));
    let (blocks, pages) = delete_at(&mut prj, &BlockLevel::new("A1", "")).unwrap();
    assert_eq!((blocks, pages), (vec!["B".to_string()], vec!["1".to_string(), "2".to_string()]));
    assert_eq!(prj.pages.iter().map(|p| p.id).collect::<Vec<_>>(), [3]);
    assert!(prj.report_blocks.is_empty());
}

#[test]
fn stored_identifiers_with_signs_or_spaces_are_found() {
    let b = ReportBlock { name: "B".into(), function: " =A1.P2".into(), location: "+CAB1 ".into(), ..Default::default() };
    assert!(BlockLevel::new("A1", "").holds(&b) && BlockLevel::new("=A1.P2", "+CAB1").holds(&b));
    let mut prj = Project::default();
    prj.report_blocks.push(b);
    let tree = block_tree(&prj, &BlockLevel::default());
    assert_eq!(tree.children[0].level.designation(), "=A1");
    assert_eq!(tree.children[0].children[0].children[0].level.designation(), "=A1.P2+CAB1");
    assert_eq!(tree.subtree(), [0]);
}

#[test]
fn a_node_shows_only_the_blocks_of_its_own_level_and_below() {
    let mut prj = Project::default();
    for (name, function, location) in [("P", "", "CAB1"), ("Q", "A1", "CAB1"), ("R", "A1.P2", "CAB1")] {
        prj.report_blocks.push(ReportBlock { name: name.into(), function: function.into(), location: location.into(), ..Default::default() });
    }
    let tree = block_tree(&prj, &BlockLevel::default());
    let by: Vec<(String, Vec<usize>)> = flatten_nodes(&tree).into_iter().map(|n| (n.level.designation(), n.subtree())).collect();
    assert_eq!(by, [("".into(), vec![2, 1, 0]), ("=A1".into(), vec![2, 1]), ("=A1.P2".into(), vec![2]), ("=A1.P2+CAB1".into(), vec![2]), ("=A1+CAB1".into(), vec![1]), ("+CAB1".into(), vec![0])]);
}

fn flatten_nodes(node: &BlockNode) -> Vec<&BlockNode> {
    std::iter::once(node).chain(node.children.iter().flat_map(flatten_nodes)).collect()
}
