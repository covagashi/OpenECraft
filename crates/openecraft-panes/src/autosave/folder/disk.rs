//! A worker of the private file system without a browser, for the tests of the autosave.

use super::*;
use openecraft_core::fsys::mirror::{self, Answer};
use openecraft_core::fsys::MemoryFs;
use std::cell::RefCell;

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
}

impl Disk {
    pub fn new(disk: &Arc<MemoryFs>) -> Disk {
        Disk { disk: disk.clone(), held: true, unreadable: None, loads: RefCell::default() }
    }
}

impl Worker for Disk {
    fn send(&self, mirror: &MirrorFs) {
        let batch = mirror::Batch::decode(&mirror.take().encode().unwrap()).unwrap();
        for change in &batch.changes {
            mirror::apply(&*self.disk, change).unwrap();
        }
        if !batch.changes.is_empty() {
            mirror.confirm(batch.mirror, batch.last());
        }
    }

    fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        let loads = std::mem::take(&mut *self.loads.borrow_mut());
        loads
            .into_iter()
            .filter_map(|(id, path, as_of)| {
                let answer = match &self.unreadable {
                    Some(message) => Answer::NotLoaded { mirror: id, path, message: message.clone() },
                    None => {
                        self.disk.create_dir_all(&path).unwrap();
                        let snapshot = mirror::encode_snapshot(id, &mirror::snapshot(&*self.disk, &path).unwrap()).unwrap();
                        Answer::Loaded { mirror: id, path, as_of, snapshot }
                    }
                };
                mirror.answer(answer)
            })
            .collect()
    }

    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()> {
        self.loads.borrow_mut().push((mirror.id(), folder.to_path_buf(), mirror.handed()));
        Ok(())
    }

    fn lock(&self, _folder: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn held(&self, _folder: &Path) -> Option<bool> {
        Some(self.held)
    }

    fn stopped(&self) -> Option<String> {
        None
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
