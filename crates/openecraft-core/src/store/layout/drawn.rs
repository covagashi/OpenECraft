//! The graphics of the pages of a project folder, loaded when a page is shown, edited or
//! exported (plan 3.27 / 3.3, section 6). An open from the files reads every graphics file for
//! its stamp and the IDs it holds ([`storage::graphics::summary`]); an open from the open cache
//! reads none: the cache keeps that of every file ([`cache::Drawn`], PR 11). Either keeps the
//! pages on disk (`Page::put_on_disk`); [`FolderGraphics`] reads a file when its page is loaded.
//!
//! - A file whose hash differs from the stamp of the open, or that is gone while its page file
//!   is there (git removed the drawing: no file is no drawing), was changed by another program:
//!   the page takes it, the file is noted ([`FolderGraphics::take_changed`]) and the save sees it
//!   as read. Its drawn IDs reach the counter of the project (`Project::share_drawn_ids`),
//!   whichever clone loads it.
//! - A file that cannot be read, or that is gone with its page or the whole folder (moved,
//!   a drive unplugged), marks the drawing failed: the page shows nothing drawn and its graphics
//!   file is never written ([`Page::graphics_stay`]). Showing the page again tries the file again
//!   ([`Page::retry_graphics`]).
//! - Before a save removes or writes over a graphics file, the pages on disk of that file that
//!   are still held (undo steps) are loaded ([`FolderGraphics::keep`]): an undo of the delete
//!   still has the drawing.
//! - One source per folder in the process, as the files seen ([`super::SEEN`]); a reopen
//!   puts the pages on disk with the same source. The read of a refresh of the open cache, held
//!   only while it writes, has a source of its own ([`ProjectFolder::refresh_cache`]).

use super::{cache, cannot_read, Key, ProjectFolder, DOCUMENTS, INDEX_FILE, SEEN};
use crate::fsys::Fs;
use crate::model::page_graphics::{DiskCell, Drawing, DrawnIds, GraphicsSource};
use crate::model::{Page, PageGraphics, Project};
use crate::storage::{self, graphics, stamps, Files, EMBEDDED};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// The graphics files of the pages of one folder.
pub struct FolderGraphics {
    fs: Fs,
    dir: PathBuf,
    key: Key,
    loads: AtomicUsize,
    /// How many drawings in memory were written as a graphics file to compare them ([`FolderGraphics::binder`]).
    compared: AtomicUsize,
    /// The cells of the pages on disk by the page whose file they read.
    cells: Mutex<BTreeMap<u64, Vec<Weak<DiskCell>>>>,
    changed: Mutex<Vec<String>>,
    /// A step of a fold stopped after its journal (`fold::Stopped::journaled`): the files seen
    /// are those it leaves, not those on the disk yet.
    stopped: AtomicBool,
    /// The embedded files the graphics file of a page names, by page, with the hash of the
    /// file: kept from the open for the open cache ([`FolderGraphics::drawings`]).
    embedded: Mutex<BTreeMap<u64, (String, BTreeSet<String>)>>,
    /// The drawn IDs of the files another program changed since the open, read by a load:
    /// shared with the projects of the pages on disk ([`Project::share_drawn_ids`]), whose
    /// counters pass them ([`Project::new_id`]).
    ///
    /// [`Project::share_drawn_ids`]: crate::model::Project::share_drawn_ids
    /// [`Project::new_id`]: crate::model::Project::new_id
    ids: DrawnIds,
}

impl std::fmt::Debug for FolderGraphics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FolderGraphics").field("dir", &self.dir).field("loaded", &self.loaded()).finish()
    }
}

/// The source of every folder opened in the process while a page on disk or a session holds
/// it: one that nothing holds goes with its file system at the next open.
static SOURCES: Mutex<BTreeMap<Key, Weak<FolderGraphics>>> = Mutex::new(BTreeMap::new());

impl ProjectFolder {
    /// The source of the graphics of the pages this folder keeps on disk.
    pub fn graphics(&self) -> Arc<FolderGraphics> {
        if let Some(own) = &self.graphics {
            return own.clone();
        }
        let key = self.key();
        let mut all = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|_, source| source.strong_count() > 0);
        if let Some(source) = all.get(&key).and_then(Weak::upgrade) {
            return source;
        }
        let source = self.new_graphics();
        all.insert(key, Arc::downgrade(&source));
        source
    }

    /// A source of the folder that no other open shares.
    pub(super) fn new_graphics(&self) -> Arc<FolderGraphics> {
        let (fs, dir, key) = (self.fs.clone(), self.dir().to_path_buf(), self.key());
        Arc::new(FolderGraphics { fs, dir, key, loads: AtomicUsize::new(0), compared: AtomicUsize::new(0), cells: Mutex::default(), changed: Mutex::default(), embedded: Mutex::default(), ids: DrawnIds::default(), stopped: AtomicBool::new(false) })
    }

    /// Puts the pages of `prj` whose graphics file is in `drawn` (by page: what the file
    /// holds, [`cache::Drawn`]) on disk.
    pub(super) fn put_on_disk(&self, prj: &mut crate::model::Project, drawn: &BTreeMap<u64, cache::Drawn>) {
        if drawn.is_empty() {
            return;
        }
        let source = self.graphics();
        {
            let mut embedded = source.embedded.lock().unwrap_or_else(|e| e.into_inner());
            for (page, record) in drawn {
                embedded.insert(*page, (record.hash.clone(), record.embedded.clone()));
            }
        }
        for pg in &mut prj.pages {
            if let Some(record) = drawn.get(&pg.id) {
                let source: Arc<dyn GraphicsSource> = source.clone();
                pg.put_on_disk(source, record.hash.clone(), record.summary.clone());
            }
        }
        // The highest drawn ID of a file (another program's drawing too) is known without a
        // load: the counter passes it, as `fix_next_id` does for a project read whole.
        prj.pass_ids(drawn.values().flat_map(|record| record.summary.ids.iter().copied()));
        // That of a file changed after the open, when its page is loaded.
        prj.share_drawn_ids(&source.ids);
    }
}

impl FolderGraphics {
    /// What the graphics files of the pages of `prj` hold, by page, for the open cache
    /// ([`cache::Files::drawings`], plan 3.27 PR 11), for the files of the stamps `stamps`: a page
    /// on disk of this source still holding the file the open read (loaded or not; an edit takes
    /// the drawing into the page) gives the record the open made of it, a damaged file's too,
    /// as the next open makes it again; another loaded page the file of its drawing; a page whose
    /// drawing is not that of its file (edited since, changed by another program) gives none,
    /// and the next open reads its file.
    pub(super) fn drawings(self: &Arc<Self>, prj: &crate::model::Project, stamps: &stamps::Table) -> BTreeMap<u64, cache::Drawn> {
        let embedded = self.embedded.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let own: Arc<dyn GraphicsSource> = self.clone();
        let mut out = BTreeMap::new();
        for pg in &prj.pages {
            let Some(stamp) = stamps.get(&graphics::path(pg.id)) else { continue };
            if let Some(cell) = pg.graphics_on_disk().filter(|cell| cell.page() == pg.id && cell.is_of(&own)) {
                let known = embedded.get(&pg.id).filter(|(hash, _)| *hash == stamp.hash && cell.file_hash() == stamp.hash);
                if let Some((hash, names)) = known {
                    let summary = pg.graphics_if_loaded().map_or_else(|| cell.summary().clone(), |g| g.summary());
                    out.insert(pg.id, cache::Drawn { hash: hash.clone(), summary, embedded: names.clone() });
                    continue;
                }
            }
            let Some(g) = pg.graphics_if_loaded() else { continue };
            let Ok(file) = storage::graphics_file(g) else { continue };
            if stamps::hash(&file) == stamp.hash {
                out.insert(pg.id, cache::Drawn { hash: stamp.hash.clone(), summary: g.summary(), embedded: storage::named_embedded(&file) });
            }
        }
        out
    }

    /// How many times a graphics file was read for a page (done-when 3 of plan 3.27).
    pub fn loaded(&self) -> usize {
        self.loads.load(Ordering::SeqCst)
    }

    /// How many drawings in memory [`FolderGraphics::binder`] compared with their graphics files.
    pub fn compared(&self) -> usize {
        self.compared.load(Ordering::SeqCst)
    }

    /// The graphics files another program changed since the open, found by loading their
    /// pages (by path in the folder); taken once.
    pub fn take_changed(&self) -> Vec<String> {
        std::mem::take(&mut *self.changed.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Loads the pages on disk of the graphics file of `page` that are still held, before the
    /// file is removed or written over. False when one of them cannot read it: a damaged file
    /// of a page still held (an undo of its delete) is not removed, so that it can be repaired.
    pub(super) fn keep(&self, page: u64) -> bool {
        let held: Vec<Arc<DiskCell>> = {
            let mut cells = self.cells.lock().unwrap_or_else(|e| e.into_inner());
            let list = cells.entry(page).or_default();
            list.retain(|cell| cell.strong_count() > 0);
            list.iter().filter_map(Weak::upgrade).collect()
        };
        let mut readable = true;
        for cell in held {
            cell.load();
            readable &= cell.failed().is_none();
        }
        readable
    }

    /// The cells of pages on disk of this folder that something holds and that hold their
    /// drawing loaded: what a whole-project reader (an export, an archive, Save as) must leave as
    /// it found (done-when of plan 3.27 PR 9).
    pub fn held(&self) -> usize {
        self.live().iter().filter(|cell| cell.is_loaded()).count()
    }

    fn live(&self) -> Vec<Arc<DiskCell>> {
        let mut cells = self.cells.lock().unwrap_or_else(|e| e.into_inner());
        cells.retain(|_, list| {
            list.retain(|cell| cell.strong_count() > 0);
            !list.is_empty()
        });
        cells.values().flatten().filter_map(Weak::upgrade).collect()
    }

    /// The hash of the graphics file of each page as this folder last read or wrote it.
    fn stamps(&self) -> BTreeMap<u64, String> {
        let Ok(all) = SEEN.lock() else { return BTreeMap::new() };
        let Some(seen) = all.get(&self.key) else { return BTreeMap::new() };
        let pages = format!("{}/", storage::PAGES);
        seen.stamps
            .range(pages.clone()..)
            .take_while(|(rel, _)| rel.starts_with(&pages))
            .filter_map(|(rel, stamp)| Some((rel.strip_prefix(&pages)?.strip_suffix(graphics::EXT)?.parse().ok()?, stamp.hash.clone())))
            .collect()
    }

    /// After `prj` was saved into this folder from another (Save as): every drawing on disk of
    /// the folders its pages were read from, in the pages, their undo steps and copies, is read
    /// from this folder's file from now on where that file holds it ([`DiskCell::rebind`]),
    /// without loading it when the hashes agree; one this folder does not hold (an older state
    /// kept for undo) is loaded, so that the folder it came from may go. `from`: the folder the
    /// project was saved to before, whose drawings undo steps may hold when no page does.
    pub fn adopt(self: &Arc<Self>, prj: &Project, from: Option<&Arc<FolderGraphics>>) -> Adopted {
        let me: Arc<dyn GraphicsSource> = self.clone();
        let others = sources_of(prj, from, Some(&me));
        let mut adopted = Adopted::default();
        if others.is_empty() {
            return adopted;
        }
        let stamps = self.stamps();
        for cell in others.iter().flat_map(|source| source.cells()) {
            if cell.is_of(&me) {
                continue;
            }
            if cell.failed().is_some() {
                adopted.failed += 1;
                continue;
            }
            let stamp = stamps.get(&cell.page()).cloned().unwrap_or_default();
            let holds = cell.file_hash() == stamp
                || (!cell.is_loaded() && !stamp.is_empty() && cell.read().ok().and_then(|(drawing, _)| storage::graphics_file(drawing.graphics()).ok()).is_some_and(|file| stamps::hash(&file) == stamp));
            if holds && cell.rebind(&me, &stamp) {
                adopted.rebound += 1;
            } else if !cell.is_loaded() {
                adopted.load(&cell);
            }
        }
        adopted
    }

    /// What [`Project::bind_graphics`] asks for a page whose drawing is in memory (edited, or of a
    /// project file) after a save into this folder: the graphics file of the page where it holds
    /// that drawing, loaded for the pages `keep` names.
    pub fn binder<'a>(self: &'a Arc<Self>, keep: &'a dyn Fn(u64) -> bool) -> impl Fn(&Page) -> Option<(Arc<dyn GraphicsSource>, String, bool)> + 'a {
        let stamps = self.stamps();
        move |pg: &Page| {
            let stamp = stamps.get(&pg.id)?;
            let graphics = pg.graphics_if_loaded()?;
            self.compared.fetch_add(1, Ordering::SeqCst);
            let file = storage::graphics_file(graphics).ok()?;
            let me: Arc<dyn GraphicsSource> = self.clone();
            (stamps::hash(&file) == *stamp).then(|| (me, stamp.clone(), keep(pg.id)))
        }
    }

    /// [`FolderGraphics::keep`] before the file `name` (in the store) is removed or written:
    /// for a graphics file. False: the file stays ([`FolderGraphics::keep`]).
    pub(super) fn before_change(&self, name: &str) -> bool {
        let page = graphics::page_file(name).and_then(|page| page.strip_prefix("pages/")?.strip_suffix(".json")?.parse().ok());
        page.is_none_or(|page| self.keep(page))
    }

    /// A step stopped after its journal was written (`true`), or was finished: meanwhile no
    /// loaded drawing is dropped ([`GraphicsSource::holds`]).
    pub(super) fn set_stopped(&self, stopped: bool) {
        self.stopped.store(stopped, Ordering::SeqCst);
    }

    /// Whether the folder has the page of the graphics file `rel`: that file alone is gone.
    fn has_page(&self, rel: &str) -> bool {
        self.fs.is_file(&self.dir.join(INDEX_FILE)) && graphics::page_file(rel).is_some_and(|page| self.fs.is_file(&self.dir.join(page)))
    }

    /// Notes what the folder now holds of `rel` (read by a load): the save takes it as read.
    fn seen(&self, rel: &str, content: Option<&[u8]>) {
        let Ok(mut all) = SEEN.lock() else { return };
        let Some(seen) = all.get_mut(&self.key) else { return };
        match content {
            Some(content) => {
                let path = self.dir.join(rel);
                if let Ok(stat) = self.fs.stat(&path) {
                    seen.insert(rel.to_string(), stamps::stamp(&*self.fs, &path, &stat, stamps::hash(content), None), content, None);
                }
            }
            None => seen.remove(rel),
        }
    }
}

impl GraphicsSource for FolderGraphics {
    fn load(&self, page: u64, hash: &str) -> Result<(Drawing, String), String> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        let rel = graphics::path(page);
        let path = self.dir.join(&rel);
        let content = match self.fs.read(&path) {
            Ok(content) => Some(content),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.has_page(&rel) => None,
            Err(e) => return Err(cannot_read(&path, &e)),
        };
        let now = content.as_deref().map(stamps::hash).unwrap_or_default();
        let drawing = match &content {
            None => Drawing::default(),
            Some(content) => {
                let mut embedded = Files::new();
                for named in storage::named_embedded(content) {
                    let name = &named[EMBEDDED.len()..];
                    if let Ok(bytes) = self.fs.read(&self.dir.join(DOCUMENTS).join(name)) {
                        embedded.insert(named.clone(), bytes);
                        if let Some(seen) = SEEN.lock().ok().as_mut().and_then(|all| all.get_mut(&self.key)) {
                            seen.name(format!("{DOCUMENTS}/{name}"));
                        }
                    }
                }
                storage::read_drawing(content, &embedded).map_err(|e| format!("{rel}: {e}"))?
            }
        };
        if now != hash {
            self.ids.pass(drawing.graphics().summary().ids);
            self.seen(&rel, content.as_deref());
            let mut changed = self.changed.lock().unwrap_or_else(|e| e.into_inner());
            if !changed.contains(&rel) {
                changed.push(rel);
            }
        }
        Ok((drawing, now))
    }

    fn file_hash(&self, g: PageGraphics<'_>) -> Option<String> {
        storage::graphics_file(g).ok().map(|file| stamps::hash(&file))
    }

    // The folder's record of the file: what it last read or wrote of it.
    fn holds(&self, page: u64, hash: &str) -> bool {
        if self.stopped.load(Ordering::SeqCst) {
            return false;
        }
        let Ok(all) = SEEN.lock() else { return true };
        let Some(seen) = all.get(&self.key) else { return true };
        match seen.stamps.get(&graphics::path(page)) {
            Some(stamp) => stamp.hash == hash,
            None => hash.is_empty(),
        }
    }

    fn register(&self, cell: Arc<DiskCell>) -> Arc<DiskCell> {
        let mut cells = self.cells.lock().unwrap_or_else(|e| e.into_inner());
        let list = cells.entry(cell.page()).or_default();
        list.retain(|cell| cell.strong_count() > 0);
        if list.iter().any(|known| std::ptr::eq(known.as_ptr(), Arc::as_ptr(&cell))) {
            return cell;
        }
        // A new cell (held by nothing else) takes one of the same file not loaded yet; a cell held
        // already (rebound after Save as) is listed as it is.
        let same = |held: &Arc<DiskCell>| !held.is_loaded() && held.file_hash() == cell.file_hash() && held.summary() == cell.summary();
        if Arc::strong_count(&cell) == 1 {
            if let Some(held) = list.iter().filter_map(Weak::upgrade).find(same) {
                return held;
            }
        }
        list.push(Arc::downgrade(&cell));
        cell
    }

    fn cells(&self) -> Vec<Arc<DiskCell>> {
        self.live()
    }

    fn forget(&self, cell: &DiskCell) {
        let mut cells = self.cells.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(list) = cells.get_mut(&cell.page()) {
            list.retain(|known| known.strong_count() > 0 && !std::ptr::eq(known.as_ptr(), cell));
        }
    }
}

/// What [`FolderGraphics::adopt`] did: drawings read from the new folder from now on, drawings
/// loaded because it does not hold them, and drawings (of undo steps) whose file in the folder
/// they came from could not be read: that folder still has to be kept for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Adopted {
    pub rebound: usize,
    pub loaded: usize,
    pub failed: usize,
}

impl Adopted {
    fn load(&mut self, cell: &DiskCell) {
        cell.load();
        if cell.failed().is_some() {
            self.failed += 1;
        } else {
            self.loaded += 1;
        }
    }
}

fn cell_source_is(a: &Arc<dyn GraphicsSource>, b: &Arc<dyn GraphicsSource>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// After `prj` was saved into a file that holds every drawing (`.oec`, `.oecp`, an archive):
/// the drawings of its pages on disk, and of their undo steps and copies, are loaded, so that
/// the folder they were read from may go; `from`: the folder the project was saved to before
/// ([`FolderGraphics::adopt`]). Returns how many were loaded and how many could not be read.
pub fn hold_drawings(prj: &Project, from: Option<&Arc<FolderGraphics>>) -> Adopted {
    let mut held = Adopted::default();
    for source in sources_of(prj, from, None) {
        for cell in source.cells() {
            if cell.is_loaded() {
                held.failed += usize::from(cell.failed().is_some());
            } else {
                held.load(&cell);
            }
        }
    }
    // A source that keeps no list of its cells: the pages' own.
    for cell in prj.pages.iter().filter_map(Page::graphics_on_disk).filter(|cell| !cell.is_loaded()) {
        held.load(cell);
    }
    held
}

/// The sources of the drawings on disk of the pages of `prj` and `from`, but `but`.
fn sources_of(prj: &Project, from: Option<&Arc<FolderGraphics>>, but: Option<&Arc<dyn GraphicsSource>>) -> Vec<Arc<dyn GraphicsSource>> {
    let mut sources: Vec<Arc<dyn GraphicsSource>> = Vec::new();
    let from: Option<Arc<dyn GraphicsSource>> = from.cloned().map(|f| f as _);
    for source in from.into_iter().chain(prj.pages.iter().filter_map(Page::graphics_on_disk).map(DiskCell::source)) {
        if but.is_none_or(|but| !cell_source_is(but, &source)) && !sources.iter().any(|known| cell_source_is(known, &source)) {
            sources.push(source);
        }
    }
    sources
}

/// The page files whose graphics file can stay on disk: the page file holds the engineering
/// only (`storage::graphics::engineering_only`), so its fields come from the graphics file
/// alone, which holds no others (`storage::graphics::unknown_fields`). Takes those graphics files out of `files` (by page: path and content).
pub(super) fn take_apart(files: &mut Files) -> BTreeMap<u64, Vec<u8>> {
    let candidates: Vec<(String, String)> = files.keys().filter_map(|name| Some((name.clone(), graphics::page_file(name)?))).collect();
    let mut apart = BTreeMap::new();
    for (name, page) in candidates {
        let Some(id) = files.get(&page).and_then(|content| graphics::engineering_only(content)) else { continue };
        if graphics::path(id) == name && !files.get(&name).is_some_and(|content| graphics::unknown_fields(content)) {
            if let Some(content) = files.remove(&name) {
                apart.insert(id, content);
            }
        }
    }
    apart
}

/// Whether `pg` keeps its graphics file of `source` as it is (no load needed for a save).
pub(super) fn stays(pg: &Page, source: &Arc<dyn GraphicsSource>) -> bool {
    crate::model::page_graphics::graphics_left_on(source, || pg.graphics_stay())
}

#[cfg(test)]
mod tests;
