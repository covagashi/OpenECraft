//! The graphics of the pages of a project folder, loaded when a page is shown, edited or
//! exported (plan 3.27 / 3.3, section 6). The open reads every graphics file for its stamp
//! and the IDs it holds ([`storage::graphics::summary`]) and keeps the pages on disk
//! (`Page::put_on_disk`); [`FolderGraphics`] reads a file again when its page is loaded.
//!
//! - A file whose hash differs from the stamp of the open, or that is gone while its page file
//!   is there (git removed the drawing: no file is no drawing), was changed by another program:
//!   the page takes it, the file is noted ([`FolderGraphics::take_changed`]) and the save sees it
//!   as read.
//! - A file that cannot be read, or that is gone with its page or the whole folder (moved,
//!   a drive unplugged), marks the drawing failed: the page shows nothing drawn and its graphics
//!   file is never written ([`Page::graphics_stay`]). Showing the page again tries the file again
//!   ([`Page::retry_graphics`]).
//! - Before a save removes or writes over a graphics file, the pages on disk of that file that
//!   are still held (undo steps) are loaded ([`FolderGraphics::keep`]): an undo of the delete
//!   still has the drawing.
//! - One source per folder in the process, as the files seen ([`super::SEEN`]); a reopen
//!   puts the pages on disk with the same source.

use super::{cannot_read, Key, ProjectFolder, DOCUMENTS, INDEX_FILE, SEEN};
use crate::fsys::Fs;
use crate::model::page_graphics::{DiskCell, Drawing, GraphicsSource, Summary};
use crate::model::{Page, PageGraphics};
use crate::storage::{self, graphics, stamps, Files, EMBEDDED};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    /// A step of a fold stopped after its journal (`fold::Stopped::journaled`): the files seen
    /// are those it leaves, not those on the disk yet.
    stopped: AtomicBool,
}

/// The source of every folder opened in the process while a page on disk or a session holds
/// it: one that nothing holds goes with its file system at the next open.
static SOURCES: Mutex<BTreeMap<Key, Weak<FolderGraphics>>> = Mutex::new(BTreeMap::new());

impl ProjectFolder {
    /// The source of the graphics of the pages this folder keeps on disk.
    pub fn graphics(&self) -> Arc<FolderGraphics> {
        let key = self.key();
        let mut all = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|_, source| source.strong_count() > 0);
        if let Some(source) = all.get(&key).and_then(Weak::upgrade) {
            return source;
        }
        let source = Arc::new(FolderGraphics { fs: self.fs.clone(), dir: self.dir().to_path_buf(), key: key.clone(), loads: AtomicUsize::new(0), cells: Mutex::default(), changed: Mutex::default(), stopped: AtomicBool::new(false) });
        all.insert(key, Arc::downgrade(&source));
        source
    }

    /// Puts the pages of `prj` whose graphics file is in `drawn` (by page: the hash of the file
    /// and the file, for its summary) on disk.
    pub(super) fn put_on_disk(&self, prj: &mut crate::model::Project, drawn: &BTreeMap<u64, (String, Vec<u8>)>) {
        if drawn.is_empty() {
            return;
        }
        let source = self.graphics();
        let summaries = crate::parallel::par_map(&drawn.iter().collect::<Vec<_>>(), |(_, (_, content))| graphics::summary(content).unwrap_or_else(|_| Summary::unread()));
        let summaries: BTreeMap<u64, _> = drawn.keys().copied().zip(summaries).collect();
        for pg in &mut prj.pages {
            if let (Some((hash, _)), Some(summary)) = (drawn.get(&pg.id), summaries.get(&pg.id)) {
                let source: Arc<dyn GraphicsSource> = source.clone();
                pg.put_on_disk(source, hash.clone(), summary.clone());
            }
        }
    }
}

impl FolderGraphics {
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
        let same = |held: &Arc<DiskCell>| !held.is_loaded() && held.file_hash() == cell.file_hash() && held.summary() == cell.summary();
        if let Some(held) = list.iter().filter_map(Weak::upgrade).find(same) {
            return held;
        }
        list.push(Arc::downgrade(&cell));
        cell
    }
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
