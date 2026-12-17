use super::*;
use super::disk::{opened, Disk};
use openecraft_core::fsys::MemoryFs;

fn named(name: &str) -> Project {
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = name.into();
    prj
}

#[test]
fn an_empty_folder_holds_no_project_until_one_is_saved_and_then_reads_it_back() {
    let disk = Arc::new(MemoryFs::new());
    let mut folder = opened(Disk::new(&disk));
    assert!(folder.is_open());
    assert!(folder.project().is_none(), "nothing there yet");
    folder.save(&named("plant")).unwrap();
    assert!(folder.written(), "the worker made the changes");
    assert!(disk.is_file(Path::new(MANIFEST)), "{:?}", disk.files());
    // The next page reads the folder from the disk.
    let next = opened(Disk::new(&disk));
    assert_eq!(next.project().unwrap().unwrap().info.name, "plant");
}

#[test]
fn later_saves_write_what_changed_and_a_new_page_saves_over_the_folder() {
    let disk = Arc::new(MemoryFs::new());
    let mut folder = opened(Disk::new(&disk));
    let mut prj = named("plant");
    folder.save(&prj).unwrap();
    let writes = disk.writes();
    prj.pages[0].name.push_str(" (edited)");
    folder.save(&prj).unwrap();
    assert!(disk.writes() - writes < 10, "{} files written for one page", disk.writes() - writes);
    let mut next = opened(Disk::new(&disk));
    assert!(next.project().unwrap().unwrap() == prj);
    // A page of a new load saves over what the folder held before.
    prj.pages[1].name.push_str(" (next)");
    next.save(&prj).unwrap();
    assert!(opened(Disk::new(&disk)).project().unwrap().unwrap() == prj);
}

#[test]
fn a_folder_another_tab_holds_is_not_opened() {
    let disk = Arc::new(MemoryFs::new());
    let folder = opened(Disk { held: false, ..Disk::new(&disk) });
    assert!(!folder.is_open() && folder.decided());
    assert!(disk.files().is_empty(), "nothing written");
}

#[test]
fn a_folder_that_cannot_be_read_is_not_opened_and_says_why() {
    let disk = Arc::new(MemoryFs::new());
    let folder = opened(Disk { unreadable: Some("no private file system".into()), ..Disk::new(&disk) });
    assert!(!folder.is_open() && folder.decided());
    assert_eq!(folder.failure().as_deref(), Some("no private file system"));
}

#[test]
fn a_folder_is_undecided_until_the_worker_answers() {
    let disk = Arc::new(MemoryFs::new());
    let mut folder = Folder::with_worker(Arc::new(MirrorFs::new(9)), Box::new(Disk::new(&disk)));
    assert!(!folder.decided());
    folder.pump();
    assert!(!folder.decided(), "the load was asked for, not answered");
    folder.pump();
    assert!(folder.decided() && folder.is_open());
}

static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000);

#[test]
fn a_worker_that_never_answers_leaves_the_autosave_to_the_store() {
    struct Silent;
    impl Worker for Silent {
        fn send(&self, _: &MirrorFs) {}
        fn poll(&self, _: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
            Vec::new()
        }
        fn load(&self, _: &MirrorFs, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
        fn lock(&self, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
        fn unlock(&self, _: &Path) {}
        fn held(&self, _: &Path) -> Option<bool> {
            None
        }
        fn stopped(&self) -> Option<String> {
            None
        }
    }
    let mirror = MirrorFs::new(9).with_clock(|| CLOCK.load(std::sync::atomic::Ordering::Relaxed));
    let mut folder = Folder::with_worker(Arc::new(mirror), Box::new(Silent));
    folder.pump();
    assert!(!folder.decided());
    CLOCK.fetch_add(60_000, std::sync::atomic::Ordering::Relaxed);
    folder.pump();
    assert!(folder.decided() && !folder.is_open() && folder.failure().is_some());
}

#[test]
fn a_save_after_the_worker_stopped_is_refused_so_that_it_goes_to_the_store() {
    let disk = Arc::new(MemoryFs::new());
    let worker = Disk::new(&disk);
    let control = worker.control.clone();
    let mut folder = opened(worker);
    folder.save(&named("plant")).unwrap();
    *control.stopped.borrow_mut() = Some("the worker ended".into());
    assert!(folder.save(&named("later")).is_err(), "the save did not reach the disk");
    assert!(!folder.is_open() && folder.failure().is_some());
}

#[test]
fn a_worker_that_stops_while_the_folder_is_open_closes_it_at_the_next_pump() {
    let disk = Arc::new(MemoryFs::new());
    let worker = Disk::new(&disk);
    let control = worker.control.clone();
    let mut folder = opened(worker);
    *control.stopped.borrow_mut() = Some("the private file system was revoked".into());
    folder.pump();
    assert!(!folder.is_open());
    assert_eq!(folder.failure().as_deref(), Some("the private file system was revoked"));
}

#[test]
fn a_folder_that_fails_lets_its_lock_go() {
    let disk = Arc::new(MemoryFs::new());
    let worker = Disk::new(&disk);
    let control = worker.control.clone();
    let mut folder = opened(worker);
    *control.failing.borrow_mut() = Some("the quota is used up".into());
    assert!(folder.save(&named("plant")).is_err());
    assert_eq!(control.unlocks.get(), 1, "another tab may take the folder");
    folder.pump();
    assert_eq!(control.unlocks.get(), 1, "once");
}

#[test]
fn a_tab_without_the_lock_reads_the_folder_and_writes_nothing() {
    let disk = Arc::new(MemoryFs::new());
    opened(Disk::new(&disk)).save(&named("kept")).unwrap();
    let files = disk.files();
    let mut other = opened(Disk { held: false, ..Disk::new(&disk) });
    assert!(other.decided() && !other.is_open());
    assert_eq!(other.project().unwrap().unwrap().info.name, "kept", "read, not taken");
    assert!(other.save(&named("other")).is_err());
    assert_eq!(disk.files(), files, "nothing written");
}

/// The disk after the first `cut` changes of `log`: the page was closed then.
fn closed_after(log: &[openecraft_core::fsys::mirror::Change], cut: usize) -> Arc<MemoryFs> {
    let disk = Arc::new(MemoryFs::new());
    for change in &log[..cut] {
        openecraft_core::fsys::mirror::apply(&*disk, change).unwrap();
    }
    disk
}

#[test]
fn a_page_closed_while_one_project_replaces_another_leaves_one_of_them_whole() {
    let disk = Arc::new(MemoryFs::new());
    let worker = Disk::new(&disk);
    let control = worker.control.clone();
    let mut folder = opened(worker);
    let before = named("before");
    folder.save(&before).unwrap();
    let start = control.log.borrow().len();
    let mut other = named("after");
    for pg in &mut other.pages {
        pg.name.push_str(" (after)");
    }
    other.pages.pop();
    folder.save(&other).unwrap();
    let log = control.log.borrow().clone();
    let after = opened(Disk::new(&closed_after(&log, log.len()))).project().unwrap().unwrap();
    assert!(after.info.name == "after" && after.pages.len() == other.pages.len());
    for cut in (start..log.len()).step_by(7) {
        let read = opened(Disk::new(&closed_after(&log, cut))).project().unwrap().unwrap();
        assert!(read == before || read == after, "a mix after {cut} of {} changes", log.len());
    }
}

#[test]
fn a_page_closed_during_the_first_save_leaves_a_folder_that_takes_the_next_one() {
    let disk = Arc::new(MemoryFs::new());
    let worker = Disk::new(&disk);
    let control = worker.control.clone();
    let prj = named("plant");
    opened(worker).save(&prj).unwrap();
    let log = control.log.borrow().clone();
    let mut without = 0;
    for cut in (1..log.len()).step_by(11) {
        let disk = closed_after(&log, cut);
        let mut next = opened(Disk::new(&disk));
        match next.project() {
            None => without += 1,
            Some(read) => assert!(read.is_ok(), "after {cut} changes: {:?}", read.err()),
        }
        next.save(&prj).unwrap();
        assert!(opened(Disk::new(&disk)).project().unwrap().unwrap() == prj, "after {cut} changes");
    }
    assert!(without > 0, "a folder without its index holds no project");
}

#[test]
fn the_folder_keeps_no_backup_or_open_cache_of_the_project_of_before() {
    use openecraft_core::store::{cache, integrity, layout};
    let disk = Arc::new(MemoryFs::new());
    // As in a released page: a build ID and the kept record of the computer.
    layout::with_open_cache(cache::Context::new(b"the user's secret", "test build"), || {
        opened(Disk::new(&disk)).save(&named("confidential")).unwrap();
        let mut folder = opened(Disk::new(&disk));
        assert_eq!(folder.project().unwrap().unwrap().info.name, "confidential");
        folder.save(&named("other")).unwrap();
    });
    let dir = Path::new(DIR);
    assert!(!disk.is_file(&dir.join(integrity::BACKUP)) && !disk.is_dir(&dir.join(cache::DIR)), "{:?}", disk.files());
}

static SLOW_CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000);

#[test]
fn a_slow_load_is_waited_for_longer_than_the_lock() {
    struct Slow;
    impl Worker for Slow {
        fn send(&self, _: &MirrorFs) {}
        fn poll(&self, _: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
            Vec::new()
        }
        fn load(&self, _: &MirrorFs, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
        fn lock(&self, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
        fn unlock(&self, _: &Path) {}
        fn held(&self, _: &Path) -> Option<bool> {
            Some(true)
        }
        fn stopped(&self) -> Option<String> {
            None
        }
    }
    let tick = |ms| SLOW_CLOCK.fetch_add(ms, std::sync::atomic::Ordering::Relaxed);
    let mirror = MirrorFs::new(9).with_clock(|| SLOW_CLOCK.load(std::sync::atomic::Ordering::Relaxed));
    let mut folder = Folder::with_worker(Arc::new(mirror), Box::new(Slow));
    tick(10_000);
    folder.pump();
    // A large project read while another tab writes a batch takes longer than the lock may.
    tick(50_000);
    folder.pump();
    assert!(!folder.decided(), "the load is still waited for");
    tick(10 * 60_000);
    folder.pump();
    assert!(folder.decided() && folder.failure().is_some());
}
