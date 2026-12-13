use openecraft_analysis::reports::builtin;
use openecraft_core::ext::Report;
use openecraft_core::model::Project;
use std::sync::Arc;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::model::{ReportId, ReportKind};
use openecraft_core::report_queries::Area;
use openecraft_i18n::{with_lang, Lang};

fn analysis(prj: &Project, cache: &mut QueryDb, reports: &[Report]) -> Analysis {
    let mut an = cache.analyse(prj);
    an.set_reports(reports.iter().cloned());
    an
}

fn example(key: &str) -> Project {
    (openecraft_core::sample::EXAMPLES.iter().find(|e| e.key == key).unwrap().build)()
}

const MIGRATED: [ReportKind; 2] = [ReportKind::RackElevation, ReportKind::PvStrings];

#[test]
fn a_report_that_declares_its_reads_is_kept_by_an_unrelated_edit_and_computed_again_by_its_own() {
    let reports = builtin();
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before: Vec<_> = MIGRATED.iter().map(|k| first.report(&prj, *k).unwrap()).collect();
    assert_eq!(first.reports_computed(), 2);

    // A page and the project info are not read: same tables, nothing computed.
    prj.info.name.push('x');
    prj.pages[0].description.push('x');
    let second = analysis(&prj, &mut cache, &reports);
    for (k, old) in MIGRATED.iter().zip(&before) {
        assert!(Arc::ptr_eq(old, &second.report(&prj, *k).unwrap()), "{k:?}");
    }
    assert_eq!(second.reports_computed(), 2);

    // The layout is read: computed again; tables that come out equal stay the same.
    prj.layout.wire_reserve += 1.0;
    let third = analysis(&prj, &mut cache, &reports);
    for (k, old) in MIGRATED.iter().zip(&before) {
        assert!(Arc::ptr_eq(old, &third.report(&prj, *k).unwrap()), "{k:?}");
    }
    assert_eq!(third.reports_computed(), 4);

    // The parts are read too.
    prj.parts.push(Default::default());
    let fourth = analysis(&prj, &mut cache, &reports);
    fourth.report(&prj, ReportKind::PvStrings).unwrap();
    assert_eq!(fourth.reports_computed(), 5);
}

#[test]
fn a_change_of_the_layout_changes_the_table() {
    let reports = builtin();
    let mut prj = example("conveyor");
    let mut cache = QueryDb::default();
    let before = analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::RackElevation).unwrap();
    assert!(before.rows.is_empty(), "the example has no rack");
    prj.layout.enclosures.clear();
    prj.layout.enclosures.push(Default::default());
    prj.layout.enclosures[0].build.system = openecraft_core::panel::rack::RACK_SYSTEM.into();
    let after = analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::RackElevation).unwrap();
    assert!(!after.rows.is_empty());
}

#[test]
fn wrapped_reports_equal_the_direct_run_on_the_examples() {
    let reports = builtin();
    for e in openecraft_core::sample::EXAMPLES {
        let prj = (e.build)();
        let an = analysis(&prj, &mut QueryDb::default(), &reports);
        for r in &reports {
            let direct = (r.run)(&prj, &an).unwrap_or_default();
            assert_eq!(*an.report(&prj, ReportId::new(&r.name)).unwrap(), direct, "{} in {}", r.name, e.key);
        }
    }
}

#[test]
fn a_wrapped_report_is_computed_again_with_every_analysis() {
    let reports = builtin();
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    let (first, second) = (analysis(&prj, &mut cache, &reports), analysis(&prj, &mut cache, &reports));
    let toc = ReportId::new(ReportKind::TableOfContents.name());
    let a = first.report(&prj, toc).unwrap();
    let b = second.report(&prj, toc).unwrap();
    assert_eq!(a, b);
    // Computed again, but an equal table stays the same one (early cut-off).
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(second.reports_computed(), 2);
}

#[test]
fn a_switch_of_the_language_computes_the_reports_again() {
    let reports = builtin();
    let prj = example("conveyor");
    let an = with_lang(Lang::En, || analysis(&prj, &mut QueryDb::default(), &reports));
    let ask = |lang| with_lang(lang, || an.report(&prj, ReportKind::PvStrings).unwrap());
    let (en, de) = (ask(Lang::En), ask(Lang::De));
    assert_ne!(en.rows, de.rows);
    assert!(Arc::ptr_eq(&de, &ask(Lang::De)));
    assert_eq!(an.reports_computed(), 2);
}

#[test]
fn a_report_asked_for_by_a_report_does_not_lock_up() {
    let mut reports = builtin();
    let inner = reports[0].name.clone();
    let asked = inner.clone();
    reports.push(Report {
        name: "outer".into(),
        title: openecraft_core::params::Text::Borrowed("Outer"),
        keywords: Vec::new(),
        run: Arc::new(move |prj, an| Ok((*an.report(prj, ReportId::new(&asked)).unwrap()).clone())),
        reads: None,
        areas: Vec::new(),
        stamp: None,
    });
    let prj = example("conveyor");
    let an = analysis(&prj, &mut QueryDb::default(), &reports);
    assert_eq!(*an.report(&prj, ReportId::new("outer")).unwrap(), *an.report(&prj, ReportId::new(&inner)).unwrap());
}

const DIAGRAMS: [ReportKind; 3] = [ReportKind::TerminalDiagram, ReportKind::TerminalStripOverview, ReportKind::DeviceConnections];

/// An example with strips: the terminal diagram has rows.
fn with_strips() -> (&'static str, Project) {
    let e = openecraft_core::sample::EXAMPLES
        .iter()
        .find(|e| {
            let prj = (e.build)();
            let an = analysis(&prj, &mut QueryDb::default(), &builtin());
            !an.report(&prj, ReportKind::TerminalDiagram).unwrap().rows.is_empty() && !an.report(&prj, ReportKind::DeviceConnections).unwrap().rows.is_empty()
        })
        .expect("an example with terminal strips");
    (e.key, (e.build)())
}

#[test]
fn the_diagram_reports_declare_their_reads_and_are_kept_by_what_they_do_not_read() {
    let reports = builtin();
    for k in DIAGRAMS {
        assert!(reports.iter().find(|r| r.name == k.name()).unwrap().reads.is_some(), "{k:?} declares its reads");
    }
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before: Vec<_> = DIAGRAMS.iter().map(|k| first.report(&prj, *k).unwrap()).collect();
    assert_eq!(first.reports_computed(), 3);

    // The info, the revisions, the report blocks and the counter of ids are not read; neither is
    // another analysis of the same project.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        for (k, old) in DIAGRAMS.iter().zip(&before) {
            assert!(Arc::ptr_eq(old, &an.report(&prj, *k).unwrap()), "{k:?}");
        }
        assert_eq!(an.reports_computed(), 3);
        assert!(an.reports_undeclared().is_empty());
    }

    // A page is read by all three.
    prj.pages[0].description.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    for k in DIAGRAMS {
        an.report(&prj, k).unwrap();
    }
    assert_eq!(an.reports_computed(), 6);

    // The project outside the pages (the strips with their spares) is read by the diagram and the overview.
    let strip = openecraft_core::strips::strip_tags(&prj).into_iter().next().expect("a strip");
    prj.strips.entry(strip.clone()).or_default().spares += 3;
    let an = analysis(&prj, &mut cache, &reports);
    let overview = an.report(&prj, ReportKind::TerminalStripOverview).unwrap();
    assert!(overview.rows.iter().any(|r| r[0] == strip && r[4] == prj.strips.get(&strip).unwrap().spares.to_string()));
    assert_eq!(an.reports_computed(), 7, "only the report that was asked for ran");
    assert!(an.reports_undeclared().is_empty());
}

#[test]
fn a_change_of_the_connections_recomputes_the_reports_that_read_them() {
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, ReportKind::DeviceConnections).unwrap();
    // A wire that connects two pins changes the connections and the table of the device connections.
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceConnections).unwrap();
    assert_eq!(an.reports_computed(), 2);
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (reports.iter().find(|r| r.name == ReportKind::DeviceConnections.name()).unwrap().run)(&prj, &an).unwrap());
}

/// A report that counts the connections, declaring `areas`.
fn counting(name: &str, areas: Vec<openecraft_core::report_queries::Area>) -> Report {
    use openecraft_core::table::Table;
    Report {
        name: name.into(),
        title: openecraft_core::params::Text::Borrowed("Counting"),
        keywords: Vec::new(),
        run: Arc::new(|_, an| Ok(Table { rows: vec![vec![an.connections.len().to_string()]], ..Default::default() })),
        reads: Some(Arc::new(|rd| Ok(Table { rows: vec![vec![rd.connections().len().to_string()]], ..Default::default() }))),
        areas,
        stamp: None,
    }
}

#[test]
fn a_report_that_reads_an_area_it_did_not_declare_is_never_stale_even_when_another_report_synced_it() {
    use openecraft_core::report_queries::Area;
    let mut reports = builtin();
    reports.push(counting("wrong", vec![Area::Layout]));
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    // Another report syncs the connections first, so the read of "wrong" finds the input.
    first.report(&prj, ReportKind::DeviceConnections).unwrap();
    let before = first.report(&prj, ReportId::new("wrong")).unwrap();
    assert!(first.reports_undeclared().iter().any(|(n, a)| n == "wrong" && *a == Area::Connections));
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = analysis(&prj, &mut cache, &reports);
    // Asked for alone after the edit: the table follows.
    let after = an.report(&prj, ReportId::new("wrong")).unwrap();
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (reports.last().unwrap().run)(&prj, &an).unwrap());
    assert!(!an.reports_undeclared().is_empty());
}

#[test]
fn a_report_that_declares_reads_without_areas_is_computed_again_with_every_analysis() {
    use openecraft_core::table::Table;
    use std::sync::atomic::{AtomicUsize, Ordering};
    // Its function takes nothing from the reader: only the missing areas make every analysis a change.
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = runs.clone();
    let mut reports = builtin();
    reports.push(Report {
        name: "no_areas".into(),
        title: openecraft_core::params::Text::Borrowed("No areas"),
        keywords: Vec::new(),
        run: Arc::new(|_, _| Ok(Table::default())),
        reads: Some(Arc::new(move |_| Ok(Table { rows: vec![vec![counted.fetch_add(1, Ordering::Relaxed).to_string()]], ..Default::default() }))),
        areas: Vec::new(),
        stamp: None,
    });
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    for n in 1..=3 {
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, ReportId::new("no_areas")).unwrap();
        an.report(&prj, ReportId::new("no_areas")).unwrap();
        assert_eq!((an.reports_computed(), runs.load(Ordering::Relaxed)), (n, n), "once for each analysis of the unchanged project");
        assert!(an.reports_undeclared().is_empty());
    }
}

#[test]
fn a_read_that_was_not_declared_is_named_once_however_often_it_happens() {
    use openecraft_core::report_queries::Area;
    let mut reports = builtin();
    reports.push(counting("wrong", vec![Area::Layout]));
    let prj = example("conveyor");
    let mut cache = QueryDb::default();
    for _ in 0..3 {
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, ReportId::new("wrong")).unwrap();
        assert_eq!(an.reports_undeclared(), [("wrong".to_string(), Area::Connections)]);
    }
}

/// The example with strips, its pages on a frame of its own with other columns than the default one.
pub fn with_frames() -> Project {
    let (_, mut prj) = with_strips();
    let mut frame = openecraft_core::frame::find(&prj, openecraft_core::frame::DEFAULT);
    (frame.name, frame.columns, frame.rows) = ("Plant 3x2".into(), 3, 2);
    prj.forms.frames.push(frame);
    prj.forms.default_frame = "Plant 3x2".into();
    for p in &mut prj.pages {
        p.frame.clear();
    }
    prj
}

#[test]
fn the_diagram_reports_place_their_cross_references_on_the_frames_of_the_project() {
    let reports = builtin();
    let mut prj = with_frames();
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let (_, plain) = with_strips();
    let plain_an = analysis(&plain, &mut QueryDb::default(), &reports);
    for k in DIAGRAMS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        let table = an.report(&prj, k).unwrap();
        assert_eq!(*table, (r.run)(&prj, &an).unwrap(), "{k:?}: the frame of the project, not the default one");
        if k != ReportKind::TerminalStripOverview {
            assert_ne!(table.rows, plain_an.report(&plain, k).unwrap().rows, "{k:?}: the columns of the frame show");
        }
    }
    assert!(an.reports_undeclared().is_empty());
    // A frame with other columns is a change of what they read.
    let computed = an.reports_computed();
    prj.forms.frames[0].columns = 5;
    let an = analysis(&prj, &mut cache, &reports);
    for k in DIAGRAMS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        assert_eq!(*an.report(&prj, k).unwrap(), (r.run)(&prj, &an).unwrap(), "{k:?}");
    }
    assert_eq!(an.reports_computed(), computed + 3);
}

/// The demo with what only some projects have: structure identifiers that are not defined, a structure box, further
/// designations of a device, and tags of a cable, a harness and a panel item that no page has.
fn structured_project() -> Project {
    use openecraft_core::model::{harness::Harness, panel::PanelItem, structure::StructureBox};
    let mut prj = openecraft_core::sample::demo_project();
    prj.structures.define(openecraft_core::structure::Aspect::Function, "ZZFUNC", "Defined and unused");
    prj.structures.define_code("document", "ZZDOC", "A code", None);
    prj.pages[0].designation.insert("document".into(), "ZZUNDEFINED".into());
    prj.pages[0].structure_boxes.push(StructureBox::default());
    prj.devices.entry("=ZZBOX+ZZLOC-Q1".into()).or_default().values.insert(openecraft_core::structure::FURTHER_DESIGNATIONS.into(), "=ZZFURTHER-X1".into());
    prj.cables.push(openecraft_core::model::Cable { tag: "=ZZCABLE-W1".into(), ..Default::default() });
    prj.harnesses.push(Harness { tag: "=ZZHARNESS-W2".into(), ..Default::default() });
    let enclosure = prj.layout.enclosures.first_mut().expect("an enclosure");
    enclosure.items.push(PanelItem { tag: "=ZZPANEL-Q9".into(), ..Default::default() });
    prj
}

#[test]
fn the_structure_overview_declares_its_reads_and_equals_its_full_computation() {
    let reports = builtin();
    let r = reports.iter().find(|r| r.name == ReportKind::StructureOverview.name()).unwrap();
    assert!(r.reads.is_some() && r.areas == [Area::Pages, Area::Rest], "{:?}", r.areas);
    let mut projects: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    projects.extend([("demo".into(), openecraft_core::sample::demo_project()), ("structured".into(), structured_project()), ("bench".into(), openecraft_core::sample::bench_project(20, 1))]);
    let mut with_rows = 0;
    for (name, prj) in &projects {
        for lang in if name == "structured" { vec![Lang::En, Lang::De] } else { vec![Lang::En] } {
            with_lang(lang, || {
                let an = analysis(prj, &mut QueryDb::default(), &reports);
                let table = an.report(prj, ReportKind::StructureOverview).unwrap();
                assert_eq!(*table, (r.run)(prj, &an).unwrap(), "{name} in {lang:?}");
                assert!(an.reports_undeclared().is_empty(), "{name}: {:?}", an.reports_undeclared());
                with_rows += usize::from(!table.rows.is_empty());
            });
        }
    }
    assert!(with_rows > 2, "the overview has rows in some of the projects");
    let table = (r.run)(&structured_project(), &analysis(&structured_project(), &mut QueryDb::default(), &reports)).unwrap();
    for id in ["ZZFUNC", "ZZDOC", "ZZUNDEFINED", "ZZFURTHER", "ZZCABLE", "ZZHARNESS", "ZZPANEL"] {
        assert!(table.rows.iter().any(|row| row[1].contains(id)), "{id} in the overview");
    }
}

#[test]
fn the_structure_overview_is_kept_by_what_it_does_not_read_and_follows_what_it_reads() {
    let reports = builtin();
    let k = ReportKind::StructureOverview;
    let r = reports.iter().find(|r| r.name == k.name()).unwrap();
    let mut prj = structured_project();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, k).unwrap();
    assert_eq!(first.reports_computed(), 1);

    // The info, the revisions, the report blocks, the forms and the counter of ids are not read; neither is another
    // analysis of the same project.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.forms.default_title_block.push('x');
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()));
        assert_eq!(an.reports_computed(), 1);
        assert!(an.reports_undeclared().is_empty());
    }

    // Each edit of what it reads computes it again and changes the table.
    type Edit = (&'static str, fn(&mut Project));
    let edits: [Edit; 6] = [
        ("a description", |p| p.structures.define(openecraft_core::structure::Aspect::Function, "ZZFUNC", "Changed")),
        ("the code of a page", |p| { p.pages[1].designation.insert("document".into(), "ZZOTHER".into()); }),
        ("the tag of a cable", |p| p.cables.last_mut().unwrap().tag = "=ZZCABLE2-W1".into()),
        ("the tag of a panel item", |p| p.layout.enclosures[0].items.last_mut().unwrap().tag = "=ZZPANEL2-Q9".into()),
        ("a further designation", |p| { p.devices.get_mut("=ZZBOX+ZZLOC-Q1").unwrap().values.insert(openecraft_core::structure::FURTHER_DESIGNATIONS.into(), "=ZZFURTHER2-X1".into()); }),
        ("the tag of a symbol", |p| { p.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| !s.tag.is_empty()).unwrap().tag = "=ZZSYMBOL-K1".into() }),
    ];
    let mut computed = 1;
    let mut last = before.clone();
    for (what, edit) in edits {
        edit(&mut prj);
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        computed += 1;
        assert_eq!(an.reports_computed(), computed, "{what}");
        assert_ne!(last.rows, after.rows, "{what}");
        assert_eq!(*after, (r.run)(&prj, &an).unwrap(), "{what}");
        assert!(an.reports_undeclared().is_empty(), "{what}: {:?}", an.reports_undeclared());
        last = after;
    }
}

#[test]
fn the_structure_overview_follows_the_language() {
    let reports = builtin();
    let prj = structured_project();
    let mut cache = QueryDb::default();
    let en = with_lang(Lang::En, || analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::StructureOverview).unwrap());
    let de = with_lang(Lang::De, || analysis(&prj, &mut cache, &reports).report(&prj, ReportKind::StructureOverview).unwrap());
    assert_ne!(en.rows, de.rows);
}

#[test]
fn report_blocks_generated_with_one_analysis_take_the_tables_of_the_project_it_was_built_from() {
    use openecraft_core::model::report_blocks::ReportBlock;
    let reports = builtin();
    let (_, mut prj) = with_strips();
    for (name, kind) in [("DC", ReportKind::DeviceConnections), ("TD", ReportKind::TerminalDiagram)] {
        prj.report_blocks.push(ReportBlock { name: name.into(), kind: kind.into(), per_group: true, auto: true, ..Default::default() });
    }
    openecraft_core::report_blocks::generate_all_with(&mut prj, reports.clone()).unwrap();
    // The pages of the device connections go before the schematics, and one of them is gone.
    let of = |p: &openecraft_core::model::Page, b: &str| p.report.as_ref().is_some_and(|r| r.block == b);
    let mut dc: Vec<_> = prj.pages.iter().filter(|p| of(p, "DC")).cloned().collect();
    assert!(dc.len() > 1, "a page for every device, {}", dc.len());
    prj.pages.retain(|p| !of(p, "DC"));
    dc.remove(0);
    prj.pages.splice(0..0, dc);
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let before = prj.clone();
    // Following the project inserts the page again in front of the pages the connections point at.
    assert_eq!(openecraft_core::report_blocks::follow(&mut prj, &an), 1);
    assert_eq!(prj.pages.len(), before.pages.len() + 1);
    assert_eq!(an.reports_computed(), 2, "each table once, before the first block changed the pages");
    let td = reports.iter().find(|r| r.name == ReportKind::TerminalDiagram.name()).unwrap();
    assert_eq!(*an.report(&prj, ReportKind::TerminalDiagram).unwrap(), (td.run)(&before, &an).unwrap());
    assert_eq!(an.reports_computed(), 2);
}

#[test]
fn two_blocks_of_one_report_compute_its_table_once() {
    use openecraft_core::model::report_blocks::ReportBlock;
    let reports = builtin();
    let (_, mut prj) = with_strips();
    for name in ["TD 1", "TD 2"] {
        prj.report_blocks.push(ReportBlock { name: name.into(), kind: ReportKind::TerminalDiagram.into(), auto: true, ..Default::default() });
    }
    let an = analysis(&prj, &mut QueryDb::default(), &reports);
    assert_eq!(openecraft_core::report_blocks::follow(&mut prj, &an), 2);
    assert_eq!(an.reports_computed(), 1);
}

/// The reports of the third batch of E3 that declare their reads (`reads_everything.txt`).
const E3_REPORTS: [ReportKind; 3] = [ReportKind::ElectroFluid, ReportKind::PotentialList, ReportKind::TerminalLineup];

/// The first example in which the table of `k` has rows.
fn example_with_rows(k: ReportKind) -> Project {
    let e = openecraft_core::sample::EXAMPLES
        .iter()
        .find(|e| {
            let prj = (e.build)();
            !analysis(&prj, &mut QueryDb::default(), &builtin()).report(&prj, k).unwrap().rows.is_empty()
        })
        .unwrap_or_else(|| panic!("an example with rows in {k:?}"));
    (e.build)()
}

#[test]
fn the_fluid_potential_and_lineup_reports_equal_their_full_computation() {
    let reports = builtin();
    let mut projects = vec![("demo", openecraft_core::sample::demo_project()), ("bench", openecraft_core::sample::bench_project(30, 1))];
    projects.extend(E3_REPORTS.map(|k| (k.name(), example_with_rows(k))));
    let mut with_rows = Vec::new();
    for (name, prj) in &projects {
        let an = analysis(prj, &mut QueryDb::default(), &reports);
        for k in E3_REPORTS {
            let r = reports.iter().find(|r| r.name == k.name()).unwrap();
            assert!(r.reads.is_some() && !r.areas.is_empty(), "{k:?} declares its reads");
            let table = an.report(prj, k).unwrap();
            assert_eq!(*table, (r.run)(prj, &an).unwrap(), "{k:?} in {name}");
            if !table.rows.is_empty() {
                with_rows.push(k);
            }
        }
        assert!(an.reports_undeclared().is_empty(), "{name}: {:?}", an.reports_undeclared());
    }
    for k in E3_REPORTS {
        assert!(with_rows.contains(&k), "{k:?} has rows in one of the projects");
    }
    let bench = analysis(&projects[1].1, &mut QueryDb::default(), &reports);
    for k in [ReportKind::PotentialList, ReportKind::TerminalLineup] {
        assert!(!bench.report(&projects[1].1, k).unwrap().rows.is_empty(), "{k:?} has rows in the benchmark project");
    }
}

/// An edit of what `k` reads outside the pages (the project without them) that changes its table.
fn edit_own_area(k: ReportKind, prj: &mut Project, table: &openecraft_core::table::Table) {
    match k {
        ReportKind::ElectroFluid => prj.fluid.links.entry(table.rows[0][0].clone()).or_default().push("-X999".into()),
        ReportKind::PotentialList => {
            let name = table.rows[0][0].clone();
            match prj.potentials.iter_mut().find(|p| p.name == name) {
                Some(p) => p.voltage = "999 V".into(),
                None => prj.potentials.push(openecraft_core::model::potentials::PotentialDef { name, voltage: "999 V".into(), ..Default::default() }),
            }
        }
        ReportKind::TerminalLineup => prj.strips.entry(table.rows[0][0].clone()).or_default().spares += 3,
        _ => unreachable!(),
    }
}

#[test]
fn the_fluid_potential_and_lineup_reports_are_kept_by_what_they_do_not_read_and_follow_what_they_read() {
    let reports = builtin();
    for k in E3_REPORTS {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        let mut prj = example_with_rows(k);
        let mut cache = QueryDb::default();
        let first = analysis(&prj, &mut cache, &reports);
        let before = first.report(&prj, k).unwrap();
        assert_eq!(first.reports_computed(), 1);

        // The info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, k).unwrap()), "{k:?}");
        assert_eq!(an.reports_computed(), 1, "{k:?}");

        // A page is read.
        prj.pages[0].description.push('x');
        let an = analysis(&prj, &mut cache, &reports);
        an.report(&prj, k).unwrap();
        assert_eq!(an.reports_computed(), 2, "{k:?}");

        // So is the project outside the pages: the table changes.
        edit_own_area(k, &mut prj, &before);
        let an = analysis(&prj, &mut cache, &reports);
        let after = an.report(&prj, k).unwrap();
        assert_eq!(an.reports_computed(), 3, "{k:?}");
        assert_ne!(before.rows, after.rows, "{k:?}");
        assert_eq!(*after, (r.run)(&prj, &an).unwrap(), "{k:?}");
        assert!(an.reports_undeclared().is_empty(), "{k:?}: {:?}", an.reports_undeclared());
    }
}

fn same_as_the_function(prj: &Project, an: &Analysis, reports: &[Report], kinds: &[ReportKind], on: &str) {
    for k in kinds {
        let r = reports.iter().find(|r| r.name == k.name()).unwrap();
        assert_eq!(*an.report(prj, *k).unwrap(), (r.run)(prj, an).unwrap(), "{k:?} on {on}");
    }
    assert!(an.reports_undeclared().is_empty(), "{on}: {:?}", an.reports_undeclared());
}

#[test]
fn the_device_list_declares_its_reads_and_gives_the_table_of_its_function() {
    let reports = builtin();
    let r = reports.iter().find(|r| r.name == ReportKind::DeviceList.name()).unwrap();
    assert!(r.reads.is_some() && !r.areas.is_empty(), "the device list declares its reads");
    let mut projects = vec![("demo".to_string(), openecraft_core::sample::demo_project()), ("bench".to_string(), openecraft_core::sample::bench_project(60, 2026))];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    projects.push(("frames".to_string(), with_frames()));
    for (on, prj) in &projects {
        let an = analysis(prj, &mut QueryDb::default(), &reports);
        same_as_the_function(prj, &an, &reports, &[ReportKind::DeviceList], on);
    }
}

#[test]
fn the_potential_list_follows_the_wires() {
    let reports = builtin();
    let k = ReportKind::PotentialList;
    let r = reports.iter().find(|r| r.name == k.name()).unwrap();
    let mut prj = openecraft_core::sample::bench_project(30, 1);
    let mut cache = QueryDb::default();
    let before = analysis(&prj, &mut cache, &reports).report(&prj, k).unwrap();
    // A wire taken away changes the netlist.
    for p in prj.pages.iter_mut().filter(|p| !p.wires.is_empty()) {
        p.wires.clear();
    }
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, k).unwrap();
    assert_ne!(before.rows, after.rows);
    assert_eq!(*after, (r.run)(&prj, &an).unwrap());
}

#[test]
fn the_device_list_is_kept_by_an_unrelated_edit_and_computed_again_by_its_own() {
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let mut cache = QueryDb::default();
    let first = analysis(&prj, &mut cache, &reports);
    let before = first.report(&prj, ReportKind::DeviceList).unwrap();
    assert_eq!(first.reports_computed(), 1);

    // The revisions, the report blocks, the layers and the counter of ids are not read; neither is another
    // analysis of the same project.
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.layers.push(Default::default());
    prj.next_id += 10;
    for _ in 0..2 {
        let an = analysis(&prj, &mut cache, &reports);
        assert!(Arc::ptr_eq(&before, &an.report(&prj, ReportKind::DeviceList).unwrap()));
        assert_eq!(an.reports_computed(), 1);
        assert!(an.reports_undeclared().is_empty());
    }

    // The project info is read (a property can show it), so are a page and the devices.
    prj.info.name.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "the info edited");
    assert_eq!(an.reports_computed(), 2);
    prj.pages[0].description.push('x');
    let an = analysis(&prj, &mut cache, &reports);
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "a page edited");
    assert_eq!(an.reports_computed(), 3);
    let tag = an.index.sorted_tags()[0].clone();
    prj.devices.entry(tag).or_default().description = "Described E3".into();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Described E3")));
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "a device edited");
    assert_eq!(an.reports_computed(), 4);
}

#[test]
fn the_device_list_follows_the_project_info_a_property_of_the_devices_shows() {
    use openecraft_core::model::properties::{FormatDef, Group, ObjectClass, PropDef};
    let reports = builtin();
    let (_, mut prj) = with_strips();
    let plant = PropDef { key: "user.plant".into(), name: "Plant".into(), class: ObjectClass::Device, group: Group::User, format: FormatDef { text: "project.name".into(), ..Default::default() }, ..Default::default() };
    openecraft_core::properties::define(&mut prj, plant).unwrap();
    prj.info.name = "Plant A".into();
    let mut cache = QueryDb::default();
    let an = analysis(&prj, &mut cache, &reports);
    let before = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(before.rows.iter().any(|r| r.iter().any(|c| c == "Plant A")), "the property column shows the project name");
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "Plant A");
    prj.info.name = "Plant B".into();
    let an = analysis(&prj, &mut cache, &reports);
    let after = an.report(&prj, ReportKind::DeviceList).unwrap();
    assert!(after.rows.iter().any(|r| r.iter().any(|c| c == "Plant B")));
    same_as_the_function(&prj, &an, &reports, &[ReportKind::DeviceList], "Plant B");
}

#[test]
fn the_derived_device_properties_are_what_the_device_list_shows() {
    use openecraft_core::properties::Object;
    use openecraft_core::properties::get;
    let keys = ["device.main_function", "device.shown_function_text", "device.main_reference", "device.aux_functions"];
    let mut compared = 0;
    for ex in openecraft_core::sample::EXAMPLES {
        let prj = (ex.build)();
        let an = openecraft_analysis::builtin_analysis(&prj);
        let t = openecraft_analysis::reports::device_list_in(&prj, &an, &openecraft_core::tables::ViewUnits::new());
        // The first row of a device holds its own values; the further ones (one per part) leave them empty.
        for row in t.rows.iter().filter(|r| !r[1].is_empty()) {
            let dev = Object::Device(row[0].clone());
            let derived: Vec<String> = keys.iter().map(|k| get(&prj, &dev, k)).collect();
            assert_eq!(derived, row[1..5].to_vec(), "{}: {}", ex.key, row[0]);
            compared += 1;
        }
    }
    assert!(compared > 50, "{compared}");
}
