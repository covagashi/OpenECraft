//! The autosaved project and parts database: kept in the app's [`Store`] (IndexedDB in
//! the browser, whose local storage is too small for large projects), read back
//! asynchronously at start-up. In the browser the project goes to a project folder on the
//! private file system instead ([`folder`]), and a project an earlier version autosaved in
//! IndexedDB moves there. No UI code; `App` calls it.

use crate::session::Session;
use openecraft_parts::PartsDb;
use openecraft_ui::io::Store;

pub mod folder;

const PROJECT: &str = "project";
const PARTS: &str = "parts_db";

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
    /// The store holds a project the folder took over: emptied once the folder holds it, and
    /// told when it moved there (true).
    moving: Option<bool>,
    /// The project moved from the store into the folder: told once ([`Autosave::take_moved`]).
    moved: bool,
}

impl Autosave {
    /// Transfers the outstanding write to the closing worker; never joins on the UI.
    pub fn closing(&mut self) -> (Option<std::thread::JoinHandle<()>>, Store, bool) {
        (self.writing.take(), self.store.clone(), !self.awaiting_project && self.awaiting_parts.is_none())
    }

    /// Starts reading the stored project and parts database (`parts`: the database the
    /// app starts with).
    pub fn start(store: Store, ctx: &egui::Context, parts: &PartsDb) -> Autosave {
        store.load(ctx, PROJECT);
        store.load(ctx, PARTS);
        Autosave {
            store,
            awaiting_project: true,
            awaiting_parts: Some(parts.clone()),
            writing: None,
            handed: None,
            backup: None,
            foreign_copy: false,
            refused: None,
            start_rev: 1,
            folder: None,
            from_store: None,
            moving: None,
            moved: false,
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

    /// The folder takes the project.
    fn in_folder(&self) -> bool {
        self.folder.as_ref().is_some_and(folder::Folder::is_open)
    }

    /// Takes values that finished loading. Returns true if the project was replaced.
    pub fn poll(&mut self, session: &mut Session, parts: &mut PartsDb) -> bool {
        let mut replaced = false;
        let waiting = self.awaiting_project || self.awaiting_parts.is_some();
        if let Some(folder) = &mut self.folder {
            folder.pump();
        }
        while let Some((key, value)) = self.store.poll() {
            match key.as_str() {
                PROJECT => self.from_store = Some(value),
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
        // The project once the folder told whether it holds one (it has the last word).
        if self.awaiting_project && self.folder.as_ref().is_none_or(folder::Folder::decided) {
            if let Some(value) = self.from_store.take() {
                replaced |= self.take_project(session, value);
            }
        }
        // The copy of the store goes once the folder holds the project.
        if let Some(tell) = self.moving.filter(|_| self.folder.as_ref().is_some_and(folder::Folder::written)) {
            self.store.store(PROJECT, Vec::new());
            self.moving = None;
            self.moved = tell;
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

    /// Takes the stored project, `value` of the store, or the folder's when it holds one.
    fn take_project(&mut self, session: &mut Session, value: Option<Vec<u8>>) -> bool {
        let mut replaced = false;
        let waited = std::mem::take(&mut self.awaiting_project);
        let value = value.filter(|v| !v.is_empty());
        let in_folder = self.folder.as_ref().and_then(folder::Folder::project);
        if self.in_folder() && value.is_some() {
            // The copy of an earlier version moves into the folder; one beside a folder that
            // holds a project already is only let go.
            self.moving = Some(in_folder.is_none());
        }
        let unpacked = in_folder.or_else(|| value.as_ref().map(|v| openecraft_core::archive::unpack(&String::from_utf8_lossy(v))));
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
        // The folder of the private file system takes the project; one that fails leaves it to the store.
        let project = match (project, &mut self.folder) {
            (Some(prj), Some(folder)) if folder.is_open() => folder.save(&prj).err().map(|e| {
                log::warn!("The autosave goes back to IndexedDB: {e}");
                prj
            }),
            (project, _) => project,
        };
        let parts = self.awaiting_parts.is_none().then(|| parts.clone());
        let store = self.store.clone();
        let write = move || {
            if let Some(prj) = project {
                store.store(PROJECT, openecraft_core::archive::pack(&prj).into_bytes());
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
            if let Some(state) = self.handed.take() {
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
