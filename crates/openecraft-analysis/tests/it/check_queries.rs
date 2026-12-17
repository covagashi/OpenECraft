use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::report_queries::Area;
use openecraft_core::ext::{Check, CheckQueries, Reads};
use openecraft_core::model::Project;
use openecraft_core::ext::Scope;
use openecraft_core::model::{DeviceData, PartRef};
use openecraft_core::sample::EXAMPLES;

fn declared(name: &str) -> Check {
    openecraft_analysis::checks::builtin().into_iter().find(|c| c.name == name).unwrap()
}

fn stale_mark() -> openecraft_core::model::mounting::MountingMark {
    openecraft_core::model::mounting::MountingMark { item: 999_999, ..Default::default() }
}

#[test]
fn mounting_marks_follow_their_edits_and_ignore_the_rest() {
    let (check, mut q, mut prj) = (declared("mounting_marks"), CheckQueries::default(), Project::default());
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    let first = q.recomputed();
    prj.mounting_marks.push(stale_mark());
    let found = q.issues(&check, &prj, &Analysis::default()).unwrap();
    assert_eq!(found.len(), 1, "a mark of an item that does not exist");
    assert_eq!(q.recomputed(), first + 1);
    assert_eq!(found, (check.run)(&prj, &Analysis::default()).unwrap(), "the query gives what the function gives");
    // An edit of something it does not read recomputes nothing.
    prj.info.name = "Other".into();
    prj.pages[0].name = "Renamed".into();
    prj.layout.wire_reserve += 10.0;
    prj.layout.duct_fill_limit += 1.0;
    assert_eq!(q.issues(&check, &prj, &Analysis::default()).unwrap(), found);
    assert_eq!(q.recomputed(), first + 1);
    prj.mounting_marks.clear();
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    assert_eq!(q.recomputed(), first + 2);
}

#[test]
fn translations_skips_the_source_language_and_follows_the_dictionary() {
    let (check, mut q) = (declared("translations"), CheckQueries::default());
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.info.description = "Motor".into();
    // The source changed to a language that is still a target (the Languages pane allows it).
    prj.languages.source = "de".into();
    prj.languages.targets = vec!["de".into(), "fr".into()];
    let found = q.issues(&check, &prj, &Analysis::default()).unwrap();
    assert_eq!(found, (check.run)(&prj, &Analysis::default()).unwrap(), "the query gives what the function gives");
    assert_eq!(found.len(), 1, "the source language misses nothing: {found:?}");
    assert!(found[0].message().contains("(fr)"), "{found:?}");
    openecraft_core::translation::set(&mut prj, "Motor", "fr", "Moteur");
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
}

#[test]
fn integration_reports_a_blocked_part_until_it_is_released() {
    let (check, mut q, mut prj) = (declared("integration"), CheckQueries::default(), Project::default());
    prj.devices.insert("-K1".into(), DeviceData { parts: vec![PartRef { number: "P1".into(), count: 1, total: false }], ..Default::default() });
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    let first = q.recomputed();
    prj.integration.items.entry("P1".into()).or_default().lifecycle = "obsolete".into();
    assert_eq!(q.issues(&check, &prj, &Analysis::default()).unwrap().len(), 1);
    assert_eq!(q.recomputed(), first + 1);
    prj.cables.clear();
    prj.devices.get_mut("-K1").unwrap().parts[0].count = 5;
    prj.mounting_marks.push(stale_mark());
    assert_eq!(q.issues(&check, &prj, &Analysis::default()).unwrap().len(), 1);
    assert_eq!(q.recomputed(), first + 1, "a mounting mark is not read");
    prj.integration.items.get_mut("P1").unwrap().lifecycle = "active".into();
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    assert_eq!(q.recomputed(), first + 2);
}

#[test]
fn part_numbers_differing_only_in_case_follow_the_parts_and_ignore_the_rest() {
    let (check, mut q, mut prj) = (declared("part_number_case"), CheckQueries::default(), Project::default());
    let part = |number: &str| openecraft_core::model::Part { number: number.into(), ..Default::default() };
    prj.parts = vec![part("SIE.3RT"), part("PX.1")];
    prj.pages.push(openecraft_core::model::Page::new(1, "1", "", openecraft_core::model::PageKind::Schematic));
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    let first = q.recomputed();
    prj.pages[0].name = "Renamed".into();
    prj.parts[1].description = "Not a number".into();
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    assert_eq!(q.recomputed(), first, "only the numbers are read");
    prj.parts[1].number = "sie.3rt".into();
    let found = q.issues(&check, &prj, &Analysis::default()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(q.recomputed(), first + 1);
    assert_eq!(found, (check.run)(&prj, &Analysis::default()).unwrap(), "the query gives what the function gives");
}

#[test]
fn a_changed_language_recomputes_the_texts() {
    let (check, mut q, mut prj) = (declared("mounting_marks"), CheckQueries::default(), Project::default());
    prj.mounting_marks.push(stale_mark());
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || q.issues(&check, &prj, &Analysis::default()));
    let n = q.recomputed();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || q.issues(&check, &prj, &Analysis::default()));
    assert_eq!(q.recomputed(), n);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || q.issues(&check, &prj, &Analysis::default()));
    assert_eq!(q.recomputed(), n + 1);
}

#[test]
fn a_check_of_a_plain_function_is_not_asked_and_is_global_unless_said() {
    let mut q = CheckQueries::default();
    let all = openecraft_analysis::checks::builtin();
    let wrapped = all.iter().find(|c| c.name == "clamp_wires").unwrap();
    assert!(matches!(wrapped.reads, Reads::Everything) && q.issues(wrapped, &Project::default(), &Analysis::default()).is_none());
    assert_eq!(wrapped.scope, Scope::Global);
    assert_eq!(declared("climate").scope, Scope::Local);
}

#[test]
fn declared_checks_give_the_same_issues_as_their_function_on_the_examples() {
    let mut q = CheckQueries::default();
    for e in EXAMPLES {
        let prj = (e.build)();
        for name in ["mounting_marks", "integration", "irregular_tags", "enclosure_models", "part_number_case"] {
            let check = declared(name);
            let direct = (check.run)(&prj, &Analysis::default()).unwrap();
            assert_eq!(q.issues(&check, &prj, &Analysis::default()).unwrap(), direct, "{} on {}", name, e.key);
        }
    }
}

#[test]
fn the_standards_check_gives_its_issues_declared_and_follows_the_list_and_the_pages() {
    let mut prj = example("conveyor");
    let used = openecraft_core::frame::page_frame_name(&prj, 0).to_string();
    let frame = |name: &str| openecraft_core::model::standards::Library { plot_frame: vec![openecraft_core::frame::PlotFrame { name: name.into(), ..Default::default() }], ..Default::default() };
    prj.standards.libraries.insert("nfpa".into(), frame("NFPA sheet"));
    prj.standards.libraries.insert("iec".into(), frame(&used));
    prj.standards.order = vec!["nfpa".into(), "iec".into()];
    let (check, mut q) = (declared("standards"), CheckQueries::default());
    let direct = (check.run)(&prj, &Analysis::default()).unwrap();
    assert_eq!(direct.len(), 1, "{direct:?}");
    assert_eq!(q.issues(&check, &prj, &Analysis::default()).unwrap(), direct);
    // The Turkish text names the standards in its own order: the frame comes from IEC, below NFPA.
    let turkish = openecraft_i18n::with_lang(openecraft_i18n::Lang::Tr, || direct[0].message());
    assert!(turkish.contains("listede nfpa standardından daha aşağıdaki iec standardından"), "{turkish}");
    // The list and the frames of the pages are what it reads.
    prj.standards.order = vec!["iec".into(), "nfpa".into()];
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
    prj.standards.order = vec!["nfpa".into(), "iec".into()];
    for page in &mut prj.pages {
        page.frame = "NFPA sheet".into();
    }
    assert!(q.issues(&check, &prj, &Analysis::default()).unwrap().is_empty());
}

fn example(key: &str) -> Project {
    (EXAMPLES.iter().find(|e| e.key == key).unwrap().build)()
}

/// The issues of `check` in a project analysed with `cache`, with the queries of the cache.
fn ask(cache: &mut QueryDb, check: &Check, prj: &Project) -> Vec<openecraft_core::issue::Issue> {
    let an = cache.analyse(prj);
    let found = cache.checks_mut().issues(check, prj, &an).unwrap();
    assert!(cache.checks_mut().undeclared().is_empty(), "{:?}", cache.checks_mut().undeclared());
    found
}

#[test]
fn a_check_that_declares_its_areas_is_kept_by_an_unrelated_edit_and_runs_again_after_its_own() {
    let mut prj = example("conveyor");
    let (twins, structure) = (declared("twin_ferrules"), declared("structure"));
    let mut cache = QueryDb::default();
    let first = (ask(&mut cache, &twins, &prj), ask(&mut cache, &structure, &prj));
    let ran = cache.checks_mut().recomputed();
    assert_eq!(ran, 2);
    // The project info, the revisions and another analysis of the same project are read by neither.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    assert_eq!((ask(&mut cache, &twins, &prj), ask(&mut cache, &structure, &prj)), first);
    assert_eq!(cache.checks_mut().recomputed(), ran);
    // A page description is read by the structure check, not by the twin ferrules (the wire ends stay as they are).
    prj.pages[0].description.push('x');
    assert_eq!((ask(&mut cache, &twins, &prj), ask(&mut cache, &structure, &prj)), first);
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
    // The ferrule settings of the layout are read by the twin ferrules only.
    prj.layout.twin_ferrules = !prj.layout.twin_ferrules;
    ask(&mut cache, &twins, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 2);
    // A wire taken away changes the wire ends.
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    ask(&mut cache, &twins, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 3);
}

#[test]
fn the_cache_of_the_analysis_keeps_the_declared_checks_through_the_host() {
    let checks = openecraft_analysis::checks::builtin();
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let run = |cache: &mut QueryDb, prj: &Project| {
        let an = cache.analyse(prj);
        openecraft_api::run_checks_in(cache.checks_mut(), &checks, prj, &an)
    };
    let first = run(&mut cache, &prj);
    let ran = cache.checks_mut().recomputed();
    prj.info.name.push('x');
    assert_eq!(run(&mut cache, &prj), first);
    // Only the readability reads the project information: texts print it through their
    // placeholders, so a new name can move a text onto another.
    assert_eq!(cache.checks_mut().recomputed(), ran + 1, "only the readability ran again");
    prj.pages[0].description.push('x');
    run(&mut cache, &prj);
    assert!(cache.checks_mut().recomputed() > ran, "the checks that read the pages ran again");
    assert!(cache.checks_mut().undeclared().is_empty());
}

#[test]
fn a_check_that_reads_an_area_it_did_not_declare_is_reported_and_never_stale() {
    let wrong = Check::reading("wrong", "Wrong", &[Area::Layout], |rd| Ok(vec![openecraft_core::issue::Issue::plain(openecraft_core::issue::Severity::Info, rd.connections().len().to_string(), None)]));
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let an = cache.analyse(&prj);
    let before = cache.checks_mut().issues(&wrong, &prj, &an).unwrap();
    assert!(cache.checks_mut().undeclared().iter().any(|(n, a)| n == "wrong" && *a == Area::Connections));
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = cache.analyse(&prj);
    let after = cache.checks_mut().issues(&wrong, &prj, &an).unwrap();
    assert_ne!(before, after);
    assert_eq!(after, (wrong.run)(&prj, &an).unwrap());
}

#[test]
fn a_check_that_declares_reads_without_areas_runs_again_every_time() {
    let none = Check::reading("none", "None", &[], |_| Ok(Vec::new()));
    let (prj, mut q) = (Project::default(), CheckQueries::default());
    for n in 1..=3 {
        q.issues(&none, &prj, &Analysis::default());
        assert_eq!(q.recomputed(), n);
    }
}

#[test]
fn check_reads_makes_the_check_added_last_declare_its_areas_and_leaves_the_reports() {
    use openecraft_core::ext::Registry;
    let mut reg = Registry::default();
    reg.report("table", "Table", |_, _| Ok(Default::default()));
    reg.check("first", "First", |_, _| Ok(Vec::new()));
    reg.check("second", "Second", |_, _| Ok(Vec::new())).check_reads(&[Area::Pages], |_| Ok(Vec::new()));
    assert!(matches!(reg.checks[0].reads, Reads::Everything));
    assert!(matches!(&reg.checks[1].reads, Reads::Declared(d) if d.areas == [Area::Pages] && d.slice.is_none()));
    assert!(reg.reports[0].reads.is_none() && reg.reports[0].areas.is_empty());
}

#[test]
fn an_undeclared_read_follows_the_analysis_and_is_named_once() {
    // Declares the layout, reads the netlist: the project stays, only the analysis differs.
    let wrong = Check::reading("wrong_nets", "Wrong", &[Area::Layout], |rd| Ok(vec![openecraft_core::issue::Issue::plain(openecraft_core::issue::Severity::Info, rd.netlist().nets.len().to_string(), None)]));
    let (prj, other) = (example("conveyor"), Project::default());
    let mut cache = QueryDb::default();
    let (full, empty) = (QueryDb::default().analyse(&prj), QueryDb::default().analyse(&other));
    let mut seen = Vec::new();
    for an in [&full, &empty, &full, &empty] {
        seen.push(cache.checks_mut().issues(&wrong, &prj, an).unwrap());
    }
    assert_ne!(seen[0], seen[1], "the issues of the other analysis, not the ones kept");
    assert_eq!((&seen[0], &seen[1]), (&seen[2], &seen[3]));
    assert_eq!(cache.checks_mut().undeclared(), vec![("wrong_nets".to_string(), Area::Netlist)], "named once however often it ran");
}

#[test]
fn the_fluid_and_process_check_is_kept_by_what_it_does_not_read_and_runs_again_after_its_own() {
    let check = declared("fluid_and_process");
    assert!(matches!(&check.reads, Reads::Declared(d) if d.areas == [Area::Pages, Area::Rest, Area::Index, Area::Open]));
    let mut prj = example("pneumatic_press");
    let mut cache = QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    // The info, the revisions, the report blocks and the counter of ids are not read.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.next_id += 10;
    assert_eq!(ask(&mut cache, &check, &prj), first);
    assert_eq!(cache.checks_mut().recomputed(), ran);
    // A loop of the pre-planning without an instrument is read: a new issue.
    prj.pct_loops.push(openecraft_core::model::process::PctLoop { name: "999".into(), ..Default::default() });
    let with_loop = ask(&mut cache, &check, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
    assert_eq!(with_loop.len(), first.len() + 1);
    // So is a link to a fluid device that is not in the schematic.
    prj.fluid.links.insert("-QM999".into(), Vec::new());
    assert_eq!(ask(&mut cache, &check, &prj).len(), with_loop.len() + 1);
    assert_eq!(cache.checks_mut().recomputed(), ran + 2);
    // A page is read.
    prj.pages[0].description.push('x');
    ask(&mut cache, &check, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 3);
}

#[test]
fn open_wire_ends_is_kept_by_an_unrelated_edit_and_runs_again_after_an_edit_of_a_page_or_a_frame() {
    let check = declared("open_wire_ends");
    assert!(matches!(&check.reads, Reads::Declared(d) if d.areas == [Area::Pages, Area::Rest]));
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    // The project info, the revisions and another analysis of the same project are not read.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    for _ in 0..2 {
        assert_eq!(ask(&mut cache, &check, &prj), first);
        assert_eq!(cache.checks_mut().recomputed(), ran);
    }
    // A wire that ends in the middle of a page is found.
    let page = prj.pages.iter().position(|p| p.kind == openecraft_core::model::PageKind::Schematic).expect("a schematic");
    let id = prj.new_id();
    let (a, b) = (openecraft_core::geom::P { x: 200.0, y: 271.0 }, openecraft_core::geom::P { x: 208.0, y: 271.0 });
    prj.pages[page].wires.push(openecraft_core::model::Wire { id, a, b, ..Default::default() });
    let open = ask(&mut cache, &check, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
    assert!(open.len() > first.len(), "{open:?}");
    assert_eq!(open, (check.run)(&prj, &cache.analyse(&prj)).unwrap());
    // The frame of the page places the issue: other columns, another text.
    let mut frame = openecraft_core::frame::of_page(&prj, page);
    frame.columns += 3;
    openecraft_core::frame::set(&mut prj, frame).expect("the frame of the project");
    let moved = ask(&mut cache, &check, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 2);
    assert_ne!(moved, open);
    assert_eq!(moved, (check.run)(&prj, &cache.analyse(&prj)).unwrap());
}

#[test]
fn a_page_of_a_type_that_is_not_analysed_leaves_the_checks_and_comes_back() {
    use openecraft_core::model::page_types::PageType;
    let check = declared("open_wire_ends");
    let mut prj = example("conveyor");
    let page = prj.pages.iter().position(|p| p.kind == openecraft_core::model::PageKind::Schematic).expect("a schematic");
    let id = prj.new_id();
    let (a, b) = (openecraft_core::geom::P { x: 200.0, y: 271.0 }, openecraft_core::geom::P { x: 208.0, y: 271.0 });
    prj.pages[page].wires.push(openecraft_core::model::Wire { id, a, b, ..Default::default() });
    let mut cache = QueryDb::default();
    let open = ask(&mut cache, &check, &prj);
    let on_page = |issues: &[openecraft_core::issue::Issue]| issues.iter().filter(|i| i.target.is_some_and(|(pi, _)| pi == page)).count();
    assert!(on_page(&open) > 0, "{open:?}");
    // A draft type, not analysed: the page leaves the check.
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    prj.pages[page].type_key = "draft".into();
    let draft = ask(&mut cache, &check, &prj);
    assert_eq!(on_page(&draft), 0, "{draft:?}");
    assert_eq!(draft, (check.run)(&prj, &cache.analyse(&prj)).unwrap());
    // Only the flag of the type changes: the check runs again and the page is back.
    let ran = cache.checks_mut().recomputed();
    prj.page_types[0].analysed = true;
    let back = ask(&mut cache, &check, &prj);
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
    assert_eq!(back, open);
}

#[test]
fn readability_reads_the_layers_the_pages_are_printed_with() {
    use openecraft_core::geom::P;
    use openecraft_core::model::{graphics::Layer, TextItem, Wire};
    let check = declared("readability");
    let mut prj = Project::default();
    prj.layers.push(Layer { name: "Notes".into(), visible: true, print: true, ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 1, a: P { x: 100.0, y: 200.0 }, b: P { x: 220.0, y: 200.0 }, ..Default::default() });
    prj.pages[0].texts.push(TextItem { id: 2, pos: P { x: 150.0, y: 200.0 }, text: "On the wire".into(), layer: "Notes".into(), ..Default::default() });
    let mut cache = QueryDb::default();
    assert_eq!(ask(&mut cache, &check, &prj).len(), 1, "a printed text on a wire");
    // A layer that is not printed is not on the paper: its text hides nothing.
    prj.layers[0].print = false;
    assert_eq!(ask(&mut cache, &check, &prj), Vec::new());
    prj.layers[0].print = true;
    assert_eq!(ask(&mut cache, &check, &prj).len(), 1);
}
