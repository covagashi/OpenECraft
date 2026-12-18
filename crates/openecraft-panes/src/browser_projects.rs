//! The project folders the web editor keeps on the browser's private file system (OPFS;
//! roadmap 3.30 slice 3, `docs/roadmap/plans/3-30-opfs.md`): File › Open of a project folder
//! (`.oecproj`) copies the folder the browser hands over into OPFS and opens it there, so that
//! the session saves it per operation and journals it on the mirror of its folder
//! (`Session::replace_in`); the list of the folders kept is read at the start for File › Open
//! to open them again. Each opened folder has a mirror and a worker of its own, and the Web
//! Lock of the folder: a tab without the lock (another tab edits it) opens it read-only. No
//! browser code: the workers are [`Worker`]s, which the tests replace by a disk in memory.

use crate::autosave::folder::Worker;
use openecraft_core::fsys::mirror::MirrorFs;
use openecraft_core::fsys::{FileSystem, Fs};
use openecraft_core::model::Project;
use openecraft_core::store::{layout, ProjectFolderStore, ProjectStore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The folder of the project folders kept, as the worker spells paths.
pub const ROOT: &str = "/openecraft/projects";
/// The folder of the list: a file per project kept, so that two tabs that each keep a
/// project never write the same file.
pub const LIST: &str = "/openecraft/kept";

/// How long the lock and the load of a folder are waited for (as for the autosave folder).
const LOCK_WAIT: Duration = Duration::from_secs(15);
const LOAD_WAIT: Duration = Duration::from_secs(5 * 60);

/// The files of a folder the browser handed over: each path in the folder with its content.
pub type Files = Vec<(String, Vec<u8>)>;

/// A worker of the private file system and the mirror it makes the changes of.
pub type Started = (Arc<MirrorFs>, Box<dyn Worker>);

/// Starts a worker with a mirror of its own; none where there is no private file system.
pub type Starter = Box<dyn FnMut() -> Option<Started>>;

/// A project folder kept on the private file system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The name of the project folder as it was picked.
    pub name: String,
    /// The manifest of the copy, as the worker spells paths.
    pub manifest: String,
    /// When it was copied in, in milliseconds since 1970 by the page's clock.
    pub kept: u64,
}

/// A project folder read into its mirror.
pub struct Opened {
    pub project: Project,
    /// The manifest of the folder on `fs`.
    pub manifest: PathBuf,
    /// The mirror of the folder: the session opens, saves and journals it there.
    pub fs: Fs,
    /// Another tab holds the folder's lock: shown, not saved.
    pub read_only: bool,
    /// The mark of the changes of the folder in the mirror ([`FileSystem::barrier`]) its worker may
    /// not have made yet (the files of a copy, the changes of the folder open before): the folder
    /// is on the disk once the worker confirmed them (`Session::await_disk`).
    pub written: Option<u64>,
}

/// The line of the list of a folder copied in, written once the folder is on the disk: a
/// folder listed is always whole.
struct Listing {
    file: PathBuf,
    json: Vec<u8>,
    /// The mirror of the folder and the mark of its copy.
    fs: Fs,
    mark: u64,
}

/// A kept folder to be removed: locked and loaded, then emptied in its mirror.
struct Removal {
    name: String,
    folder: Folder,
    /// Its files were removed in the mirror; the worker follows.
    made: bool,
}

/// How an opening ended.
pub enum Event {
    Opened(Box<Opened>),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Locking,
    Loading { held: bool },
    /// The folder is in the mirror; open, or read without its lock.
    Ready { held: bool },
    Failed,
}

/// A folder on its own mirror and worker: locked, then loaded.
struct Folder {
    mirror: Arc<MirrorFs>,
    worker: Box<dyn Worker>,
    dir: PathBuf,
    stage: Stage,
    asked: SystemTime,
    /// Why the lock or the load could not even be asked for, to be told once.
    refused: Option<String>,
    /// The folder's lock was asked for: without it the folder is another tab's, and nothing of
    /// its mirror is handed to the worker.
    locked: bool,
}

impl Folder {
    fn start((mirror, worker): Started, dir: PathBuf, lock: bool) -> Folder {
        let asked = mirror.now();
        let mut folder = Folder { mirror, worker, dir, stage: Stage::Locking, asked, refused: None, locked: lock };
        if !lock {
            folder.load(false);
        } else if let Err(e) = folder.worker.lock(&folder.dir) {
            folder.stage = Stage::Failed;
            folder.refused = Some(e.to_string());
        }
        folder
    }

    fn load(&mut self, held: bool) {
        self.asked = self.mirror.now();
        // A load reads the folder as of the changes handed out: all of them.
        self.worker.send(&self.mirror);
        match self.worker.load(&self.mirror, &self.dir) {
            Ok(()) => self.stage = Stage::Loading { held },
            Err(e) => {
                if held {
                    self.worker.unlock(&self.dir);
                }
                self.stage = Stage::Failed;
                self.refused = Some(e.to_string());
            }
        }
    }

    /// Takes the worker's answers; the folder's load once it came (or the reason it failed).
    fn pump(&mut self) -> Option<Result<bool, String>> {
        if let Some(why) = self.refused.take() {
            return Some(Err(why));
        }
        if let Some(why) = self.worker.stopped().filter(|_| self.stage != Stage::Failed) {
            return Some(self.fail(why));
        }
        let wait = if self.stage == Stage::Locking { LOCK_WAIT } else { LOAD_WAIT };
        let waiting = matches!(self.stage, Stage::Locking | Stage::Loading { .. });
        if waiting && self.mirror.now().duration_since(self.asked).is_ok_and(|waited| waited > wait) {
            return Some(self.fail("the worker of the private file system does not answer".into()));
        }
        match self.stage {
            Stage::Locking => {
                let held = self.worker.held(&self.dir)?;
                self.load(held);
                self.refused.take().map(Err)
            }
            Stage::Loading { held } => {
                let loaded = self.worker.poll(&self.mirror).into_iter().find(|(path, _)| *path == self.dir)?.1;
                Some(match loaded {
                    Ok(()) => {
                        self.stage = Stage::Ready { held };
                        Ok(held)
                    }
                    Err(e) => self.fail(e.to_string()),
                })
            }
            Stage::Ready { .. } | Stage::Failed => None,
        }
    }

    fn fail(&mut self, why: String) -> Result<bool, String> {
        if matches!(self.stage, Stage::Loading { held: true } | Stage::Ready { held: true }) {
            self.worker.unlock(&self.dir);
        }
        self.stage = Stage::Failed;
        Err(why)
    }

    /// The folder takes writes: it needs no lock (the list), or this tab holds it.
    fn writes(&self) -> bool {
        !self.locked || matches!(self.stage, Stage::Loading { held: true } | Stage::Ready { held: true })
    }

    /// The changes the worker has not confirmed yet: none, or why they never reach the disk.
    fn unconfirmed(&self) -> Result<bool, String> {
        match self.mirror.durable(self.mirror.logged()) {
            Ok(true) => Ok(false),
            Ok(false) => self.worker.stopped().map_or(Ok(true), Err),
            Err(e) => Err(openecraft_i18n::io_error(&e)),
        }
    }

    /// Hands the changes to the worker (those of a folder this tab may write) and takes its answers.
    fn sync(&self) {
        if self.writes() {
            self.worker.send(&self.mirror);
        }
        self.worker.poll(&self.mirror);
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        self.sync();
        if matches!(self.stage, Stage::Loading { held: true } | Stage::Ready { held: true }) {
            self.worker.unlock(&self.dir);
        }
    }
}

/// An opening under way: the folder and, for a copy, the files to write into it.
struct Opening {
    folder: Folder,
    manifest: PathBuf,
    copy: Option<(String, Files)>,
}

/// The project folders of the page on the private file system.
pub struct BrowserProjects {
    start: Starter,
    /// The folder of the list, read without a lock (every tab writes files of its own).
    list: Option<Folder>,
    opening: Option<Opening>,
    /// The folder of the project open in the session, synced every frame.
    open: Option<Folder>,
    /// The open folder asked for again (its manifest): read from its mirror under the lock
    /// this tab holds, not locked anew.
    again: Option<PathBuf>,
    /// Folders closed while their worker had not made all their changes: kept, with their lock,
    /// until it did.
    closing: Vec<Folder>,
    /// Why changes of folders closed never reached the disk, to be told once.
    failures: Vec<String>,
    /// The lines of the list of folders copied in, waiting for their folder to be on the disk.
    listing: Vec<Listing>,
    /// The folders being removed ([`BrowserProjects::remove`]).
    removing: Vec<Removal>,
    /// The list was asked for once more after it could not be read.
    relisted: bool,
}

impl BrowserProjects {
    /// The projects of the page on the worker `opfs.js` beside it: none on the desktop, which
    /// opens project folders where they are.
    pub fn start(ctx: &egui::Context) -> Option<BrowserProjects> {
        let ctx = ctx.clone();
        BrowserProjects::with_workers(Box::new(move || {
            let worker = openecraft_ui::io::OpfsWorker::start(&ctx)?;
            // The page draws the nonce and gives the time: std has neither in the browser.
            let mirror = MirrorFs::new(openecraft_ui::io::random()).with_clock(openecraft_ui::io::unix_millis);
            Some((Arc::new(mirror), Box::new(worker) as Box<dyn Worker>))
        }))
    }

    /// The projects with the workers `start` gives; the list is asked for at once.
    pub fn with_workers(mut start: Starter) -> Option<BrowserProjects> {
        let list = Folder::start(start()?, PathBuf::from(LIST), false);
        Some(BrowserProjects { start, list: Some(list), opening: None, open: None, again: None, closing: Vec::new(), failures: Vec::new(), listing: Vec::new(), removing: Vec::new(), relisted: false })
    }

    /// The list of kept projects was read.
    pub fn listed(&self) -> bool {
        self.list.as_ref().is_some_and(|l| matches!(l.stage, Stage::Ready { .. }))
    }

    /// The projects kept, the one copied in last first.
    pub fn kept(&self) -> Vec<Kept> {
        let Some(list) = self.list.as_ref().filter(|_| self.listed()) else { return Vec::new() };
        let entries = list.mirror.list(&list.dir).unwrap_or_default();
        let mut kept: Vec<Kept> = entries.iter().filter_map(|e| serde_json::from_slice(&list.mirror.read(&e.path).ok()?).ok()).collect();
        kept.sort_by(|a, b| b.kept.cmp(&a.kept).then_with(|| a.name.cmp(&b.name)));
        kept
    }

    /// Copies the files of a project folder the browser handed over (`files`: every path
    /// below the folder picked, as [`picked_files`] reads them) into a new folder of
    /// [`ROOT`] and opens it there ([`BrowserProjects::pump`] tells when).
    pub fn copy_in(&mut self, manifest_name: &str, files: Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
        let picked = picked_files(manifest_name, &paths)?;
        let mut files: Vec<Option<(String, Vec<u8>)>> = files.into_iter().map(Some).collect();
        let copy: Vec<(String, Vec<u8>)> = picked.into_iter().filter_map(|(at, name)| Some((name, files.get_mut(at)?.take()?.1))).collect();
        let manifest_name = copy.first().map(|(name, _)| name.clone()).unwrap_or_default();
        let name = manifest_name.trim_end_matches(&format!(".{}", layout::EXT)).to_string();
        let started = (self.start)().ok_or_else(no_worker)?;
        let dir = Path::new(ROOT).join(format!("{}-{:x}", slug(&name), started.0.now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())));
        let manifest = dir.join(&manifest_name);
        self.again = None;
        self.opening = Some(Opening { folder: Folder::start(started, dir, true), manifest, copy: Some((name, copy)) });
        Ok(())
    }

    /// Opens the kept folder of `manifest` again: with its lock, or read-only when another
    /// tab holds it.
    pub fn open(&mut self, manifest: &Path) -> Result<(), String> {
        let dir = manifest.parent().filter(|dir| dir.starts_with(ROOT)).ok_or_else(|| tr_fmt!("{} is not a project kept in the browser", manifest.display()))?;
        // Closed while its worker makes its last changes: still this tab's, with its lock.
        if let Some(at) = self.closing.iter().position(|c| c.dir == dir) {
            let folder = self.closing.remove(at);
            self.keep_open(folder);
        }
        // The folder open here with its lock: a new worker would wait for the lock this tab holds.
        if self.open.as_ref().is_some_and(|open| open.dir == dir && open.stage == (Stage::Ready { held: true })) {
            self.opening = None;
            self.again = Some(manifest.to_path_buf());
            return Ok(());
        }
        let started = (self.start)().ok_or_else(no_worker)?;
        self.again = None;
        self.opening = Some(Opening { folder: Folder::start(started, dir.to_path_buf(), true), manifest: manifest.to_path_buf(), copy: None });
        Ok(())
    }

    /// The kept folder of `manifest` is open, closing, being opened or being removed here.
    pub fn in_use(&self, manifest: &Path) -> bool {
        let opening = self.opening.iter().map(|o| &o.folder);
        let removing = self.removing.iter().map(|r| &r.folder);
        self.open.iter().chain(&self.closing).chain(opening).chain(removing).any(|f| Some(f.dir.as_path()) == manifest.parent())
    }

    /// Removes a kept folder from the private file system and then its line from the list; it
    /// cannot be undone. One in use here ([`BrowserProjects::in_use`]) stays; a failure, also that
    /// another tab has it open, is told by [`BrowserProjects::take_failures`].
    pub fn remove(&mut self, kept: &Kept) -> Result<(), String> {
        let manifest = Path::new(&kept.manifest);
        let dir = manifest.parent().filter(|dir| dir.parent() == Some(Path::new(ROOT))).ok_or_else(|| tr_fmt!("{} is not a project kept in the browser", manifest.display()))?;
        if self.in_use(manifest) {
            return Ok(());
        }
        let started = (self.start)().ok_or_else(no_worker)?;
        self.removing.push(Removal { name: kept.name.clone(), folder: Folder::start(started, dir.to_path_buf(), true), made: false });
        Ok(())
    }

    /// Goes on with the folders being removed; the line of one goes once its worker removed it.
    fn remove_made(&mut self) {
        let (failures, mut gone) = (&mut self.failures, Vec::new());
        self.removing.retain_mut(|r| {
            let done = if r.made {
                r.folder.sync();
                r.folder.unconfirmed().map(|waiting| !waiting)
            } else {
                match r.folder.pump() {
                    None => return true,
                    Some(Ok(true)) => {
                        r.made = true;
                        let removed = remove_tree(&*r.folder.mirror, &r.folder.dir).map_err(|e| openecraft_i18n::io_error(&e));
                        r.folder.sync();
                        removed.map(|()| false)
                    }
                    Some(Ok(false)) => Err(tr("Another tab of the browser holds the folder").to_string()),
                    Some(Err(why)) => Err(why),
                }
            };
            match done {
                Ok(false) => true,
                Ok(true) => {
                    gone.push(line_of(&r.folder.dir));
                    false
                }
                Err(why) => {
                    failures.push(tr_fmt!("{} could not be removed from the browser: {}", r.name, why));
                    false
                }
            }
        });
        if let Some(list) = self.list.as_ref().filter(|l| !gone.is_empty() && matches!(l.stage, Stage::Ready { .. })) {
            for line in gone {
                // Without its folder a line left over only fails to open.
                let _ = list.mirror.remove_file(&line);
            }
            list.sync();
        }
    }

    /// An opening is under way.
    pub fn opening(&self) -> bool {
        self.opening.is_some() || self.again.is_some()
    }

    /// Takes the workers' answers (every frame): the list, and the opening once it ended.
    pub fn pump(&mut self) -> Option<Event> {
        if let Some(list) = &mut self.list {
            if let Some(Err(_)) = list.pump() {
                // Without a list the projects are still opened; none is offered again.
                self.list = None;
            }
        }
        if let Some(open) = &self.open {
            open.sync();
        }
        self.close_made();
        self.remove_made();
        self.write_listing();
        if let Some(manifest) = self.again.take() {
            let open = self.open.as_ref()?;
            let fs: Fs = open.mirror.clone();
            // The changes of the session before that the worker has not made yet are waited for anew.
            let written = Some(FileSystem::barrier(&*open.mirror));
            return Some(match read(&fs, &manifest) {
                Ok(project) => Event::Opened(Box::new(Opened { project, manifest, fs, read_only: false, written })),
                Err(why) => Event::Failed(why),
            });
        }
        let opening = self.opening.as_mut()?;
        let held = match opening.folder.pump()? {
            Ok(held) => held,
            Err(why) => {
                self.opening = None;
                return Some(Event::Failed(why));
            }
        };
        let Opening { folder, manifest, copy } = self.opening.take()?;
        let fs: Fs = folder.mirror.clone();
        let opened = match copy {
            Some(_) if !held => Err(tr("Another tab of the browser holds the folder").to_string()),
            Some((name, files)) => self.write_copy(&folder.mirror, &folder.dir, &name, &manifest, files).map(Some),
            None => Ok(None),
        }
        .and_then(|copied| Ok((copied, read(&fs, &manifest)?)));
        folder.sync();
        Some(match opened {
            Ok((written, project)) => {
                self.keep_open(folder);
                Event::Opened(Box::new(Opened { project, manifest, fs, read_only: !held, written }))
            }
            Err(why) => Event::Failed(why),
        })
    }

    /// Writes the files of a folder copied in below `dir`; its line of the list follows once the
    /// worker made them ([`BrowserProjects::write_listing`]). Returns the mark of the files.
    fn write_copy(&mut self, mirror: &Arc<MirrorFs>, dir: &Path, name: &str, manifest: &Path, files: Vec<(String, Vec<u8>)>) -> Result<u64, String> {
        let failed = |e: std::io::Error| tr_fmt!("The project folder could not be written: {}", openecraft_i18n::io_error(&e));
        for (name, bytes) in files {
            let path = name.split('/').fold(dir.to_path_buf(), |path, part| path.join(part));
            if let Some(parent) = path.parent() {
                mirror.create_dir_all(parent).map_err(failed)?;
            }
            mirror.write(&path, &bytes).map_err(failed)?;
        }
        let mark = mirror.barrier();
        let kept = Kept { name: name.to_string(), manifest: openecraft_core::fsys::mirror::wire(manifest).map_err(failed)?, kept: mirror.now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) };
        let file = line_of(dir);
        let json = serde_json::to_vec_pretty(&kept).map_err(|e| e.to_string())?;
        self.listing.push(Listing { file, json, fs: mirror.clone(), mark });
        Ok(mark)
    }

    /// Writes the lines of the list whose folders the worker made; a copy the worker could not
    /// make is not listed. A list that could not be read is asked for once more.
    fn write_listing(&mut self) {
        if self.listing.is_empty() {
            return;
        }
        if self.list.is_none() && !self.relisted {
            self.relisted = true;
            self.list = (self.start)().map(|started| Folder::start(started, PathBuf::from(LIST), false));
            return;
        }
        let Some(list) = self.list.as_ref().filter(|l| matches!(l.stage, Stage::Ready { .. })) else { return };
        self.listing.retain(|line| match line.fs.durable(line.mark) {
            Ok(false) => true,
            Ok(true) => {
                // Without its line the folder is kept but not offered: nothing else to do.
                let _ = list.mirror.write(&line.file, &line.json);
                false
            }
            Err(_) => false,
        });
        list.sync();
    }

    /// Hands the changes made since to the worker of the open folder: after a fold, which no frame
    /// may follow for a while.
    pub fn send(&self) {
        if let Some(open) = self.open.as_ref().filter(|open| open.writes()) {
            open.worker.send(&open.mirror);
        }
    }

    /// Hands the changes of the open folder to its worker and takes its answers (every frame;
    /// [`BrowserProjects::pump`] does it too).
    pub fn sync(&self) {
        if let Some(open) = &self.open {
            open.sync();
        }
        // Not while the list is read: its answer is for `pump`.
        if let Some(list) = self.list.as_ref().filter(|_| self.listed()) {
            list.sync();
        }
        for folder in &self.closing {
            folder.sync();
        }
    }

    /// The project of the open folder was replaced: its worker makes what it was handed and
    /// lets the folder's lock go once it did ([`BrowserProjects::take_failures`]).
    pub fn close(&mut self) {
        if let Some(open) = self.open.take() {
            self.retire(open);
        }
    }

    /// `folder` is the open one; the one open before is closed.
    fn keep_open(&mut self, folder: Folder) {
        if let Some(before) = self.open.replace(folder) {
            self.retire(before);
        }
    }

    /// A folder no longer open: kept until its worker made its changes, a failure of them told.
    fn retire(&mut self, folder: Folder) {
        folder.sync();
        if folder.locked && folder.writes() {
            self.closing.push(folder);
            self.close_made();
        }
    }

    /// Lets the folders closed go whose worker made their changes or never will.
    fn close_made(&mut self) {
        let failures = &mut self.failures;
        self.closing.retain(|folder| {
            folder.sync();
            match folder.unconfirmed() {
                Ok(waiting) => waiting,
                Err(why) => {
                    failures.push(tr_fmt!("The project folder could not be written: {}", why));
                    false
                }
            }
        });
    }

    /// A folder is open in the session.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Why changes of folders closed meanwhile never reached the disk, each told once.
    pub fn take_failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.failures)
    }
}

fn no_worker() -> String {
    tr("The browser's file system cannot be used").to_string()
}

/// The project of the kept folder of `manifest`: without the open cache, until the times of the
/// files are checked in browsers, and the daily backup, which nobody could reach there.
fn read(fs: &Fs, manifest: &Path) -> Result<Project, String> {
    ProjectFolderStore::open_in(fs, manifest)?.without_copies().load().map(|loaded| loaded.project)
}

/// The file of the list for the kept folder `dir`.
fn line_of(dir: &Path) -> PathBuf {
    Path::new(LIST).join(format!("{}.json", dir.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()))
}

/// Removes the folder `dir` with everything in it.
fn remove_tree(fs: &dyn FileSystem, dir: &Path) -> std::io::Result<()> {
    for entry in fs.list(dir)? {
        if entry.stat.is_dir {
            remove_tree(fs, &entry.path)?;
        } else {
            fs.remove_file(&entry.path)?;
        }
    }
    fs.remove_dir(dir)
}

/// A name for a folder of [`ROOT`]: letters, digits, `-` and `_` of `name`.
fn slug(name: &str) -> String {
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    if slug.is_empty() {
        "project".into()
    } else {
        slug
    }
}

/// The files of the project folder among `paths` (every path below a folder the browser
/// handed over, separated by `/`): its manifest first (the one named `manifest_name` at the
/// top, else the top one), then the files of its folder, each with its index in `paths` and
/// its name in the folder. Hidden folders (`.git`, `.cache`) and what git ignores in a project
/// folder (the journal with its lock, the output, the daily backup) are left out.
pub fn picked_files(manifest_name: &str, paths: &[String]) -> Result<Vec<(usize, String)>, String> {
    let file_name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let hidden = |path: &str| path.split('/').any(|part| part.starts_with('.'));
    let of_the_computer = |name: &str| name.starts_with("journal/") || name.starts_with("output/") || name == "backup.oecz";
    let manifests: Vec<usize> = (0..paths.len()).filter(|&at| layout::is_manifest(Path::new(&paths[at])) && !hidden(&paths[at])).collect();
    let top = manifests.iter().map(|&at| paths[at].matches('/').count()).min().ok_or_else(|| tr("The folder holds no project folder (.oecproj file).").to_string())?;
    let at_top: Vec<usize> = manifests.into_iter().filter(|&at| paths[at].matches('/').count() == top).collect();
    let named = at_top.iter().copied().find(|&at| file_name(&paths[at]).eq_ignore_ascii_case(&file_name(manifest_name)));
    let at = match (named, at_top.as_slice()) {
        (Some(at), _) | (None, &[at]) => at,
        _ => return Err(tr("The folder holds several project folders: choose the folder of one of them.").to_string()),
    };
    let dir = paths[at].rsplit_once('/').map(|(dir, _)| format!("{dir}/")).unwrap_or_default();
    let mut picked = vec![(at, file_name(&paths[at]))];
    for (i, path) in paths.iter().enumerate() {
        if let Some(name) = path.strip_prefix(&dir).filter(|name| i != at && !hidden(name) && !of_the_computer(name) && !name.is_empty()) {
            picked.push((i, name.to_string()));
        }
    }
    Ok(picked)
}

use openecraft_i18n::{tr, tr_fmt};

#[cfg(test)]
mod tests;
