use super::*;

/// A fresh temporary folder on the disk, for the tests of [`Native`] only.
fn disk_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oec-fsys-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The behaviour every implementation shares, in the new folder `dir`.
pub(super) fn contract(fs: &dyn FileSystem, dir: &Path) {
    fs.create_dir_all(dir).unwrap();
    let dir = dir.to_path_buf();
    let a = dir.join("a.json");
    assert!(!fs.exists(&a));
    assert_eq!(fs.read(&a).unwrap_err().kind(), ErrorKind::NotFound);
    fs.write(&a, b"one").unwrap();
    assert_eq!(fs.read(&a).unwrap(), b"one");
    assert!(fs.is_file(&a) && !fs.is_dir(&a) && fs.is_dir(&dir));
    assert_eq!(fs.stat(&a).unwrap().len, 3);

    fs.write(&a, b"three").unwrap();
    assert_eq!(fs.read(&a).unwrap(), b"three", "a write replaces the content");
    assert_eq!(fs.create_new(&a, b"x").unwrap_err().kind(), ErrorKind::AlreadyExists, "create_new never replaces");
    assert_eq!(fs.read(&a).unwrap(), b"three");

    assert!(fs.write(&dir.join("missing").join("b.json"), b"").is_err(), "a write needs its folder");
    let sub = dir.join("pages").join("deep");
    fs.create_dir_all(&sub).unwrap();
    fs.create_dir_all(&sub).unwrap();
    fs.write(&sub.join("p.json"), b"p").unwrap();

    let mut names: Vec<_> = fs.list(&dir).unwrap().into_iter().map(|e| (e.name, e.stat.is_dir)).collect();
    names.sort();
    assert_eq!(names, vec![("a.json".to_string(), false), ("pages".to_string(), true)], "a listing holds the direct entries only");

    let b = dir.join("b.json");
    fs.rename(&a, &b).unwrap();
    assert!(!fs.exists(&a) && fs.read(&b).unwrap() == b"three");
    fs.write(&a, b"new").unwrap();
    fs.rename(&a, &b).unwrap();
    assert_eq!(fs.read(&b).unwrap(), b"new", "a rename replaces the file at its target");

    fs.write_atomic(&b, b"atomic").unwrap();
    assert_eq!(fs.read(&b).unwrap(), b"atomic");
    assert!(!fs.exists(&dir.join("b.json.tmp")));
    assert_eq!(fs.copy(&b, &a).unwrap(), 6);
    assert_eq!(fs.read(&a).unwrap(), b"atomic");
    fs.flush(&a).unwrap();
    fs.flush(&dir).unwrap();

    let log = dir.join("log.jsonl");
    fs.append(&log, b"one\n").unwrap();
    fs.append(&log, b"two\n").unwrap();
    assert_eq!(fs.read(&log).unwrap(), b"one\ntwo\n", "an append makes the file and adds to its end");
    assert!(fs.append(&dir.join("missing").join("log.jsonl"), b"x").is_err(), "an append needs its folder");
    fs.remove_file(&log).unwrap();

    let moved = dir.join("moved");
    assert!(fs.rename(&dir.join("pages"), &sub.join("inner")).is_err(), "a folder never moves into itself");
    assert_eq!(fs.read(&sub.join("p.json")).unwrap(), b"p", "a refused move leaves the folder as it was");
    fs.rename(&dir.join("pages"), &moved).unwrap();
    assert_eq!(fs.read(&moved.join("deep").join("p.json")).unwrap(), b"p", "a folder moves with its content");

    assert!(fs.remove_dir(&moved).is_err(), "a folder with files is not removed");
    fs.remove_file(&moved.join("deep").join("p.json")).unwrap();
    fs.remove_dir(&moved.join("deep")).unwrap();
    fs.remove_dir(&moved).unwrap();
    assert!(!fs.exists(&moved));
    assert_eq!(fs.remove_file(&moved).unwrap_err().kind(), ErrorKind::NotFound);
}

pub(super) fn locks(fs: Fs, dir: &Path) {
    fs.create_dir_all(dir).unwrap();
    let path = dir.join(".lock");
    let lock = Lock::take(&fs, &path, "first").unwrap();
    assert_eq!(Lock::take(&fs, &path, "second").unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert_eq!(Lock::holder(&*fs, &path).as_deref(), Some("first"));
    drop(lock);
    assert!(!fs.exists(&path), "dropping the lock removes its file");

    // The lock file was removed by hand and taken by another holder: dropping the first
    // lock leaves it.
    let stale = Lock::take(&fs, &path, "stalled").unwrap();
    fs.remove_file(&path).unwrap();
    let other = Lock::take(&fs, &path, "other").unwrap();
    drop(stale);
    assert_eq!(Lock::holder(&*fs, &path).as_deref(), Some("other"), "another holder's lock file stays");
    drop(other);
    assert!(!fs.exists(&path));
}

#[test]
fn native_keeps_the_contract() {
    let (dir, lock_dir) = (disk_folder("native-contract"), disk_folder("native-locks"));
    contract(&Native, &dir);
    locks(native(), &lock_dir);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(lock_dir);
}

#[test]
fn memory_keeps_the_contract() {
    contract(&MemoryFs::new(), Path::new("/mem/memory-contract"));
    locks(MemoryFs::shared(), Path::new("/mem/memory-locks"));
}

#[test]
fn a_held_file_waits_for_its_holder() {
    let dir = disk_folder("native-hold");
    Native.create_dir_all(&dir).unwrap();
    let path = dir.join("record.lock");
    let held = Native.hold(&path).unwrap();
    assert!(Native.is_file(&path), "the lock file is made");
    let (sent, got) = std::sync::mpsc::channel();
    let waiting = {
        let path = path.clone();
        std::thread::spawn(move || {
            let _again = Native.hold(&path).unwrap();
            sent.send(()).unwrap();
        })
    };
    assert!(got.recv_timeout(Duration::from_millis(200)).is_err(), "a second holder waits");
    drop(held);
    got.recv_timeout(Duration::from_secs(10)).unwrap();
    waiting.join().unwrap();
    let _ = std::fs::remove_dir_all(dir);
    assert!(MemoryFs::new().hold(Path::new("/mem/record.lock")).is_ok());
}

#[test]
fn every_memory_file_system_has_an_id_of_its_own() {
    let (a, b) = (MemoryFs::new(), MemoryFs::new());
    assert!(a.id() != 0 && b.id() != 0 && a.id() != b.id());
    assert_eq!(Native.id(), native().id(), "all of the disk is one file system");
}

/// A file system shared with other pages draws its own nonces; a lock never removes the
/// file of a holder whose line is not its own.
#[derive(Debug, Default)]
struct Shared(MemoryFs, AtomicU64);

impl FileSystem for Shared {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.0.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.0.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.0.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        self.0.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.0.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.0.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.0.canonicalize(path)
    }
    fn nonce(&self) -> u64 {
        self.1.fetch_add(1, Ordering::Relaxed) + 1000
    }
}

#[test]
fn a_lock_takes_its_nonce_from_the_file_system() {
    let fs: Fs = Arc::new(Shared::default());
    let path = Path::new("/mem/.lock");
    fs.create_dir_all(path.parent().unwrap()).unwrap();
    let lock = Lock::take(&fs, path, "page").unwrap();
    let line = String::from_utf8(fs.read(path).unwrap()).unwrap();
    assert!(line.starts_with(&format!("page
{:016x}-", 1000)), "{line}");
    drop(lock);
    assert!(!fs.exists(path));
}

#[test]
fn memory_paths_are_made_canonical_as_given() {
    let fs = MemoryFs::new();
    fs.create_dir_all(Path::new("/mem/x")).unwrap();
    let canonical = fs.canonicalize(Path::new("/mem/./y/../x")).unwrap();
    assert_eq!(canonical, Path::new("/mem/x"));
    assert_eq!(canonical.components().next(), Some(Component::RootDir), "no drive of the current folder: {canonical:?}");
    assert_eq!(fs.canonicalize(Path::new("/mem/missing")).unwrap_err().kind(), ErrorKind::NotFound);
}

#[test]
fn memory_times_count_up_with_each_write() {
    let fs = MemoryFs::new();
    fs.write(Path::new("a"), b"1").unwrap();
    let first = fs.stat(Path::new("a")).unwrap().modified;
    fs.write(Path::new("a"), b"2").unwrap();
    assert!(fs.stat(Path::new("a")).unwrap().modified > first);
    assert_eq!(fs.files(), vec![PathBuf::from("a")]);
}

#[test]
fn display_paths_lose_the_verbatim_prefix_of_windows() {
    assert_eq!(display_path(Path::new(r"\\?\C:\Projects\Plant\Plant.oecproj")), r"C:\Projects\Plant\Plant.oecproj");
    assert_eq!(display_path(Path::new(r"\\?\UNC\server\share\Plant.oecproj")), r"\\server\share\Plant.oecproj");
    assert_eq!(display_path(Path::new("/home/u/Plant.oecproj")), "/home/u/Plant.oecproj");
}

#[test]
fn a_memory_file_takes_the_time_it_is_given() {
    let fs = MemoryFs::new();
    fs.create_dir_all(Path::new("/d")).unwrap();
    fs.write(Path::new("/d/a"), b"1").unwrap();
    let writes = fs.writes();
    let at = UNIX_EPOCH + Duration::from_millis(1_765_000_000_123);
    fs.set_modified(Path::new("/d/a"), Some(at)).unwrap();
    assert_eq!(fs.writes(), writes, "no write");
    assert_eq!(fs.stat(Path::new("/d/a")).unwrap().modified, Some(at));
    assert_eq!(fs.list(Path::new("/d")).unwrap()[0].stat.modified, Some(at));
    fs.set_modified(Path::new("/d/a"), None).unwrap();
    assert_eq!(fs.stat(Path::new("/d/a")).unwrap().modified, None, "a file whose time is not known");
    assert_eq!(fs.stat(Path::new("/d/a")).unwrap().len, 1);
    fs.write(Path::new("/d/a"), b"2").unwrap();
    assert!(fs.stat(Path::new("/d/a")).unwrap().modified.is_some(), "the next write dates it again");
    assert_eq!(fs.set_modified(Path::new("/d/missing"), Some(at)).unwrap_err().kind(), ErrorKind::NotFound);
    assert!(fs.set_modified(Path::new("/d"), Some(at)).is_err(), "a folder has no time here");
    fs.link(Path::new("/d/l"), Path::new("/d/a")).unwrap();
    fs.set_modified(Path::new("/d/l"), Some(at)).unwrap();
    assert_eq!(fs.stat(Path::new("/d/a")).unwrap().modified, Some(at), "through a link to its target");
}

#[test]
fn a_coarse_memory_file_system_steps_its_times_by_two_seconds() {
    let fs = MemoryFs::coarse();
    fs.write(Path::new("a"), b"1").unwrap();
    let first = fs.stat(Path::new("a")).unwrap().modified.unwrap();
    fs.write(Path::new("a"), b"2").unwrap();
    assert_eq!(fs.stat(Path::new("a")).unwrap().modified, Some(first), "a write in the same step keeps the time");
    fs.advance(Duration::from_secs(2));
    fs.write(Path::new("a"), b"3").unwrap();
    let later = fs.stat(Path::new("a")).unwrap().modified.unwrap();
    assert_eq!(later.duration_since(first).unwrap(), Duration::from_secs(2));
    assert_eq!(later.duration_since(UNIX_EPOCH).unwrap().subsec_nanos(), 0);
}

#[test]
fn memory_links_lead_to_their_target_and_are_listed_as_links() {
    let fs = MemoryFs::new();
    let dir = Path::new("/mem/links");
    fs.create_dir_all(dir).unwrap();
    let (target, link) = (dir.join("target.json"), dir.join("link.json"));
    fs.write(&target, b"target").unwrap();
    fs.link(&link, &target).unwrap();
    let reads = fs.reads();
    assert_eq!(fs.read(&link).unwrap(), b"target");
    assert_eq!(fs.reads(), reads + 1, "reads are counted");
    assert_eq!(fs.stat(&link).unwrap(), fs.stat(&target).unwrap(), "stat follows the link");
    let listed = fs.list(dir).unwrap().into_iter().find(|e| e.name == "link.json").unwrap();
    assert!(listed.stat.is_link && !listed.stat.is_dir, "the listing has the link itself");
    // A write goes to the target; the link stays as it was.
    fs.write(&link, b"through").unwrap();
    assert_eq!(fs.read(&target).unwrap(), b"through");
    assert_eq!(fs.list(dir).unwrap().into_iter().find(|e| e.name == "link.json").unwrap().stat, listed.stat);
    // A link whose target is gone cannot be stat'ed or read.
    fs.remove_file(&target).unwrap();
    assert_eq!(fs.stat(&link).unwrap_err().kind(), ErrorKind::NotFound);
    assert!(fs.read(&link).is_err());
    fs.remove_file(&link).unwrap();
    assert!(fs.list(dir).unwrap().is_empty());
}

#[test]
fn a_write_through_a_link_goes_to_its_target() {
    let fs = MemoryFs::new();
    let dir = Path::new("/mem/written");
    fs.create_dir_all(&dir.join("shared")).unwrap();
    fs.write(&dir.join("shared/item.json"), b"old").unwrap();
    fs.link(&dir.join("item.json"), Path::new("/mem/written/shared/item.json")).unwrap();
    assert_eq!(written_path(&fs, &dir.join("item.json")), dir.join("shared/item.json"));
    assert_eq!(written_path(&fs, &dir.join("shared/item.json")), dir.join("shared/item.json"), "no link: the path itself");
    assert_eq!(fs.link_target(&dir.join("item.json")), Some(dir.join("shared/item.json")));
    assert_eq!(fs.link_target(&dir.join("shared/item.json")), None);
}

/// A link made on the disk, or none where the system refuses it (Windows without the
/// right to make links).
fn disk_link(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, link);
    #[cfg(not(any(unix, windows)))]
    let made: io::Result<()> = Err(io::Error::from(ErrorKind::Unsupported));
    made.is_ok()
}

#[test]
fn native_lists_links_as_links_and_stats_through_them() {
    let dir = disk_folder("native-links");
    Native.create_dir_all(&dir).unwrap();
    let (target, link) = (dir.join("target.json"), dir.join("link.json"));
    Native.write(&target, b"target").unwrap();
    let listed = |name: &str| Native.list(&dir).unwrap().into_iter().find(|e| e.name == name).unwrap().stat;
    // A plain file: the listing and stat agree on everything, the inode included on Unix.
    let plain = listed("target.json");
    assert!(!plain.is_link);
    assert_eq!(plain, Native.stat(&target).unwrap());
    #[cfg(unix)]
    assert!(plain.changed.is_some() && plain.inode.is_some());
    if !disk_link(&target, &link) {
        eprintln!("no right to make links here: the link part is skipped");
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let own = listed("link.json");
    assert!(own.is_link && !own.is_dir, "the listing has the link itself");
    let through = Native.stat(&link).unwrap();
    assert!(!through.is_link && through.len == 6, "stat follows the link");
    assert_eq!(Native.read(&link).unwrap(), b"target");
    assert_eq!(written_path(&Native, &link), target);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_flush_the_file_system_does_not_offer_is_told_apart() {
    assert!(flush_unsupported(&io::Error::from(ErrorKind::Unsupported)));
    assert!(flush_unsupported(&io::Error::from(ErrorKind::InvalidInput)), "EINVAL of a folder");
    assert!(!flush_unsupported(&io::Error::from(ErrorKind::StorageFull)));
    assert!(!flush_unsupported(&io::Error::from(ErrorKind::TimedOut)));
}
