use super::*;

fn drawn() -> Page {
    let mut pg = Page::default();
    pg.shapes.push(Shape { id: 1, ..Default::default() });
    pg.dimensions.push(Dimension { id: 5, ..Default::default() });
    pg.images.push(ImageItem { id: 2, ..Default::default() });
    pg.ref_drawings.push(RefDrawing { id: 3, ..Default::default() });
    pg.document = Some(Document { name: "a.pdf".into(), ..Default::default() });
    pg
}

#[test]
fn graphics_read_every_drawn_field() {
    let pg = drawn();
    let g = pg.graphics();
    assert_eq!(g.document().map(|d| d.name.as_str()), Some("a.pdf"));
    assert_eq!(g.shapes().iter().map(|s| s.id).collect::<Vec<_>>(), [1]);
    assert_eq!(g.dimensions().iter().map(|d| d.id).collect::<Vec<_>>(), [5]);
    assert_eq!(g.images().iter().map(|i| i.id).collect::<Vec<_>>(), [2]);
    assert_eq!(g.ref_drawings().iter().map(|r| r.id).collect::<Vec<_>>(), [3]);
    assert!(!g.is_empty());
}

#[test]
fn graphics_mut_writes_the_page() {
    let mut pg = drawn();
    pg.graphics_mut().shapes_mut().push(Shape { id: 4, ..Default::default() });
    pg.graphics_mut().dimensions_mut().clear();
    pg.graphics_mut().images_mut().clear();
    let refs = pg.graphics_mut().ref_drawings_mut();
    refs.clear();
    *pg.graphics_mut().document_mut() = None;
    assert_eq!(pg.shapes.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 4]);
    assert!(pg.dimensions.is_empty() && pg.images.is_empty() && pg.ref_drawings.is_empty() && pg.document.is_none());
    pg.graphics_mut().shapes_mut().clear();
    assert!(!pg.has_graphics(), "nothing drawn is left");
}

#[test]
fn loaded_graphics_are_ready_and_loaded() {
    let pg = drawn();
    assert_eq!(pg.graphics_ready(), Some(pg.graphics()));
    assert_eq!(pg.graphics_if_loaded(), Some(pg.graphics()));
    assert_eq!(pg.with_graphics(|g| g.shapes().len() + g.images().len()), 2);
}

#[test]
fn graphics_compare_the_drawn_fields_only() {
    let (a, mut b) = (drawn(), drawn());
    b.name = "Other".into();
    b.texts.push(Default::default());
    assert_eq!(a.graphics(), b.graphics());
    b.graphics_mut().shapes_mut()[0].id = 9;
    assert_ne!(a.graphics(), b.graphics());
}

#[test]
fn a_page_has_graphics_when_any_drawn_field_holds_something() {
    assert!(!Page::default().has_graphics());
    assert!(Page::default().graphics().is_empty());
    let only = |f: fn(&mut Page)| {
        let mut pg = Page::default();
        f(&mut pg);
        pg.has_graphics()
    };
    assert!(only(|p| p.document = Some(Document::default())));
    assert!(only(|p| p.shapes.push(Shape::default())));
    assert!(only(|p| p.dimensions.push(Dimension::default())));
    assert!(only(|p| p.images.push(ImageItem::default())));
    assert!(only(|p| p.ref_drawings.push(RefDrawing::default())));
    // Engineering alone is no drawn content.
    assert!(!only(|p| p.texts.push(Default::default())));
}

#[test]
fn assign_copies_every_drawn_field() {
    let from = drawn();
    let mut pg = Page { name: "2".into(), ..Default::default() };
    pg.texts.push(Default::default());
    pg.graphics_mut().assign(from.graphics());
    assert_eq!(pg.graphics(), from.graphics());
    assert_eq!((pg.name.as_str(), pg.texts.len()), ("2", 1), "the engineering stays");
    pg.graphics_mut().assign(Page::default().graphics());
    assert!(!pg.has_graphics());
}

#[test]
fn the_parts_follow_the_names_of_the_fields() {
    let shown = format!("{:?}", drawn().graphics());
    let at: Vec<usize> = PageGraphics::FIELDS.iter().map(|f| shown.find(&format!("{f}: ")).unwrap_or_else(|| panic!("{f} in {shown}"))).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{shown}");
    assert!(shown.contains("a.pdf"));
}

#[test]
fn the_same_engineering_leaves_the_drawn_fields_out() {
    let (drawn, plain) = (drawn(), Page::default());
    assert!(drawn.same_engineering(&plain) && plain.same_engineering(&drawn) && drawn != plain);
    let mut other = plain.clone();
    other.texts.push(Default::default());
    assert!(!drawn.same_engineering(&other));
    other = plain.clone();
    other.other = "#A".into();
    assert!(!plain.same_engineering(&other), "the other aspect is compared too");
}

/// Every field of `Page` has a side, and the drawn side is the one list of them. A new field
/// does not compile here until it is listed: as drawn it has to be one of
/// `PageGraphics::FIELDS` (and so of `Graphics` and the graphics file, whose test in
/// openecraft-core, storage/graphics, compares them); `same_engineering` leaves out exactly
/// the drawn fields and compares every other one.
#[test]
fn every_page_field_has_a_side() {
    macro_rules! sides {
        ($($field:ident: $side:literal),* $(,)?) => {{
            let Page { $($field: _),* } = Page::default();
            vec![$((stringify!($field), $side)),*]
        }};
    }
    let sides = sides!(
        id: "engineering",
        name: "engineering",
        description: "engineering",
        section: "engineering",
        assignment: "engineering",
        function: "engineering",
        installation: "engineering",
        location: "engineering",
        other: "engineering",
        product: "engineering",
        designation: "engineering",
        locked: "engineering",
        generated: "engineering",
        condition: "engineering",
        title_block: "engineering",
        frame: "engineering",
        scale: "engineering",
        grid: "engineering",
        document: "graphics",
        kind: "engineering",
        plan: "engineering",
        model: "engineering",
        report: "engineering",
        symbols: "engineering",
        wires: "engineering",
        texts: "engineering",
        shapes: "graphics",
        dimensions: "graphics",
        images: "graphics",
        ref_drawings: "graphics",
        conn_defs: "engineering",
        cable_defs: "engineering",
        junctions: "engineering",
        values: "engineering",
        macro_boxes: "engineering",
        structure_boxes: "engineering",
        regions: "engineering",
        moved_lines: "engineering",
        extra: "engineering",
        disk: "state",
    );
    assert!(sides.iter().all(|(_, side)| ["engineering", "graphics", "state"].contains(side)), "{sides:?}");
    let side = |name: &str| sides.iter().filter(|(_, s)| *s == name).map(|(f, _)| *f).collect::<Vec<_>>();
    let (engineering, drawn, state) = (side("engineering"), side("graphics"), side("state"));
    assert_eq!(drawn, PageGraphics::FIELDS, "a drawn field without an accessor of `PageGraphics`");
    // `same_engineering` names every field (it does not compile otherwise): the ones it binds
    // to `_` are the drawn ones, and it compares each of the others with the other page's.
    let text = include_str!("../page_graphics.rs");
    let body: Vec<&str> = text[text.find("pub fn same_engineering(").unwrap()..].lines().map(str::trim_end).take_while(|l| *l != "    }").collect();
    let left_out: Vec<&str> = body.iter().filter_map(|l| l.trim().strip_suffix(": _,")).collect();
    assert_eq!(left_out, [drawn.clone(), state].concat(), "`same_engineering` leaves out a field that is not drawn, or compares a drawn one");
    for field in engineering {
        let compared = body.iter().any(|l| l.ends_with(&format!("== other.{field}")));
        assert!(compared, "`same_engineering` does not compare {field}");
    }
}

/// A source that hands out the drawing of `drawn()` and counts its loads.
#[derive(Default)]
struct Counted {
    loads: std::sync::atomic::AtomicUsize,
    damaged: bool,
    /// The files were written with other drawings since.
    stale: bool,
}

impl GraphicsSource for Counted {
    fn load(&self, _page: u64, hash: &str) -> Result<(Drawing, String), String> {
        self.loads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.damaged {
            return Err("damaged".into());
        }
        Ok((drawn().graphics().to_drawing(), hash.to_string()))
    }

    fn holds(&self, _page: u64, _hash: &str) -> bool {
        !self.stale
    }
}

impl Counted {
    fn loads(&self) -> usize {
        self.loads.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// A page with the engineering of `drawn()` whose drawing is on disk in `source`.
fn on_disk(source: &Arc<Counted>) -> Page {
    let mut pg = drawn();
    let summary = pg.graphics().summary();
    pg.put_on_disk(source.clone(), "h".into(), summary);
    pg
}

#[test]
fn a_page_on_disk_answers_from_its_summary_without_loading() {
    let source = Arc::new(Counted::default());
    let pg = on_disk(&source);
    assert!(pg.has_graphics());
    assert_eq!(pg.drawn_ids(), [1, 5, 2, 3]);
    assert_eq!(pg.drawn_counts(), [1, 1, 1, 1]);
    assert!(pg.may_hold_drawn(5) && !pg.may_hold_drawn(9));
    assert!(pg.graphics_if_loaded().is_none());
    assert!(pg.shapes.is_empty() && pg.document.is_none(), "the fields hold nothing while on disk");
    let copy = pg.clone();
    assert_eq!(pg, copy, "clones of a page on disk are equal without loading");
    assert_eq!(source.loads(), 0);
}

#[test]
fn a_page_on_disk_loads_once_for_all_its_clones() {
    let source = Arc::new(Counted::default());
    let pg = on_disk(&source);
    let copy = pg.clone();
    assert_eq!(pg.graphics(), drawn().graphics());
    assert_eq!(copy.graphics_if_loaded(), Some(drawn().graphics()), "the clone shares the load");
    assert_eq!(pg, drawn(), "equal to the page it was put on disk from");
    assert_eq!(source.loads(), 1);
}

#[test]
fn with_graphics_keeps_nothing_loaded() {
    let source = Arc::new(Counted::default());
    let pg = on_disk(&source);
    assert_eq!(pg.with_graphics(|g| g.shapes().len()), 1);
    assert!(pg.graphics_if_loaded().is_none());
    assert_eq!(source.loads(), 1);
}

#[test]
fn an_edit_takes_the_drawing_into_the_page() {
    let source = Arc::new(Counted::default());
    let mut pg = on_disk(&source);
    let undo = pg.clone();
    pg.graphics_mut().shapes_mut().push(Shape { id: 7, ..Default::default() });
    assert!(pg.graphics_on_disk().is_none());
    assert_eq!(pg.drawn_ids(), [1, 7, 5, 2, 3]);
    assert_eq!(undo.graphics_if_loaded(), Some(drawn().graphics()), "the undo step keeps the drawing of the file");
    assert_ne!(pg, undo);
    assert_eq!(source.loads(), 1);
}

#[test]
fn unloading_drops_the_drawing_of_one_clone() {
    let source = Arc::new(Counted::default());
    let of: Arc<dyn GraphicsSource> = source.clone();
    let mut pg = on_disk(&source);
    assert!(!pg.unload_graphics(&of), "nothing loaded");
    pg.graphics();
    let held = pg.clone();
    assert!(pg.unload_graphics(&of));
    assert!(pg.graphics_if_loaded().is_none());
    assert!(held.graphics_if_loaded().is_some(), "a clone keeps its own");
    assert_eq!(pg, held, "the same file with the same hash");
    assert_eq!(pg.drawn_ids(), [1, 5, 2, 3]);
    assert_eq!(source.loads(), 1);
    pg.graphics_mut();
    assert!(!pg.unload_graphics(&of), "an edited drawing stays");
}

#[test]
fn a_page_on_disk_is_written_whole_and_its_engineering_without_loading() {
    let source = Arc::new(Counted::default());
    let pg = on_disk(&source);
    let engineering = crate::model::graphics_apart(|| serde_json::to_string(&pg).unwrap());
    assert_eq!(source.loads(), 0);
    assert_eq!(engineering, crate::model::graphics_apart(|| serde_json::to_string(&drawn()).unwrap()));
    assert_eq!(serde_json::to_string(&pg).unwrap(), serde_json::to_string(&drawn()).unwrap());
    assert!(pg.graphics_if_loaded().is_none(), "the write kept nothing loaded");
    let back: Page = serde_json::from_str(&serde_json::to_string(&pg).unwrap()).unwrap();
    assert_eq!(back, drawn());
}

#[test]
fn a_damaged_file_marks_the_drawing_failed_and_is_never_left_as_written() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let mut pg = on_disk(&source);
    assert!(pg.graphics().is_empty());
    assert_eq!(pg.graphics_failed(), Some("damaged"));
    assert!(pg.graphics_if_loaded().is_none(), "a save finds nothing to write");
    pg.graphics_mut().shapes_mut().push(Shape { id: 8, ..Default::default() });
    assert_eq!(pg.graphics().shapes().len(), 1, "the page stays editable");
    assert!(pg.graphics_failed().is_some() && pg.graphics_if_loaded().is_none(), "its file is still not written");
}

#[test]
fn graphics_stay_on_disk_only_in_the_save_of_their_folder() {
    let source = Arc::new(Counted::default());
    let pg = on_disk(&source);
    let ours: Arc<dyn GraphicsSource> = source.clone();
    let other: Arc<dyn GraphicsSource> = Arc::new(Counted::default());
    assert!(!pg.graphics_stay());
    assert!(graphics_left_on(&ours, || pg.graphics_stay()));
    assert!(!graphics_left_on(&other, || pg.graphics_stay()), "another folder gets the drawing");
    let mut renumbered = pg.clone();
    renumbered.id = 99;
    assert!(!graphics_left_on(&ours, || renumbered.graphics_stay()), "a page with another id has another file");
    assert!(!pg.graphics_stay(), "restored after the call");
}

#[test]
fn a_new_id_is_above_the_drawn_ids_of_pages_on_disk() {
    let source = Arc::new(Counted::default());
    let mut prj = crate::model::Project::default();
    let mut pg = drawn();
    pg.graphics_mut().shapes_mut()[0].id = 500;
    let summary = pg.graphics().summary();
    pg.put_on_disk(source.clone(), "h".into(), summary);
    prj.pages = vec![pg];
    prj.fix_next_id();
    assert!(prj.new_id() > 500);
    assert!(crate::engine::find(&prj, 12345).is_none());
    assert_eq!(source.loads(), 0, "neither the ids nor a search for another id load the page");
    crate::engine::find(&prj, 500);
    assert_eq!(source.loads(), 1, "a search for a drawn id loads the page that holds it");
}

#[test]
fn a_damaged_file_stays_in_the_save_of_its_folder() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let mut pg = on_disk(&source);
    pg.graphics_mut().shapes_mut().push(Shape::default());
    let ours: Arc<dyn GraphicsSource> = source.clone();
    assert!(graphics_left_on(&ours, || pg.graphics_stay()));
}

#[test]
fn the_pages_shown_last_keep_their_drawings() {
    let source = Arc::new(Counted::default());
    let mut prj = crate::model::Project { pages: (1..=3).map(|id| Page { id, ..on_disk(&source) }).collect(), ..Default::default() };
    let of: Arc<dyn GraphicsSource> = source.clone();
    let mut shown = RecentPages::new(2);
    for id in [1, 2, 1] {
        assert!(!shown.show(id), "nothing leaves while two fit");
        prj.pages[id as usize - 1].graphics();
    }
    assert!(shown.show(3));
    prj.pages[2].graphics();
    assert!(shown.holds(3) && shown.holds(1) && !shown.holds(2));
    assert_eq!(prj.unload_graphics(&of, |id| shown.holds(id)), 1);
    assert!(prj.pages[1].graphics_if_loaded().is_none() && prj.pages[0].graphics_if_loaded().is_some());
    assert_eq!(source.loads(), 3);
}

#[test]
fn a_page_whose_drawing_cannot_be_read_is_not_written_without_it() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let pg = on_disk(&source);
    assert!(serde_json::to_string(&pg).is_err_and(|e| e.to_string().contains("damaged")), "not loaded yet");
    pg.graphics();
    assert!(serde_json::to_string(&pg).is_err(), "the load failed");
    let mut edited = pg.clone();
    edited.graphics_mut().shapes_mut().push(Shape { id: 8, ..Default::default() });
    assert!(serde_json::to_string(&edited).is_err(), "the edits alone are not the drawing");
    assert!(crate::model::graphics_apart(|| serde_json::to_string(&pg)).is_ok(), "its engineering is written");
}

#[test]
fn pages_compare_alike_both_ways_when_one_file_failed() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let unloaded = on_disk(&source);
    let mut failed = on_disk(&source);
    failed.graphics();
    failed.graphics_mut().shapes_mut().push(Shape { id: 8, ..Default::default() });
    assert!(failed.graphics_failed().is_some() && unloaded.graphics_failed().is_none());
    assert!(unloaded != failed && failed != unloaded);
    assert!(!unloaded.same_drawing_on_disk(&failed) && !failed.same_drawing_on_disk(&unloaded));
}

#[test]
fn only_a_drawing_of_the_folder_saved_to_and_still_its_file_is_dropped() {
    let source = Arc::new(Counted::default());
    let other: Arc<dyn GraphicsSource> = Arc::new(Counted::default());
    let mut pg = on_disk(&source);
    pg.graphics();
    assert!(!pg.unload_graphics(&other), "a drawing of another folder stays loaded");
    let stale = Arc::new(Counted { stale: true, ..Default::default() });
    let of: Arc<dyn GraphicsSource> = stale.clone();
    let mut undone = on_disk(&stale);
    undone.graphics();
    assert!(!undone.unload_graphics(&of), "its file holds another drawing now");
    assert!(undone.graphics_if_loaded().is_some());
}

#[test]
fn the_layer_lists_read_pages_on_disk_without_loading() {
    let source = Arc::new(Counted::default());
    let mut prj = crate::model::Project { pages: (1..=3).map(|id| Page { id, ..on_disk(&source) }).collect(), ..Default::default() };
    let mut layered = drawn();
    layered.shapes[0].layer = "Walls".into();
    layered.images[0].layer = "Photos".into();
    let summary = layered.graphics().summary();
    let mut pg = layered.clone();
    pg.id = 4;
    pg.put_on_disk(source.clone(), "h".into(), summary);
    prj.pages.push(pg);
    assert_eq!(crate::graphics::layer_names(&prj), ["Walls", "Photos"]);
    assert_eq!(crate::graphics::layer_count(&prj, "Walls"), 1);
    assert_eq!(crate::graphics::layer_count(&prj, ""), 3 * 3 + 1);
    assert_eq!(crate::graphics::item_layer(&prj.pages[0], 12345), None);
    assert_eq!(source.loads(), 0, "the lists load no drawing");
    crate::graphics::rename_layer(&mut prj, "Walls", "Outer walls");
    assert_eq!(source.loads(), 1, "a rename loads only the page that uses the layer");
    assert!(prj.pages[3].graphics_on_disk().is_none(), "taken for the edit");
    assert!(prj.pages[..3].iter().all(|pg| pg.graphics_if_loaded().is_none()));
}

#[test]
fn a_drawing_that_could_not_be_read_at_the_open_is_not_taken_as_none() {
    let source = Arc::new(Counted::default());
    let mut pg = Page { id: 1, ..Default::default() };
    pg.put_on_disk(source.clone(), "h".into(), Summary::unread());
    assert!(!pg.is_empty() && pg.has_graphics());
    assert_eq!(source.loads(), 0);
}

#[test]
fn a_whole_project_reader_marks_a_damaged_file_failed() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let pg = on_disk(&source);
    assert!(pg.with_graphics(|g| g.is_empty()));
    assert_eq!(pg.graphics_failed(), Some("damaged"), "the failure is kept, not taken as no drawing");
    assert!(pg.drawn_unread() && pg.has_graphics());
    let other = on_disk(&source);
    assert!(other.try_with_graphics(|_| ()).is_err());
    assert!(other.graphics_failed().is_some());
}

#[test]
fn a_reader_of_a_drawing_that_cannot_be_read_fails_naming_the_page() {
    let source = Arc::new(Counted { damaged: true, ..Default::default() });
    let pg = Page { name: "=A+B&EFS/7".into(), ..on_disk(&source) };
    let read = drawings_read(|| pg.graphics().shapes().len());
    assert!(read.is_err_and(|e| e.contains("=A+B&EFS/7") && e.contains("damaged")));
    let failed = drawings_read(|| pg.graphics().is_empty());
    assert!(failed.is_err(), "also once the load failed before");
    let unloaded = Page { name: "2".into(), ..on_disk(&source) };
    assert!(drawings_read(|| unloaded.with_graphics(|g| g.is_empty())).is_err());
    let readable = on_disk(&Arc::new(Counted::default()));
    assert_eq!(drawings_read(|| readable.graphics().shapes().len()), Ok(1));
    assert!(drawings_read(|| (pg.drawn_counts(), pg.drawn_ids(), pg.has_graphics())).is_ok(), "what is not read does not fail");
    pg.graphics();
    assert!(drawings_read(|| ()).is_ok(), "nothing is noted outside a call");
}

#[test]
fn the_ids_of_a_page_on_disk_are_renumbered_without_loading_it_for_nothing() {
    let source = Arc::new(Counted::default());
    let mut pg = on_disk(&source);
    crate::options::item_ids_mut(&mut pg, |_| {});
    assert_eq!(source.loads(), 0, "no drawn id changes: the page stays on disk");
    assert!(pg.graphics_on_disk().is_some());
    crate::options::item_ids_mut(&mut pg, |id| {
        if *id == 5 {
            *id = 50;
        }
    });
    assert_eq!(source.loads(), 1);
    assert!(pg.graphics_on_disk().is_none(), "taken for the edit");
    assert_eq!(pg.drawn_ids(), [1, 50, 2, 3]);
}

/// A source whose files hash as the length of the shapes' list (`file_hash`).
#[derive(Default)]
struct Hashed(Counted);

impl GraphicsSource for Hashed {
    fn load(&self, page: u64, hash: &str) -> Result<(Drawing, String), String> {
        self.0.load(page, hash)
    }

    fn file_hash(&self, g: PageGraphics<'_>) -> Option<String> {
        Some(format!("{}", g.shapes().len()))
    }
}

#[test]
fn a_rebound_cell_reads_its_new_source_for_every_clone() {
    let (old, new) = (Arc::new(Counted::default()), Arc::new(Counted::default()));
    let pg = on_disk(&old);
    let copy = pg.clone();
    let cell = pg.disk.clone().unwrap();
    let to: Arc<dyn GraphicsSource> = new.clone();
    assert!(cell.rebind(&to, "h"));
    assert!(copy.graphics_on_disk().is_some_and(|cell| cell.is_of(&to)), "the clone follows");
    assert_eq!(copy.graphics(), drawn().graphics());
    assert_eq!((old.loads(), new.loads()), (0, 1));
    // A cell loaded from a file of another hash keeps what it holds.
    let loaded = on_disk(&old);
    loaded.graphics();
    assert!(!loaded.disk.clone().unwrap().rebind(&to, "other"));
}

#[test]
fn a_drawing_in_memory_goes_on_disk_and_stays_equal() {
    let source = Arc::new(Counted::default());
    let mut prj = super::super::Project { pages: vec![drawn(), drawn()], ..Default::default() };
    prj.pages[1].id = 9;
    let before = prj.clone();
    let of: Arc<dyn GraphicsSource> = source.clone();
    let bound = prj.bind_graphics(&|pg: &Page| (pg.id == 9).then(|| (of.clone(), "h".to_string(), false)));
    assert_eq!(bound, 1);
    assert!(prj.pages[1].graphics_if_loaded().is_none() && prj.pages[0].graphics_on_disk().is_none());
    assert_eq!(prj.pages[1].drawn_ids(), before.pages[1].drawn_ids(), "the summary of the drawing");
    let kept = prj.bind_graphics(&|_: &Page| Some((of.clone(), "h".to_string(), true)));
    assert_eq!(kept, 1, "a page on disk is not bound again");
    assert!(prj.pages[0].graphics_if_loaded().is_some(), "kept loaded");
    assert_eq!(source.loads(), 0);
}

#[test]
fn a_page_on_disk_and_one_in_memory_compare_by_the_hash_of_the_file_first() {
    let source = Arc::new(Hashed::default());
    let mut pg = drawn();
    let summary = pg.graphics().summary();
    pg.put_on_disk(source.clone(), "1".into(), summary);
    assert!(pg == drawn() && drawn() == pg, "the same hash: equal without loading");
    assert_eq!(source.0.loads(), 0);
    let mut other = drawn();
    other.graphics_mut().shapes_mut().clear();
    assert!(pg != other, "another hash: the drawings are compared");
    assert_eq!(source.0.loads(), 1);
}

/// A source whose file holds `file` shapes; its first load waits at a gate after saying so.
struct Gated {
    file: std::sync::Mutex<usize>,
    entered: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
    gate: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

impl GraphicsSource for Gated {
    fn load(&self, _page: u64, _hash: &str) -> Result<(Drawing, String), String> {
        let first = self.entered.lock().unwrap().take();
        if let Some(entered) = first {
            entered.send(()).unwrap();
            let gate = self.gate.lock().unwrap().take().unwrap();
            gate.recv().unwrap();
        }
        let n = *self.file.lock().unwrap();
        let shapes = (1..=n as u64).map(|id| Shape { id, ..Default::default() }).collect();
        Ok((Drawing { shapes, ..Default::default() }, n.to_string()))
    }
}

/// Review of PR 9: a job that reads a drawing without keeping it (an export) and a save that
/// loads the cell before it writes the file over (`FolderGraphics::keep`) take turns, so the job
/// reads the file as it was, not the one written after.
#[test]
fn a_read_on_a_job_and_the_load_before_a_write_take_turns() {
    use std::sync::mpsc::channel;
    let (entered, entering) = channel();
    let (open, gate) = channel();
    let source = Arc::new(Gated { file: std::sync::Mutex::new(1), entered: std::sync::Mutex::new(Some(entered)), gate: std::sync::Mutex::new(Some(gate)) });
    let mut pg = Page::default();
    pg.put_on_disk(source.clone(), "1".into(), Summary::default());
    let on_job = pg.clone();
    let job = std::thread::spawn(move || on_job.with_graphics(|g| g.shapes().len()));
    entering.recv().unwrap();
    let (saver_pg, file) = (pg.clone(), source.clone());
    let (wrote, written) = channel();
    let saver = std::thread::spawn(move || {
        saver_pg.graphics_on_disk().unwrap().load();
        *file.file.lock().unwrap() = 2;
        wrote.send(()).unwrap();
    });
    let wrote_first = written.recv_timeout(std::time::Duration::from_millis(300)).is_ok();
    open.send(()).unwrap();
    assert_eq!(job.join().unwrap(), 1, "the job reads the file as it was");
    saver.join().unwrap();
    assert!(!wrote_first, "the write waits for the read");
    assert_eq!(pg.graphics().shapes().len(), 1, "the load before the write holds the file as it was");
}
