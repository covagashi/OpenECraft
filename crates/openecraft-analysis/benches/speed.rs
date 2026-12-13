//! Speed budgets of `docs/architecture.md` ("Benchmarks"): measures opening (also of a project
//! folder with the open cache), an edit with
//! the analysis refresh, drawing and switching a page and the full checks on the benchmark projects of
//! `sample::bench_project` and fails when one is over its budget; before them an own edit on 500 pages
//! (with `all` and `scaling` also on 2,000, which fails when its time grows with the project).
//!
//!     cargo bench -p openecraft-analysis --bench speed               # 1,000 pages
//!     cargo bench -p openecraft-analysis --bench speed -- all        # 1,000 and 5,000 pages
//!     cargo bench -p openecraft-analysis --bench speed -- 5000       # one size
//!     cargo bench -p openecraft-analysis --bench speed -- scaling    # the own edit on 500 and 2,000 pages only
//!
//! No benchmark crate: each measurement is the median of a few runs of a closure (one run
//! at 5,000 pages).

use openecraft_api::Plugins;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
use openecraft_core::geom::P;
use openecraft_core::history::History;
use openecraft_core::model::prop_value::PropValue;
use openecraft_core::model::Project;
use openecraft_core::phases;
use openecraft_core::render::{draw_page, Draw, Ink, Opts, VAnchor};
use openecraft_core::symbols::Anchor;
use openecraft_jobs::Runner;
use openecraft_session::session::Session;
use openecraft_core::sample::{bench_project, BENCH_SEED, BENCH_SIZES};
use openecraft_core::store::cache::{self, Context};
use openecraft_core::store::layout::with_open_cache;
use openecraft_core::store::{ProjectFolderStore, ProjectStore};
use std::time::Instant;

/// `target_ms`: the budget of `docs/architecture.md` (None: the document names none); only
/// reported, as the editor does not reach it yet. `limit_ms`: what CI enforces for 1,000 and
/// 5,000 pages: the measurement on a CI machine with a wide margin, to be lowered towards the
/// target as the architecture lands (`docs/architecture.md`).
struct Budget {
    name: &'static str,
    target_ms: Option<f64>,
    limit_ms: [f64; 2],
}

const OPEN: Budget = Budget { name: "open", target_ms: Some(1000.0), limit_ms: [40_000.0, 400_000.0] };
const FOLDER_MISS: Budget = Budget { name: "open folder, cache written", target_ms: None, limit_ms: [120_000.0, 1_200_000.0] };
const FOLDER_HIT: Budget = Budget { name: "open folder from its cache", target_ms: Some(1000.0), limit_ms: [30_000.0, 300_000.0] };
const FOLDER_SAVE: Budget = Budget { name: "save folder, cache written", target_ms: None, limit_ms: [180_000.0, 1_800_000.0] };
const EDIT: Budget = Budget { name: "edit + analysis refresh", target_ms: Some(100.0), limit_ms: [30_000.0, 200_000.0] };
const EDIT_FRAME_WORKER: Budget = Budget { name: "edit frame, analysis on worker", target_ms: Some(100.0), limit_ms: [30_000.0, 200_000.0] };
const EDIT_FRAME_INLINE: Budget = Budget { name: "edit frame, analysis inline", target_ms: None, limit_ms: [60_000.0, 400_000.0] };
const SNAPSHOT: Budget = Budget { name: "snapshot (project + queries)", target_ms: Some(10.0), limit_ms: [5_000.0, 50_000.0] };
const COMMIT: Budget = Budget { name: "commit one edit (tracked)", target_ms: Some(10.0), limit_ms: [1_000.0, 10_000.0] };
const OWN_EDIT: Budget = Budget { name: "own edit (session commit)", target_ms: Some(10.0), limit_ms: [3.0, 10.0] };
/// How many times the time of the own edit may grow for four times the pages: 4 would be in proportion to the project.
const OWN_EDIT_GROWTH: f64 = 4.5;
/// Below this time on 2,000 pages the growth is not judged: the median of a tenth of a millisecond is mostly noise.
const OWN_EDIT_GROWTH_FLOOR_MS: f64 = 1.0;
const COMMIT_WHOLE: Budget = Budget { name: "commit one edit (whole compare)", target_ms: None, limit_ms: [5_000.0, 50_000.0] };
const PAGE: Budget = Budget { name: "page to Draw", target_ms: Some(16.0), limit_ms: [100.0, 100.0] };
const SWITCH: Budget = Budget { name: "switch page (cold)", target_ms: Some(50.0), limit_ms: [250.0, 250.0] };
const COLLAB: Budget = Budget { name: "collab changes (property rows)", target_ms: Some(100.0), limit_ms: [2_000.0, 20_000.0] };
const SYNC: Budget = Budget { name: "sync ids (current)", target_ms: None, limit_ms: [1_000.0, 10_000.0] };
const SYNC_STRUCTURE: Budget = Budget { name: "  of it: structure rows", target_ms: None, limit_ms: [500.0, 5_000.0] };
const CHECKS: Budget = Budget { name: "full checks", target_ms: None, limit_ms: [15_000.0, 120_000.0] };

/// A Draw that only counts what it is given.
#[derive(Default)]
struct Count(usize);

impl Draw for Count {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {
        self.0 += 1;
    }
    fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.0 += 1;
    }
}

fn median_ms(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..runs)
        .map(|_| {
            let at = Instant::now();
            f();
            at.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// Prints one result and returns whether it is within its CI limit.
fn report(pages: usize, size: usize, b: &Budget, ms: f64) -> bool {
    let limit = b.limit_ms[size];
    let target = b.target_ms.map_or("-".to_string(), |t| format!("{t:.0}"));
    let note = if ms > limit { "OVER LIMIT" } else if b.target_ms.is_some_and(|t| ms > t) { "over target" } else { "ok" };
    println!("{pages:>5} pages  {:<26} {ms:>10.1} ms   target {target:>5} ms   CI limit {limit:>8.0} ms   {note}", b.name);
    ms <= limit
}

/// A project folder of `prj` opened and saved the way the published builds do (built with a build ID: with
/// the open cache, `store::cache`): opened from its files, which writes the cache, opened from the cache, and
/// saved whole, which writes it again. The files only, without the analysis.
fn folder_budgets(pages: usize, size: usize, runs: usize, prj: &Project) -> bool {
    let dir = std::env::temp_dir().join(format!("openecraft-speed-{}-{pages}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("Bench.oecproj");
    ProjectFolderStore::create(&manifest, prj).expect("project folder");
    let cached = || std::fs::read_dir(dir.join(cache::DIR)).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().ends_with(".bin"))));
    let ok = with_open_cache(Context::new(b"speed", "speed build"), || {
        let open = || drop(ProjectFolderStore::open(&manifest).expect("open").load().expect("load"));
        let mut ok = report(pages, size, &FOLDER_MISS, median_ms(runs, || {
            let _ = std::fs::remove_dir_all(dir.join(cache::DIR));
            open();
        }));
        assert!(cached(), "an open of the files writes the open cache");
        ok &= report(pages, size, &FOLDER_HIT, median_ms(runs, open));
        open_phases(pages, &manifest);
        ok &= report(pages, size, &FOLDER_SAVE, median_ms(runs, || {
            let _ = std::fs::remove_dir_all(dir.join(cache::DIR));
            ProjectFolderStore::open(&manifest).expect("open").save(prj).expect("save");
        }));
        assert!(cached(), "a save writes the open cache");
        ok
    });
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

/// Prints the phases of an open of the project folder of `manifest` from its cache as the editor opens it
/// (`openecraft_core::phases`): the store, the session (which normalises again) and the analysis.
fn open_phases(pages: usize, manifest: &std::path::Path) {
    let plugins = Plugins::new(Vec::<String>::new());
    let ((), phases) = phases::measure(|| {
        let loaded = phases::time("store", || ProjectFolderStore::open(manifest).expect("open").load().expect("load"));
        let mut session = phases::time("session", || Session::new(loaded.project, None));
        phases::time("analysis", || session.wait_opened(&plugins));
    });
    println!("{pages:>5} pages  open folder from its cache, in phases: {phases}");
}

/// Moves one symbol and refreshes the session the way a frame of the editor does after an edit (typed ops, known
/// change set), then polls frames until the analysis and the checks are done. Gives the longest time the UI
/// thread spent in one frame, the structure and the checks run apart on a worker (`checks_on_worker`) or in
/// the frame of the edit.
fn longest_frame(s: &mut Session, plugins: &Plugins, edits: usize, checks_on_worker: bool) -> f64 {
    s.set_runner(checks_on_worker.then(|| Runner::new(|work| drop(std::thread::spawn(work)), || {})));
    let (page, mut longest, mut waited) = (s.prj.pages.len() / 2, 0.0f64, 0);
    let sym = s.prj.pages[page].symbols[3].id;
    for k in 0..edits {
        let at = Instant::now();
        let x = 50.0 + 2.0 * (k as f32 + 1.0);
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolPos, Value::Pos(P { x, y: 7.0 })).expect("symbol"));
        s.edit_ops(openecraft_core::engine::Origin::default(), "move", vec![op]).expect("op");
        s.refresh(plugins, false);
        longest = longest.max(at.elapsed().as_secs_f64() * 1000.0);
        // The frames while the checks run: each one only asks whether they are done.
        while s.checking() {
            waited += 1;
            let at = Instant::now();
            s.refresh(plugins, false);
            longest = longest.max(at.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    assert!(!checks_on_worker || waited > 0, "the analysis never ran beside the window");
    assert!(!s.checking() && s.analysis_current(), "the last frame shows the analysis of the project");
    longest
}

/// The sizes of [`own_edit_budgets`]: four times the pages.
const SCALING_SIZES: [usize; 2] = [500, 2000];

/// The time of an own edit as the editor makes it (one symbol moved by a typed op and committed with its fixups by the
/// session, without the analysis after it) on the benchmark project of `pages` pages.
fn own_edit_ms(pages: usize) -> f64 {
    let mut s = Session::new(bench_project(pages, BENCH_SEED), None);
    let sym = s.prj.pages[10..].iter().find(|pg| !pg.symbols.is_empty()).expect("a page with symbols").symbols[0].id;
    let mut x = 0.0;
    median_ms(9, || {
        x += 2.0;
        let op = Op::Typed(TypedOp::set(&s.prj, sym, PropRef::SymbolPos, Value::Pos(P { x, y: 7.0 })).expect("symbol"));
        s.edit_ops(openecraft_core::engine::Origin::default(), "move", vec![op]).expect("op");
    })
}

/// The own edit on 500 pages and, with `scaling`, on 2,000 pages too: tracked changes (roadmap 1.2) make it cost about
/// the same on both, where a walk of the project would cost four times as much on the larger one, which fails.
fn own_edit_budgets(scaling: bool) -> bool {
    let small = own_edit_ms(SCALING_SIZES[0]);
    let mut ok = report(SCALING_SIZES[0], 0, &OWN_EDIT, small);
    if !scaling {
        return ok;
    }
    let large = own_edit_ms(SCALING_SIZES[1]);
    ok &= report(SCALING_SIZES[1], 1, &OWN_EDIT, large);
    let growth = large / small.max(1e-6);
    let judged = large >= OWN_EDIT_GROWTH_FLOOR_MS;
    let note = if !judged { "not judged" } else if growth > OWN_EDIT_GROWTH { "OVER LIMIT" } else { "ok" };
    println!("{}x the pages  own edit {growth:.2}x the time   CI limit {OWN_EDIT_GROWTH:.1}x (4.0: in proportion to the project)   {note}", SCALING_SIZES[1] / SCALING_SIZES[0]);
    ok && !(judged && growth > OWN_EDIT_GROWTH)
}

fn main() {
    let arg = std::env::args().skip(1).find(|a| !a.starts_with('-')).unwrap_or_default();
    let sizes: Vec<(usize, usize)> = BENCH_SIZES.iter().copied().enumerate().filter(|(_, n)| arg == "all" || arg.is_empty() && *n == BENCH_SIZES[0] || arg == n.to_string()).collect();
    if sizes.is_empty() && arg != "scaling" {
        eprintln!("unknown size '{arg}': all, scaling, {:?}", BENCH_SIZES);
        std::process::exit(2);
    }
    // The 2,000-page project runs nightly (D-R8): with `all`, or alone with `scaling`.
    let mut ok = own_edit_budgets(arg == "all" || arg == "scaling");
    for (size, pages) in sizes {
        // The large project takes minutes per run: one run each, the small ones a median.
        let runs = |n: usize| if pages > 2000 { 1 } else { n };
        let mut prj = bench_project(pages, BENCH_SEED);
        let json = prj.to_json();
        ok &= report(pages, size, &OPEN, median_ms(runs(3), || drop(Analysis::build(&Project::from_json(&json).expect("project")))));
        ok &= folder_budgets(pages, size, runs(3), &prj);

        // After every edit the ids of the devices and of the structure levels are synced: a project that is current must cost little.
        prj.sync_device_ids();
        ok &= report(pages, size, &SYNC, median_ms(runs(5), || prj.sync_device_ids()));
        ok &= report(pages, size, &SYNC_STRUCTURE, median_ms(runs(5), || prj.sync_structure_ids()));

        let mut cache = QueryDb::default();
        let mut an = cache.analyse(&prj);
        let (page, mut moved) = (pages / 2, 0.0);
        ok &= report(pages, size, &EDIT, median_ms(runs(5), || {
            moved += 2.0;
            prj.pages[page].symbols[3].pos.x += moved;
            // The way the session refreshes after an edit: the routing of the state before stands in.
            an = cache.analyse_kept(&prj, &an.routing);
        }));

        // The editor: the structure of an edit (netlists, wiring, index, panels) and then its checks run on a worker;
        // the frame of the edit only copies the project and the queries, the frames after it ask whether the
        // jobs are done and the frame that adopts the structure swaps it in. Without a runner `refresh` builds
        // and checks in the frame. The longest frame of either is the time the window is blocked.
        let plugins = Plugins::new(Vec::<String>::new());
        let mut session = Session::new(prj.clone(), None);
        session.wait_opened(&plugins);
        ok &= report(pages, size, &SNAPSHOT, median_ms(runs(5), || drop((session.prj.clone(), session.queries().clone(), session.analysis.routing.clone()))));
        ok &= report(pages, size, &EDIT_FRAME_WORKER, longest_frame(&mut session, &plugins, runs(5), true));
        ok &= report(pages, size, &EDIT_FRAME_INLINE, longest_frame(&mut session, &plugins, runs(3), false));
        drop(session);

        // What the history costs to commit one small edit of one symbol, apart from the analysis: the edit names its page
        // (`set_known`), or the whole project is compared as for a write that names nothing.
        let sym = prj.pages[page].symbols[3].id;
        let mut h = History::new(&prj);
        let mut commit = |known: bool| {
            moved += 2.0;
            let op = Op::Typed(TypedOp::set(&prj, sym, PropRef::SymbolPos, Value::Pos(P { x: moved, y: 7.0 })).expect("symbol"));
            op.apply(&mut prj).expect("op");
            h.set_known(known);
            assert!(h.track_ops(&prj, vec![op], "move"));
        };
        ok &= report(pages, size, &COMMIT, median_ms(runs(9), || commit(true)));
        ok &= report(pages, size, &COMMIT_WHOLE, median_ms(runs(5), || commit(false)));

        let opts = Opts::default();
        let mut n = 0;
        ok &= report(pages, size, &PAGE, median_ms(9, || {
            let mut d = Count::default();
            draw_page(&mut d, &prj, &an.index, &an, page, &opts);
            n = d.0;
        }));
        assert!(n > 100, "the page drew {n} elements");

        // Another page each run, none drawn before: what a click in the navigator costs.
        let mut next = 0;
        ok &= report(pages, size, &SWITCH, median_ms(9, || {
            next += 7;
            draw_page(&mut Count::default(), &prj, &an.index, &an, (page + next) % pages, &opts);
        }));

        // A custom value on every symbol: what the server sync compares on every change.
        let def = openecraft_core::properties::PropDef { key: "user.bench".into(), name: "Bench".into(), class: openecraft_core::properties::ObjectClass::Function, ..Default::default() };
        openecraft_core::properties::define(&mut prj, def).expect("define");
        let prop = openecraft_core::properties::all_defs(&prj).find(|d| d.key == "user.bench").expect("defined").id;
        let ids: Vec<u64> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.id)).collect();
        for id in &ids {
            prj.property_rows.set(*id, prop, 0, Some(PropValue::Text("x".into())));
        }
        let mut other = prj.clone();
        other.property_rows.set(ids[ids.len() / 2], prop, 0, Some(PropValue::Text("y".into())));
        ok &= report(pages, size, &COLLAB, median_ms(runs(5), || assert_eq!(openecraft_core::collab::changes(&prj, &other).len(), 1)));

        ok &= report(pages, size, &CHECKS, median_ms(runs(3), || drop(openecraft_analysis::checks::run_builtin(&prj, &an))));
    }
    if !ok {
        eprintln!("speed budget exceeded");
        std::process::exit(1);
    }
}
