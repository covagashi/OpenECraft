//! The graphics of the pages of a project folder, loaded when a page is shown, edited or
//! exported (plan 3.27 / 3.3, section 6). An open from the files reads every graphics file for
//! its stamp and the IDs it holds ([`storage::graphics::summary`]); an open from the open cache
//! reads none: the cache keeps that of every file ([`cache::Drawn`], PR 11). Either keeps the
//! pages on disk (`Page::put_on_disk`); [`FolderGraphics`] reads a file when its page is loaded.
//!
//! - A file whose hash differs from the stamp of the open, or that is gone (git removed the
//!   drawing: no file is no drawing), was changed by another program: the page takes it, the
//!   file is noted ([`FolderGraphics::take_changed`]) and the save sees it as read. Its drawn
//!   IDs reach the counter of the project (`Project::share_drawn_ids`), whichever clone loads it.
//! - A file that exists and cannot be read marks the drawing failed: the page shows nothing
//!   drawn and its graphics file is never written ([`Page::graphics_stay`]).
//! - Before a save removes or writes over a graphics file, the pages on disk of that file that
//!   are still held (undo steps) are loaded ([`FolderGraphics::keep`]): an undo of the delete
//!   still has the drawing.
//! - One source per folder in the process, as the files seen ([`super::SEEN`]); a reopen
//!   puts the pages on disk with the same source. The read of a refresh of the open cache, held
//!   only while it writes, has a source of its own ([`ProjectFolder::refresh_cache`]).

use super::{cache, cannot_read, Key, ProjectFolder, DOCUMENTS, SEEN};
use crate::fsys::Fs;
use crate::model::page_graphics::{DiskCell, Drawing, DrawnIds, GraphicsSource};
use crate::model::{Page, PageGraphics};
use crate::storage::{self, graphics, stamps, Files, EMBEDDED};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// The graphics files of the pages of one folder.
pub struct FolderGraphics {
    fs: Fs,
    dir: PathBuf,
    key: Key,
    loads: AtomicUsize,
    /// The cells of the pages on disk by the page whose file they read.
    cells: Mutex<BTreeMap<u64, Vec<Weak<DiskCell>>>>,
    changed: Mutex<Vec<String>>,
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
        Arc::new(FolderGraphics { fs, dir, key, loads: AtomicUsize::new(0), cells: Mutex::default(), changed: Mutex::default(), embedded: Mutex::default(), ids: DrawnIds::default() })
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

    /// [`FolderGraphics::keep`] before the file `name` (in the store) is removed or written:
    /// for a graphics file. False: the file stays ([`FolderGraphics::keep`]).
    pub(super) fn before_change(&self, name: &str) -> bool {
        let page = graphics::page_file(name).and_then(|page| page.strip_prefix("pages/")?.strip_suffix(".json")?.parse().ok());
        page.is_none_or(|page| self.keep(page))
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
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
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
        let Ok(all) = SEEN.lock() else { return true };
        let Some(seen) = all.get(&self.key) else { return true };
        match seen.stamps.get(&graphics::path(page)) {
            Some(stamp) => stamp.hash == hash,
            None => hash.is_empty(),
        }
    }

    fn register(&self, cell: &Arc<DiskCell>) {
        let mut cells = self.cells.lock().unwrap_or_else(|e| e.into_inner());
        let list = cells.entry(cell.page()).or_default();
        list.retain(|cell| cell.strong_count() > 0);
        list.push(Arc::downgrade(cell));
    }
}

/// The page files whose graphics file can stay on disk: the page file holds the engineering
/// only (`storage::graphics::engineering_only`), so its fields come from the graphics file
/// alone. Takes those graphics files out of `files` (by page: path and content).
pub(super) fn take_apart(files: &mut Files) -> BTreeMap<u64, Vec<u8>> {
    let candidates: Vec<(String, String)> = files.keys().filter_map(|name| Some((name.clone(), graphics::page_file(name)?))).collect();
    let mut apart = BTreeMap::new();
    for (name, page) in candidates {
        let Some(id) = files.get(&page).and_then(|content| graphics::engineering_only(content)) else { continue };
        if graphics::path(id) == name {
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
