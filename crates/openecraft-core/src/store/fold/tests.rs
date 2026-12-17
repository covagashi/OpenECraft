use super::*;
use crate::fsys::{Entry, Fs, MemoryFs, Stat};
use crate::store::{ProjectFolderStore, ProjectStore};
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
    fn id(&self) -> u64 {
        self.fs.id()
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
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_none(), "nothing to finish");
}

#[test]
fn a_kill_in_the_middle_of_a_step_is_finished_by_the_next_open() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    // The journal and one file are in place when the program dies.
    *faulty.fail_after.lock().unwrap() = Some(2);
    let (writes, removes) = step();
    assert!(apply(&faulty, &dir, &writes, &removes, &quick()).unwrap_err().journaled);
    assert!(fs.exists(&dir.join(JOURNAL)));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
    assert_eq!(read(&*fs, &dir, "project.json"), None, "the index takes its place last");
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_some());
    for (rel, content) in &writes {
        assert_eq!(read(&*fs, &dir, rel).as_deref().map(str::as_bytes), Some(content.as_slice()), "{rel}");
    }
    assert_eq!(read(&*fs, &dir, "pages/3.json"), None);
    assert!(!fs.exists(&dir.join(JOURNAL)) && leftovers(&fs).is_empty());
    // Finishing it again changes nothing.
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_none());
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
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_none());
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
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_some());
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("new 1"));
}

#[test]
fn a_journal_that_cannot_be_read_or_leads_outside_is_dropped() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    fs.write(&dir.join(JOURNAL), b"{\"write\":[\"pages/1.js").unwrap();
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_some());
    assert!(!fs.exists(&dir.join(JOURNAL)));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
    fs.write(&dir.join(JOURNAL), br#"{"write":[],"remove":["../outside.json","pages/2.json"]}"#).unwrap();
    fs.write(Path::new("/outside.json"), b"theirs").unwrap();
    assert!(recover(&*fs, &dir, &quick()).unwrap().is_some());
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

/// A step stopped after its journal and its first file.
fn stopped() -> (Arc<MemoryFs>, PathBuf) {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    *faulty.fail_after.lock().unwrap() = Some(2);
    let (mut writes, removes) = step();
    writes.push(("journal/seq.json".into(), b"7".to_vec()));
    assert!(apply(&faulty, &dir, &writes, &removes, &quick()).unwrap_err().journaled);
    (fs, dir)
}

#[test]
fn a_file_changed_after_the_crash_is_not_overwritten_by_the_step() {
    let (fs, dir) = stopped();
    // A pull brings another index and another page 3 before the folder is opened again.
    fs.write(&dir.join("project.json"), b"their index").unwrap();
    fs.write(&dir.join("pages/3.json"), b"their 3").unwrap();
    assert_eq!(recover(&*fs, &dir, &quick()).unwrap(), Some(vec!["project.json".to_string(), "pages/3.json".to_string()]));
    assert_eq!(read(&*fs, &dir, "project.json").as_deref(), Some("their index"));
    assert_eq!(read(&*fs, &dir, "pages/3.json").as_deref(), Some("their 3"));
    assert_eq!(read(&*fs, &dir, "data/devices.json").as_deref(), Some("new devices"), "the others are finished");
    assert_eq!(read(&*fs, &dir, "journal/seq.json"), None, "the lines do not count as folded");
    assert!(!fs.exists(&dir.join(JOURNAL)));
    // Without changes of others the number follows its files.
    let (fs, dir) = stopped();
    assert_eq!(recover(&*fs, &dir, &quick()).unwrap(), Some(Vec::new()));
    assert_eq!(read(&*fs, &dir, "journal/seq.json").as_deref(), Some("7"));
}

#[test]
fn a_half_written_file_beside_its_place_is_never_put_there() {
    let (fs, dir) = stopped();
    // The next step of a program that still runs, or a file the power cut left torn.
    fs.write(&dir.join("data/devices.json.tmp"), b"new dev").unwrap();
    assert_eq!(recover(&*fs, &dir, &quick()).unwrap(), Some(vec!["data/devices.json".to_string()]));
    assert_eq!(read(&*fs, &dir, "data/devices.json"), None);
    assert_eq!(read(&*fs, &dir, "project.json").as_deref(), Some("new index"));
}

#[test]
fn the_graphics_of_a_page_stay_with_a_page_changed_by_others() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    // Only the journal is in place.
    *faulty.fail_after.lock().unwrap() = Some(1);
    let writes = vec![("pages/1.graphics.json".to_string(), b"new graphics".to_vec()), ("pages/1.json".to_string(), b"new 1".to_vec())];
    assert!(apply(&faulty, &dir, &writes, &[], &quick()).unwrap_err().journaled);
    fs.write(&dir.join("pages/1.json"), b"their 1").unwrap();
    assert_eq!(recover(&*fs, &dir, &quick()).unwrap().map(|kept| kept.len()), Some(2));
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("their 1"));
    assert_eq!(read(&*fs, &dir, "pages/1.graphics.json"), None);
}

#[test]
fn a_full_disk_at_the_journal_leaves_nothing_behind() {
    let (fs, dir) = folder();
    let faulty = Faulty::new(&fs);
    // The three files are written, the journal is not.
    *faulty.writes_fail_from.lock().unwrap() = Some(3);
    let (writes, removes) = step();
    assert!(!apply(&faulty, &dir, &writes, &removes, &quick()).unwrap_err().journaled);
    assert!(!fs.exists(&dir.join(JOURNAL)) && leftovers(&fs).is_empty());
    assert_eq!(read(&*fs, &dir, "pages/1.json").as_deref(), Some("old 1"));
}

#[test]
fn a_page_changed_again_after_a_stopped_step_is_no_file_of_another_program() {
    let mem = MemoryFs::shared();
    let manifest = PathBuf::from("/plant/Plant.oecproj");
    let plain: Fs = mem.clone();
    ProjectFolderStore::create_in(&plain, &manifest, &crate::sample::demo_project()).unwrap();
    let faulty = Arc::new(Faulty::new(&mem));
    let fs: Fs = faulty.clone();
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    let old = store.load().unwrap().project;
    let mut first = old.clone();
    first.pages[1].name = "First".into();
    *faulty.held.lock().unwrap() = (format!("pages/{}.json", old.pages[1].id), 100);
    let changes = store.changes(Some(&old), &first, false).unwrap();
    assert!(store.commit_folded(&changes, Some(1), &quick(), None).unwrap_err().journaled);
    faulty.held.lock().unwrap().1 = 0;
    // The next fold counts from the project of the stopped one.
    let mut second = first.clone();
    second.pages[1].name = "Second".into();
    let changes = store.changes(Some(&first), &second, false).unwrap();
    assert_eq!(store.commit_folded(&changes, Some(2), &quick(), None).unwrap().foreign, 0);
    let read = ProjectFolderStore::open_in(&plain, &manifest).unwrap().load().unwrap().project;
    assert_eq!(read.pages[1].name, "Second");
}
