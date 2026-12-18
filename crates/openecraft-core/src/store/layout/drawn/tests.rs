use super::*;
use crate::document::Document;
use crate::fsys;
use crate::model::{PageKind, Project, Shape};
use crate::sample::{bench_project, demo_project};
use crate::store::{ProjectFolderStore, ProjectStore};
use std::path::Path;

/// The demo with a line on every page and a document page.
fn drawn_project() -> Project {
    let mut prj = demo_project();
    for i in 0..prj.pages.len() {
        let id = prj.new_id();
        prj.pages[i].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    }
    let id = prj.new_id();
    let mut doc = Page::new(id, "D1", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    prj.pages.push(doc);
    prj
}

/// `prj` written into a folder of a new file system, and the folder opened again.
fn opened(prj: &Project) -> (Fs, PathBuf, ProjectFolderStore, Project) {
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/drawn/plant/Plant.oecproj");
    ProjectFolder::create_at_in(&fs, &manifest, prj).unwrap();
    let store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    let loaded = store.load().unwrap().project;
    (fs, manifest, store, loaded)
}

fn graphics_of(store: &ProjectFolderStore) -> Arc<FolderGraphics> {
    store.folder.graphics()
}

fn file(manifest: &Path, page: u64) -> PathBuf {
    manifest.parent().unwrap().join(graphics::path(page))
}

/// What a save does as the editor's session saves: the changes of one operation.
fn commit(store: &mut ProjectFolderStore, old: &Project, new: &Project) -> super::super::Saved {
    let changes = store.changes(Some(old), new, false).unwrap();
    store.commit_counted(&changes).unwrap()
}

#[test]
fn the_open_keeps_every_drawing_on_disk_until_its_page_is_shown() {
    let prj = drawn_project();
    let (_, _, store, mut loaded) = opened(&prj);
    let source = graphics_of(&store);
    assert!(loaded.pages.iter().all(|pg| pg.graphics_on_disk().is_some() && pg.graphics_if_loaded().is_none()));
    loaded.normalize();
    assert_eq!(source.loaded(), 0, "the open and the IDs load no drawing");
    assert_eq!(loaded.pages[1].graphics(), prj.pages[1].graphics());
    let doc = loaded.pages.last().unwrap();
    assert_eq!(doc.graphics().document().map(|d| d.name.as_str()), Some("sheet.pdf"), "the embedded file is read with the drawing");
    assert_eq!(source.loaded(), 2);
    assert!(loaded == prj, "the project of the folder");
}

/// Plan 3.27 / 3.3, done-when 3: opening a project of 5,000 pages and showing one page loads
/// the graphics of that page only.
#[test]
fn showing_one_page_of_five_thousand_loads_one_drawing() {
    let mut prj = bench_project(5_000, 1);
    for i in 0..prj.pages.len() {
        let id = prj.new_id();
        prj.pages[i].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    }
    let (_, _, store, mut loaded) = opened(&prj);
    loaded.normalize();
    let shown = &loaded.pages[2_500];
    assert_eq!(shown.graphics().shapes().len(), 1);
    assert_eq!(graphics_of(&store).loaded(), 1);
}

#[test]
fn an_edit_of_the_engineering_writes_no_graphics_file() {
    let (fs, manifest, mut store, loaded) = opened(&drawn_project());
    let mut edited = loaded.clone();
    edited.pages[1].name.push_str(" (edited)");
    let before = fs.read(&file(&manifest, edited.pages[1].id)).unwrap();
    assert_eq!(commit(&mut store, &loaded, &edited).changed, 1, "the page file only");
    edited.pages[2].description.push_str(" (edited)");
    assert_eq!(ProjectFolder::open_in(&fs, &manifest).unwrap().save(&edited).unwrap().changed, 1, "a whole save writes the page file only too");
    assert_eq!(graphics_of(&store).loaded(), 0);
    assert_eq!(fs.read(&file(&manifest, edited.pages[1].id)).unwrap(), before);
    assert!(ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project == edited);
}

#[test]
fn a_graphics_file_changed_after_the_open_is_taken_and_reported() {
    let prj = drawn_project();
    let (fs, manifest, mut store, loaded) = opened(&prj);
    // Another program draws a second line on the first page.
    let mut theirs = prj.clone();
    let id = theirs.new_id();
    theirs.pages[0].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    let path = file(&manifest, prj.pages[0].id);
    fs.write(&path, &crate::storage::graphics_file(theirs.pages[0].graphics()).unwrap()).unwrap();
    // Exports read it before the page is shown: it is noted once.
    loaded.pages[0].with_graphics(|_| ());
    loaded.pages[0].with_graphics(|_| ());
    assert_eq!(loaded.pages[0].graphics().shapes().len(), 2, "the page takes the file");
    let source = graphics_of(&store);
    assert_eq!(source.take_changed(), [graphics::path(prj.pages[0].id)]);
    assert!(source.take_changed().is_empty(), "reported once");
    // The file is the page's now: an edit of the page writes over it, nothing is foreign.
    let mut edited = loaded.clone();
    edited.pages[0].graphics_mut().shapes_mut().pop();
    let saved = commit(&mut store, &loaded, &edited);
    assert_eq!((saved.changed, saved.foreign), (1, 0));
}

#[test]
fn a_graphics_file_removed_by_a_branch_switch_leaves_an_empty_editable_drawing() {
    let prj = drawn_project();
    let (fs, manifest, mut store, loaded) = opened(&prj);
    let page = prj.pages[0].id;
    fs.remove_file(&file(&manifest, page)).unwrap();
    assert!(loaded.pages[0].graphics().is_empty(), "no file is no drawing");
    assert!(loaded.pages[0].graphics_failed().is_none());
    assert_eq!(graphics_of(&store).take_changed(), [graphics::path(page)]);
    let mut edited = loaded.clone();
    let id = edited.new_id();
    edited.pages[0].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    let saved = commit(&mut store, &loaded, &edited);
    assert_eq!(saved.foreign, 0, "the file gone is no foreign change");
    let back = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    assert_eq!(back.pages[0].graphics().shapes().iter().map(|s| s.id).collect::<Vec<_>>(), [id]);
}

#[test]
fn a_damaged_graphics_file_is_never_written_over() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/damaged/plant/Plant.oecproj");
    ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    let path = file(&manifest, prj.pages[0].id);
    fs.write(&path, b"{\"shapes\": [{\"id\": ").unwrap();
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    let loaded = store.load().unwrap().project;
    assert!(loaded.pages[0].graphics().is_empty());
    assert!(loaded.pages[0].graphics_failed().is_some_and(|e| e.contains(&graphics::path(prj.pages[0].id))));
    assert!(loaded.pages[0].graphics_on_disk().is_some_and(|cell| cell.summary().unread), "what it holds is not known");
    // An edit of its engineering and of its drawing, saved both ways, leaves the file.
    let mut edited = loaded.clone();
    edited.pages[0].name.push_str(" (edited)");
    edited.pages[0].graphics_mut().shapes_mut().push(Shape { id: 999_999, ..Default::default() });
    commit(&mut store, &loaded, &edited);
    ProjectFolder::open_in(&fs, &manifest).unwrap().save(&edited).unwrap();
    assert_eq!(fs.read(&path).unwrap(), b"{\"shapes\": [{\"id\": ");
}

#[test]
fn an_unloaded_page_deleted_saved_undone_and_saved_keeps_its_drawing() {
    let prj = drawn_project();
    let (fs, manifest, mut store, loaded) = opened(&prj);
    let page = loaded.pages[1].id;
    let mut deleted = loaded.clone();
    deleted.pages.remove(1);
    commit(&mut store, &loaded, &deleted);
    assert!(!fs.is_file(&file(&manifest, page)), "the graphics file goes with its page");
    // The undo brings back the page the undo step held: it was loaded before its file went.
    commit(&mut store, &deleted, &loaded);
    let back = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    assert_eq!(back.pages[1].graphics(), prj.pages[1].graphics());
    // The same with whole saves.
    let folder = ProjectFolder::open_in(&fs, &manifest).unwrap();
    let opened = folder.load().unwrap().project;
    folder.save(&deleted).unwrap();
    assert!(!fs.is_file(&file(&manifest, page)));
    folder.save(&opened).unwrap();
    let back = ProjectFolder::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    assert_eq!(back.pages[1].graphics(), prj.pages[1].graphics());
}

#[test]
fn a_new_shape_never_takes_the_id_of_an_unloaded_one() {
    let mut prj = drawn_project();
    let high = prj.new_id() + 1_000;
    prj.pages[2].graphics_mut().shapes_mut()[0].id = high;
    prj.next_id = 1;
    let (_, _, store, mut loaded) = opened(&prj);
    loaded.next_id = 1;
    loaded.normalize();
    assert!(loaded.new_id() > high);
    assert_eq!(graphics_of(&store).loaded(), 0);
}

/// Review of PR 11: a drawing another program wrote after the open, with IDs above the counter,
/// is loaded through a clone of the project (an undo step, a query input): no new ID of the
/// project, nor of a clone or an undo, is one of them.
#[test]
fn a_new_id_after_loading_a_drawing_changed_since_the_open_is_none_of_its_ids() {
    let prj = drawn_project();
    let (fs, manifest, _store, mut loaded) = opened(&prj);
    loaded.normalize();
    let mut theirs = prj.clone();
    theirs.next_id += 500;
    let id = theirs.new_id();
    theirs.pages[1].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    fs.write(&file(&manifest, prj.pages[1].id), &crate::storage::graphics_file(theirs.pages[1].graphics()).unwrap()).unwrap();
    let history = crate::history::History::new(&loaded);
    let (mut clone, mut undone) = (loaded.clone(), loaded.clone());
    assert!(loaded.clone().pages[1].graphics().shapes().iter().any(|s| s.id == id), "the page takes the file");
    history.revert(&mut undone);
    let given = [loaded.new_id(), clone.new_id(), undone.new_id()];
    assert!(given.iter().all(|new| crate::objectid::counter_of(*new) > crate::objectid::counter_of(id)), "{given:?} after {id}");
}

#[test]
fn a_save_as_into_another_folder_writes_every_drawing() {
    let prj = drawn_project();
    let (_, _, store, loaded) = opened(&prj);
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/copy/plant/Plant.oecproj");
    ProjectFolder::create_at_in(&fs, &manifest, &loaded).unwrap();
    assert!(graphics_of(&store).loaded() > 0, "the drawings are read for the other folder");
    assert!(ProjectFolder::open_in(&fs, &manifest).unwrap().load().unwrap().project == prj);
    assert!(crate::storage::split(&loaded).unwrap() == crate::storage::split(&prj).unwrap(), "and for other files");
}

#[test]
fn the_open_cache_keeps_the_drawings_on_disk_too() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/cached/plant/Plant.oecproj");
    let mut folder = ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    folder.cache = super::super::CacheFor::Given(super::super::Context::new(b"secret", "build"));
    assert_eq!(folder.open_project(true).unwrap().1, super::super::Opened::Written);
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, super::super::Opened::Cache);
    assert!(loaded.project.pages.iter().all(|pg| pg.graphics_if_loaded().is_none()));
    assert_eq!(folder.graphics().loaded(), 0);
    assert!(loaded.project == prj);
}

#[test]
fn a_drawing_that_cannot_be_read_fails_a_copy_instead_of_writing_it_empty() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/damaged-copy/plant/Plant.oecproj");
    ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    let path = file(&manifest, prj.pages[0].id);
    fs.write(&path, b"{\"shapes\": [{\"id\": ").unwrap();
    let loaded = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    let copy = PathBuf::from("/mem/damaged-copy/other/Plant.oecproj");
    let saved = ProjectFolder::create_at_in(&fs, &copy, &loaded);
    assert!(saved.is_err_and(|e| e.contains(&graphics::path(prj.pages[0].id))), "Save as");
    assert!(crate::storage::split(&loaded).is_err(), "other files of split pages");
    assert!(serde_json::to_string(&loaded).is_err(), ".oec");
    // Its own folder still saves: the file stays as it is.
    ProjectFolder::open_in(&fs, &manifest).unwrap().save(&loaded).unwrap();
    assert_eq!(fs.read(&path).unwrap(), b"{\"shapes\": [{\"id\": ");
}

#[test]
fn a_drawing_its_folder_wrote_again_since_its_load_stays_loaded() {
    let (_, _, mut store, loaded) = opened(&drawn_project());
    let source: Arc<dyn GraphicsSource> = graphics_of(&store);
    loaded.pages[0].graphics();
    loaded.pages[1].graphics();
    let mut edited = loaded.clone();
    edited.pages[0].graphics_mut().shapes_mut().push(Shape { id: 999_999, ..Default::default() });
    commit(&mut store, &loaded, &edited);
    // An undo across that save holds the drawing before it: read again, the file would replace it.
    let mut undone = loaded.clone();
    assert!(!undone.pages[0].unload_graphics(&source), "its file holds the edit now");
    assert!(undone.pages[1].unload_graphics(&source), "an unchanged drawing goes");
}

#[test]
fn a_damaged_graphics_file_of_a_deleted_page_stays_while_the_page_is_held() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/damaged-deleted/plant/Plant.oecproj");
    ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    let path = file(&manifest, prj.pages[0].id);
    fs.write(&path, b"{\"shapes\": [{\"id\": ").unwrap();
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    let loaded = store.load().unwrap().project;
    let mut deleted = loaded.clone();
    deleted.pages.remove(0);
    commit(&mut store, &loaded, &deleted);
    assert!(fs.is_file(&path), "the undo step still holds the page");
    ProjectFolder::open_in(&fs, &manifest).unwrap().save(&deleted).unwrap();
    assert_eq!(fs.read(&path).unwrap(), b"{\"shapes\": [{\"id\": ", "a whole save keeps it too");
}

#[test]
fn a_source_nothing_holds_goes_with_its_file_system() {
    let prj = drawn_project();
    let (fs, _, store, loaded) = opened(&prj);
    let source = Arc::downgrade(&graphics_of(&store));
    assert!(source.upgrade().is_some(), "held by the pages on disk");
    drop((loaded, store));
    assert!(source.upgrade().is_none(), "the process keeps no folder it no longer reads");
    assert_eq!(Arc::strong_count(&fs), 1, "nor its file system");
}

/// Plan 3.27 / 3.3 PR 11, done-when 1 and 3 together: a project of 5,000 pages opened from its
/// cache reads no graphics file, and showing one page loads the graphics of that page only.
#[test]
fn five_thousand_pages_open_from_the_cache_and_showing_one_loads_one_drawing() {
    let mut prj = bench_project(5_000, 1);
    for i in 0..prj.pages.len() {
        let id = prj.new_id();
        prj.pages[i].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    }
    let mem = fsys::MemoryFs::shared();
    let fs: Fs = mem.clone();
    let manifest = PathBuf::from("/mem/drawn/cached/Plant.oecproj");
    let mut folder = ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    folder.cache = super::super::CacheFor::Given(crate::store::cache::Context::new(b"a user", "a build"));
    folder.load().unwrap();
    // The clock past the resolution of the times (a microsecond a write), and an open that
    // stamps the files anew, as a person's next open: no file is racily clean any more.
    for _ in 0..3_000 {
        fs.write(Path::new("/mem/tick"), b"").unwrap();
    }
    folder.open_project(true).unwrap();
    let before = mem.reads();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, super::super::Opened::Cache);
    let read = mem.reads() - before;
    assert!(read < 50, "{read} files read: the cache and the manifest, no page or graphics file");
    let mut loaded = loaded.project;
    loaded.normalize();
    let source = folder.graphics();
    assert_eq!(source.loaded(), 0, "the open and the IDs load no drawing");
    let shown = &loaded.pages[2_500];
    assert_eq!(shown.graphics().shapes().len(), 1);
    assert_eq!(source.loaded(), 1);
    assert_eq!(loaded.pages.iter().filter(|pg| pg.graphics_if_loaded().is_some()).count(), 1, "one page in memory with its drawing");
}

/// Removes every file of the folder of `manifest` (deleted, or another branch checked out).
fn remove_folder(fs: &Fs, manifest: &Path) {
    for path in super::super::walk(&**fs, manifest.parent().unwrap()) {
        fs.remove_file(&path).unwrap();
    }
}

/// Plan 3.27 / 3.3, PR 9: exporting the pages of a project of 5,000 keeps at most the drawings
/// of the pages shown last loaded (N, `RecentPages::DESKTOP`): each drawing is read for its page
/// and let go, as by an archive of the project.
#[test]
fn exporting_five_thousand_pages_keeps_at_most_n_drawings_loaded() {
    let mut prj = Project::default();
    prj.pages.clear();
    for n in 0..5_000 {
        let id = prj.new_id();
        let mut pg = Page::new(id, &format!("{}", n + 1), "", PageKind::Schematic);
        let shape = prj.new_id();
        pg.graphics_mut().shapes_mut().push(Shape { id: shape, ..Default::default() });
        prj.pages.push(pg);
    }
    let (_, _, store, mut loaded) = opened(&prj);
    loaded.normalize();
    let source = graphics_of(&store);
    // The page the editor shows keeps its drawing.
    assert_eq!(loaded.pages[0].graphics().shapes().len(), 1);
    let an = crate::analysis::Analysis::build(&loaded);
    let pages: Vec<usize> = (0..loaded.pages.len()).collect();
    let dxf = crate::dxf::pages_dxf_with(&loaded, &an, &pages, false);
    assert!(dxf.contains("LINE"), "every drawing is in the export");
    assert_eq!(source.loaded(), 5_000, "each drawing read once");
    let n = crate::model::RecentPages::DESKTOP;
    assert!(source.held() <= n, "{} drawings held after the export", source.held());
    let opts = crate::archive::ArchiveOptions { date: "2026-12-12".into(), ..Default::default() };
    assert!(!crate::archive::archive_with(&loaded, &opts, Vec::new()).unwrap().is_empty());
    assert!(source.held() <= n, "{} drawings held after the archive", source.held());
    assert_eq!(source.held(), 1, "the page shown alone");
}

#[test]
fn an_archive_of_a_folder_with_pages_on_disk_equals_the_archive_of_the_loaded_project() {
    let prj = drawn_project();
    let (fs, manifest, store, loaded) = opened(&prj);
    let source = graphics_of(&store);
    // The same project with every drawing in memory (read from its project file).
    let whole = Project::from_json(&loaded.to_json()).unwrap();
    assert!(whole.pages.iter().all(|pg| pg.graphics_on_disk().is_none()));
    assert!(whole == loaded, "equal without loading the pages on disk");
    assert_eq!(source.held(), 0);
    let opts = crate::archive::ArchiveOptions { date: "2026-12-12".into(), comment: "PR 9".into(), ..Default::default() };
    assert!(crate::archive::archive_with(&loaded, &opts, Vec::new()) == crate::archive::archive_with(&whole, &opts, Vec::new()));
    let folder = ProjectFolder::open_in(&fs, &manifest).unwrap();
    assert!(folder.archive_with(&loaded, &opts, Vec::new()).unwrap() == folder.archive_with(&whole, &opts, Vec::new()).unwrap(), "the archive of the folder");
    assert_eq!(source.held(), 0, "the archives keep no drawing loaded");
}

#[test]
fn save_as_into_a_new_folder_then_deleting_the_old_one_shows_every_page() {
    let prj = drawn_project();
    let (fs, manifest, store, loaded) = opened(&prj);
    let old = graphics_of(&store);
    // An undo step that holds a page the project no longer has.
    let gone = loaded.pages[1].clone();
    let mut saved = loaded.clone();
    saved.pages.remove(1);
    let copy = PathBuf::from("/mem/drawn/copy/Plant.oecproj");
    let new = ProjectFolderStore::create_in(&fs, &copy, &saved).unwrap().graphics();
    assert_eq!(old.held(), 0, "Save as keeps no drawing loaded");
    let adopted = new.adopt(&saved, None);
    assert_eq!(adopted, Adopted { rebound: saved.pages.iter().filter(|pg| pg.graphics_on_disk().is_some()).count(), loaded: 1, failed: 0 }, "the page of the undo step is loaded");
    let of: Arc<dyn GraphicsSource> = new.clone();
    assert!(saved.pages.iter().filter_map(Page::graphics_on_disk).all(|cell| cell.is_of(&of) && !cell.is_loaded()), "the pages read the new folder");
    drop(store);
    remove_folder(&fs, &manifest);
    let mut expected = prj.clone();
    expected.pages.remove(1);
    assert!(saved == expected, "every page shows its drawing");
    for (pg, want) in saved.pages.iter().zip(&expected.pages) {
        assert_eq!(pg.graphics(), want.graphics());
    }
    assert!(loaded.pages[0] == prj.pages[0], "also in the copies of the pages (undo steps)");
    assert_eq!(gone.graphics(), prj.pages[1].graphics(), "and the undo step of a page the new folder lacks");
    assert_eq!(new.loaded(), saved.pages.len(), "read from the new folder");
}

#[test]
fn save_as_oec_holds_every_drawing() {
    let prj = drawn_project();
    let (fs, manifest, store, loaded) = opened(&prj);
    let json = loaded.to_json();
    assert_eq!(graphics_of(&store).held(), 0, "the file is written one drawing at a time");
    assert!(Project::from_json(&json).unwrap() == prj, "the file holds every drawing");
    // The project goes on as that file: its drawings are loaded, so that the folder may go.
    assert_eq!(hold_drawings(&loaded, None).loaded, loaded.pages.len());
    drop(store);
    remove_folder(&fs, &manifest);
    assert!(loaded == prj);
}

#[test]
fn drawings_in_memory_saved_into_a_folder_go_on_disk_where_its_files_hold_them() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/bound/plant/Plant.oecproj");
    let source = ProjectFolderStore::create_in(&fs, &manifest, &prj).unwrap().graphics();
    let mut prj = prj;
    // A drawing edited after the save is not the file's: it stays in memory.
    let id = prj.new_id();
    prj.pages[2].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    let edited = prj.pages[2].clone();
    let shown = prj.pages[0].id;
    let keep = move |page: u64| page == shown;
    let bound = prj.bind_graphics(&source.binder(&keep));
    assert_eq!(bound, prj.pages.len() - 1);
    assert!(prj.pages[2].graphics_on_disk().is_none(), "the edit stays");
    assert!(prj.pages[0].graphics_if_loaded().is_some(), "the page shown stays loaded");
    assert!(prj.pages[1].graphics_if_loaded().is_none(), "the others leave memory");
    assert_eq!(source.loaded(), 0);
    let back = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    assert!(prj.pages[1] == back.pages[1] && prj.pages[2] == edited);
}

/// Review of PR 9: the drawings of the old folder that only an undo step holds (every page of
/// the project held in memory) are taken over by Save as too, not only those of the pages.
#[test]
fn save_as_takes_over_the_drawings_only_undo_steps_hold() {
    let prj = drawn_project();
    let (fs, manifest, store, loaded) = opened(&prj);
    let old = graphics_of(&store);
    // The undo step keeps the pages on disk; the project holds every drawing in memory.
    let undo = loaded.clone();
    let saved = Project::from_json(&loaded.to_json()).unwrap();
    assert!(saved.pages.iter().all(|pg| pg.graphics_on_disk().is_none()));
    let copy = PathBuf::from("/mem/drawn/held/Plant.oecproj");
    let new = ProjectFolderStore::create_in(&fs, &copy, &saved).unwrap().graphics();
    let adopted = new.adopt(&saved, Some(&old));
    assert_eq!(adopted.rebound, undo.pages.len(), "read from the new folder");
    drop(store);
    drop(old);
    remove_folder(&fs, &manifest);
    assert!(undo == prj, "the undo step keeps every drawing");
}

#[test]
fn save_as_oec_holds_the_drawings_only_undo_steps_hold() {
    let prj = drawn_project();
    let (fs, manifest, store, loaded) = opened(&prj);
    let old = graphics_of(&store);
    let undo = loaded.clone();
    let saved = Project::from_json(&loaded.to_json()).unwrap();
    assert_eq!(hold_drawings(&saved, Some(&old)).loaded, undo.pages.len());
    drop(store);
    drop(old);
    remove_folder(&fs, &manifest);
    assert!(undo == prj, "the undo step keeps every drawing");
}

/// `prj` written into a folder whose graphics file of the first page is then damaged (a bad
/// merge), and the folder opened again.
fn damaged(tag: &str) -> (Fs, PathBuf, Project) {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from(format!("/mem/{tag}/plant/Plant.oecproj"));
    ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    fs.write(&file(&manifest, prj.pages[0].id), b"{\"shapes\": [{\"id\": ").unwrap();
    let loaded = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    (fs, manifest, loaded)
}

/// Review of PR 9: every writer of a file that holds the whole project (`.oec`, an archive, the
/// packed project of autosave) fails on a drawing that cannot be read, never writes it empty.
#[test]
fn writers_of_the_whole_project_fail_on_a_drawing_that_cannot_be_read() {
    let (fs, manifest, loaded) = damaged("damaged-writers");
    let page = graphics::path(loaded.pages[0].id);
    assert!(loaded.checked_json().is_err_and(|e| e.contains(&page)), ".oec");
    assert_eq!(loaded.to_json(), "");
    let opts = crate::archive::ArchiveOptions { date: "2026-12-12".into(), ..Default::default() };
    assert!(crate::archive::archive_with(&loaded, &opts, Vec::new()).is_err_and(|e| e.contains(&page)), "an archive without a project");
    let packed = crate::archive::pack(&loaded);
    assert!(crate::archive::not_packed(&packed) && packed.contains(&page), "the packed project");
    assert!(ProjectFolder::open_in(&fs, &manifest).unwrap().archive_with(&loaded, &opts, Vec::new()).is_err(), "the archive of the folder");
    let readable = drawn_project();
    assert!(crate::archive::unpack(&crate::archive::pack(&readable)).unwrap() == readable);
    assert_eq!(readable.checked_json().unwrap(), readable.to_json());
}

/// Review of PR 9: a drawing only an undo step holds that the folder saved before cannot give
/// is reported by Save as (`Adopted::failed`), so that the old folder is kept.
#[test]
fn save_as_reports_a_drawing_of_an_undo_step_the_old_folder_cannot_give() {
    let (fs, manifest, loaded) = damaged("damaged-adopt");
    let old = ProjectFolder::open_in(&fs, &manifest).unwrap().graphics();
    // The undo step holds the damaged page on disk; the project a page drawn anew.
    let undo = loaded.clone();
    let mut saved = drawn_project();
    let id = saved.new_id();
    saved.pages[0].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    let copy = PathBuf::from("/mem/damaged-adopt/copy/Plant.oecproj");
    let new = ProjectFolderStore::create_in(&fs, &copy, &saved).unwrap().graphics();
    let adopted = new.adopt(&saved, Some(&old));
    assert_eq!(adopted.failed, 1, "{adopted:?}");
    assert!(undo.pages[0].graphics_failed().is_some());
    let held = hold_drawings(&undo, Some(&old));
    assert_eq!(held.failed, 1, "a file that holds the project reports it too");
}

/// Review of PR 9: a drawing rebound to the new folder by Save as leaves the list of the old
/// folder, which no longer counts or loads it.
#[test]
fn a_rebound_drawing_leaves_the_old_folder() {
    let prj = drawn_project();
    let (fs, _, store, loaded) = opened(&prj);
    let old = graphics_of(&store);
    let copy = PathBuf::from("/mem/drawn/rebound/Plant.oecproj");
    let new = ProjectFolderStore::create_in(&fs, &copy, &loaded).unwrap().graphics();
    let adopted = new.adopt(&loaded, None);
    assert_eq!(adopted.rebound, loaded.pages.len());
    assert!(old.cells().is_empty(), "the old folder lists none of them");
    loaded.pages[0].graphics();
    assert_eq!(old.held(), 0);
    let before = new.loaded();
    assert!(old.keep(loaded.pages[1].id));
    assert_eq!(new.loaded(), before, "the old folder loads none of them before it writes");
}

#[test]
fn a_folder_that_is_gone_gives_no_empty_drawing_until_it_is_back() {
    let prj = drawn_project();
    let (fs, manifest, _store, mut loaded) = opened(&prj);
    // The folder is moved, or its drive is gone: the file is not found, as a removed one.
    let dir = manifest.parent().unwrap();
    let (index, graphics_file) = (dir.join(INDEX_FILE), file(&manifest, prj.pages[0].id));
    let (kept_index, kept) = (fs.read(&index).unwrap(), fs.read(&graphics_file).unwrap());
    fs.remove_file(&index).unwrap();
    fs.remove_file(&graphics_file).unwrap();
    assert!(loaded.pages[0].graphics().is_empty() && loaded.pages[0].graphics_failed().is_some());
    assert!(loaded.checked_json().is_err(), "a save as into a file does not write the page empty");
    assert!(crate::archive::archive_with(&loaded, &Default::default(), Vec::new()).is_err(), "nor an archive");
    assert!(ProjectFolder::create_at_in(&fs, Path::new("/mem/drawn/copy/Plant.oecproj"), &loaded).is_err(), "nor another folder");
    // Back again: the page shown anew reads its file.
    fs.write(&index, &kept_index).unwrap();
    fs.write(&graphics_file, &kept).unwrap();
    let page = loaded.pages[0].id;
    assert!(loaded.retry_graphics(page));
    assert_eq!(loaded.pages[0].graphics(), prj.pages[0].graphics());
    assert!(!loaded.retry_graphics(page), "read: nothing to try again");
}

#[test]
fn a_graphics_file_with_a_field_of_a_newer_version_is_joined_with_its_page_or_refused() {
    let prj = drawn_project();
    let (fs, manifest, _store, loaded) = opened(&prj);
    let path = file(&manifest, prj.pages[0].id);
    let mut value: serde_json::Value = serde_json::from_slice(&fs.read(&path).unwrap()).unwrap();
    value["of_a_newer_version"] = serde_json::json!({ "a": 1 });
    fs.write(&path, &serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    // Changed after the open: read without the field, an edit would write the file without it.
    assert!(loaded.pages[0].graphics().is_empty());
    assert!(loaded.pages[0].graphics_failed().is_some_and(|e| e.contains(&graphics::path(prj.pages[0].id))));
    // The open takes the whole file into the page.
    let again = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    assert!(again.pages[0].graphics_on_disk().is_none());
    assert_eq!(again.pages[0].graphics(), prj.pages[0].graphics());
    assert!(again.pages[1..].iter().all(|pg| pg.graphics_on_disk().is_some()), "the other drawings stay on disk");
}

#[test]
fn a_fold_loads_no_drawing_and_writes_no_graphics_file() {
    use crate::changes::{ChangeSet, Input};
    let prj = drawn_project();
    let (fs, manifest, mut store, loaded) = opened(&prj);
    let mut edited = loaded.clone();
    edited.pages[1].name.push_str(" (edited)");
    let changes = store.touched(&loaded, &edited, &ChangeSet([Input::Page(edited.pages[1].id)].into())).unwrap();
    assert_eq!(changes.pages.keys().cloned().collect::<Vec<_>>(), [format!("pages/{}.json", edited.pages[1].id)]);
    assert!(changes.removed.is_empty(), "{:?}", changes.removed);
    store.commit_counted(&changes).unwrap();
    assert_eq!(graphics_of(&store).loaded(), 0);
    assert!(ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project == edited);
}

#[test]
fn a_patched_open_cache_keeps_the_drawings_on_disk() {
    let prj = drawn_project();
    let fs: Fs = fsys::MemoryFs::shared();
    let manifest = PathBuf::from("/mem/patched/plant/Plant.oecproj");
    let mut folder = ProjectFolder::create_at_in(&fs, &manifest, &prj).unwrap();
    folder.cache = super::super::CacheFor::Given(super::super::Context::new(b"secret", "build"));
    folder.open_project(true).unwrap();
    let page = manifest.parent().unwrap().join(format!("pages/{}.json", prj.pages[0].id));
    let text = String::from_utf8(fs.read(&page).unwrap()).unwrap().replacen("\"name\": \"", "\"name\": \"Renamed ", 1);
    fs.write(&page, text.as_bytes()).unwrap();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, super::super::Opened::Patched);
    assert!(loaded.project.pages.iter().all(|pg| pg.graphics_on_disk().is_some() && pg.graphics_if_loaded().is_none()));
    assert_eq!(folder.graphics().loaded(), 0);
    assert_eq!(loaded.project.pages[0].graphics(), prj.pages[0].graphics());
}

#[test]
fn the_copies_of_a_page_read_its_file_once_after_their_drawings_went() {
    let (_, _, store, mut loaded) = opened(&drawn_project());
    let source = graphics_of(&store);
    let of: Arc<dyn GraphicsSource> = source.clone();
    loaded.pages[0].graphics();
    let mut committed = loaded.clone();
    assert!(loaded.pages[0].unload_graphics(&of) && committed.pages[0].unload_graphics(&of));
    loaded.pages[0].graphics();
    assert!(committed.pages[0].graphics_if_loaded().is_some(), "they share the drawing again");
    assert_eq!(source.loaded(), 2);
}

#[test]
fn no_drawing_goes_while_a_step_of_a_fold_is_stopped() {
    let (_, _, mut store, loaded) = opened(&drawn_project());
    let source = graphics_of(&store);
    let of: Arc<dyn GraphicsSource> = source.clone();
    let mut shown = loaded.clone();
    shown.pages[0].graphics();
    source.set_stopped(true);
    assert!(!shown.pages[0].unload_graphics(&of), "its file may not be in place yet");
    // The next save finishes the step first.
    let mut edited = loaded.clone();
    edited.pages[1].name.push_str(" (edited)");
    commit(&mut store, &loaded, &edited);
    assert!(shown.pages[0].unload_graphics(&of));
}
