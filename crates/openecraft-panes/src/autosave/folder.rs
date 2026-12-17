//! The autosaved project of the browser as a project folder (`.oecproj`) on the private
//! file system of the page's origin (OPFS; roadmap 3.30 slice 3, the browser part of
//! 3.14, `docs/roadmap/plans/3-30-opfs.md`) instead of one packed value in IndexedDB: a save
//! writes only the files that changed, as one step (`store::fold`): a page closed in the middle
//! leaves the project of before or the one saved. The folder lives in a [`MirrorFs`] whose changes
//! the worker of the page (`opfs.js`, `openecraft_ui::io::OpfsWorker`) makes on the disk;
//! it is read into the mirror before the store opens it, under the Web Lock of the folder.
//! No browser code: the worker is a [`Worker`], which the tests replace by a disk in memory.

use openecraft_core::fsys::mirror::MirrorFs;
use openecraft_core::fsys::{FileSystem, Fs};
use openecraft_core::model::Project;
use openecraft_core::store::{ProjectFolderStore, ProjectStore};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folder of the autosaved project and its manifest, as the worker spells paths.
pub const DIR: &str = "/openecraft/autosave";
pub const MANIFEST: &str = "/openecraft/autosave/autosave.oecproj";
/// The index of the project, which a save writes last: a folder without it holds no project
/// (the page was closed during its first save).
const INDEX: &str = "/openecraft/autosave/project.json";

/// How long the lock is waited for before the autosave stays in IndexedDB (`opfs.js` itself
/// answers within two seconds): a worker that never answers must not keep the project from
/// being saved.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(15);
/// How long the load of the folder is waited for: a large project, read after the batches
/// of other tabs (the lock `openecraft-opfs-io`), takes longer than the lock.
const LOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What [`Folder`] needs of the worker of the private file system
/// (`openecraft_ui::io::OpfsWorker`).
pub trait Worker {
    /// Hands the changes of `mirror` since the last call to the worker.
    fn send(&self, mirror: &MirrorFs);
    /// Passes the answers of the worker to `mirror`; the folders loaded since.
    fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)>;
    /// Asks for `folder` (made if missing) as the disk holds it.
    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()>;
    /// Asks for the Web Lock of `folder`.
    fn lock(&self, folder: &Path) -> std::io::Result<()>;
    /// Lets the Web Lock of `folder` go.
    fn unlock(&self, folder: &Path);
    /// Whether the page got the lock (false: another tab holds it); none until answered.
    fn held(&self, folder: &Path) -> Option<bool>;
    /// Why the worker stopped.
    fn stopped(&self) -> Option<String>;
}

impl Worker for openecraft_ui::io::OpfsWorker {
    fn send(&self, mirror: &MirrorFs) {
        openecraft_ui::io::OpfsWorker::send(self, mirror);
    }

    fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        openecraft_ui::io::OpfsWorker::poll(self, mirror)
    }

    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()> {
        openecraft_ui::io::OpfsWorker::load(self, mirror, folder)
    }

    fn lock(&self, folder: &Path) -> std::io::Result<()> {
        openecraft_ui::io::OpfsWorker::lock(self, folder)
    }

    fn unlock(&self, folder: &Path) {
        openecraft_ui::io::OpfsWorker::unlock(self, folder);
    }

    fn held(&self, folder: &Path) -> Option<bool> {
        openecraft_ui::io::OpfsWorker::held(self, folder)
    }

    fn stopped(&self) -> Option<String> {
        openecraft_ui::io::OpfsWorker::stopped(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    /// The lock of the folder is asked for.
    Locking,
    /// The folder is read into the mirror; `held`: with its lock (false: only to read it).
    Loading { held: bool },
    /// The folder is in the mirror: saves go there.
    Open,
    /// Another tab holds the folder: this one reads its project (`loaded`) and keeps the
    /// autosave of IndexedDB.
    Elsewhere { loaded: bool },
    /// The folder could not be read or written: the autosave of IndexedDB again.
    Failed(String),
}

/// The project folder of the autosave on the private file system.
pub struct Folder {
    mirror: Arc<MirrorFs>,
    worker: Box<dyn Worker>,
    state: State,
    /// The last change of the mirror the last save logged: written once the worker
    /// confirmed it.
    saved: Option<u64>,
    /// When the lock, then the load was asked for, by the clock of the page.
    asked: std::time::SystemTime,
    /// The project the folder holds as the store read or wrote it last, with the id of the
    /// mirror then: a save writes what changed since; after a load (which gives the mirror a
    /// new id) it reads the folder first.
    held: std::cell::RefCell<Option<(u64, Project)>>,
}

/// Makes the folder of `store`, which holds `before`, hold `prj`: the changes as one step, then
/// the embedded files `prj` no longer names go.
fn replace(store: &mut ProjectFolderStore, before: &Project, prj: &Project) -> Result<(), String> {
    let stale = store.pages_stale(before)?;
    let changes = store.changes(Some(before), prj, stale)?;
    if changes.is_empty() {
        return Ok(());
    }
    store.commit(&changes)?;
    if store.meta().files > 0 {
        store.save(prj)?;
    }
    Ok(())
}

/// Whether the folder of the autosave on `fs` holds a project.
fn holds_project(fs: &dyn FileSystem) -> bool {
    fs.is_file(Path::new(MANIFEST)) && fs.is_file(Path::new(INDEX))
}

/// Removes what is in the folder `dir`.
fn clear(fs: &dyn FileSystem, dir: &Path) -> std::io::Result<()> {
    for entry in fs.list(dir)? {
        if entry.stat.is_dir {
            clear(fs, &entry.path)?;
            fs.remove_dir(&entry.path)?;
        } else {
            fs.remove_file(&entry.path)?;
        }
    }
    Ok(())
}

impl Folder {
    /// The folder of the page, on the worker `opfs.js` beside it: none on the desktop,
    /// which keeps its autosave in files, and where the worker cannot start.
    pub fn start(ctx: &egui::Context) -> Option<Folder> {
        let worker = openecraft_ui::io::OpfsWorker::start(ctx)?;
        // The page draws the nonce and gives the time: std has neither in the browser.
        let mirror = MirrorFs::new(openecraft_ui::io::random()).with_clock(openecraft_ui::io::unix_millis);
        Some(Folder::with_worker(Arc::new(mirror), Box::new(worker)))
    }

    /// The folder on `mirror` with `worker`, which is asked for its lock.
    pub fn with_worker(mirror: Arc<MirrorFs>, worker: Box<dyn Worker>) -> Folder {
        let state = match worker.lock(Path::new(DIR)) {
            Ok(()) => State::Locking,
            Err(e) => State::Failed(e.to_string()),
        };
        let asked = mirror.now();
        Folder { mirror, worker, state, saved: None, asked, held: std::cell::RefCell::new(None) }
    }

    /// The folder is given up: the autosave goes back to IndexedDB, and the lock, if this
    /// page holds it, goes to another tab.
    fn fail(&mut self, why: String) {
        if matches!(self.state, State::Open | State::Loading { held: true }) {
            self.worker.unlock(Path::new(DIR));
        }
        self.state = State::Failed(why);
    }

    /// Asks for the folder as the disk holds it (`held`: with its lock).
    fn load(&mut self, held: bool) {
        self.asked = self.mirror.now();
        match self.worker.load(&self.mirror, Path::new(DIR)) {
            Ok(()) => self.state = State::Loading { held },
            Err(e) if held => self.fail(e.to_string()),
            Err(_) => self.state = State::Elsewhere { loaded: false },
        }
    }

    /// Hands the changes to the worker and takes its answers: the lock, the folder read,
    /// the changes made. Called every frame.
    pub fn pump(&mut self) {
        if let Some(why) = self.worker.stopped().filter(|_| matches!(self.state, State::Locking | State::Loading { .. } | State::Open)) {
            self.fail(why);
        }
        // A worker that never answers must not keep the project from being saved; a load
        // (a large project, a batch of another tab before it) is given longer than the lock.
        let wait = if matches!(self.state, State::Locking) { LOCK_WAIT } else { LOAD_WAIT };
        if !self.decided() && self.mirror.now().duration_since(self.asked).is_ok_and(|waited| waited > wait) {
            self.fail("the worker of the private file system does not answer".into());
        }
        match self.state {
            State::Locking => {
                if let Some(held) = self.worker.held(Path::new(DIR)) {
                    self.load(held);
                }
            }
            State::Loading { held } => {
                for (path, loaded) in self.worker.poll(&self.mirror) {
                    if path == Path::new(DIR) {
                        match (loaded, held) {
                            (Ok(()), true) => self.state = State::Open,
                            (Ok(()), false) => self.state = State::Elsewhere { loaded: true },
                            (Err(e), true) => self.fail(e.to_string()),
                            (Err(_), false) => self.state = State::Elsewhere { loaded: false },
                        }
                    }
                }
            }
            State::Open => {
                self.worker.send(&self.mirror);
                self.worker.poll(&self.mirror);
                if let Some(why) = self.mirror.failure() {
                    self.fail(why);
                }
            }
            State::Elsewhere { .. } | State::Failed(_) => {}
        }
    }

    /// The lock and the load were answered: the folder is open or will not be.
    pub fn decided(&self) -> bool {
        !matches!(self.state, State::Locking | State::Loading { .. })
    }

    /// The folder is in the mirror and takes the saves.
    pub fn is_open(&self) -> bool {
        self.state == State::Open
    }

    /// The folder is in the mirror, with its lock or without: whether it holds a project is known.
    pub fn read(&self) -> bool {
        self.is_open() || self.state == State::Elsewhere { loaded: true }
    }

    /// Why the folder could not be read or written.
    pub fn failure(&self) -> Option<String> {
        match &self.state {
            State::Failed(why) => Some(why.clone()),
            _ => None,
        }
    }

    fn fs(&self) -> Fs {
        self.mirror.clone()
    }

    /// The project the folder holds, also read by a tab without its lock; none while it is
    /// not read or holds none yet.
    pub fn project(&self) -> Option<Result<Project, String>> {
        let fs = self.fs();
        let read = (self.read() && holds_project(&*fs)).then(|| ProjectFolderStore::open_in(&fs, Path::new(MANIFEST)).and_then(|store| store.without_copies().load()).map(|loaded| loaded.project))?;
        if let Ok(prj) = &read {
            self.held.replace(Some((self.mirror.id(), prj.clone())));
        }
        Some(read)
    }

    /// Writes `prj` into the folder (the files that differ) and hands the changes to the
    /// worker. A folder that fails is not written again: the autosave goes back to
    /// IndexedDB, also for this save when the worker refused it at once (it stopped).
    pub fn save(&mut self, prj: &Project) -> Result<(), String> {
        if !self.is_open() {
            return Err(self.failure().unwrap_or_else(|| "another tab holds the folder".into()));
        }
        let (fs, manifest) = (self.fs(), Path::new(MANIFEST));
        let mut prj = prj.clone();
        prj.sync_device_ids();
        let held = self.held.take().filter(|(id, _)| *id == self.mirror.id()).map(|(_, held)| held);
        let written = if holds_project(&*fs) {
            ProjectFolderStore::open_in(&fs, manifest).and_then(|store| {
                let mut store = store.without_copies();
                let before = match held {
                    Some(held) => held,
                    None => store.load_to_save()?.project,
                };
                replace(&mut store, &before, &prj)
            })
        } else {
            let cleared = if fs.is_dir(Path::new(DIR)) { clear(&*fs, Path::new(DIR)) } else { Ok(()) };
            cleared.map_err(|e| e.to_string()).and_then(|()| ProjectFolderStore::create_in(&fs, manifest, &prj)).and_then(|store| store.without_copies().save(&prj).map(|_| ()))
        };
        if let Err(e) = written {
            self.fail(e.clone());
            return Err(e);
        }
        self.saved = Some(self.mirror.logged());
        self.held.replace(Some((self.mirror.id(), prj)));
        self.pump();
        match self.failure() {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// The worker made the changes of the last save.
    pub fn written(&self) -> bool {
        self.saved.is_some_and(|last| self.mirror.confirmed() >= last)
    }
}

#[cfg(test)]
pub(crate) mod disk;

#[cfg(test)]
mod tests;
