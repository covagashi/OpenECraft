//! State the tools work on: the open project (with its file, undo history and saved
//! state), the parts server and Autodesk Vault. The command line uses one session per
//! call, the MCP server one for the whole connection.

use crate::parts_server::{Http, Server};
use crate::vault::Vault;
use openecraft_core::archive::{self, Conversion};
use openecraft_api::output::Files;
use openecraft_api::params::Args;
use openecraft_api::Plugins;
use openecraft_core::analysis::{Analysis, QueryDb};
use openecraft_core::engine::{self, replay::Conflict, Op};
use openecraft_core::history::History;
use openecraft_core::model::{Project, FORMAT};
use openecraft_core::working_copy;
use openecraft_core::store::{history as folder_history, journal, layout, local, replay, split_folder as folder, Loaded, ProjectFolderStore, ProjectStore, Saved};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_core::store::parts_index::PartsIndex;
use openecraft_parts::api::{PartQuery, SearchResult};
use openecraft_session::copies::{self, CopyNotice};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

mod hosting;

/// Whether a project of an older file format may be written over in the current format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Upgrade {
    /// `open_project` with `upgrade`: the original is kept beside it, then written over.
    Agreed,
    /// `open_project` without `upgrade`: it is not written; opening it with `upgrade` agrees.
    Ask,
    /// `--project`, which has no way to agree: `convert_project` upgrades the file.
    Convert,
}

struct Older {
    path: PathBuf,
    conv: Conversion,
    upgrade: Upgrade,
}

pub struct Session {
    project: Option<Project>,
    pub path: Option<PathBuf>,
    /// Archive the project was read from: saving writes a project file, not the archive.
    pub archive: Option<PathBuf>,
    /// The files of a split project as they were when it was opened or last saved.
    tracked: Option<folder::Tracked>,
    /// A working copy of a project folder or split project: what the computer's record
    /// keys it by, and whether its client number was registered when it was read and is
    /// not in the files yet ([`openecraft_core::working_copy`]).
    working: Option<(String, bool)>,
    /// Whether the project folder looks like a copy made by hand: `open_project` says so
    /// and `new_project_id` gives it an ID of its own.
    copies: CopyNotice,
    /// Project as last opened / saved; `None` if it was never saved.
    saved: Option<Project>,
    /// The files of the project folder were compared with `saved` since it was read: they are of
    /// this layout and format and name the rows it has (`ProjectStore::pages_stale`; otherwise the
    /// first write writes every file).
    rows_checked: bool,
    history: Option<History>,
    /// The number of the last step of the log of `history` kept in the history of the project
    /// folder ([`Session::keep_history`]).
    historied: u64,
    /// The query databases of the analysis: a tool takes what the edits since the last one did not change.
    queries: QueryDb,
    /// The analyses built ([`Session::analysis`], [`Session::checked`]): the tests count them.
    #[cfg(test)]
    pub analyses: u64,
    /// The file the project was read from when opening converted it from an older format:
    /// it is written over only with consent, after a backup of it (D-R5).
    older: Option<Older>,
    /// Files of the project folder changed since this app last wrote it, as [`Session::open`]
    /// or a save that met changes of another program found them (a git merge or pull): the
    /// project data is to be checked.
    pub changed: Vec<String>,
    /// Warnings for the answer of the tool that runs ([`Session::take_warnings`]).
    warnings: Vec<String>,
    /// The segments of the journal of the project folder replayed on opening and the highest
    /// number replayed: they go once the folder holds the replayed changes.
    replayed: Option<(Vec<String>, u64)>,
    /// The changes of the journal replayed on opening that conflict with changes of the files
    /// meanwhile: the project kept the files' values ([`Session::take_replayed`]).
    replay_conflicts: Vec<Conflict>,
    /// The program that hosts the project folder on this computer, which this run joined
    /// (`store::local`): it folds before the run reads the files, and takes the run's steps
    /// instead of the files; an error: it does not answer, and the folder is not written.
    host: Option<Result<local::Client, String>>,
    /// The number of the last step of the log of `history` the host took.
    sent: u64,
    /// Why the host refused the last steps, for the answer of the tool ([`Session::commit`]).
    refused: Option<String>,
    /// Whether this run hosts a project folder no other program hosts ([`hosting`]): the MCP
    /// server, which stays; a one-shot command line run writes the folder alone instead.
    pub hosts: bool,
    /// The project folder this run hosts ([`hosting`]).
    hosting: Option<hosting::Hosting>,
    /// Wakes the loop of the MCP server for a request of another program ([`Session::set_wake`]).
    wake: Option<local::Wake>,
    /// When the folder this run hosts is folded: after the first without a step, after at
    /// most the second of steps that keep coming.
    fold_times: (std::time::Duration, std::time::Duration),
    pub server: Server,
    pub vault: Vault,
    /// Built-in plugins; the command line adds the external ones (see `main`).
    pub plugins: Plugins,
    /// Tools the MCP server offers: names or prefixes ending in `*`; empty = all
    /// (`OPENECRAFT_MCP_TOOLS`).
    pub mcp_tools: Vec<String>,
    /// Folder the files of the MCP tools must be in; `None` = anywhere (the command
    /// line). See `mcp::root_from_env`.
    pub mcp_root: Option<PathBuf>,
    /// Folder of the project templates of the user (`--templates`,
    /// `OPENECRAFT_TEMPLATES`, otherwise in the data folder of the editor); `None` in
    /// the tests.
    pub templates: Option<PathBuf>,
    /// Where the changes of `edit` come from; the MCP server sets `Mcp`.
    pub origin: openecraft_core::engine::Origin,
    /// The running simulation of the open project (`simulation_step`).
    pub simulation: Option<openecraft_core::simulation::Run>,
    /// The search index of the parts of the project folder as last read, by the manifest
    /// ([`Session::search_local`]); none inside: the folder cannot hold one.
    parts_index: RefCell<Option<(PathBuf, Option<PartsIndex>)>>,
    /// Writes no project: a dry run of `run_script`; saving is refused, a project folder is not written.
    pub dry_run: bool,
    /// Writes a project folder only on [`Session::write_back`], not after every tool: a project of `run_script`, which
    /// a failing step leaves unwritten like a project file.
    pub hold_writes: bool,
}

impl Session {
    pub fn new(server: Server) -> Session {
        let vault = Vault::new(Box::new(Http));
        let mut plugins = Plugins::new(crate::tools::names());
        plugins.today = Some(crate::tools::today);
        Session::with(server, vault, plugins)
    }

    fn with(server: Server, vault: Vault, plugins: Plugins) -> Session {
        Session {
            project: None,
            path: None,
            archive: None,
            tracked: None,
            working: None,
            copies: CopyNotice::default(),
            saved: None,
            rows_checked: false,
            history: None,
            historied: 0,
            queries: QueryDb::default(),
            #[cfg(test)]
            analyses: 0,
            older: None,
            changed: Vec::new(),
            warnings: Vec::new(),
            replayed: None,
            replay_conflicts: Vec::new(),
            host: None,
            sent: 0,
            refused: None,
            hosts: false,
            hosting: None,
            wake: None,
            fold_times: hosting::FOLD_TIMES,
            server,
            vault,
            plugins,
            mcp_tools: Vec::new(),
            mcp_root: None,
            templates: None,
            origin: openecraft_core::engine::Origin::Cli,
            simulation: None,
            parts_index: RefCell::new(None),
            dry_run: false,
            hold_writes: false,
        }
    }

    /// A session of its own for one project of `run_script`: it has the parts server, the vault and the plugins of
    /// this one until [`Session::give_back`] returns them, and the project open here stays as it is.
    pub fn lend(&mut self) -> Session {
        let server = std::mem::replace(&mut self.server, Server::from_settings(&crate::args::Options::default(), |_| None));
        let vault = std::mem::replace(&mut self.vault, Vault::new(Box::new(Http)));
        let mut run = Session::with(server, vault, std::mem::take(&mut self.plugins));
        run.templates = self.templates.clone();
        run.mcp_root = self.mcp_root.clone();
        run.origin = self.origin;
        run
    }

    /// Takes back what [`Session::lend`] lent `run`.
    pub fn give_back(&mut self, mut run: Session) {
        // Swapped, not moved: `run` lets its folder go when it is dropped.
        std::mem::swap(&mut self.server, &mut run.server);
        std::mem::swap(&mut self.vault, &mut run.vault);
        std::mem::swap(&mut self.plugins, &mut run.plugins);
    }

    pub fn project(&self) -> Result<&Project, String> {
        self.project.as_ref().ok_or_else(no_project)
    }

    /// The analysis of the open project with the reports of the plugins, built on the
    /// query databases of the session like the editor's (no checks: [`Session::checked`]).
    pub fn analysis(&mut self) -> Result<Analysis, String> {
        #[cfg(test)]
        {
            self.analyses += 1;
        }
        let prj = self.project.as_ref().ok_or_else(no_project)?;
        Ok(openecraft_session::session::analyse(prj, &mut self.queries, None, self.plugins.reports().cloned(), |_, _, _| Vec::new(), &|_| {}))
    }

    /// Like [`Session::analysis`], with the issues of the checks of the plugins.
    pub fn checked(&mut self) -> Result<Analysis, String> {
        #[cfg(test)]
        {
            self.analyses += 1;
        }
        let prj = self.project.as_ref().ok_or_else(no_project)?;
        let plugins = &self.plugins;
        Ok(openecraft_session::session::analyse(prj, &mut self.queries, None, plugins.reports().cloned(), |p, a, q| plugins.check_in(q, p, a), &|_| {}))
    }

    /// Whether the project is a project folder (its path is a manifest).
    fn is_folder(&self) -> bool {
        self.path.as_deref().is_some_and(layout::is_manifest)
    }

    /// Changes the project by `f` on a copy as one undo step named `command` ([`crate::tools::edit_copy`]).
    /// Only the tests write this way; the tools go through [`Session::edit_typed`].
    #[cfg(test)]
    pub fn edit<R>(&mut self, command: &str, f: impl FnOnce(&mut Project) -> R) -> Result<R, String> {
        crate::tools::edit_copy(self, command, |p| Ok(f(p)))
    }

    /// Makes the copy of the open project `build` returns one undo step named `command`, made of the typed ops of what it
    /// changed (`engine::diff`) with the fixups of [`Session::commit`]. No change makes no step. When `build` fails or the
    /// step is refused nothing changes and the error is given. `build` only reads the project, so no write bypasses an op.
    pub fn edit_typed<R>(&mut self, command: &str, build: impl FnOnce(&Project) -> Result<(Project, R), String>) -> Result<R, String> {
        let (origin, folder) = (self.origin, self.is_folder());
        let prj = self.project.as_mut().ok_or_else(no_project)?;
        let (mut next, r) = build(prj)?;
        fixups(&mut next, folder, self.history.as_ref());
        if let Some(h) = &mut self.history {
            if let Some(reason) = openecraft_core::model::protection::refused(h.committed(), &next, command) {
                return Err(reason);
            }
            let ops: Vec<Op> = engine::diff(h.committed(), &next).into_iter().map(Op::Typed).collect();
            // The ops are all that differs from the committed project.
            let done = ops.is_empty() || with_origin(h, origin, |h| {
                h.set_known(true);
                h.track_ops(&next, ops, command)
            });
            if !done {
                return Err(tr("The change could not be made an undo step and was not made").to_string());
            }
        }
        *prj = next;
        Ok(r)
    }

    /// The changes of the journal replayed on opening the project folder that conflict with
    /// changes of its files meanwhile: the project kept the files' values.
    pub fn replay_conflicts(&self) -> &[Conflict] {
        &self.replay_conflicts
    }

    /// Takes the journal's values of the replay conflicts `picked` (indices of
    /// [`Session::replay_conflicts`], each once) as one undo step named `replay_conflicts`
    /// ([`openecraft_session::conflicts::take_ops`]); the others keep the files' values, and the
    /// list is empty afterwards. When that leaves the project as its files are, the replayed
    /// segments of the journal go now (no write follows that drops them), so that the next
    /// opening does not bring the conflicts back. An error, changing nothing, for an index that
    /// is not there, a conflict whose value cannot be taken or one that no longer fits.
    pub fn take_replayed(&mut self, picked: &[usize]) -> Result<(), String> {
        let ops = openecraft_session::conflicts::take_ops(self.project()?, &self.replay_conflicts, picked)?;
        if !ops.is_empty() {
            self.edit_typed("replay_conflicts", |prj| {
                let mut next = prj.clone();
                for op in &ops {
                    op.apply(&mut next).map_err(|e| tr_fmt!("The values of the operation journal could not be taken: {}", e))?;
                }
                Ok((next, ()))
            })?;
        }
        self.replay_conflicts.clear();
        if self.project.is_some() && self.project == self.saved {
            if let (Some((segments, seq)), Some(dir)) = (self.replayed.take(), self.path.as_deref().and_then(Path::parent)) {
                drop_replayed(dir, &segments, seq);
            }
        }
        Ok(())
    }

    /// The steps done in the log of the history (not their undo and redo), oldest first: where each came from and its name.
    #[cfg(test)]
    pub fn steps(&self) -> Vec<(engine::Origin, String)> {
        self.history.iter().flat_map(|h| h.log().entries()).filter(|e| e.kind == engine::Kind::Do).map(|e| (e.txn.origin, e.txn.command.clone())).collect()
    }

    /// Runs a tool of `openecraft_api::output` on a copy of the open project: what it changed is one undo step named
    /// after it ([`Session::edit_typed`]), a failure changes nothing. A tool that only reads makes no step; without a
    /// project the tool gets none.
    pub fn run_output(&mut self, tool: &openecraft_api::output::Tool, args: &Args, files: &mut dyn Files) -> Result<serde_json::Value, String> {
        // A tool that only reads gets the project itself, no copy.
        if openecraft_api::output::effect_of(tool, args.0) == openecraft_api::Effect::Read {
            return (tool.run)(&self.plugins, self.project.as_mut(), args, files);
        }
        let Some(prj) = &self.project else { return (tool.run)(&self.plugins, None, args, files) };
        let mut next = prj.clone();
        let value = (tool.run)(&self.plugins, Some(&mut next), args, files)?;
        // A file the tool wrote stays written: a step that cannot be recorded is a warning then, not a failure.
        let wrote = tool.params.iter().any(|p| p.name == "path");
        match self.edit_typed(tool.name, |_| Ok((next, ()))) {
            Err(e) if wrote => self.warnings.push(e),
            done => done?,
        }
        Ok(value)
    }

    /// Replaces the project. `path` is the file it was read from (counts as saved).
    pub fn replace(&mut self, prj: Project, path: Option<PathBuf>) {
        // Not read from that folder: nothing is known of its files, so a save
        // replaces none that differs from the project.
        let tracked = path.as_deref().filter(|p| folder::is_index(p)).map(folder::Tracked::unknown);
        self.replace_tracked(prj, path, tracked);
    }

    /// Like [`Session::replace`], with the files of a split project as they were read.
    fn replace_tracked(&mut self, mut prj: Project, path: Option<PathBuf>, tracked: Option<folder::Tracked>) {
        // The folder this run hosts takes what it lacks before the project goes.
        self.leave_hosting();
        prj.normalize();
        self.forget_parts_index();
        self.rows_checked = false;
        self.older = None;
        self.replayed = None;
        self.replay_conflicts.clear();
        self.host = None;
        self.refused = None;
        self.working = path.as_deref().and_then(layout::project_key).map(|key| {
            let registered = prj.work_here(&key);
            (key, registered)
        });
        self.copies.check(path.as_deref());
        self.tracked = tracked;
        match &mut self.history {
            Some(h) => {
                h.origin = self.origin;
                h.replace(&prj, "replace_project");
            }
            None => self.history = Some(History::new(&prj)),
        }
        // Opening is no step of the history.
        self.historied = self.last_step();
        self.saved = path.is_some().then(|| prj.clone());
        self.path = path;
        self.archive = None;
        self.project = Some(prj);
        self.simulation = None;
    }

    /// Opens a project file or archive for `--project`: one of an older file format is
    /// read, but not written ([`Upgrade::Convert`]).
    pub fn open(&mut self, path: &str) -> Result<Conversion, String> {
        log::debug!("open {path}");
        self.open_as(path, Upgrade::Convert)
    }

    /// Opens a project file or archive, converted to the current file format in memory:
    /// nothing is written but the open cache of a project folder, in its `.cache/`, which
    /// ignores itself in git. Whether a file of an older format may be written over is `upgrade`.
    /// A project folder replays the lines of its journal that programs ended before their
    /// fold left ([`replay_journal`]): the next write puts them into the files. The lines of
    /// a program that has the folder open now are its own to fold and stay as they are.
    pub fn open_as(&mut self, path: &str, upgrade: Upgrade) -> Result<Conversion, String> {
        // The folder this run hosts is let go first when it is opened again: the run must not
        // ask itself to fold. Another project is read before it goes ([`Session::replace_tracked`]).
        if self.hosts_path(Path::new(path)) {
            self.leave_hosting();
        }
        let opened = self.open_read(path, upgrade);
        // Not opened: the run keeps its project and hosts its folder again, or joins the program
        // that took it meanwhile, so that it never writes the files beside a host.
        if opened.is_err() {
            self.host_folder(self.last_step());
        }
        opened
    }

    fn open_read(&mut self, path: &str, upgrade: Upgrade) -> Result<Conversion, String> {
        self.changed.clear();
        let file = PathBuf::from(path);
        let (conv, is_archive) = if folder::is_index(&file) {
            let (prj, conv, tracked) = folder::open_tracked(&file)?;
            self.replace_tracked(prj, Some(file.clone()), Some(tracked));
            (conv, false)
        } else if layout::is_manifest(&file) {
            // A program that has the folder open folds first: the files then hold its changes.
            let host = join_host(&file)?;
            let Loaded { mut project, conversion: conv, changed } = ProjectFolderStore::open(&file)?.load()?;
            let replayed = if host.is_some() { None } else { replay_journal(&file, &mut project) };
            self.replace(project, Some(file.clone()));
            self.changed = changed;
            if let Some(host) = host {
                if let Err(why) = &host {
                    self.warnings.push(why.clone());
                }
                self.host = Some(host);
                self.sent = self.last_step();
            }
            if let Some((base, replayed)) = replayed {
                // The folder lacks the replayed changes: the next write puts them there.
                if base.is_some() {
                    self.saved = base;
                }
                self.warnings.extend(replayed.notes());
                self.replay_conflicts = replayed.report.conflicts;
                self.replayed = Some((replayed.segments, replayed.seq));
            }
            (conv, false)
        } else {
            let (prj, conv, is_archive) = read_project(&file)?;
            // Saving writes a project file, not the archive.
            self.replace(prj, (!is_archive).then(|| file.clone()));
            if is_archive {
                // Counts as saved: only changes made after opening are refused.
                self.saved = self.project.clone();
                self.archive = Some(file.clone());
            }
            (conv, is_archive)
        };
        // An archive is never written over.
        if conv.converted() && !is_archive {
            self.older = Some(Older { path: file, conv: conv.clone(), upgrade });
        }
        // An MCP server hosts a folder no other program has open.
        self.host_folder(self.last_step());
        Ok(conv)
    }

    /// Before `target` is written: when it is the file of an older format the project was
    /// read from, refuses without consent, otherwise keeps the original beside it first.
    fn keep_original(&mut self, target: &Path) -> Result<(), String> {
        let Some(o) = self.older.as_ref().filter(|o| same_file(&o.path, target)) else { return Ok(()) };
        if o.upgrade != Upgrade::Agreed {
            return Err(self.not_written().unwrap_or_default());
        }
        backup_original(&o.path, &o.conv)?;
        self.older = None;
        Ok(())
    }

    /// Why the file of an older format the project was read from is not written, and what
    /// agrees to it; none when it may be written.
    pub fn not_written(&self) -> Option<String> {
        let o = self.older.as_ref()?;
        let name = o.path.display();
        match o.upgrade {
            Upgrade::Ask => Some(tr_fmt!("{} is in the older file format {} and is not written: open it or save it with upgrade to write it in format {} (the original is kept beside it)", name, o.conv.from, FORMAT)),
            Upgrade::Convert => Some(tr_fmt!("{} is in the older file format {} and is not written: convert it with convert_project to format {} first (the original is kept beside it)", name, o.conv.from, FORMAT)),
            Upgrade::Agreed => None,
        }
    }

    /// The changes of a project folder that [`Session::commit`] could not write for want of
    /// consent: the answer of the tool says so, they are not dropped in silence.
    pub fn unwritten(&self) -> Option<String> {
        let folder = self.path.as_deref().is_some_and(layout::is_manifest);
        if folder && self.unsaved() { self.not_written() } else { None }
    }

    /// Agrees that the file of an older format the project was read from is written over
    /// (`save_project` with `upgrade`): the changes made since opening it stay.
    pub fn agree_upgrade(&mut self) {
        if let Some(o) = &mut self.older {
            o.upgrade = Upgrade::Agreed;
        }
    }

    /// `path` was converted on disk (`convert_project`): the project read from it no longer
    /// writes over a file of an older format.
    pub fn converted_on_disk(&mut self, path: &Path) {
        if self.older.as_ref().is_some_and(|o| same_file(&o.path, path)) {
            self.older = None;
        }
    }

    /// Saves to `path`, or to the file of the project. Returns the file.
    pub fn save(&mut self, path: Option<&str>) -> Result<PathBuf, String> {
        if self.dry_run {
            return Err(tr("A dry run writes no project").into());
        }
        let saved = self.save_as(path);
        // Not saved elsewhere: the folder this run let go for it is hosted again (or joined).
        if saved.is_err() {
            self.host_folder(self.last_step());
        }
        saved
    }

    fn save_as(&mut self, path: Option<&str>) -> Result<PathBuf, String> {
        self.forget_parts_index();
        if self.host.is_some() {
            let own = self.path.clone().ok_or_else(no_project)?;
            // The folder the host writes: the host takes the steps.
            if path.is_none_or(|p| same_file(Path::new(p), &own)) {
                self.forward()?;
                // Unless the host went: the run writes the folder alone then.
                if self.host.is_some() {
                    return Ok(own);
                }
            } else {
                // Saved elsewhere: the run works on that project alone from now on.
                self.host = None;
            }
        }
        if self.hosting.is_some() {
            let own = self.path.clone().ok_or_else(no_project)?;
            // The folder this run hosts: its journal is folded into the files.
            if path.is_none_or(|p| same_file(Path::new(p), &own)) {
                self.fold_now()?;
                return Ok(own);
            }
            // Saved elsewhere: this folder gets what it lacks first.
            self.leave_hosting();
        }
        // Devices placed in any way get their hidden id in the file: on a copy, which becomes the project once it is
        // written. A project whose devices all have their ids is written as it is.
        let synced = match self.project()?.complete() {
            std::borrow::Cow::Owned(prj) => Some(prj),
            std::borrow::Cow::Borrowed(_) => None,
        };
        let no_file = || match &self.archive {
            Some(a) => tr_fmt!("{} is an archive: pass a path to save the project as a project file", a.display()),
            None => tr("The project has no file yet: pass a path").to_string(),
        };
        let path = path.map(PathBuf::from).or_else(|| self.path.clone()).ok_or_else(no_file)?;
        self.keep_original(&path)?;
        let prj = synced.as_ref().or(self.project.as_ref()).ok_or_else(no_project)?;
        // The record of the counter before the files that hold the new ids: without it they are not written.
        self.keep_counter_of(prj)?;
        if layout::is_manifest(&path) {
            // A new manifest makes a folder of its own: `create` refuses one with other files in it.
            let (path, saved) = if path.is_file() {
                let saved = ProjectFolderStore::save_to(&path, prj)?;
                (path, saved)
            } else {
                let path = layout::place(&path);
                ProjectFolderStore::create(&path, prj)?;
                (path, Saved::default())
            };
            let same = self.path.as_deref() == Some(path.as_path());
            if saved.foreign > 0 {
                // Another program changed files of the folder meanwhile: they were
                // kept, the project is read again with them and they are listed.
                let Loaded { project, changed, .. } = ProjectFolderStore::open(&path)?.load()?;
                // The run's changes are in the files all the same: into the history before the log starts anew.
                if let Some(dir) = path.parent().filter(|_| same) {
                    if let Some((segments, seq)) = self.replayed.take() {
                        drop_replayed(dir, &segments, seq);
                    }
                    self.keep_history(dir);
                }
                self.replace_tracked(project, Some(path.clone()), None);
                self.changed = changed;
            } else {
                // The folder the journal was replayed from holds the replayed changes now.
                if let Some((segments, seq)) = self.replayed.take().filter(|_| same) {
                    if let Some(dir) = path.parent() {
                        drop_replayed(dir, &segments, seq);
                    }
                }
                self.written(synced);
                // The steps since the last write are in the folder now; another folder starts without them.
                match path.parent().filter(|_| same) {
                    Some(dir) => self.keep_history(dir),
                    None => self.historied = self.last_step(),
                }
                self.changed.clear();
                self.path = Some(path.clone());
                self.work_on_copy();
            }
            // An MCP server hosts the folder it saved to.
            self.host_folder(self.last_step());
            return Ok(path);
        }
        if !folder::is_index(&path) {
            // A file another program rewrote in a newer format is kept (D-R5).
            if let Ok(bytes) = std::fs::read(&path) {
                archive::refuse_newer_file(&bytes)?;
            }
            std::fs::write(&path, prj.to_json()).map_err(|e| tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
            self.written(synced);
            self.path = Some(path.clone());
            // A project file: no folder that could be a copy.
            self.copies.check(Some(&path));
            return Ok(path);
        }
        let saved = folder::save_tracked(&path, prj, &mut self.tracked)?;
        // Another program changed files of the folder meanwhile (git): they were
        // kept and are taken over into the project and its undo steps, which
        // must not take back the changes of others. Read before the ids are a step: a failure records none.
        let foreign = if saved.foreign > 0 {
            let names = self.tracked.as_ref().map(|t| t.foreign().clone()).unwrap_or_default();
            let (disk, _, tracked) = folder::open_tracked(&path)?;
            Some((names, disk, tracked))
        } else {
            None
        };
        self.written(synced);
        if let Some((names, disk, tracked)) = foreign {
            if let (Some(history), Some(prj)) = (&mut self.history, &mut self.project) {
                history.rebase(prj, |p| openecraft_core::storage::take_over(p, &disk, &names));
            }
            self.tracked = Some(tracked);
            self.saved = self.project.clone();
        }
        self.path = Some(path.clone());
        self.work_on_copy();
        Ok(path)
    }

    /// A project folder takes every change at once: the changes of `project` since
    /// the last write go into the folder. A failed write leaves the project unsaved,
    /// so that `write_back` tries again with a full save and reports the error.
    fn write_folder(&mut self) {
        if self.dry_run || self.hold_writes {
            return;
        }
        if self.host.is_some() {
            if let Err(e) = self.forward() {
                self.refused = Some(e);
            }
            // Unless the host went: the run writes the folder alone then.
            if self.host.is_some() {
                return;
            }
        }
        // The folder this run hosts: a line of its journal now, the files in a fold.
        if self.hosting.is_some() {
            self.journal_steps();
            if self.fold_due_in() == Some(std::time::Duration::ZERO) {
                if let Err(e) = self.fold() {
                    self.warnings.push(e);
                }
            }
            return;
        }
        let (Some(path), Some(prj), Some(saved)) = (self.path.as_ref().filter(|p| layout::is_manifest(p) && p.is_file()), &self.project, &self.saved) else { return };
        if prj == saved {
            return;
        }
        // Without consent the folder of an older format stays as it is: `write_back` names what to do.
        let path = path.clone();
        if self.keep_original(&path).is_err() {
            return;
        }
        let (Some(prj), Some(saved)) = (&self.project, &self.saved) else { return };
        // The files as read may name other rows than the project has (an older format, rows that loading joined): the first write puts them right.
        let checked = self.rows_checked;
        // The record of the counter before the files that hold the new ids: without it the
        // project stays unsaved and `write_back` reports the error.
        if let Some((key, _)) = &self.working {
            if working_copy::keep_here(prj, key).is_err() {
                return;
            }
        }
        // The client number registered on reading is not in the folder yet.
        let mut base = saved.clone();
        if let Some((_, true)) = self.working {
            base.clients.0.retain(|c| c.number != prj.client);
        }
        let done = ProjectFolderStore::open(&path).and_then(|mut store| {
            let stale = !checked && store.pages_stale(&base)?;
            let changes = store.changes(Some(&base), prj, stale)?;
            store.commit(&changes)
        });
        // An error also covers files another program changed (kept as they are): a full save by `write_back` reads them in.
        if done.is_ok() {
            self.saved = self.project.clone();
            self.rows_checked = true;
            if let (Some((segments, seq)), Some(dir)) = (self.replayed.take(), path.parent()) {
                drop_replayed(dir, &segments, seq);
            }
            // After the replayed lines: the run's lines are numbered after them.
            if let Some(dir) = path.parent() {
                self.keep_history(dir);
            }
            if let Some((_, registered)) = &mut self.working {
                *registered = false;
            }
            // An MCP server that took the folder over from a host that went hosts it from now on.
            self.host_folder(self.last_step());
        }
    }

    /// Sends the steps the host of the project folder does not have yet (undo and redo as
    /// such) to it, which applies and journals them: the run writes no file of the folder.
    /// When the host refuses one (a value it changed meanwhile), the project is read again
    /// from the folder after its fold, so the next tool works on what the host has; when
    /// it does not answer, the steps stay unsaved.
    fn forward(&mut self) -> Result<(), String> {
        let client = match &self.host {
            None => return Ok(()),
            Some(Err(why)) => return Err(why.clone()),
            Some(Ok(client)) => client,
        };
        let Some(h) = &self.history else { return Ok(()) };
        let entries = h.log().entries();
        // The log starts anew with a replacement.
        let after = if entries.last().map_or(0, |e| e.seq) < self.sent { 0 } else { self.sent };
        let steps: Vec<(u64, engine::Txn)> = entries.iter().filter(|e| e.seq > after).map(|e| (e.seq, step_txn(e))).collect();
        let mut sent = after;
        let mut refused = None;
        for (seq, txn) in &steps {
            match client.apply(txn) {
                Ok(_) => sent = *seq,
                Err(e) => {
                    refused = Some(e);
                    break;
                }
            }
        }
        self.sent = sent;
        let Some(e) = refused else {
            self.saved = self.project.clone();
            return Ok(());
        };
        // Not answered: nothing taken, tried again with the next write. Refused: the host has the steps before it, and its own changes.
        let (e, path) = match (e, self.path.clone()) {
            (local::Failed::Unanswered(why), _) if sent == after => return self.rejoin(why),
            (e, None) => return Err(e.to_string()),
            (e, Some(path)) => (e.to_string(), path),
        };
        match self.open(&path.to_string_lossy()) {
            Ok(_) => Err(tr_fmt!("{}: the project was read again from the program that has it open", e)),
            Err(again) => Err(format!("{e}\n{again}")),
        }
    }

    /// The host took none of the steps (`why`): a host that went (the editor closed) leaves the
    /// folder to the run, which writes it alone from now on (the host has the steps it took in
    /// its history); a program that hosts it anew (the editor opened it again) is joined and
    /// takes the steps. A host still there that does not answer keeps them unsaved.
    fn rejoin(&mut self, why: String) -> Result<(), String> {
        let Some(Ok(before)) = &self.host else { return Err(why) };
        let Some(dir) = self.path.as_deref().and_then(Path::parent) else { return Err(why) };
        match local::Client::join(&openecraft_core::fsys::Native, dir) {
            Ok(local::Join::Alone) => {
                self.host = None;
                self.historied = self.sent;
                // The run writes the folder alone first: a step the host journaled before it went
                // without an answer is in its journal and in the project, and a journal of this
                // run must not hold it a second time. An MCP server hosts the folder after that write.
                self.take_over_folder();
                Ok(())
            }
            Ok(local::Join::Joined(client)) if client.host != before.host => {
                self.host = Some(Ok(client));
                self.forward()
            }
            _ => Err(why),
        }
    }

    /// The host went and the run writes the project folder alone: the files are the base of
    /// its next write, and what they lack of the host's journal (a host killed before its
    /// fold) is replayed over the project first, as a change no undo takes back; the next
    /// write puts it into the files with the run's steps and drops the replayed segments.
    fn take_over_folder(&mut self) {
        let Some(path) = self.path.clone() else { return };
        let Ok(Loaded { project: mut disk, .. }) = ProjectFolderStore::open(&path).and_then(|store| store.load()) else { return };
        disk.normalize();
        let pending = path.parent().and_then(|dir| replay::pending(&openecraft_core::fsys::Native, dir).ok()).filter(|p| !p.is_empty() || !p.segments().is_empty());
        if let (Some(pending), Some(h), Some(prj)) = (pending, &mut self.history, &mut self.project) {
            let report = pending.replay_over(&mut prj.clone());
            if report.changed() {
                h.rebase(prj, |p| {
                    let mut p = p.clone();
                    pending.replay_over(&mut p);
                    p
                });
                self.warnings.push(tr_fmt!("{} changes of the operation journal were not in the files yet: they were replayed", report.applied + report.merged));
            }
            self.replayed = Some((pending.segments().to_vec(), pending.max_seq()));
        }
        self.saved = Some(disk);
        self.rows_checked = false;
    }

    /// The number of the last step of the log of the undo history; 0 without one.
    fn last_step(&self) -> u64 {
        self.history.as_ref().and_then(|h| h.log().entries().last().map(|e| e.seq)).unwrap_or(0)
    }

    /// Keeps the steps written to the project folder of `dir` since the last write (undo and
    /// redo as such) in its history, in the segment of the runs of the command line of today
    /// and the branch of git ([`folder_history::record_run`]). An error is a warning: the
    /// changes are in the files, and the steps are tried again with the next write.
    fn keep_history(&mut self, dir: &Path) {
        let (Some(h), Some(prj)) = (&self.history, &self.project) else { return };
        let entries = h.log().entries();
        let last = entries.last().map_or(0, |e| e.seq);
        // The log starts anew with a replacement.
        if last < self.historied {
            self.historied = 0;
        }
        let txns: Vec<engine::Txn> = entries
            .iter()
            .filter(|e| e.seq > self.historied)
            .map(step_txn)
            .collect();
        let fs = openecraft_core::fsys::Native;
        let session = folder_history::run_session(folder_history::git_branch(&fs, dir).as_deref());
        match folder_history::record_run(&fs, dir, prj.client, &session, &txns, openecraft_core::uuid::now_ms()) {
            Ok(_) => self.historied = last,
            Err(e) => self.warnings.push(tr_fmt!("The history of the project folder cannot be written: {}", openecraft_i18n::io_error(&e))),
        }
    }

    /// The project was saved to a project folder or split project: from now on it is a
    /// working copy of it and creates its objects as this computer's client number. Its
    /// registration is written with the next change.
    fn work_on_copy(&mut self) {
        self.working = None;
        self.copies.check(self.path.as_deref());
        let Some(key) = self.path.as_deref().and_then(layout::project_key) else { return };
        let Some(prj) = self.project.as_mut() else { return };
        let registered = prj.work_here(&key);
        // The registration is no step: the committed project and the undo steps take it too, as the editor does.
        if let Some(h) = &mut self.history {
            let committed = h.committed();
            if (committed.client, &committed.clients) != (prj.client, &prj.clients) {
                let copy = prj.working_copy();
                h.rebase(prj, |p| {
                    let mut p = p.clone();
                    p.go_on_as(&copy);
                    p
                });
            }
        }
        if let (true, Some(saved)) = (registered, self.saved.as_mut()) {
            // Nor is it a change of its own: the next write takes it along.
            saved.clients = prj.clients.clone();
            saved.client = prj.client;
            saved.next_id = prj.next_id;
            saved.id_floor = prj.id_floor;
        }
        self.working = Some((key, registered));
    }

    /// Gives the open project folder a new project ID; it then creates its objects under
    /// a client number registered with the new ID. The counter of the old ID is kept
    /// first: the folder it was copied from goes on with it. Returns the new ID.
    pub fn new_project_id(&mut self) -> Result<String, String> {
        if let Some(path) = self.path.clone() {
            self.keep_original(&path)?;
        }
        let id = copies::renew(self.path.as_deref(), || self.keep_counter())?;
        self.work_on_copy();
        Ok(id)
    }

    /// The copy keeps the project ID of its original: it is no longer told as a copy.
    /// Returns whether the folder was told as a copy and is kept.
    pub fn keep_project_id(&mut self) -> Result<bool, String> {
        copies::project_folder(self.path.as_deref())?;
        Ok(self.copies.keep())
    }

    /// The manifest of the folder this project folder looks like a copy of (canonical).
    pub fn copy_of(&self) -> Option<&str> {
        self.copies.of()
    }

    /// Keeps the counter of a working copy in the computer's record.
    fn keep_counter(&self) -> Result<(), String> {
        self.project.as_ref().map_or(Ok(()), |prj| self.keep_counter_of(prj))
    }

    /// Keeps the counter of `prj`, the open project as it is to be written, in the computer's record.
    fn keep_counter_of(&self, prj: &Project) -> Result<(), String> {
        match &self.working {
            Some((key, _)) => working_copy::keep_here(prj, key),
            None => Ok(()),
        }
    }

    /// The project was written: as `synced`, the open project with the ids its devices got for the file, or as it is
    /// (`None`). The ids are a step of their own, which undo takes back alone; a step that cannot be recorded leaves
    /// the save standing, with a warning. Keeps what was written as saved.
    fn written(&mut self, synced: Option<Project>) {
        let Some(prj) = synced else {
            self.saved = self.project.clone();
            return;
        };
        self.saved = Some(prj.clone());
        if let Err(e) = self.edit_typed("sync_device_ids", |_| Ok((prj, ()))) {
            self.warnings.push(e);
        }
    }

    /// The warnings of the last tool for its answer: a change of the project that could not be recorded after a file was
    /// written, or pages of report blocks that could not follow a command.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// [`PartQuery::search`] of the parts of the open project and the built-in catalog, with
    /// the same result: through the search index of a project folder (roadmap 3.10), read once
    /// after an open or save; only the parts in memory that are as their files were indexed are
    /// narrowed by it (a part edited since, or whose file another program changed, is searched).
    pub fn search_local(&self, query: &PartQuery) -> SearchResult {
        let prj = self.project.as_ref();
        let local = openecraft_core::parts::local_parts(prj);
        // A query without words keeps every part: nothing to narrow.
        let words = query.q.as_deref().is_some_and(|q| !q.trim().is_empty());
        let folder = self.path.as_deref().filter(|path| words && layout::is_manifest(path));
        let mut cached = self.parts_index.borrow_mut();
        if let (Some(_), Some(path)) = (prj, folder) {
            if cached.as_ref().is_none_or(|(at, _)| at != path) {
                *cached = Some((path.to_path_buf(), ProjectFolderStore::open(path).ok().and_then(|store| store.parts_index()).map(|(index, _)| index)));
            }
        }
        match (prj, cached.as_ref().and_then(|(_, index)| index.as_ref()).filter(|_| folder.is_some())) {
            (Some(prj), Some(index)) => index.narrowing(&prj.parts).search(query, &prj.parts, &local[prj.parts.len()..], 0),
            _ => query.search(&local.into_iter().cloned().collect::<Vec<_>>(), 0),
        }
    }

    /// The files of the project changed: the search index is read again.
    fn forget_parts_index(&self) {
        self.parts_index.borrow_mut().take();
    }

    /// The project has changes that are not in its file.
    pub fn unsaved(&self) -> bool {
        // The folder this run hosts has every step in its journal: the files follow in a fold.
        let journaled = self.hosting_unsafe() == Some(false);
        self.project.is_some() && self.saved != self.project && !journaled
    }

    /// The command line has no session: changes are written back to the project file
    /// at once. An archive is not rewritten, the changes are refused instead.
    pub fn write_back(&mut self) -> Result<(), String> {
        if let Some(e) = self.refused.take() {
            return Err(e);
        }
        if !self.unsaved() || self.dry_run {
            return Ok(());
        }
        match (&self.path, &self.archive) {
            (Some(_), _) => self.save(None).map(|_| ()),
            (None, Some(a)) => Err(tr_fmt!("{} is an archive and stays unchanged: save the project as a project file (save_project --path <file>.oec) or convert the archive (convert_project)", a.display())),
            (None, None) => Ok(()),
        }
    }

    /// Runs a command of a plugin on the open project as one transaction of the history
    /// (see [`Plugins::run_txn`]): the change is one undo step, a failure changes nothing.
    /// A command that needs no project runs on an empty one while none is open. Report blocks that follow the project get
    /// pages for the rows the command added or removed, in its undo step.
    pub fn run_command(&mut self, command: &openecraft_api::Command, args: &serde_json::Map<String, serde_json::Value>) -> Result<serde_json::Value, String> {
        let sync_ids = self.is_folder();
        let (Some(prj), Some(h)) = (&mut self.project, &mut self.history) else {
            if command.needs_project {
                return Err(no_project());
            }
            return (command.run)(&mut Project::default(), &openecraft_api::params::Args(args));
        };
        let before = h.state();
        let (value, _) = self.plugins.run_txn(command, h, prj, self.origin, sync_ids, args)?;
        let after = self.history.as_ref().map(History::state);
        // A follow that cannot be a step leaves the command's step as it is; the answer warns.
        if let Err(e) = self.follow_report_blocks() {
            self.warnings.push(e);
        }
        // The pages that follow join the step of the command; after a command that changed nothing they stay a step of their own.
        if let Some(h) = self.history.as_mut().filter(|h| after != Some(before) && Some(h.state()) != after) {
            h.join_last();
        }
        Ok(value)
    }

    /// Runs the commands of `batch` as one transaction of the history (see [`Plugins::run_batch`]): one undo step, a
    /// failure of any of them changes nothing and names it. Report blocks that follow the project get their pages once,
    /// after the last command, in the same undo step.
    pub fn run_batch(&mut self, batch: &openecraft_api::Batch) -> Result<Vec<serde_json::Value>, String> {
        let sync_ids = self.is_folder();
        let (Some(prj), Some(h)) = (&mut self.project, &mut self.history) else { return Err(no_project()) };
        let before = h.state();
        let (values, _) = self.plugins.run_batch(batch, h, prj, self.origin, sync_ids, false)?;
        let after = self.history.as_ref().map(History::state);
        if let Err(e) = self.follow_report_blocks() {
            self.warnings.push(e);
        }
        if let Some(h) = self.history.as_mut().filter(|h| after != Some(before) && Some(h.state()) != after) {
            h.join_last();
        }
        Ok(values)
    }

    /// Report blocks that follow the project get pages for the rows added or removed: a step of their own, which
    /// [`Session::run_command`] joins to the command's.
    fn follow_report_blocks(&mut self) -> Result<(), String> {
        if !self.project()?.report_blocks.iter().any(|b| b.auto) {
            return Ok(());
        }
        let an = self.analysis()?;
        // Read first: the project is copied and compared only when a block gets pages, not after every command.
        if !openecraft_core::report_blocks::outdated(self.project()?, &an) {
            return Ok(());
        }
        self.edit_typed("follow_report_blocks", |prj| {
            engine::stats::cloned_project();
            let mut next = prj.clone();
            openecraft_core::report_blocks::follow(&mut next, &an);
            Ok((next, ()))
        })
    }

    /// The state of the history (none without a project): [`Session::take_back`] returns to it.
    pub fn state(&self) -> Option<u64> {
        self.history.as_ref().map(History::state)
    }

    /// Puts back the project as it was before a failed tool, at the state `state` with the project `before`: the steps
    /// it made are undone. A tool that replaced the whole project (opened one) left no step to undo back to that state:
    /// the one before is put back the same way, as a replacement. A tool that made no step touches nothing (the
    /// projects are not compared: one holding a value that is no number never equals itself).
    pub fn take_back(&mut self, state: Option<u64>, before: Project) {
        while self.state() != state && self.can_undo() && self.undo().is_ok_and(|done| done) {}
        if self.project.is_some() && self.state() != state && !self.can_undo() {
            if let Some(h) = &mut self.history {
                h.replace(&before, "take_back");
            }
            self.project = Some(before);
        }
    }

    /// After a tool: a project folder takes its changes at once. Every change of the tool is a step of its own
    /// ([`Session::edit_typed`], [`Session::run_command`]), so there is nothing left to record.
    pub fn commit(&mut self) {
        self.write_folder();
    }

    /// Why the host of the project folder refused the steps of the last write, once ([`Session::forward`]).
    pub(crate) fn host_refused(&mut self) -> Result<(), String> {
        self.refused.take().map_or(Ok(()), Err)
    }

    pub fn can_undo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_undo())
    }

    pub fn can_redo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_redo())
    }

    /// Undoes the last change; false if there is none.
    pub fn undo(&mut self) -> Result<bool, String> {
        let (Some(h), Some(prj)) = (&mut self.history, &mut self.project) else { return Err(no_project()) };
        let can = h.can_undo();
        let refused = h.undo(prj);
        self.write_folder();
        refused.map_or(Ok(can), Err).and_then(|can| self.host_refused().map(|()| can))
    }

    pub fn redo(&mut self) -> Result<bool, String> {
        let (Some(h), Some(prj)) = (&mut self.history, &mut self.project) else { return Err(no_project()) };
        let can = h.can_redo();
        let refused = h.redo(prj);
        self.write_folder();
        refused.map_or(Ok(can), Err).and_then(|can| self.host_refused().map(|()| can))
    }
}

impl Drop for Session {
    /// The folder this run hosts gets what it lacks, and a guest takes it over.
    fn drop(&mut self) {
        self.leave_hosting();
    }
}

/// Reads a project file, the index of a split project or an archive (`true`), only to read
/// it: a project folder gets no open cache and is not remembered for a save.
pub fn read_project(path: &Path) -> Result<(Project, Conversion, bool), String> {
    openecraft_core::projects::peek_path(path)
}

/// [`read_project`] of a project written over next (`vault_open`, `convert_project` in place):
/// the files of a project folder are remembered for the save that follows, its open cache is
/// not written ([`openecraft_core::projects::read_path`]).
pub fn read_project_to_write(path: &Path) -> Result<(Project, Conversion, bool), String> {
    openecraft_core::projects::read_path(path)
}

/// The fixups after every change of a tool: devices placed in any way get their hidden id now (project folders), so it
/// stays the same in every write; library items added, removed or renamed get and keep their ids, as in the editor.
fn fixups(prj: &mut Project, folder: bool, history: Option<&History>) {
    if folder {
        prj.sync_device_ids();
    }
    if let Some(h) = history {
        prj.follow_library_ids(h.committed());
    }
}

/// Runs `f` with the steps it makes coming from `origin`.
fn with_origin<T>(h: &mut History, origin: engine::Origin, f: impl FnOnce(&mut History) -> T) -> T {
    let own = std::mem::replace(&mut h.origin, origin);
    let r = f(h);
    h.origin = own;
    r
}

fn no_project() -> String {
    tr("No project is open: use open_project or new_project first").to_string()
}

/// Keeps the original of a project of an older format before it is written over
/// ([`openecraft_core::store::backup_original`]).
pub fn backup_original(path: &Path, conv: &Conversion) -> Result<(), String> {
    openecraft_core::store::backup_original(path, conv, None).map(|_| ())
}

/// Replays the lines of the journal of the project folder of `manifest` that its files lack
/// over `prj`, the project of the files (`openecraft_core::store::replay`): the project of
/// the files (normalised) when the replay changed `prj`, and what it did; none when there is
/// nothing to replay. A run of the command line keeps no journal: the next write of the
/// project puts the replayed changes into the files ([`drop_replayed`]).
fn replay_journal(manifest: &Path, prj: &mut Project) -> Option<(Option<Project>, replay::Replayed)> {
    let dir = manifest.parent()?;
    let pending = replay::pending(&openecraft_core::fsys::Native, dir).ok().filter(|p| !p.is_empty() || p.has_live())?;
    let foreign = ProjectFolderStore::open(manifest).ok().and_then(|store| store.changed_since_fold()).is_none_or(|changed| !changed.is_empty());
    prj.normalize();
    let base = prj.clone();
    let replayed = pending.replay(prj, foreign);
    Some((replayed.report.changed().then_some(base), replayed))
}

/// The transaction of a step of the log: an undo or redo with the command `undo` or `redo`.
fn step_txn(e: &engine::log::Entry) -> engine::Txn {
    match e.kind {
        engine::Kind::Do => e.txn.clone(),
        engine::Kind::Undo => engine::Txn { command: "undo".into(), ..e.txn.clone() },
        engine::Kind::Redo => engine::Txn { command: "redo".into(), ..e.txn.clone() },
    }
}

/// The program that hosts the project folder of `manifest` on this computer, which has
/// folded its journal into the files (`store::local`); none when no program hosts it. One
/// that does not answer gives why: the run reads the files and writes nothing. An error
/// when its session file cannot be read.
fn join_host(manifest: &Path) -> Result<Option<Result<local::Client, String>>, String> {
    let Some(dir) = manifest.parent() else { return Ok(None) };
    match local::Client::join(&openecraft_core::fsys::Native, dir)? {
        local::Join::Alone => Ok(None),
        local::Join::Joined(client) => Ok(Some(match client.fold() {
            Ok(_) => Ok(client),
            Err(e) => Err(tr_fmt!("{}: the project is read as its files are, and its changes are not written", e)),
        })),
    }
}

/// The folder `dir` holds the replayed changes up to `seq`: the number is recorded as folded
/// and the replayed segments go. Best effort: the lines left are applied already at the next replay.
fn drop_replayed(dir: &Path, segments: &[String], seq: u64) {
    let fs = openecraft_core::fsys::Native;
    let Ok(folded) = journal::folded_seq(&fs, dir) else { return };
    // An editor that opened the folder since: its lines are not in the files.
    let seq = journal::live_floor(&fs, dir, None).map_or(seq, |first| seq.min(first - 1));
    if journal::write_seq(&fs, dir, folded.max(seq)).is_ok() {
        replay::drop_replayed(&fs, dir, segments, folded.max(seq));
    }
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

#[cfg(test)]
mod tests;
