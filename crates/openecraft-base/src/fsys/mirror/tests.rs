use super::*;
use crate::fsys::{Fs, Lock};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The changes of a batch made on `disk` through the encoded buffer, as by the worker.
fn replay(batch: &Batch, disk: &dyn FileSystem) {
    let decoded = Batch::decode(&batch.encode().unwrap()).unwrap();
    assert_eq!(&decoded, batch, "a batch survives its encoding");
    for change in &decoded.changes {
        apply(disk, change).unwrap_or_else(|e| panic!("{change:?} fails on the disk: {e}"));
    }
}

/// Loads `entries` into `mirror` as a snapshot read after every change handed out.
fn load(mirror: &MirrorFs, entries: Vec<(PathBuf, Option<Vec<u8>>)>) -> io::Result<()> {
    mirror.load(mirror.id(), mirror.logged(), entries)
}

/// Some work of a store: folders, writes, an exclusive create, an atomic save, renames
/// of a file and a folder, removals and flushes.
fn work(fs: &dyn FileSystem, root: &Path) {
    fs.create_dir_all(&root.join("pages")).unwrap();
    fs.write(&root.join("project.json"), b"{}").unwrap();
    fs.create_new(&root.join(".lock"), b"me").unwrap();
    fs.write(&root.join("pages").join("1.json"), b"one").unwrap();
    fs.write_atomic(&root.join("pages").join("1.json"), b"one, changed").unwrap();
    fs.write(&root.join("pages").join("2.json"), b"two").unwrap();
    fs.rename(&root.join("pages").join("2.json"), &root.join("pages").join("3.json")).unwrap();
    fs.create_dir_all(&root.join("old").join("deep")).unwrap();
    fs.write(&root.join("old").join("deep").join("x"), b"x").unwrap();
    fs.rename(&root.join("old"), &root.join("new")).unwrap();
    fs.copy(&root.join("project.json"), &root.join("copy.json")).unwrap();
    fs.flush(&root.join("pages").join("1.json")).unwrap();
    fs.create_dir_all(&root.join("empty")).unwrap();
    fs.remove_dir(&root.join("empty")).unwrap();
    fs.remove_file(&root.join(".lock")).unwrap();
    fs.flush(root).unwrap();
}

#[test]
fn the_disk_ends_as_the_mirror_after_the_replay() {
    let root = Path::new("/opfs/Plant.oecproj");
    let mirror = MirrorFs::new(7);
    work(&mirror, root);
    let disk = MemoryFs::new();
    replay(&mirror.take(), &disk);
    assert_eq!(snapshot(&disk, Path::new("/opfs")).unwrap(), snapshot(&mirror, Path::new("/opfs")).unwrap());
    assert_eq!(disk.read(&root.join("pages").join("1.json")).unwrap(), b"one, changed");
    assert!(disk.is_file(&root.join("new").join("deep").join("x")) && !disk.exists(&root.join(".lock")));
}

#[test]
fn the_mirror_keeps_the_contract_and_the_disk_follows() {
    let mirror = MirrorFs::new(1);
    crate::fsys::tests::contract(&mirror, Path::new("/opfs/contract"));
    let shared = Arc::new(MirrorFs::new(2));
    crate::fsys::tests::locks(shared.clone(), Path::new("/opfs/locks"));
    for mirror in [&mirror, &*shared] {
        let disk = MemoryFs::new();
        replay(&mirror.take(), &disk);
        assert_eq!(snapshot(&disk, Path::new("/")).unwrap(), snapshot(mirror, Path::new("/")).unwrap(), "refused calls left nothing in the log");
    }
}

type Snapshot = Vec<(PathBuf, Option<Vec<u8>>)>;

/// A file system that records a snapshot of the mirror after every call that may change
/// it, by the number of changes logged then.
#[derive(Debug)]
struct Recording<'a> {
    mirror: &'a MirrorFs,
    states: Mutex<BTreeMap<u64, Snapshot>>,
}

impl Recording<'_> {
    fn record<T>(&self, result: io::Result<T>) -> io::Result<T> {
        self.states.lock().unwrap().insert(self.mirror.logged(), snapshot(self.mirror, Path::new("/")).unwrap());
        result
    }
}

impl FileSystem for Recording<'_> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.mirror.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.record(self.mirror.write(path, bytes))
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.record(self.mirror.create_new(path, bytes))
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.record(self.mirror.rename(from, to))
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.record(self.mirror.remove_file(path))
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.record(self.mirror.remove_dir(path))
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.record(self.mirror.create_dir_all(path))
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.mirror.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.mirror.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.record(self.mirror.flush(path))
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.mirror.canonicalize(path)
    }
}

#[test]
fn every_prefix_of_the_log_is_a_state_the_mirror_went_through() {
    // A page killed after any change leaves the disk as the mirror was after it.
    let root = Path::new("/opfs/p");
    let mirror = MirrorFs::new(1);
    let recording = Recording { mirror: &mirror, states: Mutex::default() };
    recording.record(Ok(())).unwrap();
    work(&recording, root);
    let batch = mirror.take();
    let states = recording.states.into_inner().unwrap();
    assert_eq!(states.len(), batch.changes.len() + 1, "a state after every change");
    for cut in 0..=batch.changes.len() {
        let disk = MemoryFs::new();
        replay(&Batch { changes: batch.changes[..cut].to_vec(), ..batch.clone() }, &disk);
        assert_eq!(snapshot(&disk, Path::new("/")).unwrap(), states[&(cut as u64)], "after {cut} changes");
    }

    // The atomic save in particular leaves the old or the new content, never a missing file.
    let a = root.join("pages").join("1.json");
    let save = batch.changes.iter().position(|c| matches!(c, Change::Rename { to, .. } if *to == a)).unwrap();
    for cut in save - 1..=save + 1 {
        let content = states[&(cut as u64)].iter().find(|(p, _)| *p == a).and_then(|(_, b)| b.clone()).unwrap();
        assert!(content == b"one" || content == b"one, changed", "after {cut} changes");
    }
}

#[test]
fn changes_are_numbered_across_batches_and_confirmed() {
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    assert_eq!(mirror.take(), Batch { mirror: id, first: 1, changes: Vec::new() }, "nothing logged");
    mirror.create_dir_all(Path::new("/d")).unwrap();
    mirror.write(Path::new("/d/a"), b"a").unwrap();
    let first = mirror.take();
    assert_eq!((first.first, first.last()), (1, 2));
    mirror.write(Path::new("/d/b"), b"b").unwrap();
    assert!(!mirror.confirm(id, 3), "a change not handed out yet");
    let second = mirror.take();
    assert_eq!((second.first, second.last(), mirror.logged()), (3, 3, 3));
    assert_eq!(mirror.confirmed(), 0);
    assert!(!mirror.confirm(id, mirror.logged() + 1) && !mirror.confirm(id, u64::MAX), "a change that does not exist");
    assert_eq!(mirror.confirmed(), 0);
    assert!(mirror.confirm(id, 3));
    mirror.confirm(id, 2);
    assert_eq!(mirror.confirmed(), 3, "a late answer never takes a confirmation back");
    assert_eq!(Batch { mirror: id, first: 0, changes: Vec::new() }.last(), 0, "no overflow");
    assert_eq!(Batch { mirror: id, first: u64::MAX, changes: vec![Change::Flush { path: "/".into() }] }.last(), u64::MAX);
}

#[test]
fn an_answer_for_another_mirror_is_ignored() {
    // The batch of a project closed meanwhile is still with the worker when the next
    // project's mirror logs its first changes.
    let old = MirrorFs::new(1);
    old.create_dir_all(Path::new("/opfs/a")).unwrap();
    for n in 0..56 {
        old.write(&Path::new("/opfs/a").join(n.to_string()), b"x").unwrap();
    }
    let late = old.take();
    let new = MirrorFs::new(1);
    new.create_dir_all(Path::new("/opfs/b")).unwrap();
    new.write(Path::new("/opfs/b/x"), b"x").unwrap();
    new.take();
    assert!(!new.confirm(late.mirror, late.last()) && !new.confirm(late.mirror, 1));
    assert!(!new.fail(late.mirror, 3, "quota exceeded"));
    assert_eq!((new.confirmed(), new.failure()), (0, None));
}

#[test]
fn failed_calls_are_not_logged() {
    let mirror = MirrorFs::new(1);
    assert!(mirror.write(Path::new("/missing/a"), b"a").is_err());
    assert!(mirror.remove_file(Path::new("/nothing")).is_err());
    assert!(mirror.rename(Path::new("/nothing"), Path::new("/else")).is_err());
    mirror.create_dir_all(Path::new("/d")).unwrap();
    mirror.create_dir_all(Path::new("/d")).unwrap();
    mirror.create_dir_all(Path::new("/d/")).unwrap();
    mirror.write(Path::new("/d/a"), b"a").unwrap();
    assert_eq!(mirror.create_new(Path::new("/d/a"), b"b").unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert_eq!(mirror.take().changes.len(), 2, "only the folder and the write");
    mirror.create_dir_all(Path::new("/d")).unwrap();
    assert_eq!(mirror.take().changes, Vec::new(), "a folder that exists is not made again");
}

#[test]
fn paths_go_to_the_worker_in_one_spelling() {
    let spellings = ["/opfs/p/x", "/opfs//p/x", "/opfs/./p/x/", "/opfs/p/./x"];
    let encoded: Vec<Vec<u8>> = spellings.iter().map(|p| Batch { mirror: 1, first: 1, changes: vec![Change::RemoveFile { path: p.into() }] }.encode().unwrap()).collect();
    assert!(encoded.iter().all(|e| *e == encoded[0]), "every spelling encodes alike");
    assert_eq!(wire(&Path::new("/opfs/p").join("x")).unwrap(), "/opfs/p/x", "a joined path, also on Windows");
    assert_eq!(wire(Path::new("/")).unwrap(), "/");
    assert_eq!(wire(Path::new("/./")).unwrap(), "/");
    for bad in ["a/b", "", ".", "./a"] {
        assert_eq!(wire(Path::new(bad)).unwrap_err().kind(), ErrorKind::InvalidInput, "{bad:?} is not rooted");
    }
    // A name with a `\` (an archive entry of a Windows tool) where `\` parts no names.
    let entry = Path::new("/opfs/pages\\p1.json");
    if entry.components().count() == 3 {
        assert_eq!(wire(entry).unwrap_err().kind(), ErrorKind::InvalidInput);
    } else {
        assert_eq!(wire(entry).unwrap(), "/opfs/pages/p1.json");
    }

    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/opfs/p")).unwrap();
    for bad in ["/opfs/p/../q", "/opfs/../x", "opfs/q", "x"] {
        assert_eq!(mirror.create_dir_all(Path::new(bad)).unwrap_err().kind(), ErrorKind::InvalidInput, "{bad}");
        assert_eq!(mirror.write(Path::new(bad), b"x").unwrap_err().kind(), ErrorKind::InvalidInput, "{bad}");
    }
    assert!(["/opfs/q", "/opfs/x", "opfs/q", "x"].iter().all(|p| !mirror.exists(Path::new(p))), "the memory is unchanged");
    assert_eq!(mirror.logged(), 1);
}

#[test]
fn after_a_failure_of_the_worker_changes_are_refused_and_reads_go_on() {
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    mirror.create_dir_all(Path::new("/d")).unwrap();
    mirror.write(Path::new("/d/a"), b"a").unwrap();
    mirror.write(Path::new("/d/b"), b"b").unwrap();
    let sent = mirror.take();
    assert_eq!(sent.last(), 3);
    // The worker fails on change 2 while the page has logged two more.
    mirror.write(Path::new("/d/c"), b"c").unwrap();
    mirror.write(Path::new("/d/d"), b"d").unwrap();
    assert!(mirror.fail(id, 2, "quota exceeded"));
    assert!(!mirror.fail(id, 3, "later"), "a second failure is not taken");
    assert_eq!(mirror.failure().as_deref(), Some("quota exceeded"), "the first failure is kept");
    assert_eq!(mirror.confirmed(), 1, "the changes before the failed one are on the disk");
    assert_eq!(mirror.take().changes, Vec::new(), "nothing past the failure is handed out");
    let refused = mirror.write(Path::new("/d/a"), b"b").unwrap_err();
    assert!(refused.to_string().contains("quota exceeded"));
    assert!(mirror.flush(Path::new("/d/a")).is_err());
    assert_eq!(mirror.take().changes, Vec::new());
    assert_eq!(mirror.read(Path::new("/d/a")).unwrap(), b"a", "the memory is unchanged");
    assert_eq!(mirror.logged(), 5);
    // A late answer for changes after the failed one, or for those never handed out, is
    // not taken: the worker made nothing after the failure.
    assert!(!mirror.confirm(id, 3) && !mirror.confirm(id, mirror.logged()));
    assert_eq!(mirror.confirmed(), 1);
    let snapshot = vec![(PathBuf::from("/e"), None)];
    let refused = mirror.load(id, 5, snapshot).unwrap_err();
    assert!(refused.kind() != ErrorKind::ResourceBusy && refused.to_string().contains("quota exceeded"), "a load waits in vain: {refused}");
}

#[test]
fn a_failure_with_changes_not_handed_out_confirms_nothing_past_it() {
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    mirror.create_dir_all(Path::new("/d")).unwrap();
    for n in 2..=10 {
        mirror.write(&Path::new("/d").join(n.to_string()), b"x").unwrap();
    }
    assert_eq!(mirror.take().last(), 10);
    for n in 11..=15 {
        mirror.write(&Path::new("/d").join(n.to_string()), b"x").unwrap();
    }
    assert!(!mirror.fail(id, 0, "no change") && !mirror.fail(id, 11, "not handed out"), "a failure of no change sent");
    assert_eq!(mirror.failure(), None);
    assert!(mirror.fail(id, 4, "quota exceeded"));
    assert_eq!(mirror.confirmed(), 3);
    assert!(!mirror.confirm(id, 15) && !mirror.confirm(id, 10) && !mirror.confirm(id, 5));
    assert_eq!(mirror.confirmed(), 3, "the disk holds changes 1 to 3 only");
}

#[test]
fn a_rename_onto_itself_is_not_logged() {
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/d")).unwrap();
    mirror.write(Path::new("/d/a"), b"a").unwrap();
    let logged = mirror.logged();
    mirror.rename(Path::new("/d/a"), Path::new("/d/a")).unwrap();
    mirror.rename(Path::new("/d/a"), Path::new("/d/./a")).unwrap();
    mirror.rename(Path::new("/d"), Path::new("/d/")).unwrap();
    assert_eq!(mirror.logged(), logged);
    assert_eq!(mirror.read(Path::new("/d/a")).unwrap(), b"a");
    assert!(mirror.rename(Path::new("/d/none"), Path::new("/d/none")).is_err(), "a missing file is still missing");
}

#[test]
fn a_loaded_snapshot_is_not_logged_and_reads_as_the_disk() {
    let disk = MemoryFs::new();
    work(&disk, Path::new("/opfs/q"));
    disk.link(Path::new("/opfs/q/link"), Path::new("/opfs/q/project.json")).unwrap();
    let entries = snapshot(&disk, Path::new("/opfs/q")).unwrap();
    assert_eq!(entries[0], (PathBuf::from("/opfs/q"), None), "the folder itself first");
    assert!(entries.iter().all(|(p, _)| !p.ends_with("link")), "links are left out");
    for (i, (path, _)) in entries.iter().enumerate().skip(1) {
        let dir = path.parent().unwrap();
        assert!(entries[..i].iter().any(|(p, b)| p == dir && b.is_none()), "{} after its folder", path.display());
    }
    let mirror = MirrorFs::new(1);
    load(&mirror, entries.clone()).unwrap();
    assert_eq!(mirror.logged(), 0);
    assert_eq!(snapshot(&mirror, Path::new("/opfs/q")).unwrap(), entries);
    let (q, a) = (PathBuf::from("/opfs/q"), PathBuf::from("/opfs/q/a"));
    let refused = [
        ("no folder first", vec![]),
        ("a file first", vec![(a.clone(), Some(Vec::new()))]),
        ("an entry outside the folder", vec![(q.clone(), None), (PathBuf::from("/opfs/r"), None)]),
        ("a folder below a file", vec![(q.clone(), None), (a.clone(), Some(b"a".to_vec())), (a.join("b"), None)]),
        ("a file before its folder", vec![(q.clone(), None), (a.join("b"), Some(Vec::new())), (a.clone(), None)]),
        ("an entry twice", vec![(q.clone(), None), (a.clone(), None), (a.clone(), Some(Vec::new()))]),
    ];
    for (why, entries) in refused {
        assert_eq!(load(&mirror, entries).unwrap_err().kind(), ErrorKind::InvalidData, "{why}");
    }
    assert_eq!(snapshot(&mirror, Path::new("/opfs/q")).unwrap(), entries, "a refused snapshot changes nothing");
    assert_eq!(mirror.load(mirror.id() + 1, 0, entries.clone()).unwrap_err().kind(), ErrorKind::InvalidInput, "a snapshot for another mirror");
    assert_eq!(mirror.load(mirror.id(), 1, entries).unwrap_err().kind(), ErrorKind::InvalidData, "a snapshot after a change not handed out");
}

#[test]
fn an_empty_folder_is_loaded_as_a_folder() {
    let disk = MemoryFs::new();
    disk.create_dir_all(Path::new("/opfs/new.oecproj")).unwrap();
    let entries = snapshot(&disk, Path::new("/opfs/new.oecproj")).unwrap();
    let mirror = MirrorFs::new(1);
    load(&mirror, entries).unwrap();
    assert!(mirror.list(Path::new("/opfs/new.oecproj")).unwrap().is_empty());
    mirror.write(Path::new("/opfs/new.oecproj/project.json"), b"{}").unwrap();
    assert_eq!(mirror.logged(), 1, "only the write");
}

#[test]
fn a_folder_reopened_before_its_changes_are_on_the_disk_is_not_loaded() {
    let disk = MemoryFs::new();
    let root = Path::new("/opfs/A.oecproj");
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    mirror.create_dir_all(root).unwrap();
    mirror.write(&root.join("page"), b"old").unwrap();
    mirror.create_new(&root.join(".lock"), b"editor").unwrap();
    let batch = mirror.take();
    replay(&batch, &disk);
    mirror.confirm(id, batch.last());
    // Closed: the last save and the removal of the lock are logged, not yet on the disk.
    mirror.write_atomic(&root.join("page"), b"new").unwrap();
    mirror.remove_file(&root.join(".lock")).unwrap();
    let stale = snapshot(&disk, root).unwrap();
    assert_eq!(mirror.load(id, 3, stale.clone()).unwrap_err().kind(), ErrorKind::ResourceBusy, "pending changes");
    let batch = mirror.take();
    assert_eq!(mirror.load(id, 3, stale).unwrap_err().kind(), ErrorKind::ResourceBusy, "changes not made");
    assert_eq!(mirror.read(&root.join("page")).unwrap(), b"new");
    assert!(!mirror.exists(&root.join(".lock")));
    replay(&batch, &disk);
    mirror.confirm(id, batch.last());
    // Reopened: the folder is read anew, a file only the disk lost is gone.
    disk.remove_file(&root.join("page")).unwrap();
    disk.write(&root.join("other"), b"theirs").unwrap();
    mirror.load(id, batch.last(), snapshot(&disk, root).unwrap()).unwrap();
    assert_eq!(snapshot(&mirror, root).unwrap(), snapshot(&disk, root).unwrap(), "the folder is replaced");
    assert_eq!(mirror.logged(), mirror.confirmed());
}

#[test]
fn a_snapshot_read_before_a_confirmed_change_is_refused() {
    // The worker reads the folder while it makes a batch posted meanwhile: the snapshot
    // arrives after the confirmation, older than the change.
    let disk = MemoryFs::new();
    let root = Path::new("/opfs/p");
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    mirror.create_dir_all(root).unwrap();
    mirror.write(&root.join("page.json"), b"old").unwrap();
    let batch = mirror.take();
    replay(&batch, &disk);
    assert!(mirror.confirm(id, batch.last()));
    let (as_of, read) = (batch.last(), snapshot(&disk, root).unwrap());
    mirror.write(&root.join("page.json"), b"new").unwrap();
    let batch = mirror.take();
    replay(&batch, &disk);
    assert!(mirror.confirm(id, batch.last()));
    assert_eq!(mirror.confirmed(), mirror.logged());
    assert_eq!(mirror.load(id, as_of, read).unwrap_err().kind(), ErrorKind::ResourceBusy);
    assert_eq!(mirror.read(&root.join("page.json")).unwrap(), b"new", "the newer content stays");
}

#[test]
fn a_load_gives_the_mirror_a_new_id() {
    // The caches of the process know the files of a folder by the id of its file system:
    // a folder read anew is another one for them.
    let disk = MemoryFs::new();
    let root = Path::new("/opfs/p");
    disk.create_dir_all(root).unwrap();
    disk.write(&root.join("hashes.json"), b"theirs").unwrap();
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/opfs/other")).unwrap();
    let batch = mirror.take();
    let before = mirror.id();
    assert!(mirror.confirm(before, batch.last()));
    mirror.load(before, batch.last(), snapshot(&disk, root).unwrap()).unwrap();
    assert_ne!(mirror.id(), before);
    assert_ne!(mirror.id(), MemoryFs::new().id(), "apart from the ids of memory file systems");
    assert!(!mirror.confirm(before, batch.last()), "an answer for the old id is not taken");
    assert_eq!(mirror.confirmed(), batch.last(), "the load confirmed what the worker had made");
    mirror.write(&root.join("x"), b"x").unwrap();
    assert_eq!(mirror.take().mirror, mirror.id(), "batches carry the new id");
    assert_eq!(mirror.read(&root.join("hashes.json")).unwrap(), b"theirs");
}

/// The page's clock of the tests below, in milliseconds since 1970.
static PAGE_CLOCK: AtomicU64 = AtomicU64::new(1_765_000_000_000);

fn page_clock() -> u64 {
    PAGE_CLOCK.load(Ordering::Relaxed)
}

fn at_ms(ms: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms)
}

#[test]
fn the_mirror_reports_the_times_of_the_snapshot_and_of_its_writes() {
    // The times of the files as the worker read them (`File.lastModified`): a stamp saved
    // by an earlier load holds for a file no one changed, and not for one another tab
    // changed meanwhile, which has a new time on the disk.
    let root = Path::new("/d");
    let mirror = MirrorFs::new(1).with_clock(page_clock);
    let entries = vec![(root.to_path_buf(), None), (root.join("a"), Some(b"a".to_vec())), (root.join("b"), Some(b"b".to_vec())), (root.join("sub"), None)];
    let loaded = at_ms(page_clock() + 60_000);
    let times = Times::from([(root.join("a"), loaded)]);
    mirror.load_with_times(mirror.id(), 0, entries, &times).unwrap();
    assert_eq!(mirror.stat(&root.join("a")).unwrap().modified, Some(loaded));
    assert_eq!(mirror.stat(&root.join("b")).unwrap().modified, None, "a file the snapshot gives no time is hashed at every check");
    let listed: BTreeMap<String, Option<std::time::SystemTime>> = mirror.list(root).unwrap().into_iter().map(|e| (e.name, e.stat.modified)).collect();
    assert_eq!(listed["a"], Some(loaded));
    assert_eq!(listed["sub"], None);
    // A write takes the page's clock, never a time before a file loaded (the page's clock
    // behind the disk's): a stamp of a file loaded never holds for its new content.
    mirror.write(&root.join("a"), b"A").unwrap();
    let written = mirror.stat(&root.join("a")).unwrap().modified.unwrap();
    assert!(written > loaded, "after every time loaded: {written:?}");
    PAGE_CLOCK.fetch_add(120_000, Ordering::Relaxed);
    mirror.write(&root.join("b"), b"B").unwrap();
    assert_eq!(mirror.stat(&root.join("b")).unwrap().modified, Some(at_ms(page_clock())), "the page's clock");
    // The clock set back: the times never go back.
    PAGE_CLOCK.fetch_sub(30_000, Ordering::Relaxed);
    mirror.create_new(&root.join("c"), b"c").unwrap();
    assert_eq!(mirror.stat(&root.join("c")).unwrap().modified, Some(at_ms(page_clock() + 30_000)));
    PAGE_CLOCK.fetch_add(40_000, Ordering::Relaxed);
    mirror.append(&root.join("c"), b"+").unwrap();
    assert_eq!(mirror.stat(&root.join("c")).unwrap().modified, Some(at_ms(page_clock())), "an append dates the file");
    // A rename keeps the time of the file, as on a disk.
    let before = mirror.stat(&root.join("b")).unwrap().modified;
    PAGE_CLOCK.fetch_add(1_000, Ordering::Relaxed);
    mirror.rename(&root.join("b"), &root.join("sub").join("b")).unwrap();
    assert_eq!(mirror.stat(&root.join("sub").join("b")).unwrap().modified, before);
}

#[test]
fn writes_after_a_disk_ahead_of_the_page_clock_share_one_time() {
    // The files' times an hour ahead of the page's clock (the clock corrected back after the
    // worker wrote): every write is dated just after the newest time loaded until the clock
    // catches up, never later, so that no stamp of the page runs ahead of the times the
    // worker records for the same writes. The stamps stay racy meanwhile (plan 3.30).
    fn stopped() -> u64 {
        1_765_000_000_000
    }
    let root = Path::new("/d");
    let mirror = MirrorFs::new(1).with_clock(stopped);
    let loaded = at_ms(stopped() + 3_600_000);
    let entries = vec![(root.to_path_buf(), None), (root.join("a"), Some(b"a".to_vec()))];
    mirror.load_with_times(mirror.id(), 0, entries, &Times::from([(root.join("a"), loaded)])).unwrap();
    mirror.write(&root.join("a"), b"A").unwrap();
    mirror.write(&root.join("b"), b"B").unwrap();
    let after = loaded + std::time::Duration::from_millis(1);
    assert_eq!(mirror.stat(&root.join("a")).unwrap().modified, Some(after));
    assert_eq!(mirror.stat(&root.join("b")).unwrap().modified, Some(after), "the same time, not one running ahead");
    assert_eq!(mirror.now(), at_ms(stopped()), "the page's clock itself is not moved");
}

#[test]
fn a_snapshot_with_times_is_of_version_3_and_one_without_stays_readable() {
    let root = Path::new("/opfs/s");
    let disk = MemoryFs::new();
    disk.advance(std::time::Duration::from_secs(1_765_000_000));
    work(&disk, root);
    let entries = snapshot(&disk, root).unwrap();
    let times = times(&disk, root).unwrap();
    assert_eq!(times.len(), entries.iter().filter(|(_, bytes)| bytes.is_some()).count(), "a time for every file, none for a folder");
    let data = encode_timed_snapshot(7, &entries, &times).unwrap();
    assert_eq!(data[4], 3);
    let (mirror, read, read_times) = decode_snapshot(&data).unwrap();
    assert_eq!((mirror, &read), (7, &entries));
    // The times go in whole milliseconds, as `File.lastModified` gives them.
    let whole = |t: &std::time::SystemTime| at_ms(u64::try_from(t.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap());
    assert_eq!(read_times, times.iter().map(|(path, t)| (path.clone(), whole(t))).collect::<Times>());
    assert_eq!(Batch::decode(&data).unwrap_err().kind(), ErrorKind::InvalidData, "no batch of the worker");
    // A snapshot of an earlier worker (version 1) has no times.
    let plain = encode_snapshot(7, &entries).unwrap();
    assert_eq!(plain[4], 1);
    assert_eq!(decode_snapshot(&plain).unwrap(), (7, entries.clone(), Times::new()));
    // A file without a time goes as in version 1, within a snapshot of version 3.
    let some: Times = times.iter().take(1).map(|(p, t)| (p.clone(), *t)).collect();
    assert_eq!(decode_snapshot(&encode_timed_snapshot(7, &entries, &some).unwrap()).unwrap().2.len(), 1);
    // The file with its time only in version 3; a later version is refused.
    let mut old = data.clone();
    old[4] = 1;
    assert_eq!(decode_snapshot(&old).unwrap_err().kind(), ErrorKind::InvalidData);
    let mut newer = data.clone();
    newer[4] = 4;
    assert_eq!(decode_snapshot(&newer).unwrap_err().kind(), ErrorKind::InvalidData);
    assert_eq!(decode_snapshot(&data[..data.len() - 1]).unwrap_err().kind(), ErrorKind::InvalidData);
    // The bytes `opfs.js` writes: the head, then per file its tag 8, path, time and content.
    let mut js = b"OECM\x03".to_vec();
    js.extend_from_slice(&9u64.to_le_bytes());
    js.extend_from_slice(&1u64.to_le_bytes());
    js.extend_from_slice(&2u32.to_le_bytes());
    js.extend_from_slice(&[5, 2, 0, 0, 0, b'/', b'x']);
    js.extend_from_slice(&[8, 4, 0, 0, 0, b'/', b'x', b'/', b'a']);
    js.extend_from_slice(&1_765_000_000_123u64.to_le_bytes());
    js.extend_from_slice(&2u64.to_le_bytes());
    js.extend_from_slice(b"hi");
    let entries = vec![(PathBuf::from("/x"), None), (PathBuf::from("/x/a"), Some(b"hi".to_vec()))];
    let times = Times::from([(PathBuf::from("/x/a"), at_ms(1_765_000_000_123))]);
    assert_eq!(decode_snapshot(&js).unwrap(), (9, entries.clone(), times.clone()));
    assert_eq!(encode_timed_snapshot(9, &entries, &times).unwrap(), js);
}

#[test]
fn a_load_answered_with_times_dates_the_files() {
    let root = Path::new("/opfs/t");
    let disk = MemoryFs::new();
    disk.advance(std::time::Duration::from_secs(1_765_000_000));
    disk.create_dir_all(root).unwrap();
    disk.write(&root.join("a"), b"a").unwrap();
    let mirror = MirrorFs::new(1);
    let id = mirror.id();
    let snapshot = encode_timed_snapshot(id, &snapshot(&disk, root).unwrap(), &times(&disk, root).unwrap()).unwrap();
    mirror.answer(Answer::Loaded { mirror: id, path: root.into(), as_of: 0, snapshot }).unwrap().1.unwrap();
    let ms = disk.stat(&root.join("a")).unwrap().modified.unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    assert_eq!(mirror.stat(&root.join("a")).unwrap().modified, Some(at_ms(u64::try_from(ms).unwrap())));
}

#[test]
fn a_damaged_batch_is_refused() {
    let mirror = MirrorFs::new(1);
    work(&mirror, Path::new("/opfs/r"));
    let data = mirror.take().encode().unwrap();
    for cut in 0..data.len() {
        assert_eq!(Batch::decode(&data[..cut]).unwrap_err().kind(), ErrorKind::InvalidData, "cut at {cut}");
    }
    let mut longer = data.clone();
    longer.push(0);
    assert!(Batch::decode(&longer).is_err(), "data after the last change");
    let mut version = data.clone();
    version[4] = VERSION + 1;
    assert!(Batch::decode(&version).is_err(), "another version");
    let mut tag = data.clone();
    tag[HEADER] = 99;
    assert!(Batch::decode(&tag).is_err(), "an unknown change");
    let mut zero = data.clone();
    zero[13..21].copy_from_slice(&0u64.to_le_bytes());
    assert_eq!(Batch::decode(&zero).unwrap_err().kind(), ErrorKind::InvalidData, "a first change 0");
    let mut past = data;
    past[13..21].copy_from_slice(&(u64::MAX - 1).to_le_bytes());
    assert_eq!(Batch::decode(&past).unwrap_err().kind(), ErrorKind::InvalidData, "a last change past the numbers");
    let empty = Batch { mirror: 1, first: 0, changes: Vec::new() }.encode().unwrap();
    assert!(Batch::decode(&empty).is_err(), "an empty batch numbered 0");
    for edge in [Batch { mirror: 1, first: u64::MAX, changes: vec![Change::Flush { path: "/".into() }] }, Batch { mirror: 1, first: u64::MAX, changes: Vec::new() }] {
        assert_eq!(Batch::decode(&edge.encode().unwrap()).unwrap(), edge, "the last number there is");
    }
}

#[test]
fn locks_hold_on_a_mirror_with_the_nonce_of_the_page() {
    let mirror = Arc::new(MirrorFs::new(0xfeed));
    assert_eq!(mirror.nonce(), 0xfeed);
    assert_ne!(mirror.id(), MirrorFs::new(0xfeed).id(), "every mirror has an id of its own");
    let fs: Fs = mirror.clone();
    fs.create_dir_all(Path::new("/l")).unwrap();
    let held = Lock::take(&fs, Path::new("/l/.lock"), "editor").unwrap();
    assert_eq!(Lock::take(&fs, Path::new("/l/.lock"), "other").unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert!(String::from_utf8(mirror.read(Path::new("/l/.lock")).unwrap()).unwrap().contains("000000000000feed"));
    drop(held);
    assert!(!fs.exists(Path::new("/l/.lock")));
    let disk = MemoryFs::new();
    replay(&mirror.take(), &disk);
    assert!(!disk.exists(Path::new("/l/.lock")), "the removal of the lock reaches the disk");
}

#[test]
fn a_snapshot_goes_to_the_page_as_a_batch_of_its_folders_and_files() {
    let disk = MemoryFs::new();
    work(&disk, Path::new("/opfs/s"));
    let entries = snapshot(&disk, Path::new("/opfs/s")).unwrap();
    let data = encode_snapshot(u64::MAX - 3, &entries).unwrap();
    let batch = Batch::decode(&data).unwrap();
    assert_eq!((batch.mirror, batch.first), (u64::MAX - 3, 1), "the batch format, the mirror beyond the numbers of JavaScript");
    assert!(batch.changes.iter().all(|c| matches!(c, Change::CreateDir { .. } | Change::Write { .. })));
    assert_eq!(decode_snapshot(&data).unwrap(), (u64::MAX - 3, entries, Times::new()));
    let other = Batch { mirror: 1, first: 1, changes: vec![Change::CreateDir { path: "/opfs/s".into() }, Change::RemoveFile { path: "/opfs/s/a".into() }] };
    assert_eq!(decode_snapshot(&other.encode().unwrap()).unwrap_err().kind(), ErrorKind::InvalidData, "a snapshot holds folders and files only");
    assert_eq!(decode_snapshot(&data[..data.len() - 1]).unwrap_err().kind(), ErrorKind::InvalidData);
    assert_eq!(encode_snapshot(1, &[(PathBuf::from("relative"), None)]).unwrap_err().kind(), ErrorKind::InvalidInput);
}

#[test]
fn the_answers_of_the_worker_confirm_and_load() {
    let root = Path::new("/opfs/p");
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(root).unwrap();
    work(&mirror, root);
    let batch = mirror.take();
    let disk = MemoryFs::new();
    replay(&batch, &disk);
    assert!(mirror.answer(Answer::Done { mirror: batch.mirror, last: batch.last() }).is_none());
    assert_eq!(mirror.confirmed(), batch.last());
    // Another tab's change behind the mirror, seen when the folder is read again.
    disk.write(&root.join("other.json"), b"tab").unwrap();
    let id = mirror.id();
    let snapshot_of = |as_of| Answer::Loaded { mirror: id, path: root.into(), as_of, snapshot: encode_snapshot(id, &snapshot(&disk, root).unwrap()).unwrap() };
    let (path, loaded) = mirror.answer(snapshot_of(batch.last())).unwrap();
    assert_eq!(path, root);
    loaded.unwrap();
    assert_eq!(mirror.read(&root.join("other.json")).unwrap(), b"tab");
    assert_ne!(mirror.id(), id, "a load gives a new id");
    assert!(mirror.answer(snapshot_of(batch.last())).is_none(), "a second answer for the old id is not this mirror's");
    let elsewhere = Answer::Loaded { mirror: mirror.id(), path: "/opfs/q".into(), as_of: batch.last(), snapshot: encode_snapshot(mirror.id(), &snapshot(&disk, root).unwrap()).unwrap() };
    assert_eq!(mirror.answer(elsewhere).unwrap().1.unwrap_err().kind(), ErrorKind::InvalidData, "a snapshot of another folder than asked for");
    let damaged = Answer::Loaded { mirror: mirror.id(), path: root.into(), as_of: batch.last(), snapshot: b"OECM".to_vec() };
    assert_eq!(mirror.answer(damaged).unwrap().1.unwrap_err().kind(), ErrorKind::InvalidData);
    let (path, missing) = mirror.answer(Answer::NotLoaded { mirror: mirror.id(), path: "/opfs/q".into(), message: "NotFoundError".into() }).unwrap();
    assert_eq!((path, missing.unwrap_err().to_string()), (PathBuf::from("/opfs/q"), "NotFoundError".to_string()));
}

/// The answer of a load asked for by the mirror of a project closed meanwhile is not
/// taken by the mirror of the project opened next: neither its snapshot nor its error.
#[test]
fn a_load_answer_for_another_mirror_is_ignored() {
    let root = Path::new("/opfs/p");
    let closed = MirrorFs::new(1);
    let open = MirrorFs::new(2);
    let disk = MemoryFs::new();
    disk.create_dir_all(root).unwrap();
    disk.write(&root.join("a"), b"old").unwrap();
    let stale = Answer::Loaded { mirror: closed.id(), path: root.into(), as_of: 0, snapshot: encode_snapshot(closed.id(), &snapshot(&disk, root).unwrap()).unwrap() };
    assert!(open.answer(stale).is_none(), "a snapshot for another mirror");
    assert!(open.answer(Answer::NotLoaded { mirror: closed.id(), path: root.into(), message: "NotFoundError".into() }).is_none(), "an error for another mirror");
    assert!(!open.exists(&root.join("a")));
    let id = open.id();
    let own = Answer::Loaded { mirror: id, path: root.into(), as_of: 0, snapshot: encode_snapshot(id, &snapshot(&disk, root).unwrap()).unwrap() };
    assert!(open.answer(own).unwrap().1.is_ok(), "its own answer is still taken");
}

/// A load gives the mirror a new id; the next load answers with the last change handed
/// out ([`MirrorFs::handed`]), which the worker made before it read the folder.
#[test]
fn a_second_load_of_a_mirror_is_taken_as_of_the_changes_handed_out() {
    let root = Path::new("/opfs/p");
    let mirror = MirrorFs::new(1);
    let disk = MemoryFs::new();
    mirror.create_dir_all(root).unwrap();
    assert_eq!(mirror.handed(), 0);
    replay(&mirror.take(), &disk);
    assert_eq!(mirror.handed(), 1);
    for _ in 0..2 {
        let id = mirror.id();
        let loaded = Answer::Loaded { mirror: id, path: root.into(), as_of: mirror.handed(), snapshot: encode_snapshot(id, &snapshot(&disk, root).unwrap()).unwrap() };
        assert!(mirror.answer(loaded).unwrap().1.is_ok());
        assert_ne!(mirror.id(), id);
    }
    mirror.write(&root.join("a"), b"a").unwrap();
    assert_eq!(mirror.handed(), 1, "a change not taken is not handed out");
}

#[test]
fn a_failure_answer_refuses_later_changes() {
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/opfs/f")).unwrap();
    mirror.write(Path::new("/opfs/f/a"), b"a").unwrap();
    let batch = mirror.take();
    assert!(mirror.answer(Answer::Failed { mirror: batch.mirror, number: 2, message: "QuotaExceededError".into() }).is_none());
    assert_eq!((mirror.confirmed(), mirror.failure()), (1, Some("QuotaExceededError".to_string())));
    assert!(mirror.write(Path::new("/opfs/f/b"), b"b").is_err());
    assert!(mirror.answer(Answer::Done { mirror: batch.mirror, last: 2 }).is_none());
    assert_eq!(mirror.confirmed(), 1, "no answer after the failure");
}

#[test]
fn an_append_goes_to_the_worker_as_the_bytes_it_adds() {
    let mirror = MirrorFs::new(1);
    let (dir, file) = (Path::new("/opfs/j"), Path::new("/opfs/j/segment.jsonl"));
    mirror.create_dir_all(dir).unwrap();
    let disk = MemoryFs::new();
    replay(&mirror.take(), &disk);
    mirror.append(file, b"one\n").unwrap();
    mirror.append(file, b"two\n").unwrap();
    assert_eq!(mirror.read(file).unwrap(), b"one\ntwo\n");
    let batch = mirror.take();
    assert_eq!(batch.changes, vec![Change::Append { path: file.into(), bytes: b"one\n".to_vec() }, Change::Append { path: file.into(), bytes: b"two\n".to_vec() }], "not the whole file again");
    replay(&batch, &disk);
    assert_eq!(disk.read(file).unwrap(), b"one\ntwo\n");
    assert_eq!(snapshot(&disk, dir).unwrap(), snapshot(&mirror, dir).unwrap());
    assert!(mirror.append(Path::new("/opfs/missing/x"), b"x").is_err() && mirror.take().changes.is_empty(), "a failed append is not logged");
}

#[test]
fn a_batch_with_an_append_is_of_version_2_and_one_without_stays_version_1() {
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/v")).unwrap();
    mirror.write(Path::new("/v/a"), b"a").unwrap();
    let plain = mirror.take().encode().unwrap();
    assert_eq!(plain[4], 1, "a worker of version 1 still takes it");
    mirror.append(Path::new("/v/a"), b"b").unwrap();
    let appended = mirror.take().encode().unwrap();
    assert_eq!(appended[4], 2);
    assert!(Batch::decode(&plain).is_ok() && Batch::decode(&appended).is_ok());
    let mut old = appended.clone();
    old[4] = 1;
    assert_eq!(Batch::decode(&old).unwrap_err().kind(), ErrorKind::InvalidData, "version 1 has no append");
}

#[test]
fn a_mirror_tells_the_time_the_page_gives() {
    let mirror = MirrorFs::new(1).with_clock(|| 1_796_126_400_123);
    assert_eq!(mirror.now(), std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_796_126_400_123));
    let system = MirrorFs::new(1).now();
    assert!(system > std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000), "without one, the system's (native tests)");
}

#[test]
fn a_barrier_is_durable_once_the_worker_confirmed_it_and_never_after_a_failure() {
    let mirror = MirrorFs::new(1);
    let root = Path::new("/p");
    load(&mirror, vec![(root.to_path_buf(), None)]).unwrap();
    assert!(MemoryFs::new().durable(MemoryFs::new().barrier()).unwrap(), "a flush in memory waits for nothing");
    mirror.write(&root.join("a"), b"a").unwrap();
    mirror.flush(&root.join("a")).unwrap();
    let mark = mirror.barrier();
    assert_eq!(mark, 2, "the write and its barrier");
    assert!(!mirror.durable(mark).unwrap(), "logged, not yet made by the worker");
    let batch = mirror.take();
    assert!(!mirror.durable(mark).unwrap(), "handed out, not yet confirmed");
    assert!(mirror.confirm(batch.mirror, batch.last()));
    assert!(mirror.durable(mark).unwrap());
    // A change the worker could not make: the barrier after it is never reached.
    mirror.write(&root.join("b"), b"b").unwrap();
    mirror.flush(&root.join("b")).unwrap();
    let later = mirror.barrier();
    let batch = mirror.take();
    assert!(mirror.fail(batch.mirror, batch.first, "quota"));
    assert!(mirror.durable(mark).unwrap(), "what was confirmed before stays durable");
    assert_eq!(mirror.durable(later).unwrap_err().to_string(), "quota");
}
