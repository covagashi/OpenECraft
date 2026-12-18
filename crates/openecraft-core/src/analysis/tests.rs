use super::*;
use crate::geom::p;
use crate::model::PageKind;

/// Nets as sorted lists of pin designations, independent of the net order.
fn nets(prj: &Project, nl: &Netlist) -> Vec<(String, Vec<String>, usize)> {
    let mut v: Vec<_> = nl
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<String> = n.pins.iter().map(|&pin| crate::netlist::pin_designation(prj, pin)).collect();
            pins.sort();
            (n.name.clone(), pins, n.wires.len())
        })
        .collect();
    v.sort();
    v
}

fn schematic_pages(prj: &Project) -> usize {
    prj.pages.iter().filter(|p| p.kind == PageKind::Schematic).count()
}

/// Builds the analysis and tells whether the 3D routing was searched for it.
fn build_searching(prj: &Project, cache: &mut QueryDb) -> (Analysis, bool) {
    let searched = std::sync::atomic::AtomicBool::new(false);
    let an = cache.analyse_progress(prj, &|p| {
        if p.step == Step::Routing && p.total > 0 {
            searched.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    (an, searched.into_inner())
}

#[test]
fn a_routing_searched_elsewhere_is_taken_instead_of_a_search() {
    let example = |key: &str| (crate::sample::EXAMPLES.iter().find(|e| e.key == key).unwrap().build)();
    let prj = example("conveyor");
    let mut elsewhere = QueryDb::default();
    assert!(elsewhere.routing_searched().is_none());
    let (first, searched) = build_searching(&prj, &mut elsewhere);
    assert!(searched && !first.routing.items.is_empty());
    let text = elsewhere.routing_searched().unwrap();

    // Another build of the project as it was read from its file takes it.
    let read: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    let mut cache = QueryDb::default();
    cache.adopt_routing(&text).unwrap();
    let (taken, searched) = build_searching(&read, &mut cache);
    assert!(!searched);
    assert_eq!(taken.routing, first.routing);
    assert_eq!(taken.wiring, first.wiring);
    // It is kept like a routing searched here.
    assert!(!build_searching(&read, &mut cache).1);

    // One of another wiring or language is not taken, nor is text that is none.
    let mut other = QueryDb::default();
    other.adopt_routing(&text).unwrap();
    assert!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || build_searching(&prj, &mut other).1));
    let mut other = QueryDb::default();
    other.adopt_routing(&text).unwrap();
    assert!(build_searching(&example("cabinet_lineup"), &mut other).1);
    assert!(QueryDb::default().adopt_routing("{}").is_err());

    // One without translated text is taken in every language, and stays right there.
    let any = QueryDb::routing_for_any_language(&text).unwrap();
    assert_ne!(any, text);
    assert!(QueryDb::routing_for_any_language("{}").is_err());
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let mut cache = QueryDb::default();
        cache.adopt_routing(&any).unwrap();
        let (taken, searched) = build_searching(&prj, &mut cache);
        assert!(!searched);
        assert_eq!(taken.routing, Analysis::build(&prj).routing);
        assert_eq!(QueryDb::routing_for_any_language(&cache.routing_searched().unwrap()).unwrap(), any);
    });
}

#[test]
fn a_second_build_scans_only_the_changed_page() {
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    let first = cache.analyse(&prj);
    assert_eq!(cache.scanned(), 2 * schematic_pages(&prj));
    assert_eq!(nets(&prj, &first.netlist), nets(&prj, &Analysis::build(&prj).netlist));

    let page = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.wires.is_empty()).unwrap();
    let wire = prj.pages[page].wires.remove(0);
    let again = cache.analyse(&prj);
    assert_eq!(cache.scanned(), 2);
    let fresh = Analysis::build(&prj);
    assert_eq!(nets(&prj, &again.netlist), nets(&prj, &fresh.netlist));
    assert_eq!(nets(&prj, &again.open), nets(&prj, &fresh.open));
    assert_eq!(again.netlist.unconnected.len(), fresh.netlist.unconnected.len());
    assert!(!again.netlist.wire_net.contains_key(&wire.id));
    assert_eq!(again.connections.len(), fresh.connections.len());

    cache.analyse(&prj);
    assert_eq!(cache.scanned(), 0);
}

#[test]
fn a_moved_symbol_or_a_new_page_is_scanned_again() {
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    cache.analyse(&prj);
    let page = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.symbols.is_empty()).unwrap();
    prj.pages[page].symbols[0].pos = prj.pages[page].symbols[0].pos + p(4.0, 0.0);
    let mut copy = prj.pages[page].clone();
    copy.id = prj.new_id();
    for s in &mut copy.symbols {
        s.id = prj.new_id();
    }
    for w in &mut copy.wires {
        w.id = prj.new_id();
    }
    prj.pages.push(copy);
    let an = cache.analyse(&prj);
    assert_eq!(cache.scanned(), 4);
    assert_eq!(nets(&prj, &an.netlist), nets(&prj, &Analysis::build(&prj).netlist));
}

#[test]
fn changed_user_symbols_scan_every_page_again() {
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    cache.analyse(&prj);
    prj.symbols.push(crate::model::symlib::UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    cache.analyse(&prj);
    assert_eq!(cache.scanned(), 2 * schematic_pages(&prj));
}

#[test]
fn par_map_keeps_the_order_and_the_language() {
    let items: Vec<usize> = (0..100).collect();
    assert_eq!(par_map(&items, |i| i * 2), items.iter().map(|i| i * 2).collect::<Vec<_>>());
    let langs = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || par_map(&items, |_| openecraft_i18n::lang()));
    assert!(langs.iter().all(|l| *l == openecraft_i18n::Lang::De));
    let (a, b) = openecraft_i18n::with_lang(openecraft_i18n::Lang::Fr, || join(openecraft_i18n::lang, openecraft_i18n::lang));
    assert_eq!((a, b), (openecraft_i18n::Lang::Fr, openecraft_i18n::Lang::Fr));
}

#[test]
fn a_build_tells_its_steps_and_the_routes() {
    let prj = crate::sample::example("pump_room").unwrap();
    let seen = Mutex::new(Vec::new());
    let an = QueryDb::default().analyse_progress(&prj, &|p| seen.lock().unwrap().push(p));
    let seen = seen.into_inner().unwrap();
    let mut steps: Vec<Step> = seen.iter().map(|p| p.step).collect();
    steps.dedup();
    assert_eq!(steps, Step::ALL[..5]);
    let routes: Vec<&Progress> = seen.iter().filter(|p| p.step == Step::Routing && p.total > 0).collect();
    assert!(routes.len() >= 2, "a progress entry for every route, not only for every component: {}", routes.len());
    assert!(routes.windows(2).all(|w| w[0].done < w[1].done && w[1].done < w[1].total));
    assert!(!an.routing.items.is_empty());
}

/// A report that reads the connections only and counts them.
fn counting_connections() -> Report {
    Report {
        name: "counting".into(),
        title: crate::params::Text::Borrowed("Counting"),
        keywords: Vec::new(),
        run: Arc::new(|_, an| Ok(Table { rows: vec![vec![an.connections.len().to_string()]], ..Default::default() })),
        reads: Some(Arc::new(|rd| Ok(Table { rows: vec![vec![rd.connections().len().to_string()]], ..Default::default() }))),
        areas: vec![crate::report_queries::Area::Connections],
        stamp: None,
        key: None,
    }
}

fn analysed(prj: &Project, cache: &mut QueryDb, report: &Report) -> Analysis {
    let mut an = cache.analyse(prj);
    an.set_reports([report.clone()]);
    an
}

#[test]
fn the_connections_stay_the_same_arc_while_they_are_equal_and_a_report_that_reads_them_is_kept() {
    let (mut prj, report) = (crate::sample::demo_project(), counting_connections());
    let mut cache = QueryDb::default();
    let first = analysed(&prj, &mut cache, &report);
    let table = first.report(&prj, ReportId::new("counting")).unwrap();
    assert!(!first.connections.is_empty());

    // The project unchanged: the same connections, the table kept.
    let again = analysed(&prj, &mut cache, &report);
    assert!(Arc::ptr_eq(&first.connections, &again.connections));
    assert!(Arc::ptr_eq(&table, &again.report(&prj, ReportId::new("counting")).unwrap()));
    assert_eq!(again.reports_computed(), 1);

    // A page edit the connections do not see: they are collected again, come out equal and stay the same `Arc`.
    let runs = cache.recomputed("connections");
    let page = prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    prj.pages[page].description.push('x');
    let equal = analysed(&prj, &mut cache, &report);
    assert!(cache.recomputed("connections") > runs, "the edit makes the query run");
    assert!(Arc::ptr_eq(&first.connections, &equal.connections));
    assert!(Arc::ptr_eq(&table, &equal.report(&prj, ReportId::new("counting")).unwrap()));
    assert_eq!(equal.reports_computed(), 1);
}

#[test]
fn a_removed_wire_changes_the_connections_and_the_report_that_reads_them() {
    let (mut prj, report) = (crate::sample::demo_project(), counting_connections());
    let mut cache = QueryDb::default();
    let first = analysed(&prj, &mut cache, &report);
    let before = first.report(&prj, ReportId::new("counting")).unwrap();
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    let an = analysed(&prj, &mut cache, &report);
    assert!(!Arc::ptr_eq(&first.connections, &an.connections));
    assert_eq!(*an.connections, crate::netlist::connections(&prj, &Netlist::build(&prj, true), &Netlist::build(&prj, false)));
    assert_ne!(*first.connections, *an.connections);
    let after = an.report(&prj, ReportId::new("counting")).unwrap();
    assert_eq!(an.reports_computed(), 2);
    assert_ne!(before.rows, after.rows);
}

/// A report counting the pages, its functions made anew (as a report source makes them) with `key`.
fn counting_pages(key: u64) -> Report {
    Report {
        name: "pages".into(),
        title: crate::params::Text::Borrowed("Pages"),
        keywords: Vec::new(),
        run: Arc::new(|prj, _| Ok(Table { rows: vec![vec![prj.pages.len().to_string()]], ..Default::default() })),
        reads: Some(Arc::new(|rd| Ok(Table { rows: vec![vec![rd.view(&[crate::report_queries::Area::Pages]).pages.len().to_string()]], ..Default::default() }))),
        areas: vec![crate::report_queries::Area::Pages],
        stamp: None,
        key: Some(key),
    }
}

#[test]
fn a_report_made_for_the_window_keeps_its_reads_and_leaves_the_queries_free() {
    use crate::report_queries::Area;
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    let shown = Arc::new(analysed(&prj, &mut cache, &Report { name: "other".into(), ..counting_pages(7) }));
    let other = shown.report(&prj, ReportId::new("other")).unwrap();
    // While the report is made the queries still give the tables they hold.
    let (from, copy, held) = (shown.clone(), prj.clone(), other.clone());
    let slow = Report {
        reads: Some(Arc::new(move |rd| {
            assert!(Arc::ptr_eq(&held, &from.report(&copy, ReportId::new("other")).unwrap()));
            Ok(Table { rows: vec![vec![rd.view(&[Area::Pages]).pages.len().to_string()]], ..Default::default() })
        })),
        ..counting_pages(1)
    };
    let id = ReportId::new("pages");
    let mut an = analysed(&prj, &mut cache, &slow);
    an.make_report(&prj, id);
    let first = an.report(&prj, id).unwrap();
    assert_eq!(first.rows, [[prj.pages.len().to_string()]]);

    // An edit it does not read keeps the table, one it reads does not, whatever was asked for in between.
    prj.revisions.push(Default::default());
    let mut kept = analysed(&prj, &mut cache, &counting_pages(1));
    let computed = kept.reports_computed();
    kept.make_report(&prj, id);
    assert_eq!((kept.report(&prj, id).unwrap(), kept.reports_computed()), (first.clone(), computed));

    // Asked for in another language, the table stays until the next analysis, which makes its own.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || assert_eq!(*kept.report(&prj, id).unwrap(), *first));
    prj.pages.push(Default::default());
    let mut next = analysed(&prj, &mut cache, &counting_pages(1));
    next.make_report(&prj, id);
    assert_eq!(next.report(&prj, id).unwrap().rows, [[prj.pages.len().to_string()]]);
}

#[test]
fn a_made_table_stays_with_its_analysis_when_the_next_one_made_its_own() {
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    let id = ReportId::new("pages");
    let mut shown = analysed(&prj, &mut cache, &counting_pages(1));
    shown.make_report(&prj, id);
    let pages = prj.pages.len();
    prj.pages.push(Default::default());
    let mut next = analysed(&prj, &mut cache, &counting_pages(1));
    next.make_report(&prj, id);
    // The window still shows the first one, with the project as it is now.
    assert_eq!(shown.report(&prj, id).unwrap().rows, [[pages.to_string()]]);
    assert_eq!(next.report(&prj, id).unwrap().rows, [[(pages + 1).to_string()]]);
}

#[test]
fn a_failed_table_and_one_with_an_undeclared_read_are_made_again_by_the_next_analysis() {
    use crate::report_queries::Area;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let prj = crate::sample::demo_project();
    let id = ReportId::new("pages");
    for (case, apart) in [("failed", false), ("failed", true), ("error", false), ("error", true), ("undeclared", true)] {
        let made = Arc::new(AtomicUsize::new(0));
        let tally = made.clone();
        let report = Report {
            reads: Some(Arc::new(move |rd| {
                let n = tally.fetch_add(1, Ordering::Relaxed);
                match case {
                    "undeclared" => _ = rd.view(&[Area::Parts]),
                    "error" if n == 0 => return Err("no answer".into()),
                    _ => _ = rd.view(&[Area::Pages]),
                }
                Ok(Table { failed: case == "failed" && n == 0, rows: vec![vec![n.to_string()]], ..Default::default() })
            })),
            ..counting_pages(1)
        };
        let mut cache = QueryDb::default();
        let mut ask = || {
            let mut an = analysed(&prj, &mut cache, &report);
            if apart {
                an.make_report(&prj, id);
            }
            let table = an.report(&prj, id).unwrap();
            assert!(Arc::ptr_eq(&table, &an.report(&prj, id).unwrap()), "{case}: once for an analysis");
            assert_eq!(an.reports_undeclared().is_empty(), case != "undeclared");
            table
        };
        ask();
        assert_eq!((ask().rows.clone(), made.load(Ordering::Relaxed)), (vec![vec!["1".to_string()]], 2), "{case}, {apart}: asked again");
        ask();
        assert_eq!(made.load(Ordering::Relaxed), if case == "undeclared" { 3 } else { 2 }, "{case}, {apart}: a good table is kept");
    }
}

#[test]
fn a_report_with_a_key_is_kept_although_its_functions_are_made_again() {
    let mut prj = crate::sample::demo_project();
    let mut cache = QueryDb::default();
    let first = analysed(&prj, &mut cache, &counting_pages(1));
    let table = first.report(&prj, ReportId::new("pages")).unwrap();
    assert_eq!(first.reports_computed(), 1);

    // New functions with the same key and an edit it does not read: kept.
    prj.revisions.push(Default::default());
    let again = analysed(&prj, &mut cache, &counting_pages(1));
    assert!(Arc::ptr_eq(&table, &again.report(&prj, ReportId::new("pages")).unwrap()));
    assert_eq!(again.reports_computed(), 1);

    // Another key is another function: computed again.
    let other = analysed(&prj, &mut cache, &counting_pages(2));
    assert_eq!(*other.report(&prj, ReportId::new("pages")).unwrap(), *table);
    assert_eq!(other.reports_computed(), 2);
}
