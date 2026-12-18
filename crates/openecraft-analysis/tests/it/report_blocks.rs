use openecraft_analysis::{builtin_reports, page_svg};
use openecraft_core::forms::{self, ReportForm, ReportScheme};
use openecraft_core::model::*;
use openecraft_core::report_blocks::*;
use openecraft_core::sample::demo_project;
use openecraft_core::forms::{FilterOp, RowFilter, SortKey};

/// Generates all report blocks with the built-in reports.
fn generate_all(prj: &mut Project) -> Result<usize, String> {
    let reports = builtin_reports(prj);
    generate_all_with(prj, reports)
}

fn block(name: &str, kind: ReportKind) -> ReportBlock {
    ReportBlock { name: name.into(), kind: kind.into(), ..Default::default() }
}

fn block_pages_of(prj: &Project, name: &str) -> Vec<usize> {
    report_pages(prj, Some(name))
}

#[test]
fn group_filter_and_whole_report_blocks() {
    let mut prj = demo_project();
    prj.report_blocks.push(ReportBlock { groups: "-Y*".into(), ..block("None", ReportKind::TerminalDiagram) });
    prj.report_blocks.push(ReportBlock { per_group: false, ..block("All", ReportKind::DeviceList) });
    let pages = generate_all(&mut prj).unwrap();
    assert_eq!(pages, 1, "no strip matches -Y*, the device list fits one page");
    let all = block_pages_of(&prj, "All");
    let an = openecraft_analysis::checked_analysis(&prj);
    let t = page_table(&prj, &an, all[0]).unwrap();
    assert_eq!(t.rows.len(), an.report(&prj, ReportKind::DeviceList).unwrap().rows.len());
    // The block is saved with the project.
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.report_blocks, prj.report_blocks);
    assert_eq!(back.pages[all[0]].report, prj.pages[all[0]].report);
}

#[test]
fn line_up_pages_draw_the_strip() {
    let mut prj = demo_project();
    prj.report_blocks.push(block("Line-up", ReportKind::TerminalLineup));
    generate_all(&mut prj).unwrap();
    let page = block_pages_of(&prj, "Line-up")[0];
    let an = openecraft_analysis::checked_analysis(&prj);
    let t = page_table(&prj, &an, page).unwrap();
    let labels: Vec<&str> = t.lineup.iter().filter(|b| !b.accessory).map(|b| b.label.as_str()).collect();
    assert_eq!(labels, vec!["1", "2", "3", "PE"]);
    assert_eq!(t.lineup.len(), t.rows.len());
    let svg = page_svg(&prj, page);
    assert!(svg.contains(">PE<"));
}

#[test]
fn report_pages_are_output_into_other_projects() {
    let mut src = demo_project();
    src.info.name = "Conveyor".into();
    src.report_blocks.push(block("Terminals", ReportKind::TerminalDiagram));
    generate_all(&mut src).unwrap();
    let an = openecraft_analysis::checked_analysis(&src);
    let pages = report_pages(&src, Some("Terminals"));
    let mut target = Project::default();
    target.info.name = "Plant".into();
    assert_eq!(output_to_project(&src, &an, &pages, &mut target), Ok(1));
    assert_eq!(target.pages.len(), 2);
    let out = target.pages.len() - 1;
    let frozen = target.pages[out].report.as_ref().and_then(|r| r.frozen.clone()).unwrap();
    assert_eq!(frozen.source, "Conveyor");
    assert!(frozen.rows.iter().any(|r| r[1] == "PE"));
    // The fixed page does not depend on the target's schematic.
    let an_target = openecraft_analysis::checked_analysis(&target);
    assert_eq!(page_table(&target, &an_target, out).unwrap().rows, frozen.rows);
    let svg = page_svg(&target, out);
    assert!(svg.contains("Output from project Conveyor"));
    // Output again: replaced, not added; through the file as well.
    let all = report_pages(&src, None);
    let (json, n) = output_to_file(&src, &an, &all, &target.to_json()).unwrap();
    assert_eq!(n, all.len());
    let back = Project::from_json(&json).unwrap();
    assert_eq!(back.pages.len(), 1 + all.len());
    assert!(back.pages[1..].iter().all(|p| p.report.as_ref().is_some_and(|r| r.frozen.is_some())));
    let mut ids: Vec<u64> = back.pages.iter().map(|p| p.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), back.pages.len());
}

#[test]
fn renaming_keeps_blocks_schemes_and_pages_together() {
    let mut prj = demo_project();
    prj.forms.schemes.push(ReportScheme { name: "A".into(), kind: ReportKind::TerminalDiagram.into(), form: ReportForm::default() });
    prj.report_blocks.push(ReportBlock { scheme: "A".into(), ..block("Strips", ReportKind::TerminalDiagram) });
    prj.report_blocks.push(block("Other", ReportKind::DeviceList));
    generate_all(&mut prj).unwrap();
    assert!(!rename_block(&mut prj, "Strips", "Other"), "name in use");
    assert!(!rename_block(&mut prj, "Strips", " "));
    assert!(rename_block(&mut prj, "Strips", "Terminals"));
    assert_eq!(report_pages(&prj, Some("Terminals")).len(), 1);
    assert!(report_pages(&prj, Some("Strips")).is_empty());
    assert!(forms::rename_scheme(&mut prj, ReportKind::TerminalDiagram, "A", "Workshop"));
    assert!(!forms::rename_scheme(&mut prj, ReportKind::DeviceList, "Workshop", "B"), "scheme of another report");
    assert_eq!(prj.report_blocks[0].scheme, "Workshop");
    let page = report_pages(&prj, Some("Terminals"))[0];
    assert_eq!(prj.pages[page].report.as_ref().unwrap().scheme, "Workshop");
    // Generating again finds the renamed pages instead of adding new ones.
    let n = prj.pages.len();
    generate_all(&mut prj).unwrap();
    assert_eq!(prj.pages.len(), n);
}

#[test]
fn blocks_generate_one_page_set_per_group_and_replace_them() {
    let mut prj = demo_project();
    prj.forms.schemes.push(ReportScheme { name: "Short".into(), kind: ReportKind::CableConnections.into(), form: ReportForm { rows: 3, ..Default::default() } });
    prj.report_blocks.push(ReportBlock { scheme: "Short".into(), function: "A1".into(), ..block("Cables", ReportKind::CableConnections) });
    let an = openecraft_analysis::checked_analysis(&prj);
    let before = prj.pages.len();
    // -W1 has four cores: two pages with three rows each.
    assert_eq!(generate(&mut prj, &an, 0), Ok(2));
    let pages = block_pages_of(&prj, "Cables");
    assert_eq!(pages.len(), 2);
    assert_eq!(prj.pages.len(), before + 2);
    let names: Vec<String> = pages.iter().map(|&i| prj.pages[i].name.clone()).collect();
    // The page after the first is named after it.
    assert_eq!(names[1], format!("{}.1", names[0]));
    assert_eq!(prj.pages[pages[0]].function, "A1");
    let an = openecraft_analysis::checked_analysis(&prj);
    let first = page_table(&prj, &an, pages[0]).unwrap();
    let second = page_table(&prj, &an, pages[1]).unwrap();
    assert_eq!((first.rows.len(), second.rows.len()), (3, 1));
    assert!(first.continued && !second.continued);
    assert_eq!(first.title, "Cable connection diagram -W1");
    assert_eq!(second.rows[0][4], "GNYE");
    // Generating again keeps place, page names and PDM links.
    let link = openecraft_core::model::integration::DocLink { number: "DOC-W1".into(), ..Default::default() };
    prj.integration.page_links.insert(prj.pages[pages[1]].id, link.clone());
    assert_eq!(generate(&mut prj, &an, 0), Ok(2));
    let again = block_pages_of(&prj, "Cables");
    assert_eq!(again, pages);
    assert_eq!(again.iter().map(|&i| prj.pages[i].name.clone()).collect::<Vec<_>>(), names);
    assert_eq!(prj.integration.page_links.iter().collect::<Vec<_>>(), [(&prj.pages[again[1]].id, &link)]);
    // Released pages stop the block.
    prj.pages[pages[0]].locked = true;
    assert!(generate(&mut prj, &an, 0).is_err());
    assert_eq!(prj.pages.len(), before + 2);
}

#[test]
fn report_tables_get_totals_shading_and_alignment() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.kind == PageKind::Report(ReportKind::BillOfMaterials.into())).unwrap();
    let an = openecraft_analysis::checked_analysis(&prj);
    let table = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    let qty = column(&table, "Qty").unwrap();
    let sum: f64 = table.rows.iter().filter_map(|r| cell_number(&r[qty]).map(|n| n.0)).sum();
    let form = ReportForm {
        totals: vec!["Qty".into()],
        // All rows on the page: the total row follows the last one.
        rows: 80,
        shade_rows: true,
        align: [("Qty".to_string(), openecraft_core::symbols::Anchor::Right)].into(),
        ..Default::default()
    };
    prj.forms.reports.insert(ReportKind::BillOfMaterials.into(), form);
    let t = page_table(&prj, &an, page).unwrap();
    assert_eq!(t.more, 0);
    assert!(t.shade_rows);
    assert_eq!(t.align[qty], openecraft_core::symbols::Anchor::Right);
    assert_eq!(t.align[0], openecraft_core::symbols::Anchor::Left);
    assert_eq!(t.totals[0], "Total");
    assert_eq!(t.totals[qty], format!("{sum}"));
    assert!(openecraft_core::svg::page_svg_with(&prj, &openecraft_analysis::builtin_analysis(&prj), page).contains(">Total<"));
}

#[test]
fn the_sum_of_the_parts_list_follows_the_totals_of_its_form() {
    // The parts list's own sum rows give way to the total row of a form.
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.kind == PageKind::Report(ReportKind::BillOfMaterials.into())).unwrap();
    let an = openecraft_analysis::checked_analysis(&prj);
    let table = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    assert_eq!(table.sum_rows, 1);
    let (description, total) = (column(&table, "Description").unwrap(), column(&table, "Total").unwrap());
    let own = table.rows.last().unwrap()[total].clone();
    assert_eq!(table.rows.last().unwrap()[description], "Sum");
    let mut with = |totals: &[&str], hide_sums: bool| {
        let form = ReportForm { totals: totals.iter().map(|t| t.to_string()).collect(), hide_sums, rows: 500, ..Default::default() };
        prj.forms.reports.insert(ReportKind::BillOfMaterials.into(), form);
        let t = page_table(&prj, &an, page).unwrap();
        assert!(!t.rows.iter().any(|r| r[description] == "Sum"), "{totals:?}");
        assert_eq!(t.rows.len(), table.rows.len() - 1);
        t.totals
    };
    // A form sums the prices in its total row, with the columns it sums itself.
    let sums = with(&[], false);
    assert_eq!((sums[0].as_str(), sums[total].as_str()), ("Total", own.as_str()));
    let qty = column(&table, "Qty").unwrap();
    let both = with(&["Qty"], false);
    assert!(!both[qty].is_empty());
    assert_eq!(both[total], own);
    // Issue #833: with the sum of the prices switched off, no total row but that of the form.
    assert!(with(&[], true).is_empty());
    let only = with(&["Qty"], true);
    assert_eq!((only[0].as_str(), only[qty].as_str(), only[total].as_str()), ("Total", both[qty].as_str(), ""));
}

#[test]
fn schemes_filter_and_sort_the_rows() {
    let prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let table = &an.report(&prj, ReportKind::ConnectionList).unwrap();
    let form = ReportForm {
        filters: vec![RowFilter { column: "Cable".into(), op: FilterOp::Equals, value: "-w1".into() }],
        sort: vec![SortKey { column: "Core".into(), descending: true }],
        ..Default::default()
    };
    let t = scheme_table(table, Some(&form));
    let cores: Vec<&str> = t.rows.iter().map(|r| r[8].as_str()).collect();
    assert_eq!(cores, vec!["GY", "GNYE", "BN", "BK"]);
    assert_eq!(t.rows.len(), t.targets.len());
    // Unknown columns are ignored.
    let form = ReportForm { filters: vec![RowFilter { column: "Nope".into(), op: FilterOp::Empty, value: String::new() }], ..Default::default() };
    assert_eq!(scheme_table(table, Some(&form)).rows.len(), table.rows.len());
    assert!(RowFilter { op: FilterOp::NotEmpty, ..Default::default() }.passes("x"));
    assert!(RowFilter { op: FilterOp::StartsWith, value: "-K".into(), ..Default::default() }.passes("-k1:A1"));
}

/// A report page added on its own.
fn report_page(prj: &mut Project, kind: ReportKind) -> usize {
    let id = prj.new_id();
    let page = Page::new(id, "R1", "", PageKind::Report(kind.into()));
    prj.pages.push(page);
    prj.pages.len() - 1
}

#[test]
fn a_page_shows_some_groups_and_columns() {
    let mut prj = demo_project();
    let pi = report_page(&mut prj, ReportKind::DeviceList);
    let an = openecraft_analysis::checked_analysis(&prj);
    let table = an.report(&prj, ReportKind::DeviceList).unwrap();
    let all = page_table(&prj, &an, pi).unwrap();
    let names = groups(&table, 0);
    assert!(names.len() > 2, "{names:?}");
    let hide = table.header_keys()[1].to_string();
    let part = prj.pages[pi].report.get_or_insert_with(Default::default);
    part.groups = format!("{}, {}", names[0], names[2]);
    part.view.hidden = vec![hide.clone()];
    let t = page_table(&prj, &an, pi).unwrap();
    assert!(!t.rows.is_empty());
    assert!(t.rows.iter().all(|r| r[0] == names[0] || r[0] == names[2]), "{:?}", t.rows);
    assert_eq!(t.headers.len() + 1, all.headers.len());
    assert!(!t.headers.contains(&hide));
}

/// A page draws the terminal diagram graphically or as a table, as it says; with
/// *direct* only the devices wired to each terminal, and a hidden column the graphic can
/// leave out stays empty there.
#[test]
fn the_terminal_diagram_page_chooses_form_targets_and_columns() {
    let mut prj = demo_project();
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("1".into(), 1);
    data.jumpers.insert("2".into(), 1);
    let pi = report_page(&mut prj, ReportKind::TerminalDiagram);
    let an = openecraft_analysis::checked_analysis(&prj);
    let view = &mut prj.pages[pi].report.get_or_insert_with(Default::default).view;
    view.graphic = Some(true);
    view.potential = true;
    view.hidden = vec!["Potential".into(), "Function text".into()];
    let t = page_table(&prj, &an, pi).unwrap();
    assert!(t.graphic);
    let all = an.report(&prj, ReportKind::TerminalDiagram).unwrap();
    assert_eq!(t.headers.len(), all.headers.len(), "the graphic keeps every column");
    assert!(t.rows.iter().filter(|r| r[1] != "Plug-in jumper").all(|r| r[6].is_empty()), "the potential left out");
    assert_eq!(t.headers[6], "", "nor its header");
    assert!(!t.headers[7].is_empty(), "the location keeps its header");
    // The row of the jumper keeps its terminals (they stand in the function text column).
    let jumper = t.rows.iter().find(|r| r[1] == "Plug-in jumper").expect("jumper row");
    assert!(!jumper[8].is_empty(), "{jumper:?}");
    // Only the devices wired directly (the default): the external column holds the wired one.
    prj.pages[pi].report.as_mut().unwrap().view.potential = false;
    let t = page_table(&prj, &an, pi).unwrap();
    let one = t.rows.iter().position(|r| r[0] == "-X1" && r[1] == "1").unwrap();
    let full = all.rows.iter().find(|r| r[0] == "-X1" && r[1] == "1").unwrap();
    assert_eq!(t.rows[one][4], full[11]);
    // End brackets and end plates keep their part.
    let mut kept = 0;
    for (row, all) in t.rows.iter().zip(&all.rows) {
        if all[6].is_empty() && all[11].is_empty() && all[12].is_empty() && !all[4].is_empty() {
            assert_eq!(row[4], all[4], "{row:?}");
            kept += 1;
        }
    }
    assert!(kept > 0, "an end bracket, end plate or jumper row was checked");
    prj.pages[pi].report.as_mut().unwrap().view.graphic = Some(false);
    let t = page_table(&prj, &an, pi).unwrap();
    assert!(!t.graphic);
    assert_eq!(t.per_page, ROWS_PER_PAGE);
    // Reports without a graphical form stay tables.
    let pi = report_page(&mut prj, ReportKind::DeviceList);
    prj.pages[pi].report.get_or_insert_with(Default::default).view.graphic = Some(true);
    assert!(!page_table(&prj, &an, pi).unwrap().graphic);
}

#[test]
fn a_page_continues_on_following_pages_that_follow_the_rows() {
    let mut prj = demo_project();
    prj.forms.schemes.push(ReportScheme { name: "Short".into(), kind: ReportKind::ConnectionList.into(), form: ReportForm { rows: 3, ..Default::default() } });
    let pi = report_page(&mut prj, ReportKind::ConnectionList);
    prj.pages[pi].report.get_or_insert_with(Default::default).scheme = "Short".into();
    let an = openecraft_analysis::checked_analysis(&prj);
    let rows = an.report(&prj, ReportKind::ConnectionList).unwrap().rows.len();
    assert!(rows > 3);
    assert!(page_table(&prj, &an, pi).unwrap().more > 0);
    let name = continue_page(&mut prj, &an, pi, false).unwrap();
    assert_eq!(name, "R1");
    let pages = report_pages(&prj, Some("R1"));
    assert_eq!(pages.len(), rows.div_ceil(3));
    assert_eq!(prj.pages[pages[0]].name, "R1", "the page keeps its name and place");
    assert_eq!(pages[0], pi);
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(page_table(&prj, &an, pages[0]).unwrap().continued);
    // Fewer rows per page: the block follows with more pages; nothing to do when unchanged.
    assert!(!outdated(&prj, &an));
    assert_eq!(follow(&mut prj, &an), 0);
    prj.forms.schemes[0].form.rows = 2;
    assert!(outdated(&prj, &an), "what follow does next is known without a copy");
    assert_eq!(follow(&mut prj, &an), 1);
    assert_eq!(report_pages(&prj, Some("R1")).len(), rows.div_ceil(2));
    assert!(!outdated(&prj, &an));
    assert_eq!(follow(&mut prj, &an), 0);
    // A page moved elsewhere by the user stays there, with its own view.
    let pages = report_pages(&prj, Some("R1"));
    let moved = prj.pages.remove(pages[0]);
    let moved_name = moved.name.clone();
    prj.pages.insert(0, moved);
    prj.pages[0].report.as_mut().unwrap().view.hidden = vec!["Colour".into()];
    prj.forms.schemes[0].form.rows = 3;
    assert_eq!(follow(&mut prj, &an), 1);
    assert_eq!(prj.pages[0].name, moved_name, "the moved page kept its place");
    assert_eq!(prj.pages[0].report.as_ref().unwrap().view.hidden, ["Colour"], "and its own view");
    assert_eq!(report_pages(&prj, Some("R1")).len(), rows.div_ceil(3));
    // Saved with the project.
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert!(back.report_blocks.iter().any(|b| b.name == "R1" && b.auto));
}

/// The targets of a graphic link to their device also when the page shows shortened
/// tags, unless two devices are shown the same (self-review before the pull request).
#[test]
fn shortened_tags_find_the_page_of_their_device() {
    let mut prj = demo_project();
    let (pi, ids): (usize, Vec<usize>) = prj.pages.iter().enumerate().filter(|(_, p)| p.kind == PageKind::Schematic).map(|(pi, p)| (pi, p.symbols.iter().enumerate().filter(|(_, s)| !s.tag.is_empty()).map(|(i, _)| i).take(3).collect::<Vec<_>>())).find(|(_, ids)| ids.len() == 3).unwrap();
    for (&i, tag) in ids.iter().zip(["+A-F91", "+B-F91", "+A-K91"]) {
        prj.pages[pi].symbols[i].tag = tag.into();
    }
    let parts = openecraft_core::model::TagParts { product: true, ..openecraft_core::model::TagParts::NONE };
    let pages = tag_pages(&prj, Some(parts));
    assert_eq!(pages.get("-K91"), Some(&pi));
    assert_eq!(pages.get("+A-K91"), Some(&pi));
    assert_eq!(pages.get("-F91"), None, "two devices shown as -F91");
    assert_eq!(tag_pages(&prj, None).get("-K91"), None);
}

/// A block of a report the analysis does not know (a plugin's report, read without its
/// plugins, as by the command line) keeps its pages instead of shrinking to one.
#[test]
fn blocks_of_unknown_reports_keep_their_pages() {
    let mut prj = demo_project();
    prj.forms.schemes.push(ReportScheme { name: "Short".into(), kind: ReportKind::ConnectionList.into(), form: ReportForm { rows: 3, ..Default::default() } });
    let pi = report_page(&mut prj, ReportKind::ConnectionList);
    prj.pages[pi].report.get_or_insert_with(Default::default).scheme = "Short".into();
    let an = openecraft_analysis::checked_analysis(&prj);
    let name = continue_page(&mut prj, &an, pi, false).unwrap();
    let pages = report_pages(&prj, Some(&name)).len();
    assert!(pages > 1);
    let unknown = openecraft_core::analysis::Analysis::build(&prj);
    assert!(unknown.report(&prj, ReportKind::ConnectionList).is_none());
    assert_eq!(follow(&mut prj, &unknown), 0);
    let i = prj.report_blocks.iter().position(|b| b.name == name).unwrap();
    assert_eq!(generate(&mut prj, &unknown, i), Ok(pages));
    assert_eq!(report_pages(&prj, Some(&name)).len(), pages);
}

/// The groups chosen on a page of a block are the block's: every page shows them, the
/// next generate keeps them and the block counts the rows the pages show.
#[test]
fn groups_of_a_block_page_are_the_blocks() {
    let mut prj = demo_project();
    let pi = report_page(&mut prj, ReportKind::ConnectionList);
    let an = openecraft_analysis::checked_analysis(&prj);
    let name = continue_page(&mut prj, &an, pi, false).unwrap();
    let table = an.report(&prj, ReportKind::ConnectionList).unwrap();
    let first = groups(&table, 0).into_iter().find(|g| !g.is_empty()).unwrap();
    set_groups(&mut prj, &an, &name, &first).unwrap();
    let i = prj.report_blocks.iter().position(|b| b.name == name).unwrap();
    assert_eq!(prj.report_blocks[i].groups, first);
    generate(&mut prj, &an, i).unwrap();
    let pages = report_pages(&prj, Some(&name));
    assert!(pages.iter().all(|&p| prj.pages[p].report.as_ref().unwrap().groups == first));
    let rows = table.rows.iter().filter(|r| r[0] == first).count();
    assert_eq!(pages.len(), rows.div_ceil(page_rows(ReportKind::ConnectionList.into(), None, false)).max(1));
    assert!(set_groups(&mut prj, &an, "Nope", "").is_err());
}

/// The table form of the terminal diagram leaves out the columns only its graphic reads,
/// and the page properties do not offer them; a report form naming one shows it.
#[test]
fn the_table_form_leaves_out_the_columns_of_the_graphic() {
    let mut prj = demo_project();
    let pi = report_page(&mut prj, ReportKind::TerminalDiagram);
    prj.pages[pi].report.get_or_insert_with(Default::default).view.graphic = Some(false);
    let an = openecraft_analysis::checked_analysis(&prj);
    let t = page_table(&prj, &an, pi).unwrap();
    assert!(!t.graphic);
    for h in helper_columns(ReportKind::TerminalDiagram) {
        assert!(!t.headers.iter().any(|x| x == h), "{h}: {:?}", t.headers);
    }
    assert!(t.headers.iter().any(|x| x == "External (top)"));
    assert!(t.rows.iter().all(|r| r.len() == t.headers.len()));
    prj.forms.schemes.push(ReportScheme { name: "Kinds".into(), kind: ReportKind::TerminalDiagram.into(), form: ReportForm { columns: vec!["Terminal".into(), "Jumper kind".into()], ..Default::default() } });
    prj.pages[pi].report.as_mut().unwrap().scheme = "Kinds".into();
    let t = page_table(&prj, &an, pi).unwrap();
    assert_eq!(t.headers, ["Terminal", "Jumper kind"]);
}

/// The pages of a block stay together in one section: that of its first page, else the
/// block's own; when fewer pages are wanted, those in the section stay (#831).
#[test]
fn the_pages_of_a_block_stay_together_in_one_section() {
    use openecraft_core::sections;
    let mut prj = demo_project();
    prj.forms.schemes.push(ReportScheme { name: "Short".into(), kind: ReportKind::CableConnections.into(), form: ReportForm { rows: 1, ..Default::default() } });
    let a = sections::add(&mut prj, 0, "Schematic");
    let r = sections::add(&mut prj, 0, "Reports");
    while let Some(i) = (0..prj.pages.len()).find(|&i| sections::of_page(&prj, i) != a) {
        sections::move_page(&mut prj, i, a).unwrap();
    }
    prj.report_blocks.push(ReportBlock { scheme: "Short".into(), ..block("Cables", ReportKind::CableConnections) });
    let an = openecraft_analysis::checked_analysis(&prj);
    let in_order = |prj: &Project, s: u64| {
        let pages = block_pages_of(prj, "Cables");
        let firsts: Vec<usize> = pages.iter().map(|&i| prj.pages[i].report.as_ref().unwrap().first).collect();
        pages.iter().all(|&i| sections::of_page(prj, i) == s) && firsts.is_sorted() && pages.windows(2).all(|w| w[1] == w[0] + 1)
    };
    // -W1 has four cores: four pages in the last section that has pages.
    assert_eq!(generate(&mut prj, &an, 0), Ok(4));
    assert!(in_order(&prj, a));
    // The first page moved into the reports section takes the others with it.
    let first = block_pages_of(&prj, "Cables")[0];
    let id = prj.pages[first].id;
    sections::move_page(&mut prj, first, r).unwrap();
    assert_eq!(generate(&mut prj, &an, 0), Ok(4));
    assert!(in_order(&prj, r));
    let pages = block_pages_of(&prj, "Cables");
    assert_eq!(prj.pages[pages[0]].id, id);
    assert!(pages.iter().all(|&i| prj.pages[i].name.starts_with("2.")), "{:?}", pages.iter().map(|&i| &prj.pages[i].name).collect::<Vec<_>>());
    // Fewer pages: the first page stays, in its section.
    prj.forms.schemes[0].form.rows = 2;
    assert_eq!(generate(&mut prj, &an, 0), Ok(2));
    let pages = block_pages_of(&prj, "Cables");
    assert_eq!(prj.pages[pages[0]].id, id);
    assert!(in_order(&prj, r));
    // A section of the block: its pages go there.
    prj.report_blocks[0].section = a;
    assert_eq!(generate(&mut prj, &an, 0), Ok(2));
    assert!(in_order(&prj, a));
    // A new block with a section starts its pages there, also when the section has none.
    prj.report_blocks.push(ReportBlock { per_group: false, section: r, ..block("Devices", ReportKind::DeviceList) });
    assert_eq!(generate(&mut prj, &an, 1), Ok(1));
    let devices = block_pages_of(&prj, "Devices");
    assert_eq!(sections::of_page(&prj, devices[0]), r);
    assert_eq!(prj.pages[devices[0]].name, "2.1");
    // Saved with the project.
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.report_blocks, prj.report_blocks);
}
