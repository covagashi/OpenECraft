//! A worker of the private file system without a browser, for the tests of the autosave.

use super::*;
use openecraft_core::fsys::mirror::{self, Answer};
use openecraft_core::fsys::MemoryFs;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What a test changes of a [`Disk`] after the folder took it.
#[derive(Default)]
pub(crate) struct Control {
    /// The worker stopped with this message (its error event, the private file system revoked).
    pub stopped: RefCell<Option<String>>,
    /// Batches fail with this message (the quota, a browser without `move`).
    pub failing: RefCell<Option<String>>,
    /// Batches are taken, and neither made nor answered (the worker ends before).
    pub silent: Cell<bool>,
    /// The changes made, in order.
    pub log: RefCell<Vec<mirror::Change>>,
    /// The unlocks of the folder asked for.
    pub unlocks: Cell<usize>,
    /// Batches are kept, not made, while set (a worker slower than the page); the next send
    /// after it is cleared makes them in order.
    pub slow: Cell<bool>,
}

/// The worker of a page without a browser: it makes the batches on `disk` at once, as
/// `opfs.js` does, and answers a load at the next poll with a snapshot of `disk`.
pub(crate) struct Disk {
    pub disk: Arc<MemoryFs>,
    /// The lock of the folder: false, another tab holds it.
    pub held: bool,
    /// A load fails with this message.
    pub unreadable: Option<String>,
    /// The loads asked for, answered at the next poll.
    pub loads: RefCell<Vec<(u64, PathBuf, u64)>>,
    /// The batches kept while the worker is slow ([`Control::slow`]).
    pub kept: RefCell<Vec<mirror::Batch>>,
    pub control: Rc<Control>,
}

impl Disk {
    pub fn new(disk: &Arc<MemoryFs>) -> Disk {
        Disk { disk: disk.clone(), held: true, unreadable: None, loads: RefCell::default(), kept: RefCell::default(), control: Rc::default() }
    }
}

impl Worker for Disk {
    fn send(&self, mirror: &MirrorFs) {
        let batch = mirror::Batch::decode(&mirror.take().encode().unwrap()).unwrap();
        let mut kept = self.kept.borrow_mut();
        if !batch.changes.is_empty() {
            kept.push(batch);
        }
        if self.control.slow.get() {
            return;
        }
        for batch in std::mem::take(&mut *kept) {
            self.make(mirror, batch);
        }
    }

    fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        self.answer(mirror)
    }

    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()> {
        self.loads.borrow_mut().push((mirror.id(), folder.to_path_buf(), mirror.handed()));
        Ok(())
    }

    fn lock(&self, _folder: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn unlock(&self, _folder: &Path) {
        self.control.unlocks.set(self.control.unlocks.get() + 1);
    }

    fn held(&self, _folder: &Path) -> Option<bool> {
        Some(self.held)
    }

    fn stopped(&self) -> Option<String> {
        self.control.stopped.borrow().clone()
    }
}

impl Disk {
    /// Makes the changes of `batch` on the disk and confirms them, as `opfs.js` does.
    fn make(&self, mirror: &MirrorFs, batch: mirror::Batch) {
        // A stopped worker fails the mirror at the first change not confirmed, as `OpfsWorker::send` does.
        if let Some(why) = self.control.stopped.borrow().clone().or_else(|| self.control.failing.borrow().clone()) {
            mirror.fail(batch.mirror, batch.first, &why);
            return;
        }
        if self.control.silent.get() {
            return;
        }
        for change in &batch.changes {
            mirror::apply(&*self.disk, change).unwrap();
        }
        self.control.log.borrow_mut().extend(batch.changes.iter().cloned());
        mirror.confirm(batch.mirror, batch.last());
    }

    /// Answers the loads asked for with the folders as the disk holds them.
    fn answer(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        let loads = std::mem::take(&mut *self.loads.borrow_mut());
        loads
            .into_iter()
            .filter_map(|(id, path, as_of)| {
                let answer = match &self.unreadable {
                    Some(message) => Answer::NotLoaded { mirror: id, path, message: message.clone() },
                    None => {
                        self.disk.create_dir_all(&path).unwrap();
                        // With the times of the files, as `opfs.js` sends them.
                        let snapshot = mirror::encode_timed_snapshot(id, &mirror::snapshot(&*self.disk, &path).unwrap(), &mirror::times(&*self.disk, &path).unwrap()).unwrap();
                        Answer::Loaded { mirror: id, path, as_of, snapshot }
                    }
                };
                mirror.answer(answer)
            })
            .collect()
    }
}

/// A folder on `worker`, pumped until it is open or refused.
pub(crate) fn opened(worker: Disk) -> Folder {
    let mut folder = Folder::with_worker(Arc::new(MirrorFs::new(9)), Box::new(worker));
    for _ in 0..4 {
        folder.pump();
    }
    folder
}
