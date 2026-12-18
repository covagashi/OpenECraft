//! Prepare the last autosave and write the cache of a project folder without blocking the
//! closing window.

use crate::{autosave::Autosave, jobs::Job, session::Session};
use openecraft_core::macros::MacroLibrary;
use openecraft_i18n::tr_const;
use openecraft_parts::PartsDb;
use std::collections::HashMap;
use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const STEPS: [&str; 5] = [
    tr_const!("Waiting for the previous autosave"),
    tr_const!("Saving the recovery project"),
    tr_const!("Saving the parts database"),
    tr_const!("Preparing the macro library"),
    tr_const!("Writing the cache of the project folder"),
];

pub struct Shutdown {
    job: Job<Prepared>,
    step: Arc<AtomicUsize>,
    pub prepared: Option<Prepared>,
    pub error: Option<String>,
    /// The project folders whose open cache the close writes, the one in front first.
    pub cache_folders: Vec<PathBuf>,
}

/// The longest the close waits for the last writes of the open cache: it is best effort, and
/// a folder on a share that is slow or stopped answering must not keep the window open. A
/// write not over by then is stopped and the cache before stays; the next open reads the
/// files changed since.
const CACHE_WAIT: Duration = Duration::from_secs(3);

/// The last write of the open cache, given the question whether to stop.
type CacheWrite = Box<dyn FnOnce(&dyn Fn() -> bool) + Send>;

/// Whether writes of the open cache handed over before are still running.
type Handed = Box<dyn Fn() -> bool + Send>;

impl Shutdown {
    /// `session`: the project in front; `others`: those of the other project windows, whose
    /// open caches are written too.
    pub fn start(autosave: &mut Autosave, session: &Session, others: &[&Session], parts: &PartsDb, macros: &MacroLibrary, ctx: &egui::Context) -> Self {
        // The open caches of the project folders as their last commits left them (`Session::closing_cache_write`).
        let caches = std::iter::once(session)
            .chain(others.iter().copied())
            .filter_map(Session::closing_cache_write)
            .map(|write| -> (PathBuf, CacheWrite) {
                let folder = write.folder().to_path_buf();
                (folder, Box::new(move |stop| {
                    let _ = write.run(stop);
                }))
            })
            .collect();
        // The writes handed to the writer of the process before: by the first commit of a minute,
        // an open that read files or a save.
        let writer = openecraft_core::store::cache::background_writer();
        let handed: Handed = Box::new(move || writer.as_ref().is_some_and(openecraft_core::store::cache::Writer::busy));
        Self::start_with(autosave, session, parts, macros, ctx, caches, handed, CACHE_WAIT)
    }

    /// [`Shutdown::start`] with the last writes of the cache `caches` (their folders and
    /// writes) and the writes `handed` over before, waited for at most `wait` together.
    #[allow(clippy::too_many_arguments)]
    fn start_with(autosave: &mut Autosave, session: &Session, parts: &PartsDb, macros: &MacroLibrary, ctx: &egui::Context, caches: Vec<(PathBuf, CacheWrite)>, handed: Handed, wait: Duration) -> Self {
        let cache_folders = caches.iter().map(|(folder, _)| folder.clone()).collect();
        let step = Arc::new(AtomicUsize::new(0));
        let progress = step.clone();
        // A stored copy this version could not read stays (`Autosave::keeps_stored`).
        let project = (!autosave.keeps_stored(session)).then(|| session.prj.clone());
        let folder = crate::autosave::in_folder(session);
        // Beside a folder of the private file system the close writes a project that changed to IndexedDB,
        // which the worker need not have finished: that copy is the newer one at the next start.
        let (previous, store, ready, mark) = autosave.closing(session);
        let (parts, macros) = (parts.clone(), macros.clone());
        let job = Job::start(String::new(), ctx, move || {
            if let Some(previous) = previous {
                let _ = previous.join();
            }
            progress.store(1, Ordering::Relaxed);
            let mut prepared = Prepared::default();
            if let Some(project) = project {
                let packed = crate::autosave::packed(&project, folder);
                if let Some(mark) = mark.filter(|_| ready) {
                    crate::autosave::store_project(&store, packed.clone(), mark);
                }
                // Unchanged beside the folder: a copy holds it already.
                let project_ok = ready && (mark.is_none() || store.works());
                prepared.set_string("project_packed", if project_ok { String::new() } else { packed });
            }
            progress.store(2, Ordering::Relaxed);
            if ready {
                store.store("parts_db", parts.to_json().into_bytes());
            }
            if ready && store.works() {
                prepared.set_string("parts_db", String::new());
            } else {
                prepared.set_string("parts_db", parts.to_json());
            }
            progress.store(3, Ordering::Relaxed);
            prepared.set_string("macros", macros.to_json());
            progress.store(4, Ordering::Relaxed);
            // The last writes of the cache, one folder after the other, then those handed over
            // before (each stops for a newer one of its folder), waited for a moment only. No
            // clock without them (the web editor has none of either).
            if caches.is_empty() && !handed() {
                return prepared;
            }
            let until = Instant::now() + wait;
            if !caches.is_empty() {
                finish_within(
                    Box::new(move |stop| {
                        for (_, write) in caches {
                            write(stop);
                        }
                    }),
                    until,
                );
            }
            while handed() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            prepared
        });
        Self { job, step, prepared: None, error: None, cache_folders }
    }

    pub fn step(&self) -> usize {
        self.step.load(Ordering::Relaxed).min(STEPS.len() - 1)
    }

    pub fn poll(&mut self) -> bool {
        if let Some(result) = self.job.take() {
            match result {
                Ok(prepared) => self.prepared = Some(prepared),
                Err(error) => self.error = Some(error),
            }
        }
        self.prepared.is_some()
    }
}

/// Runs `write` beside the closing job and waits for it at most `until`; then it is asked to
/// stop, and the window closes without it (a write stuck on a share ends with the process).
fn finish_within(write: CacheWrite, until: Instant) {
    let stop = Arc::new(AtomicBool::new(false));
    let (done, over) = std::sync::mpsc::channel();
    let asked = stop.clone();
    openecraft_ui::io::background(move || {
        write(&|| asked.load(Ordering::Relaxed));
        let _ = done.send(());
    });
    if over.recv_timeout(until.saturating_duration_since(Instant::now())).is_err() {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Values already encoded for eframe's final save, including its recovery fallback.
#[derive(Default)]
pub struct Prepared(HashMap<String, String>);

impl Prepared {
    pub fn apply(&self, storage: &mut dyn eframe::Storage) {
        for (key, value) in &self.0 {
            storage.set_string(key, value.clone());
        }
    }
}

use eframe::Storage;

impl Storage for Prepared {
    fn get_string(&self, key: &str) -> Option<String> { self.0.get(key).cloned() }
    fn set_string(&mut self, key: &str, value: String) { self.0.insert(key.into(), value); }
    fn remove_string(&mut self, key: &str) { self.0.remove(key); }
    fn flush(&mut self) {}
}

#[cfg(test)]
mod tests;
