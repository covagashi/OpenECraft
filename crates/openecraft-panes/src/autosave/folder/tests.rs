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
