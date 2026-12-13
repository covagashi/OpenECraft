use super::*;
use crate::fsys::{Entry, MemoryFs, Stat};
use std::sync::{Arc, Mutex};

const DIR_A: &str = "/Plant A";

fn folder() -> (Arc<MemoryFs>, PathBuf) {
    let fs = MemoryFs::shared();
    let dir = PathBuf::from(DIR_A);
    fs.create_dir_all(&dir.join("pages")).unwrap();
    fs.write(&dir.join("pages/1.json"), b"old 1").unwrap();
    fs.write(&dir.join("pages/2.json"), b"old 2").unwrap();
    fs.write(&dir.join("pages/3.json"), b"old 3").unwrap();
    (fs, dir)
}

fn step() -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    (vec![("pages/1.json".into(), b"new 1".to_vec()), ("data/devices.json".into(), b"new devices".to_vec()), ("project.json".into(), b"new index".to_vec())], vec!["pages/3.json".into()])
}

fn read(fs: &dyn FileSystem, dir: &Path, rel: &str) -> Option<String> {
    fs.read(&dir.join(rel)).ok().map(|b| String::from_utf8(b).unwrap())
}

fn leftovers(fs: &MemoryFs) -> Vec<PathBuf> {
    fs.files().into_iter().filter(|p| p.to_string_lossy().ends_with(TMP)).collect()
}

fn quick() -> Retry {
    Retry { tries: 4, first: Duration::from_millis(1) }
}

/// A memory file system whose renames fail: `fail_after` renames succeed, then every one
/// fails (a crash in the middle of a step); `held` renames of `held_path` are refused as by
/// another program first; `writes_fail_from` fails the writes from that one on.
#[derive(Debug)]
struct Faulty {
    fs: Arc<MemoryFs>,
    fail_after: Mutex<Option<usize>>,
    held: Mutex<(String, usize)>,
    writes_fail_from: Mutex<Option<usize>>,
    renames: Mutex<usize>,
}

impl Faulty {
    fn new(fs: &Arc<MemoryFs>) -> Faulty {
        Faulty { fs: fs.clone(), fail_after: Mutex::new(None), held: Mutex::new((String::new(), 0)), writes_fail_from: Mutex::new(None), renames: Mutex::new(0) }
    }
}

impl FileSystem for Faulty {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.fs.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Some(n) = self.writes_fail_from.lock().unwrap().as_mut() {
            if *n == 0 {
                return Err(io::Error::new(io::ErrorKind::StorageFull, "disk full"));
            }
            *n -= 1;
        }
        self.fs.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut held = self.held.lock().unwrap();
        if held.1 > 0 && to.ends_with(&held.0) {
            held.1 -= 1;
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "held by another program"));
        }
        let mut renames = self.renames.lock().unwrap();
        if self.fail_after.lock().unwrap().is_some_and(|n| *renames >= n) {
            return Err(io::Error::other("the program was killed"));
        }
        *renames += 1;
        self.fs.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        if self.fail_after.lock().unwrap().is_some_and(|n| *self.renames.lock().unwrap() >= n) {
            return Err(io::Error::other("the program was killed"));
        }
        self.fs.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.fs.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.fs.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.fs.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.fs.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

#[test]
fn a_step_puts_every_file_in_place_and_leaves_no_journal() {
    let (fs, dir) = folder();
    let (writes, removes) = step();
    apply(&*fs, &dir, &writes, &removes, &quick()).unwrap();
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
    assert_eq!(read(&*fs, &dir, "data/devices.json").as_deref(), Some("new devices"));
    assert_eq!(read(&*fs, &dir, "project.json").as_deref(), Some("new index"));
    assert_eq!(read(&*fs, &dir, "pages/2.json").as_deref(), Some("old 2"), "a file of no step stays");
    assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
    assert!(!fs.exists(&dir.join(JOURNAL)) && leftovers(&fs).is_empty());
    assert!(!recover(&*fs, &dir, &quick()).unwrap(), "nothing to finish");
}

#[test]
fn a_kill_in_the_middle_of_a_step_is_finished_by_the_next_open() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    // The journal and one file are in place when the program dies.
    *faulty.fail_after.lock().unwrap() = Some(2);
    let (writes, removes) = step();
    assert!(apply(&faulty, &dir, &writes, &removes, &quick()).is_err());
    assert!(fs.exists(&dir.join(JOURNAL)));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
    assert_eq!(read(&*fs, &dir, "project.json"), None, "the index takes its place last");
    assert!(recover(&*fs, &dir, &quick()).unwrap());
    for (rel, content) in &writes {
        assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel}");
    }
    assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
    assert!(!fs.exists(&dir.join(JOURNAL)) && leftovers(&fs).is_empty());
    // Finishing it again changes nothing.
    assert!(!recover(&*fs, &dir, &quick()).unwrap());
}

#[test]
fn a_kill_before_the_journal_leaves_the_folder_as_it_was() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    *faulty.writes_fail_from.lock().unwrap() = Some(2);
    let (writes, removes) = step();
    assert!(apply(&faulty, &dir, &writes, &removes, &quick()).is_err());
    assert!(!fs.exists(&dir.join(JOURNAL)) && leftovers(&fs).is_empty());
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
    assert_eq!(read(&*fs, &dir, "pages/3.json").as_deref(), Some("old 3"));
    // The files a crash leaves beside their places are no part of the project.
    fs.write(&dir.join("pages/1.json.tmp"), b"half").unwrap();
    assert!(!recover(&*fs, &dir, &quick()).unwrap());
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
}

#[test]
fn a_rename_refused_twice_succeeds_on_retry() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    *faulty.held.lock().unwrap() = ("pages/1.json".into(), 2);
    let (writes, removes) = step();
    apply(&faulty, &dir, &writes, &removes, &quick()).unwrap();
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
    assert_eq!(faulty.held.lock().unwrap().1, 0, "refused twice, then taken");
    // Refused longer than the tries: the step stops, its journal finishes it later.
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    *faulty.held.lock().unwrap() = ("pages/1.json".into(), 10);
    assert!(apply(&faulty, &dir, &writes, &removes, &quick()).is_err());
    assert!(recover(&*fs, &dir, &quick()).unwrap());
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
}

#[test]
fn a_journal_that_cannot_be_read_or_leads_outside_is_dropped() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    fs.write(&dir.join(JOURNAL), b"{\"write\":[\"pages/1.js").unwrap();
    assert!(recover(&*fs, &dir, &quick()).unwrap());
    assert!(!fs.exists(&dir.join(JOURNAL)));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
    fs.write(&dir.join(JOURNAL), br#"{"write":[],"remove":["../outside.json","pages/2.json"]}"#).unwrap();
    fs.write(Path::new("/outside.json"), b"theirs").unwrap();
    assert!(recover(&*fs, &dir, &quick()).unwrap());
    assert!(fs.exists(Path::new("/outside.json")) && fs.exists(&dir.join("pages/2.json")), "nothing it names is touched");
    assert!(!fs.exists(&dir.join(JOURNAL)));
}

#[test]
fn one_file_needs_no_journal_and_nothing_writes_nothing() {
    let (fs, dir) = folder();
    apply(&*fs, &dir, &[], &[], &quick()).unwrap();
    assert!(!fs.exists(&dir.join(DIR)));
    apply(&*fs, &dir, &[("pages/2.json".into(), b"new 2".to_vec())], &[], &quick()).unwrap();
    assert!(!fs.exists(&dir.join(DIR)), "one rename is one step");
    assert_eq!(read(&*fs, &dir, "pages/2.json").as_deref(), Some("new 2"));
}

// Staged steps of a host under the lease of a share (ADR 0008, "Fencing without locks").

use crate::store::lease::{self, Claim, SessionFile, Times};

/// The folder hosted under a lease: the host of session 1 and its fence.
fn leased() -> (Arc<MemoryFs>, PathBuf) {
    let (fs, dir) = folder();
    let Claim::Host(lease) = lease::claim(fs.clone(), &dir, SessionFile { computer: "pc-1".into(), ..SessionFile::default() }, 0, Times::default()).unwrap() else { panic!("hosts") };
    assert_eq!(lease.file().n, 1);
    (fs, dir)
}

/// A takeover by session 2 whose repair did not happen (it failed, or the program stopped
/// before it): its session file and fence are made, the fence of session 1 moved aside.
fn move_aside(fs: &Arc<MemoryFs>, dir: &Path) -> u64 {
    fs.create_new(&dir.join(".session/2.json"), b"{}").unwrap();
    fs.create_dir_all(&dir.join(".save/stale")).unwrap();
    fs.rename(&lease::fence(dir, 1), &dir.join(".save/stale/1")).unwrap();
    fs.create_dir_all(&lease::fence(dir, 2)).unwrap();
    2
}

/// Another program takes the folder over once the lease of session 1 ran out.
fn take_over(fs: &Arc<MemoryFs>, dir: &Path) -> u64 {
    let Claim::Host(lease) = lease::claim(fs.clone(), dir, SessionFile { computer: "pc-2".into(), ..SessionFile::default() }, 10 * 60_000, Times::default()).unwrap() else { panic!("takes over") };
    lease.file().n
}

fn entries(fs: &MemoryFs, dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs.list(dir).map(|e| e.into_iter().map(|e| e.name).collect()).unwrap_or_default();
    names.sort();
    names
}

/// A memory file system that runs `takeover` before the rename number `at` (from 0): the
/// host stalls there, and another program takes the folder over meanwhile.
struct Stalled {
    fs: Arc<MemoryFs>,
    at: usize,
    renames: Mutex<usize>,
    takeover: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Stalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stalled").field("at", &self.at).finish_non_exhaustive()
    }
}

impl FileSystem for Stalled {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.fs.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let n = {
            let mut renames = self.renames.lock().unwrap();
            *renames += 1;
            *renames - 1
        };
        if n == self.at {
            if let Some(takeover) = self.takeover.lock().unwrap().take() {
                takeover();
            }
        }
        self.fs.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.fs.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.fs.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.fs.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.fs.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

#[test]
fn a_staged_step_is_written_in_the_fence_and_renamed_into_place() {
    let (fs, dir) = leased();
    let (writes, removes) = step();
    // Stopped before its first placing rename: the files wait in the fence, the journal names it.
    let faulty = Faulty::new(&fs);
    *faulty.fail_after.lock().unwrap() = Some(1);
    assert!(apply_staged(&faulty, &dir, 1, &writes, &removes, &quick()).is_err());
    let fence = lease::fence(&dir, 1);
    assert_eq!(entries(&fs, &fence), ["w0", "w1", "w2"], "staged in .save/1/, not beside their places");
    assert!(leftovers(&fs).is_empty());
    let journal: serde_json::Value = serde_json::from_slice(&fs.read(&dir.join(STAGED)).unwrap()).unwrap();
    assert_eq!(journal["stage"], 1);
    assert_eq!(journal["blake3"].as_array().map(Vec::len), Some(3));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
    // The whole step.
    let (fs, dir) = leased();
    apply_staged(&*fs, &dir, 1, &writes, &removes, &quick()).unwrap();
    for (rel, content) in &writes {
        assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel}");
    }
    assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
    assert!(entries(&fs, &lease::fence(&dir, 1)).is_empty(), "the fence stays, empty");
    assert!(!fs.exists(&dir.join(STAGED)) && leftovers(&fs).is_empty());
    // One file: one rename from the fence, no journal.
    apply_staged(&*fs, &dir, 1, &[("pages/2.json".into(), b"new 2".to_vec())], &[], &quick()).unwrap();
    assert_eq!(read(&*fs, &dir, "pages/2.json").as_deref(), Some("new 2"));
    assert!(entries(&fs, &lease::fence(&dir, 1)).is_empty() && !fs.exists(&dir.join(STAGED)));
}

#[test]
fn a_host_stalled_in_a_save_whose_fence_was_moved_aside_changes_no_file_afterwards() {
    let (fs, dir) = leased();
    let (writes, removes) = step();
    // The journal and the first file are in place when the host stalls; the lease runs out
    // and another program takes over, moving the fence aside.
    let (taker, at) = (fs.clone(), dir.clone());
    let stalled = Stalled { fs: fs.clone(), at: 2, renames: Mutex::new(0), takeover: Mutex::new(Some(Box::new(move || assert_eq!(move_aside(&taker, &at), 2)))) };
    let error = apply_staged(&stalled, &dir, 1, &writes, &removes, &quick()).unwrap_err();
    assert_eq!(error, lease::LeaseError::Lost { by: 2 }.to_string(), "it reports that it lost the lease");
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"), "placed before the takeover");
    assert_eq!(read(&*fs, &dir, "data/devices.json"), None, "its renames find no source");
    assert_eq!(read(&*fs, &dir, "project.json"), None);
    assert_eq!(read(&*fs, &dir, "pages/3.json").as_deref(), Some("old 3"), "nor does it remove a file");
    assert!(fs.exists(&dir.join(STAGED)), "the journal stays for the new host");
    // It wakes again and saves: nothing is written, and no fence is made again.
    let later = [("pages/2.json".to_string(), b"late 2".to_vec()), ("project.json".to_string(), b"late index".to_vec())];
    assert_eq!(apply_staged(&*fs, &dir, 1, &later, &["pages/1.json".into()], &quick()).unwrap_err(), lease::LeaseError::Lost { by: 2 }.to_string());
    assert_eq!(read(&*fs, &dir, "pages/2.json").as_deref(), Some("old 2"));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
    assert!(!fs.exists(&lease::fence(&dir, 1)));
    // A program that only reads (a guest, a tool, the old host loading a page) leaves the
    // step to the host, also with its fence moved aside.
    assert!(!recover(&*fs, &dir, &quick()).unwrap());
    assert!(fs.exists(&dir.join(STAGED)));
    assert_eq!(read(&*fs, &dir, "pages/3.json").as_deref(), Some("old 3"));
    assert_eq!(entries(&fs, &dir.join(".save/stale/1")), ["w1", "w2"]);
    // The new host finishes it from the fence moved aside, by the save journal and the hashes of the files.
    assert_eq!(recover_as(&*fs, &dir, Some(2), &quick()).unwrap().map(|done| done.damaged), Some(Vec::new()));
    for (rel, content) in &writes {
        assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel}");
    }
    assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
    assert!(!fs.exists(&dir.join(STAGED)));
    // The new host saves through its own fence.
    apply_staged(&*fs, &dir, 2, &later, &[], &quick()).unwrap();
    assert_eq!(read(&*fs, &dir, "pages/2.json").as_deref(), Some("late 2"));
}

#[test]
fn a_crash_between_two_renames_of_a_staged_step_is_repaired() {
    for by_new_host in [false, true] {
        let (fs, dir) = leased();
        let (writes, removes) = step();
        // The journal and one file are in place when the program dies.
        let faulty = Faulty::new(&fs);
        *faulty.fail_after.lock().unwrap() = Some(2);
        assert!(apply_staged(&faulty, &dir, 1, &writes, &removes, &quick()).is_err());
        assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
        assert_eq!(read(&*fs, &dir, "data/devices.json"), None);
        // Its fence is still there: a program without the lease leaves the step to its host.
        assert!(!recover(&*fs, &dir, &quick()).unwrap());
        assert!(fs.exists(&dir.join(STAGED)));
        // The host itself at its next save, or the program that took over after the lease.
        let own = if by_new_host { take_over(&fs, &dir) } else { 1 };
        // (the takeover finishes it before it reads the files)
        if !by_new_host {
            assert_eq!(recover_as(&*fs, &dir, Some(own), &quick()).unwrap().map(|done| done.damaged), Some(Vec::new()));
        }
        for (rel, content) in &writes {
            assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel} {by_new_host}");
        }
        assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
        assert!(!fs.exists(&dir.join(STAGED)) && leftovers(&fs).is_empty());
        assert!(entries(&fs, &lease::fence(&dir, own)).is_empty());
        assert_eq!(recover_as(&*fs, &dir, Some(own), &quick()).unwrap(), None, "finished once");
    }
}

#[test]
fn a_staged_file_that_lost_its_bytes_is_not_put_in_place() {
    for by_takeover in [false, true] {
        let (fs, dir) = leased();
        let (writes, removes) = step();
        let faulty = Faulty::new(&fs);
        *faulty.fail_after.lock().unwrap() = Some(1);
        assert!(apply_staged(&faulty, &dir, 1, &writes, &removes, &quick()).is_err());
        // A staged file that does not hold what the journal's hash says (cut short on the share).
        fs.write(&lease::fence(&dir, 1).join("w0"), b"ne").unwrap();
        if by_takeover {
            // Counted once by the first save of the new host.
            let Claim::Host(taken) = lease::claim(fs.clone(), &dir, SessionFile::default(), 10 * 60_000, Times::default()).unwrap() else { panic!("takes over") };
            let held = lease::Held::new(taken);
            assert_eq!((held.take_damaged(), held.take_damaged()), (1, 0));
        } else {
            let own = move_aside(&fs, &dir);
            assert_eq!(recover_as(&*fs, &dir, Some(own), &quick()).unwrap().map(|done| done.damaged), Some(vec!["pages/1.json".to_string()]), "named as not put in place");
        }
        assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"), "the file stays as it was");
        assert_eq!(read(&*fs, &dir, "project.json").as_deref(), Some("new index"));
    }
}

/// A memory file system that runs `takeover` before the first rename or removal of `path`:
/// the program stalls there, and another program takes the folder over meanwhile.
struct Touching {
    fs: Arc<MemoryFs>,
    path: PathBuf,
    takeover: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl std::fmt::Debug for Touching {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Touching").field("path", &self.path).finish_non_exhaustive()
    }
}

impl Touching {
    fn touch(&self, path: &Path) {
        if path == self.path {
            if let Some(takeover) = self.takeover.lock().unwrap().take() {
                takeover();
            }
        }
    }
}

impl FileSystem for Touching {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.fs.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.touch(from);
        self.fs.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.touch(path);
        self.fs.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.fs.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.fs.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.fs.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.fs.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.fs.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

#[test]
fn a_host_that_lost_the_lease_in_the_middle_of_a_repair_removes_nothing() {
    let (fs, dir) = leased();
    let (writes, removes) = step();
    // Host 1 dies after its journal took its place.
    let faulty = Faulty::new(&fs);
    *faulty.fail_after.lock().unwrap() = Some(1);
    assert!(apply_staged(&faulty, &dir, 1, &writes, &removes, &quick()).is_err());
    // Host 2 takes over and finishes the step; it stalls before it removes pages/3.json, and
    // host 3 takes over, finishes the step, writes pages/3.json again and begins a step of its own.
    let (taker, at) = (fs.clone(), dir.clone());
    let live = br#"{"write":["pages/3.json","project.json"],"remove":[],"stage":3}"#;
    let touching = Arc::new(Touching {
        fs: fs.clone(),
        path: dir.join("pages/3.json"),
        takeover: Mutex::new(Some(Box::new(move || {
            let me = SessionFile { computer: "pc-3".into(), ..SessionFile::default() };
            let Claim::Host(_) = lease::claim(taker.clone(), &at, me, 20 * 60_000, Times::default()).unwrap() else { panic!("takes over") };
            let _ = recover_as(&*taker, &at, Some(3), &quick());
            taker.write(&at.join("pages/3.json"), b"host 3").unwrap();
            taker.write(&at.join(STAGED), live).unwrap();
        }))),
    });
    let me = SessionFile { computer: "pc-2".into(), ..SessionFile::default() };
    let Claim::Host(_) = lease::claim(touching.clone(), &dir, me, 10 * 60_000, Times::default()).unwrap() else { panic!("takes over") };
    let _ = recover_as(&*touching, &dir, Some(2), &quick());
    assert_eq!(read(&*fs, &dir, "pages/3.json").as_deref(), Some("host 3"), "the file of host 3 stays");
    assert_eq!(fs.read(&dir.join(STAGED)).unwrap(), live, "and so does its journal");
    assert_eq!(read(&*fs, &dir, "project.json").as_deref(), Some("new index"));
}

#[test]
fn a_staged_step_keeps_its_journal_from_programs_before_staged_saves() {
    let (fs, dir) = leased();
    let (writes, removes) = step();
    let faulty = Faulty::new(&fs);
    *faulty.fail_after.lock().unwrap() = Some(1);
    assert!(apply_staged(&faulty, &dir, 1, &writes, &removes, &quick()).is_err());
    // A program before staged saves finishes `.save/fold.json` as a step beside its places.
    assert!(!fs.exists(&dir.join(JOURNAL)), "no journal it would finish");
    assert!(fs.exists(&dir.join(STAGED)));
    let own = take_over(&fs, &dir);
    assert!(!fs.exists(&dir.join(STAGED)), "the new host finished it");
    for (rel, content) in &writes {
        assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel}");
    }
    assert!(entries(&fs, &lease::fence(&dir, own)).is_empty());
}
