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
    let Claim::Host(first) = take(fs.clone(), &dir, 1, me("pc-1"), 0, Times::default()).unwrap() else { panic!("wins") };
    assert!(matches!(take(fs.clone(), &dir, 1, me("pc-2"), 0, Times::default()).unwrap(), Claim::Lost));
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
