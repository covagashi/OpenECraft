//! Plan 3.25: what the analysis reads is in the page files, so the graphics files of a
//! project (`openecraft_core::storage::graphics`) change none of its results.

use openecraft_analysis::{checked_analysis, reports};
use openecraft_core::document::Document;
use openecraft_core::model::{Dimension, ImageItem, Page, PageGraphics, PageKind, Project, ReportId, Shape};
use openecraft_core::sample::{demo_project, EXAMPLES};
use openecraft_core::model::page_graphics::{Drawing, GraphicsSource};
use openecraft_core::revision;
use openecraft_core::storage::{self, graphics};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[test]
fn the_analysis_equals_the_analysis_without_the_graphics_files() {
    let mut drawn = 0;
    for prj in std::iter::once(demo_project()).chain(EXAMPLES.iter().map(|e| (e.build)())).map(with_drawing) {
        let name = prj.info.name.clone();
        let mut files = storage::split(&prj).unwrap();
        let before = files.len();
        files.retain(|path, _| !path.ends_with(graphics::EXT));
        drawn += before - files.len();
        let (bare, _) = storage::join(&files).unwrap();
        let (mut a, mut b) = (checked_analysis(&prj), checked_analysis(&bare));
        assert!(a.netlist == b.netlist && a.open == b.open, "netlist of {name}");
        assert!(a.index == b.index, "index of {name}");
        assert!(a.connections == b.connections && a.ends == b.ends, "connections of {name}");
        assert!(a.wiring == b.wiring && a.open_wires == b.open_wires && a.duct_fill == b.duct_fill, "wiring of {name}");
        assert!(a.routing == b.routing && a.field == b.field, "routing of {name}");
        assert!(a.issues == b.issues, "issues of {name}");
        // Not the revision marks nor their report: they compare whole pages with the released
        // revision, drawing included (docs/architecture/storage.md).
        let all = reports::builtin();
        a.set_reports(all.iter().cloned());
        b.set_reports(all.iter().cloned());
        for r in all.iter().filter(|r| !r.name.starts_with("revision")) {
            assert!(a.report(&prj, ReportId::new(&r.name)) == b.report(&bare, ReportId::new(&r.name)), "report {} of {name}", r.name);
        }
    }
    assert!(drawn > 0, "the samples have drawn content");
}

/// The samples draw nothing: a line, a dimension and a picture on every page, and a document page.
fn with_drawing(mut prj: Project) -> Project {
    for i in 0..prj.pages.len() {
        let ids = [prj.new_id(), prj.new_id(), prj.new_id()];
        let pg = &mut prj.pages[i];
        pg.graphics_mut().shapes_mut().push(Shape { id: ids[0], ..Default::default() });
        pg.graphics_mut().dimensions_mut().push(Dimension { id: ids[1], ..Default::default() });
        pg.graphics_mut().images_mut().push(ImageItem { id: ids[2], file: Document::new("photo.png", b"png bytes"), ..Default::default() });
    }
    let id = prj.new_id();
    let mut doc = Page::new(id, "D1", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    prj.pages.push(doc);
    prj
}

/// The hash of the graphics file of `g`, as a project folder computes it.
fn file_hash(g: PageGraphics<'_>) -> Option<String> {
    storage::graphics_file(g).ok().map(|file| storage::stamps::hash(&file))
}

/// A source of drawings that fails the test on any load.
struct Panics;

impl GraphicsSource for Panics {
    fn load(&self, page: u64, _hash: &str) -> Result<(Drawing, String), String> {
        panic!("the drawing of page {page} was loaded")
    }
    fn file_hash(&self, g: PageGraphics<'_>) -> Option<String> {
        file_hash(g)
    }
}

/// A source that holds the drawings of the pages of a project and counts its loads.
struct Held {
    drawings: BTreeMap<u64, (Drawing, String)>,
    loads: AtomicUsize,
}

impl GraphicsSource for Held {
    fn load(&self, page: u64, _hash: &str) -> Result<(Drawing, String), String> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self.drawings[&page].clone())
    }
    fn file_hash(&self, g: PageGraphics<'_>) -> Option<String> {
        file_hash(g)
    }
}

impl Held {
    fn of(prj: &Project) -> Arc<Held> {
        let drawings = prj.pages.iter().map(|pg| (pg.id, (pg.graphics().to_drawing(), file_hash(pg.graphics()).unwrap()))).collect();
        Arc::new(Held { drawings, loads: AtomicUsize::new(0) })
    }
}

/// `prj` with the drawing of every page on disk in `source`, as a project folder opens it.
fn on_disk(prj: &Project, source: Arc<dyn GraphicsSource>) -> Project {
    let mut out = prj.clone();
    for pg in &mut out.pages {
        let (hash, summary) = (file_hash(pg.graphics()).unwrap(), pg.graphics().summary());
        pg.put_on_disk(source.clone(), hash, summary);
    }
    out
}

/// The samples with drawings and a released revision.
fn released() -> impl Iterator<Item = Project> {
    std::iter::once(demo_project()).chain(EXAMPLES.iter().map(|e| (e.build)())).map(with_drawing).map(|mut prj| {
        revision::create(&mut prj, "R1", "2026-12-01", "Test", "", false);
        // Released also where the example asks for approvals.
        prj.revisions.last_mut().unwrap().state = revision::State::Released;
        prj
    })
}

/// Plan 3.27 / 3.3, done-when 4 for the built-in analysis: the analysis, its checks and
/// reports and the revision marks of every sample with a released revision load no drawing.
#[test]
fn the_analysis_loads_no_drawing() {
    for prj in released() {
        let name = prj.info.name.clone();
        let bare = on_disk(&prj, Arc::new(Panics));
        assert!(bare.pages.iter().all(|pg| pg.graphics_if_loaded().is_none()));
        let (mut a, mut b) = (checked_analysis(&prj), checked_analysis(&bare));
        assert!(a.netlist == b.netlist && a.index == b.index && a.connections == b.connections, "netlist of {name}");
        assert!(a.wiring == b.wiring && a.routing == b.routing && a.field == b.field, "wiring of {name}");
        assert!(a.issues == b.issues, "issues of {name}");
        let all = reports::builtin();
        a.set_reports(all.iter().cloned());
        b.set_reports(all.iter().cloned());
        for r in all.iter() {
            assert!(a.report(&prj, ReportId::new(&r.name)) == b.report(&bare, ReportId::new(&r.name)), "report {} of {name}", r.name);
        }
        assert!(revision::pending(&bare).is_empty(), "nothing changed since the release of {name}");
        let mut normalized = bare.clone();
        normalized.normalize();
        assert!(normalized.next_id >= prj.next_id, "{name}");
    }
}

/// The revision marks of pages on disk equal those of the loaded pages, with drawing changes
/// and without; only a drawing that differs from the release is loaded.
#[test]
fn the_revision_marks_compare_drawings_by_hash() {
    for prj in released() {
        let name = prj.info.name.clone();
        let source = Held::of(&prj);
        let same = on_disk(&prj, source.clone());
        assert_eq!(revision::pending(&same), revision::pending(&prj), "{name}");
        assert_eq!(source.loads.load(Ordering::SeqCst), 0, "{name}");
        // A drawing changed since the release: a shape moved and one added on the first page.
        let mut changed = prj.clone();
        let id = changed.new_id();
        let pg = &mut changed.pages[0];
        pg.graphics_mut().shapes_mut()[0].a.x += 10.0;
        pg.graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
        pg.name.push_str(" (changed)");
        let source = Held::of(&changed);
        let drawn = on_disk(&changed, source.clone());
        let marks = revision::pending(&changed);
        assert!(marks.iter().any(|m| m.changes.iter().any(|c| c.what == "Graphic")), "{name}: {marks:?}");
        assert_eq!(revision::pending(&drawn), marks, "{name}");
        assert_eq!(source.loads.load(Ordering::SeqCst), 1, "{name}: only the changed drawing is loaded");
        // Later refreshes (an edit of another page) take the changes of that drawing as compared.
        let mut later = drawn.clone();
        later.pages[1].name.push_str(" (later)");
        assert!(revision::pending(&later).iter().any(|m| m.changes.iter().any(|c| c.what == "Graphic")), "{name}");
        assert_eq!(revision::pending(&drawn), marks, "{name}");
        assert_eq!(source.loads.load(Ordering::SeqCst), 1, "{name}: the changed drawing is loaded once");
    }
}
