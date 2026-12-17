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
