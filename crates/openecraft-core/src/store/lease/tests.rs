use super::*;
use crate::fsys::MemoryFs;

fn plant(fs: &Fs) -> PathBuf {
    let dir = PathBuf::from("/share/plant");
    fs.create_dir_all(&dir).unwrap();
    dir
}

fn me(computer: &str) -> SessionFile {
    SessionFile { computer: computer.into(), user: "ann".into(), client: 3, session: "a1b2".into(), address: "10.0.0.7:8091".into(), ..SessionFile::default() }
}

const MINUTE: u64 = 60_000;

#[test]
fn the_first_program_hosts_and_another_takes_over_only_after_the_lease() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let times = Times::default();
    let Claim::Host(mut first) = claim(fs.clone(), &dir, me("pc-1"), 0, times).unwrap() else { panic!("hosts") };
    assert_eq!((first.file().n, first.file().heartbeat), (1, 0));
    assert!(fs.is_dir(&fence(&dir, 1)));
    // Within the lease: another program joins.
    assert!(matches!(claim(fs.clone(), &dir, me("pc-2"), MINUTE, times).unwrap(), Claim::Held(f) if f.computer == "pc-1"));
    first.renew(MINUTE, 7).unwrap();
    assert!(matches!(claim(fs.clone(), &dir, me("pc-2"), 2 * MINUTE + 1, times).unwrap(), Claim::Held(_)), "renewed: the lease runs from then");
    assert!(!first.due(MINUTE + 14_000) && first.due(MINUTE + 15_000));
    // The heartbeat stops (the computer sleeps): taken over after the lease, with the next number.
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 3 * MINUTE + 1, times).unwrap() else { panic!("takes over") };
    assert_eq!(second.file().n, 2);
    assert_eq!(current(&*fs, &dir).unwrap().and_then(|(_, f)| f).map(|f| f.computer), Some("pc-2".into()));
    // The old host wakes: it has lost the lease and writes nothing more.
    assert_eq!(first.may_write(3 * MINUTE + 2), Err(LeaseError::Stale));
    assert_eq!(first.check(), Err(LeaseError::Lost { by: 2 }));
    assert_eq!(first.renew(3 * MINUTE + 2, 8), Err(LeaseError::Lost { by: 2 }));
    assert!(!fs.is_dir(&fence(&dir, 1)) && fs.is_dir(&dir.join(SAVE_DIR).join(STALE_DIR).join("1")), "its fence is moved away: its renames find no source");
    assert_eq!(second.may_write(3 * MINUTE + 2), Ok(()));
    second.clean();
    assert_eq!(numbers(&*fs, &dir).unwrap(), [2]);
    assert!(!fs.exists(&dir.join(SAVE_DIR).join(STALE_DIR)));
}

#[test]
fn of_two_programs_that_take_over_at_once_one_wins() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    // Both saw no host and take number 1.
    let Claim::Host(first) = take(fs.clone(), &dir, 1, me("pc-1"), None, 0, Times::default()).unwrap() else { panic!("wins") };
    assert!(matches!(take(fs.clone(), &dir, 1, me("pc-2"), None, 0, Times::default()).unwrap(), Claim::Lost));
    assert_eq!(first.check(), Ok(()));
}

#[test]
fn a_host_that_closes_hands_over_at_once_and_its_number_is_never_given_again() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let Claim::Host(first) = claim(fs.clone(), &dir, me("pc-1"), 0, Times::default()).unwrap() else { panic!("hosts") };
    first.release(12).unwrap();
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 1, Times::default()).unwrap() else { panic!("takes over at once") };
    assert_eq!(second.file().n, 2);
    // A session file being written cannot be read: it counts as a fresh heartbeat.
    fs.write(&dir.join(SESSION_DIR).join("3.json"), b"{").unwrap();
    assert!(matches!(claim(fs.clone(), &dir, me("pc-3"), 1, Times::default()).unwrap(), Claim::Held(f) if f.n == 3));
    // The files of the computer's own programs are no sessions.
    fs.write(&dir.join(SESSION_DIR).join(crate::store::local::LOCAL_FILE), b"{}").unwrap();
    assert_eq!(numbers(&*fs, &dir).unwrap(), [1, 2, 3]);
}

#[test]
fn a_session_file_left_unreadable_by_a_lost_power_is_taken_over_after_the_lease() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    // Made, but the power went before its bytes were written.
    fs.create_dir_all(&dir.join(SESSION_DIR)).unwrap();
    fs.write(&dir.join(SESSION_DIR).join("2.json"), b"").unwrap();
    assert!(matches!(claim(fs.clone(), &dir, me("pc-1"), MINUTE, Times::default()).unwrap(), Claim::Held(f) if f.n == 2), "within the lease: maybe being written");
    let Claim::Host(lease) = claim(fs.clone(), &dir, me("pc-1"), 10 * MINUTE, Times::default()).unwrap() else { panic!("takes over after the lease") };
    assert_eq!(lease.file().n, 3, "the unreadable number stays taken");
    assert_eq!(lease.check(), Ok(()));
}

#[test]
fn a_held_lease_renews_when_due_and_gives_its_number_to_a_save_while_fresh() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let Claim::Host(lease) = claim(fs.clone(), &dir, me("pc-1"), 0, Times::default()).unwrap() else { panic!("hosts") };
    let clock = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let time = clock.clone();
    let held = Held::with_clock(lease, move || time.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(held.may_save(), Ok(1));
    assert!(!held.renew_if_due(3).unwrap(), "not due yet");
    clock.store(MINUTE, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(held.may_save(), Err(LeaseError::Stale), "half the lease since the last renewal");
    assert!(held.renew_if_due(3).unwrap());
    assert_eq!(current(&*fs, &dir).unwrap().and_then(|(_, f)| f).map(|f| (f.heartbeat, f.folded)), Some((MINUTE, 3)));
    assert_eq!(held.clone().may_save(), Ok(1), "a clone shares the lease");
    // Taken over: the renewal and the save are refused.
    let Claim::Host(_) = claim(fs.clone(), &dir, me("pc-2"), 4 * MINUTE, Times::default()).unwrap() else { panic!("takes over") };
    clock.store(MINUTE + 20_000, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(held.may_save(), Err(LeaseError::Lost { by: 2 }));
    assert_eq!(held.renew_if_due(4), Err(LeaseError::Lost { by: 2 }));
}

/// A memory file system on which the first renames of a folder fail as held by another
/// program (a file of a host still open in its fence on Windows or SMB).
#[derive(Debug)]
struct Busy {
    fs: Arc<MemoryFs>,
    refusals: Mutex<u32>,
    /// Reads of session files that fail as the share does for a moment.
    unreadable: Mutex<u32>,
}

impl FileSystem for Busy {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let mut unreadable = self.unreadable.lock().unwrap();
        if *unreadable > 0 && path.parent().is_some_and(|dir| dir.ends_with(SESSION_DIR)) {
            *unreadable -= 1;
            return Err(io::Error::new(io::ErrorKind::TimedOut, "the share does not answer"));
        }
        self.fs.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.fs.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut refusals = self.refusals.lock().unwrap();
        if self.fs.is_dir(from) && *refusals > 0 {
            *refusals -= 1;
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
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
    fn list(&self, dir: &Path) -> io::Result<Vec<crate::fsys::Entry>> {
        self.fs.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<crate::fsys::Stat> {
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
fn a_fence_held_open_for_a_moment_is_moved_aside_when_it_is_free_again() {
    let memory = MemoryFs::shared();
    let busy = Arc::new(Busy { fs: memory.clone(), refusals: Mutex::new(0), unreadable: Mutex::new(0) });
    let fs: Fs = busy.clone();
    let dir = plant(&fs);
    let Claim::Host(first) = claim(fs.clone(), &dir, me("pc-1"), 0, Times::default()).unwrap() else { panic!("hosts") };
    // The old host writes a staged file in its fence while the new one moves it.
    *busy.refusals.lock().unwrap() = 2;
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 10 * MINUTE, Times::default()).unwrap() else { panic!("takes over") };
    assert_eq!(second.check(), Ok(()));
    assert_eq!(first.check(), Err(LeaseError::Lost { by: 2 }));
    assert!(!memory.is_dir(&fence(&dir, 1)) && memory.is_dir(&dir.join(SAVE_DIR).join(STALE_DIR).join("1")));
}

#[test]
fn a_host_cleans_only_the_fences_of_the_hosts_before_it_and_none_of_a_step_to_finish() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let Claim::Host(_first) = claim(fs.clone(), &dir, me("pc-1"), 0, Times::default()).unwrap() else { panic!("hosts") };
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 10 * MINUTE, Times::default()).unwrap() else { panic!("takes over") };
    let Claim::Host(third) = claim(fs.clone(), &dir, me("pc-3"), 20 * MINUTE, Times::default()).unwrap() else { panic!("takes over") };
    let stale = dir.join(SAVE_DIR).join(STALE_DIR);
    fs.write(&stale.join("2").join("w0"), b"staged").unwrap();
    // The second host, which lost the lease, removes nothing: the fence of its step is the third host's to finish.
    second.clean();
    assert!(fs.is_file(&stale.join("2").join("w0")) && fs.is_dir(&stale.join("1")));
    assert_eq!(numbers(&*fs, &dir).unwrap(), [1, 2, 3]);
    // While a save journal waits to be finished, the fences stay.
    fs.write(&dir.join(super::super::fold::JOURNAL), b"{}").unwrap();
    third.clean();
    assert!(fs.is_file(&stale.join("2").join("w0")));
    fs.remove_file(&dir.join(super::super::fold::JOURNAL)).unwrap();
    third.clean();
    assert!(!fs.exists(&stale));
    assert_eq!(numbers(&*fs, &dir).unwrap(), [3]);
}

#[test]
fn the_lease_names_the_host_it_took_over_from_as_it_read_it_just_before_its_own_number() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let times = Times::default();
    let Claim::Host(first) = claim(fs.clone(), &dir, me("pc-1"), 0, times).unwrap() else { panic!("hosts") };
    assert!(first.previous().is_none(), "the first host takes over from nobody");
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 3 * MINUTE, times).unwrap() else { panic!("takes over") };
    let Claim::Host(third) = claim(fs.clone(), &dir, me("pc-3"), 6 * MINUTE, times).unwrap() else { panic!("takes over") };
    assert_eq!(second.previous().map(|f| (f.n, f.computer.as_str())), Some((1, "pc-1")));
    assert_eq!(third.previous().map(|f| (f.n, f.computer.as_str())), Some((2, "pc-2")), "the number before its own");
}

#[test]
fn the_debug_form_of_a_session_file_hides_its_key() {
    let file = SessionFile { key: "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff".into(), ..me("pc-1") };
    let shown = format!("{file:?}");
    assert!(!shown.contains(&file.key) && shown.contains("pc-1"), "{shown}");
}

#[test]
fn the_holder_of_the_lease_is_the_host_that_renewed_within_it_and_did_not_hand_over() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let times = Times::default();
    assert!(holder(&*fs, &dir, 0, times).is_none(), "nobody hosts it");
    let Claim::Host(first) = claim(fs.clone(), &dir, me("pc-1"), 0, times).unwrap() else { panic!("hosts") };
    assert_eq!(holder(&*fs, &dir, MINUTE, times).map(|f| f.n), Some(1));
    assert!(holder(&*fs, &dir, 3 * MINUTE, times).is_none(), "after the lease");
    first.release(0).unwrap();
    assert!(holder(&*fs, &dir, MINUTE, times).is_none(), "handed over");
}

#[test]
fn a_session_file_the_share_does_not_give_for_a_moment_is_not_taken_over_without_its_host() {
    let memory = MemoryFs::shared();
    let busy = Arc::new(Busy { fs: memory.clone(), refusals: Mutex::new(0), unreadable: Mutex::new(0) });
    let fs: Fs = busy.clone();
    let dir = plant(&fs);
    let Claim::Host(_first) = claim(fs.clone(), &dir, me("pc-1"), 0, Times::default()).unwrap() else { panic!("hosts") };
    // After the lease the file of the host before cannot be read twice: the takeover would not
    // know whose journal it takes over.
    *busy.unreadable.lock().unwrap() = 2;
    assert!(claim(fs.clone(), &dir, me("pc-2"), 3 * MINUTE, Times::default()).is_err(), "no host without the one before");
    assert_eq!(numbers(&*fs, &dir).unwrap(), [1]);
    // Read once more after the first failure: the file was there all along.
    *busy.unreadable.lock().unwrap() = 1;
    let Claim::Host(second) = claim(fs.clone(), &dir, me("pc-2"), 3 * MINUTE, Times::default()).unwrap() else { panic!("takes over") };
    assert_eq!(second.previous().map(|f| (f.n, f.computer.as_str())), Some((1, "pc-1")));
}

#[test]
fn a_program_with_a_shorter_lease_waits_for_the_lease_of_the_host() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let long = Times { lease: 10 * MINUTE, heartbeat: 3 * MINUTE };
    let Claim::Host(_host) = claim(fs.clone(), &dir, me("pc-1"), 0, long).unwrap() else { panic!("hosts") };
    // Two and a half minutes after its last renewal: within its lease, past the default one.
    let now = 5 * MINUTE / 2;
    assert_eq!(holder(&*fs, &dir, now, Times::default()).map(|f| f.n), Some(1), "a program under the lock joins it");
    assert!(matches!(claim(fs.clone(), &dir, me("pc-2"), now, Times::default()).unwrap(), Claim::Held(_)), "nor does a program on the share take it over");
    assert!(holder(&*fs, &dir, 11 * MINUTE, Times::default()).is_none(), "after its lease");
}

#[test]
fn a_host_that_hands_over_takes_its_key_off_the_share() {
    let fs: Fs = MemoryFs::shared();
    let dir = plant(&fs);
    let key = "ab".repeat(32);
    let Claim::Host(first) = claim(fs.clone(), &dir, SessionFile { key: key.clone(), ..me("pc-1") }, 0, Times::default()).unwrap() else { panic!("hosts") };
    assert_eq!(current(&*fs, &dir).unwrap().unwrap().1.unwrap().key, key);
    first.release(0).unwrap();
    let file = current(&*fs, &dir).unwrap().unwrap().1.unwrap();
    assert!(file.released && file.key.is_empty());
    let bytes = fs.read(&dir.join(SESSION_DIR).join("1.json")).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains(&key));
}
