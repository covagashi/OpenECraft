//! The autosaved project and parts database: kept in the app's [`Store`] (IndexedDB in
//! the browser, whose local storage is too small for large projects), read back
//! asynchronously at start-up. In the browser the project goes to a project folder on the
//! private file system instead ([`folder`]), and a project an earlier version autosaved in
//! IndexedDB moves there. No UI code; `App` calls it.

use crate::session::Session;
use openecraft_parts::PartsDb;
use openecraft_ui::io::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub mod folder;

const PROJECT: &str = "project";
const PARTS: &str = "parts_db";
/// Where the last project was autosaved beside a folder of the private file system:
/// [`IN_STORE`] (a tab without the folder, a folder that failed, the close) or [`IN_FOLDER`].
/// The newer copy is restored; none written: the folder's.
const WHERE: &str = "project_where";
const IN_STORE: &[u8] = b"store";
const IN_FOLDER: &[u8] = b"folder";

/// What a copy of the project written to the store tells of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// No folder of the private file system beside the store (the desktop).
    Alone,
    /// Newer than the folder's: changes of a project read from the newest copy.
    Newer,
    /// Not newer than the folder's: the folder was never read and the session did not come
    /// from the newest copy (the start-up project, an older copy of the store).
    Older,
}

/// What the autosave has to tell of the folder of the private file system, with the reason
/// ([`Autosave::take_trouble`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// A save did not reach the folder: the project goes to the store from now on, also this
    /// state of it at once (the caller saves again).
    Unsaved(String),
    /// The folder holds the project of the last session but could not be read: it stays there
    /// and comes back at the next start that can, over what is drawn until then.
    Unread(String),
}

/// Writes the packed project to `store` and, beside a folder (the browser's private file
/// system), whether it is the newer copy: [`Mark::Newer`] only once the project is written,
/// so that an older copy left in the store is never told newer. Beside a folder a project that
/// could not be packed ([`packed`]) leaves both copies as they are.
pub(crate) fn store_project(store: &Store, packed: String, mark: Mark) {
    if mark != Mark::Alone && (packed.is_empty() || openecraft_core::archive::not_packed(&packed)) {
        return;
    }
    if mark == Mark::Older {
        store.store(WHERE, IN_FOLDER.to_vec());
    }
    store.store(PROJECT, packed.into_bytes());
    if mark == Mark::Newer {
        store.store_after(WHERE, IN_STORE.to_vec(), PROJECT);
    }
}

/// The recovery copy of the project of `session` (`prj`, a clone of it). One with a drawing that
/// cannot be read is not kept without it: the start would write it over the folder. Nothing is kept
/// when the folder has every change (`folder`, [`in_folder`]), which the start reads again;
/// otherwise the copy says why there is none (`archive::unpack` gives it).
pub fn packed(prj: &openecraft_core::model::Project, folder: bool) -> String {
    let text = openecraft_core::archive::pack(prj);
    if folder && openecraft_core::archive::not_packed(&text) { String::new() } else { text }
}

/// Whether the project folder has every change of the project.
pub fn in_folder(session: &Session) -> bool {
    session.saves_per_operation() && !session.dirty()
}

pub struct Autosave {
    store: Store,
    /// The stored project is still expected: it replaces the start-up project unless
    /// that was changed or replaced meanwhile.
    awaiting_project: bool,
    /// The stored parts database is still expected; the start-up one, which it replaces
    /// unless the parts were changed meanwhile.
    awaiting_parts: Option<PartsDb>,
    /// The write of the last `save` on another thread.
    writing: Option<std::thread::JoinHandle<()>>,
    /// History state of the project given to the last write, until it is known written.
    handed: Option<u64>,
    /// The last write has no project, as a drawing cannot be read ([`packed`]): no recovery copy.
    without: Arc<AtomicBool>,
    /// History state and time (`now_text`) of the last project known to be written.
    backup: Option<(u64, String)>,
    /// The stored copy could not be read (a newer version's): it is not replaced while
    /// the session is untouched ([`Autosave::keeps_stored`]).
    pub foreign_copy: bool,
    /// Why a stored copy could not be read, until the app tells it.
    pub refused: Option<String>,
    /// History revision of the session when the start-up was done (`Autosave::started`):
    /// replacements of the start-up are not changes of the user.
    start_rev: u64,
    /// The project folder on the private file system of the browser, which takes the
    /// project instead of the store while it is open.
    folder: Option<folder::Folder>,
    /// The project read from the store, kept until the folder tells whether it holds one.
    from_store: Option<Option<Vec<u8>>>,
    /// The store holds a project the folder took over or one older than the folder's: emptied
    /// once the folder holds the project, and told when it moved there from an earlier
    /// version (true).
    moving: Option<bool>,
    /// Where the last project was autosaved ([`WHERE`]) is still expected.
    awaiting_where: bool,
    /// The store's copy is newer than the folder's ([`IN_STORE`]).
    store_newer: bool,
    /// The folder's copy is newer than the store's ([`IN_FOLDER`]).
    folder_newer: bool,
    /// The session came from the newest copy, or the folder was read: only then are its
    /// changes newer than the folder's ([`Mark`]).
    newest: bool,
    /// The generation (`Prj::generation`) of the project a copy beside the folder holds
    /// (restored, written to the store, made by the worker): written again only once it
    /// changed, so that a tab that changed nothing never outranks the copy of another.
    kept: Option<u64>,
    /// The generation of the last save to the folder, kept once the worker made it.
    to_folder: Option<u64>,
    /// The last save to the folder changed the project: [`IN_FOLDER`] is written once the
    /// worker made it.
    mark_folder: bool,
    /// The project moved from the store into the folder: told once ([`Autosave::take_moved`]).
    moved: bool,
    /// What went wrong with the folder, until the app tells it.
    trouble: Option<Trouble>,
}

impl Autosave {
    /// Transfers the outstanding write to the closing worker; never joins on the UI. The last
    /// value: how the project of `session` is written ([`store_project`]); none: a copy beside
    /// the folder of the private file system holds it already.
    pub fn closing(&mut self, session: &Session) -> (Option<std::thread::JoinHandle<()>>, Store, bool, Option<Mark>) {
        (self.writing.take(), self.store.clone(), !self.awaiting_project && self.awaiting_parts.is_none(), self.mark(session))
    }

    /// How a copy of `session` written to the store tells of itself; none: beside the folder
    /// a copy of it is kept already.
    fn mark(&self, session: &Session) -> Option<Mark> {
        if self.folder.is_none() {
            Some(Mark::Alone)
        } else if self.kept == Some(session.prj.generation()) {
            None
        } else if self.newest {
            Some(Mark::Newer)
        } else {
            Some(Mark::Older)
        }
    }

    /// Starts reading the stored project and parts database (`parts`: the database the
    /// app starts with).
    pub fn start(store: Store, ctx: &egui::Context, parts: &PartsDb) -> Autosave {
        store.load(ctx, PROJECT);
        store.load(ctx, PARTS);
        store.load(ctx, WHERE);
        Autosave {
            store,
            awaiting_project: true,
            awaiting_parts: Some(parts.clone()),
            writing: None,
            handed: None,
            without: Arc::default(),
            backup: None,
            foreign_copy: false,
            refused: None,
            start_rev: 1,
            folder: None,
            from_store: None,
            moving: None,
            moved: false,
            trouble: None,
            awaiting_where: true,
            store_newer: false,
            folder_newer: false,
            newest: false,
            kept: None,
            to_folder: None,
            mark_folder: false,
        }
    }

    /// Keeps the project in `folder` (the browser's private file system; none on the
    /// desktop) instead of the store.
    pub fn with_folder(mut self, folder: Option<folder::Folder>) -> Autosave {
        self.folder = folder;
        self
    }

    /// The project of the store moved into the folder of the private file system: true once.
    pub fn take_moved(&mut self) -> bool {
        std::mem::take(&mut self.moved)
    }

    /// What went wrong with the folder of the private file system: once.
    pub fn take_trouble(&mut self) -> Option<Trouble> {
        self.trouble.take()
    }

    /// Why the folder failed, for [`Trouble`].
    fn why(&self) -> String {
        self.folder.as_ref().and_then(folder::Folder::failure).unwrap_or_default()
    }

    /// The folder takes the project.
    fn in_folder(&self) -> bool {
        self.folder.as_ref().is_some_and(folder::Folder::is_open)
    }

    /// Takes values that finished loading. Returns true if the project was replaced.
    pub fn poll(&mut self, session: &mut Session, parts: &mut PartsDb) -> bool {
        let mut replaced = false;
        let waiting = self.awaiting_project || self.awaiting_parts.is_some();
        let open = self.in_folder();
        if let Some(folder) = &mut self.folder {
            folder.pump();
        }
        if open && !self.in_folder() {
            self.trouble = Some(Trouble::Unsaved(self.why()));
        }
        while let Some((key, value)) = self.store.poll() {
            match key.as_str() {
                PROJECT => self.from_store = Some(value),
                WHERE => {
                    self.awaiting_where = false;
                    self.store_newer = value.as_deref() == Some(IN_STORE);
                    self.folder_newer = value.as_deref() == Some(IN_FOLDER);
                }
                PARTS => {
                    let start = self.awaiting_parts.take();
                    let db = value.and_then(|v| PartsDb::from_json(std::str::from_utf8(&v).ok()?));
                    if let Some(db) = db.filter(|_| start.as_ref() == Some(parts)) {
                        *parts = db;
                    }
                }
                _ => {}
            }
        }
        // The project once the folder told whether it holds one and the store which copy is newer.
        let decided = self.folder.as_ref().is_none_or(|f| f.decided() && !self.awaiting_where);
        if self.awaiting_project && decided {
            if let Some(value) = self.from_store.take() {
                replaced |= self.take_project(session, value);
            }
        }
        // The copy of the store goes once the folder holds the project, which is then the newer one.
        let written = self.folder.as_ref().is_some_and(folder::Folder::written);
        if let Some(tell) = self.moving.filter(|_| written) {
            self.store.store(PROJECT, Vec::new());
            self.moving = None;
            self.moved = tell;
        }
        if let Some(generation) = self.to_folder.filter(|_| written) {
            if self.mark_folder {
                self.store.store(WHERE, IN_FOLDER.to_vec());
            }
            (self.kept, self.to_folder, self.mark_folder) = (Some(generation), None, false);
        }
        // The last save is lost with the folder: no copy of it is claimed.
        if self.to_folder.is_some() && !self.in_folder() {
            (self.to_folder, self.mark_folder, self.handed) = (None, false, None);
        }
        if waiting && !self.awaiting_project && self.awaiting_parts.is_none() {
            // An undo step only when a part gets linked, as before; nothing to link: nothing is written (an edit still
            // open stays open).
            let before: &openecraft_core::model::Project = &session.prj;
            let mut linked = before.clone();
            openecraft_core::parts::link_unassigned_plc_parts(&mut linked, parts, None);
            if !openecraft_core::engine::diff(before, &linked).is_empty() {
                let _ = crate::app::edit_copy(session, "link_unassigned_plc_parts", |prj| {
                    openecraft_core::parts::link_unassigned_plc_parts(prj, parts, None);
                    Ok(())
                });
            }
        }
        replaced
    }

    /// Takes the stored project, `value` of the store, or the folder's: the newer copy.
    fn take_project(&mut self, session: &mut Session, value: Option<Vec<u8>>) -> bool {
        let mut replaced = false;
        let waited = std::mem::take(&mut self.awaiting_project);
        let in_folder = self.folder.as_ref().and_then(folder::Folder::project);
        // A folder that failed before it was read may hold a newer project than any other copy.
        let folder_read = self.folder.as_ref().is_some_and(folder::Folder::read);
        // The start-up project (or the user's edits of it) is the newest when the folder was read.
        if waited {
            self.newest = folder_read;
        }
        let stored = value.filter(|v| !v.is_empty()).map(|v| openecraft_core::archive::unpack(&String::from_utf8_lossy(&v)));
        // The store's copy is the newer one when it was written last (a tab without the folder,
        // a folder that failed, the close) or the folder holds none.
        let from_store = stored.is_some() && (in_folder.is_none() || self.store_newer);
        let (folder_empty, store_readable) = (in_folder.is_none(), stored.as_ref().is_some_and(Result::is_ok));
        let unpacked = if from_store { stored } else { in_folder };
        if waited && self.folder.is_some() && !folder_read && self.folder_newer && unpacked.is_none() {
            self.trouble = Some(Trouble::Unread(self.why()));
        }
        let unreadable = unpacked.as_ref().and_then(|r| r.as_ref().err().cloned());
        let prj = unpacked.and_then(Result::ok);
        if let Some(prj) = prj.filter(|_| waited && session.untouched()) {
            // Unsaved changes at the last close stay unsaved.
            let unsaved = session.dirty();
            *session = Session::new(prj, session.file_name.clone());
            if unsaved {
                session.mark_unsaved();
            }
            // The copy is ours (the eframe copy App::new could not read is replaced by it).
            self.foreign_copy = false;
            self.started(session);
            replaced = true;
            self.newest = folder_read || (from_store && !self.folder_newer);
            self.kept = Some(session.prj.generation());
            if self.in_folder() && store_readable {
                // The copy of the store moves into the folder (told when it is an earlier
                // version's, the folder holding none); one older than the folder's is let go.
                self.moving = Some(from_store && folder_empty);
            }
        } else if let Some(error) = unreadable.filter(|_| waited) {
            self.foreign_copy = true;
            self.refused.get_or_insert(error);
            if self.untouched(session) {
                // Saving the start-up project must not replace the file of the copy.
                *session = Session::new(session.prj.clone(), None);
                self.started(session);
                replaced = true;
            }
        }
        replaced
    }

    /// Writes the project and the parts database (not before the stored ones arrived,
    /// which would be overwritten by the start-up values). Returns whether the store
    /// has worked so far: until it does, the caller keeps both in eframe's storage too.
    /// Once it works, they are packed and written on another thread (after the write
    /// before has finished), so that the editor does not wait for it.
    pub fn save(&mut self, session: &Session, parts: &PartsDb) -> bool {
        let project = (!self.awaiting_project && !self.keeps_stored(session)).then(|| session.prj.clone());
        if project.is_some() {
            self.handed = Some(session.history.state());
        }
        let generation = session.prj.generation();
        // The folder of the private file system takes the project; one that fails leaves it to the store.
        let project = match (project, &mut self.folder) {
            (Some(prj), Some(folder)) if folder.is_open() => match folder.save(&prj) {
                Ok(()) => {
                    // A save that changed nothing (eframe saves every 30 seconds) does not tell the
                    // folder newer than a copy another tab kept in the store meanwhile.
                    self.mark_folder |= self.kept != Some(generation) || self.moving.is_some();
                    self.to_folder = Some(generation);
                    None
                }
                Err(e) => {
                    log::warn!("The autosave goes back to IndexedDB: {e}");
                    self.trouble = Some(Trouble::Unsaved(e));
                    Some(prj)
                }
            },
            (project, _) => project,
        };
        // Beside the folder the store takes a copy only once it changed.
        let mark = project.as_ref().and_then(|_| self.mark(session));
        let project = project.filter(|_| mark.is_some());
        if project.is_some() && self.folder.is_some() {
            (self.kept, self.to_folder, self.mark_folder) = (Some(generation), None, false);
        }
        let mark = mark.unwrap_or(Mark::Alone);
        let parts = self.awaiting_parts.is_none().then(|| parts.clone());
        let store = self.store.clone();
        let (folder, without) = (in_folder(session), self.without.clone());
        let write = move || {
            if let Some(prj) = project {
                let text = packed(&prj, folder);
                without.store(text.is_empty() || openecraft_core::archive::not_packed(&text), Ordering::Release);
                store_project(&store, text, mark);
            }
            if let Some(parts) = parts {
                store.store(PARTS, parts.to_json().into_bytes());
            }
        };
        self.finish();
        if openecraft_core::analysis::threads() < 2 || !self.store.works() {
            write();
        } else {
            self.writing = Some(std::thread::spawn(write));
        }
        !self.awaiting_project && self.awaiting_parts.is_none() && self.store.works()
    }

    /// The stored copy, which could not be read, stays: nothing replaced or changed the
    /// start-up project yet. Its file name stays stored too.
    pub fn keeps_stored(&self, session: &Session) -> bool {
        self.foreign_copy && self.untouched(session)
    }

    /// The start-up is done: what it opened or replaced is no change of the user.
    pub fn started(&mut self, session: &Session) {
        self.start_rev = session.history.rev;
    }

    fn untouched(&self, session: &Session) -> bool {
        session.history.rev == self.start_rev
    }

    /// The history state and the time of the last project that was actually written to
    /// the store (or the folder): a recovery copy is claimed only for it. A write under way,
    /// one that failed and the fallback to eframe's storage do not count.
    pub fn backup(&mut self) -> Option<&(u64, String)> {
        let written = match &self.folder {
            Some(folder) if folder.is_open() => folder.written(),
            _ => self.writing.as_ref().is_none_or(|w| w.is_finished()) && self.store.stored(PROJECT),
        };
        if written {
            if let Some(state) = self.handed.take().filter(|_| !self.without.load(Ordering::Acquire)) {
                self.backup = Some((state, openecraft_ui::io::now_text()));
            }
        }
        self.backup.as_ref()
    }

    /// Waits for the write on another thread (before the app ends).
    pub fn finish(&mut self) {
        if let Some(w) = self.writing.take() {
            let _ = w.join();
        }
    }
}


impl Autosave {
    /// Writes to `store` from now on: for the tests of this crate and of the editor (feature
    /// `test-support`).
    #[cfg(any(test, feature = "test-support"))]
    pub fn use_store_for_test(&mut self, store: Store) {
        self.store = store;
    }
}

#[cfg(test)]
mod tests;
