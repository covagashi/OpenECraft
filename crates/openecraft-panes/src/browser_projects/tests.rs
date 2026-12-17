use super::*;
use crate::autosave::folder::disk::Disk;
use openecraft_core::fsys::MemoryFs;
use std::cell::Cell;
use std::rc::Rc;

/// The files of a project folder as the browser hands a picked folder over: every path
/// below the folder picked (`Plant/...`) with its content.
fn picked_folder(name: &str) -> Vec<(String, Vec<u8>)> {
    let source: Fs = MemoryFs::shared();
    let mut prj = openecraft_core::sample::demo_project();
    prj.info.name = name.into();
    let manifest = PathBuf::from(format!("/src/{name}/{name}.oecproj"));
    ProjectFolderStore::create_in(&source, &manifest, &prj).unwrap();
    let root = PathBuf::from("/src");
    openecraft_core::fsys::mirror::snapshot(&*source, &root.join(name))
        .unwrap()
        .into_iter()
        .filter_map(|(path, bytes)| Some((path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), bytes?)))
        .collect()
}

/// Projects of a page whose workers make their changes on `disk`; `held` tells whether the
/// next folder locked is held (false: another tab has it).
fn projects(disk: &Arc<MemoryFs>, held: &Rc<Cell<bool>>) -> BrowserProjects {
    let (disk, held) = (disk.clone(), held.clone());
    BrowserProjects::with_workers(Box::new(move || {
        let worker = Disk { held: held.get(), ..Disk::new(&disk) };
        Some((Arc::new(MirrorFs::new(5)), Box::new(worker) as Box<dyn Worker>))
    }))
    .unwrap()
}

/// Pumps until the opening ends.
fn pumped(p: &mut BrowserProjects) -> Event {
    for _ in 0..8 {
        if let Some(event) = p.pump() {
            return event;
        }
    }
    panic!("nothing opened");
}

#[test]
fn the_files_of_the_project_folder_are_picked_and_others_left_out() {
    let paths: Vec<String> = ["Plant/Plant.oecproj", "Plant/pages/1.json", "Plant/.git/HEAD", "Plant/journal/history.lock", "Plant/output/plan.pdf", "Plant/backup.oecz", "Plant/Old/Old.oecproj", "Plant/Old/pages/2.json"].map(String::from).to_vec();
    let picked = picked_files("Plant.oecproj", &paths).unwrap();
    let names: Vec<&str> = picked.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["Plant.oecproj", "pages/1.json", "Old/Old.oecproj", "Old/pages/2.json"], "the folder of the manifest picked, without hidden folders and the files of the computer");
    assert_eq!(picked[0].0, 0);
    // The manifest at the top is taken when the name does not match.
    assert_eq!(picked_files("Renamed.oecproj", &paths).unwrap()[0].1, "Plant.oecproj");
    assert!(picked_files("Plant.oecproj", &["Plant/notes.txt".to_string()]).is_err(), "no project folder");
}

#[test]
fn a_folder_copied_in_is_kept_opened_with_its_lock_and_listed_for_the_next_page() {
    let (disk, held) = (Arc::new(MemoryFs::new()), Rc::new(Cell::new(true)));
    let mut p = projects(&disk, &held);
    pumped_list(&mut p);
    assert!(p.kept().is_empty());
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    assert!(!opened.read_only);
    assert_eq!(opened.project.info.name, "Plant");
    assert!(opened.manifest.starts_with(ROOT), "{}", opened.manifest.display());
    p.sync();
    assert!(disk.is_file(&opened.manifest), "the worker made the copy: {:?}", disk.files());
    // Listed once the worker made it.
    p.pump();
    assert_eq!(p.kept().iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Plant"]);
    // The next page lists it and opens it again from the disk.
    let mut next = projects(&disk, &held);
    pumped_list(&mut next);
    let kept = next.kept();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].manifest, opened.manifest.display().to_string().replace('\\', "/"));
    next.open(Path::new(&kept[0].manifest)).unwrap();
    let Event::Opened(again) = pumped(&mut next) else { panic!("not opened again") };
    assert!(!again.read_only && again.project.info.name == "Plant");
}

#[test]
fn a_tab_without_the_lock_of_the_folder_opens_it_read_only() {
    let (disk, held) = (Arc::new(MemoryFs::new()), Rc::new(Cell::new(true)));
    let mut first = projects(&disk, &held);
    first.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut first) else { panic!("not opened") };
    first.sync();
    // Another tab: the worker answers that the lock is held elsewhere.
    held.set(false);
    let mut second = projects(&disk, &held);
    second.open(&opened.manifest).unwrap();
    let Event::Opened(read) = pumped(&mut second) else { panic!("not opened") };
    assert!(read.read_only, "another tab edits it");
    assert_eq!(read.project.info.name, "Plant");
    // A copy into a folder another tab holds is refused.
    second.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    assert!(matches!(pumped(&mut second), Event::Failed(_)));
}

#[test]
fn the_session_journals_and_folds_the_folder_and_counts_it_saved_once_the_worker_made_it() {
    let (disk, held) = (Arc::new(MemoryFs::new()), Rc::new(Cell::new(true)));
    let mut p = projects(&disk, &held);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    let mut s = openecraft_session::session::Session::new(Project::default(), None);
    s.replace_in(Some(opened.fs.clone()), opened.project, Some(opened.manifest.display().to_string()), None);
    s.prj.test_edit().info.name = "Edited".into();
    s.commit(true);
    p.sync();
    let on_disk: Fs = disk.clone();
    let journal = openecraft_core::store::journal::segments(&*on_disk, opened.manifest.parent().unwrap()).unwrap();
    assert_eq!(journal.segments.iter().map(|seg| seg.lines.len()).sum::<usize>(), 1, "the journal's line on the disk before the files");
    s.fold_now();
    assert!(s.dirty() && s.awaiting_disk(), "the worker has not made it yet");
    p.sync();
    assert!(s.poll_disk() && !s.dirty());
    assert_eq!(ProjectFolderStore::open_in(&on_disk, &opened.manifest).unwrap().load().unwrap().project.info.name, "Edited");
}

#[test]
fn a_folder_that_cannot_be_read_fails_with_its_reason() {
    let disk = Arc::new(MemoryFs::new());
    let d = disk.clone();
    let mut p = BrowserProjects::with_workers(Box::new(move || Some((Arc::new(MirrorFs::new(5)), Box::new(Disk { unreadable: Some("no private file system".into()), ..Disk::new(&d) }) as Box<dyn Worker>)))).unwrap();
    p.open(Path::new("/openecraft/projects/x/Plant.oecproj")).unwrap();
    let Event::Failed(why) = pumped(&mut p) else { panic!("opened") };
    assert!(why.contains("no private file system"), "{why}");
}

/// Pumps until the list of kept projects is read.
fn pumped_list(p: &mut BrowserProjects) {
    for _ in 0..4 {
        p.pump();
    }
    assert!(p.listed());
}

/// A worker of a tab with the browser's Web Locks: a lock is held by one worker until it lets
/// it go, and asked for by another meanwhile it is answered as held elsewhere.
struct Tab {
    disk: Disk,
    locks: Rc<std::cell::RefCell<Vec<PathBuf>>>,
    mine: std::cell::RefCell<Vec<PathBuf>>,
    answers: std::cell::RefCell<Vec<(PathBuf, bool)>>,
}

impl Worker for Tab {
    fn send(&self, mirror: &MirrorFs) {
        self.disk.send(mirror);
    }

    fn poll(&self, mirror: &MirrorFs) -> Vec<(PathBuf, std::io::Result<()>)> {
        self.disk.poll(mirror)
    }

    fn load(&self, mirror: &MirrorFs, folder: &Path) -> std::io::Result<()> {
        self.disk.load(mirror, folder)
    }

    fn lock(&self, folder: &Path) -> std::io::Result<()> {
        let free = !self.locks.borrow().iter().any(|l| l == folder);
        if free {
            self.locks.borrow_mut().push(folder.to_path_buf());
            self.mine.borrow_mut().push(folder.to_path_buf());
        }
        self.answers.borrow_mut().push((folder.to_path_buf(), free));
        Ok(())
    }

    fn unlock(&self, folder: &Path) {
        if self.mine.borrow().iter().any(|l| l == folder) {
            self.mine.borrow_mut().retain(|l| l != folder);
            self.locks.borrow_mut().retain(|l| l != folder);
        }
    }

    fn held(&self, folder: &Path) -> Option<bool> {
        self.answers.borrow().iter().rev().find(|(f, _)| f == folder).map(|(_, held)| *held)
    }

    fn stopped(&self) -> Option<String> {
        self.disk.stopped()
    }
}

/// The workers of a tab on `disk` with the Web Locks `locks` and the worker control `control`;
/// the first worker (the list's) stopped when `list_stopped`.
fn tab(disk: &Arc<MemoryFs>, locks: &Rc<std::cell::RefCell<Vec<PathBuf>>>, control: &Rc<crate::autosave::folder::disk::Control>, list_stopped: bool) -> BrowserProjects {
    let (disk, locks, control) = (disk.clone(), locks.clone(), control.clone());
    let started = Cell::new(0);
    BrowserProjects::with_workers(Box::new(move || {
        started.set(started.get() + 1);
        let mut worker = Disk { control: control.clone(), ..Disk::new(&disk) };
        if list_stopped && started.get() == 1 {
            worker.control = Rc::new(crate::autosave::folder::disk::Control { stopped: std::cell::RefCell::new(Some("gone".into())), ..Default::default() });
        }
        let worker = Tab { disk: worker, locks: locks.clone(), mine: Default::default(), answers: Default::default() };
        Some((Arc::new(MirrorFs::new(5)), Box::new(worker) as Box<dyn Worker>))
    }))
    .unwrap()
}

/// The project a tab has open, opened again from its list: still with the lock of this tab,
/// not read only because the tab holds the lock itself.
#[test]
fn the_project_open_in_the_tab_opened_again_stays_editable() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::default());
    let mut p = tab(&disk, &locks, &control, false);
    pumped_list(&mut p);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    assert!(!opened.read_only);
    p.open(&opened.manifest).unwrap();
    let Event::Opened(again) = pumped(&mut p) else { panic!("not opened again") };
    assert!(!again.read_only, "this tab holds the lock");
    assert_eq!(again.project.info.name, "Plant");
    // Another tab still opens it read only.
    let mut other = tab(&disk, &locks, &control, false);
    other.open(&opened.manifest).unwrap();
    let Event::Opened(read) = pumped(&mut other) else { panic!("not opened") };
    assert!(read.read_only);
}

/// A folder copied in while the list could not be read is listed all the same, for the next page.
#[test]
fn a_folder_copied_in_without_the_list_is_listed_all_the_same() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::default());
    let mut p = tab(&disk, &locks, &control, true);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(_) = pumped(&mut p) else { panic!("not opened") };
    for _ in 0..8 {
        p.pump();
    }
    let mut next = tab(&disk, &locks, &control, false);
    pumped_list(&mut next);
    assert_eq!(next.kept().iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Plant"]);
}

/// A kept folder removed goes from the disk, then from the list, and lets its lock go; one open
/// here or in another tab stays.
#[test]
fn a_kept_folder_removed_goes_from_the_disk_and_the_list() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::default());
    let mut p = tab(&disk, &locks, &control, false);
    pumped_list(&mut p);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    p.sync();
    p.pump();
    let kept = p.kept().pop().expect("listed");
    let settle = |p: &mut BrowserProjects| (0..6).for_each(|_| assert!(p.pump().is_none()));
    assert!(p.in_use(&opened.manifest));
    p.remove(&kept).unwrap();
    settle(&mut p);
    assert!(disk.is_file(&opened.manifest), "open here: it stays");
    let mut other = tab(&disk, &locks, &control, false);
    pumped_list(&mut other);
    other.remove(&kept).unwrap();
    settle(&mut other);
    assert_eq!(other.take_failures().len(), 1, "open in another tab");
    assert!(disk.is_file(&opened.manifest) && other.kept().len() == 1);
    p.close();
    settle(&mut p);
    p.remove(&kept).unwrap();
    assert!(p.in_use(&opened.manifest), "not opened meanwhile");
    settle(&mut p);
    assert!(p.take_failures().is_empty() && p.kept().is_empty() && !p.in_use(&opened.manifest));
    assert!(disk.files().is_empty(), "{:?}", disk.files());
    assert!(locks.borrow().is_empty());
    assert!(p.remove(&Kept { manifest: "/openecraft/autosave/project.oecproj".into(), ..kept }).is_err(), "only folders kept");
}

/// What the session folds after the frame's pump is handed to the worker at once, and a list
/// still read takes its answer all the same.
#[test]
fn a_fold_is_handed_to_the_worker_without_another_pump() {
    let (disk, held) = (Arc::new(MemoryFs::new()), Rc::new(Cell::new(true)));
    let mut p = projects(&disk, &held);
    p.sync();
    pumped_list(&mut p);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    opened.fs.write(&opened.manifest, b"folded").unwrap();
    p.send();
    assert_eq!(disk.read(&opened.manifest).unwrap(), b"folded");
}

/// The copy counts as saved, and is listed, only once the worker made its files: a folder
/// listed is always whole on the disk.
#[test]
fn a_folder_copied_in_is_saved_and_listed_once_the_worker_made_it() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::<crate::autosave::folder::disk::Control>::default());
    let mut p = tab(&disk, &locks, &control, false);
    pumped_list(&mut p);
    control.slow.set(true);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    let mark = opened.written.expect("a copy has a mark");
    let mut s = openecraft_session::session::Session::new(Project::default(), None);
    s.replace_in(Some(opened.fs.clone()), opened.project, Some(opened.manifest.display().to_string()), None);
    s.await_disk(mark);
    for _ in 0..4 {
        p.pump();
    }
    assert!(!s.poll_disk() && s.dirty() && s.awaiting_disk(), "the copy is in the mirror only");
    assert!(!disk.is_file(&opened.manifest));
    assert!(disk.files().iter().all(|f| !f.starts_with(LIST)), "not listed before the folder is whole: {:?}", disk.files());
    control.slow.set(false);
    for _ in 0..4 {
        p.pump();
    }
    assert!(s.poll_disk() && !s.dirty());
    assert!(disk.is_file(&opened.manifest));
    let mut next = tab(&disk, &locks, &control, false);
    pumped_list(&mut next);
    assert_eq!(next.kept().len(), 1);
}

/// A tab without the lock of a folder never hands what its mirror holds to the worker: the
/// folder is the other tab's.
#[test]
fn a_folder_opened_read_only_never_hands_its_mirror_to_the_worker() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::default());
    let mut first = tab(&disk, &locks, &control, false);
    first.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut first) else { panic!("not opened") };
    first.sync();
    let mut other = tab(&disk, &locks, &control, false);
    other.open(&opened.manifest).unwrap();
    let Event::Opened(read) = pumped(&mut other) else { panic!("not opened") };
    assert!(read.read_only);
    let before = disk.read(&opened.manifest).unwrap();
    read.fs.write(&opened.manifest, b"changed").unwrap();
    for _ in 0..4 {
        other.pump();
    }
    other.sync();
    assert_eq!(disk.read(&opened.manifest).unwrap(), before);
    drop(other);
    assert_eq!(disk.read(&opened.manifest).unwrap(), before, "not on closing either");
}

/// The project this tab has open, opened again while its worker has not made the last change:
/// the project is saved only once the worker made it, and a failure of it is told.
#[test]
fn the_open_folder_opened_again_waits_for_the_change_its_worker_has_not_made() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::<crate::autosave::folder::disk::Control>::default());
    let mut p = tab(&disk, &locks, &control, false);
    pumped_list(&mut p);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    p.sync();
    let mut s = openecraft_session::session::Session::new(Project::default(), None);
    s.replace_in(Some(opened.fs.clone()), opened.project, Some(opened.manifest.display().to_string()), None);
    control.slow.set(true);
    s.prj.test_edit().info.name = "Edited".into();
    s.commit(true);
    s.fold_now();
    p.sync();
    assert!(s.awaiting_disk());
    p.open(&opened.manifest).unwrap();
    let Event::Opened(again) = pumped(&mut p) else { panic!("not opened again") };
    assert_eq!(again.project.info.name, "Edited");
    s.replace_in(Some(again.fs.clone()), again.project, Some(again.manifest.display().to_string()), None);
    if let Some(mark) = again.written {
        s.await_disk(mark);
    }
    assert!(s.dirty() && s.awaiting_disk(), "the edit is not on the disk yet");
    *control.failing.borrow_mut() = Some("QuotaExceededError".into());
    control.slow.set(false);
    p.sync();
    assert!(s.poll_disk());
    assert!(s.dirty());
    assert!(s.take_save_error().is_some_and(|e| e.contains("QuotaExceededError")));
}

/// The open folder replaced (by another project) before its worker made its last change: the
/// lock stays until the worker made it, and a failure of it is told.
#[test]
fn a_folder_replaced_before_its_worker_made_its_change_tells_its_failure() {
    let (disk, locks, control) = (Arc::new(MemoryFs::new()), Rc::default(), Rc::<crate::autosave::folder::disk::Control>::default());
    let mut p = tab(&disk, &locks, &control, false);
    pumped_list(&mut p);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    p.sync();
    let dir = opened.manifest.parent().unwrap().to_path_buf();
    control.slow.set(true);
    opened.fs.write(&opened.manifest, b"changed").unwrap();
    p.close();
    assert!(!p.is_open());
    assert!(locks.borrow().contains(&dir), "the lock stays until the worker made the change");
    *control.failing.borrow_mut() = Some("QuotaExceededError".into());
    control.slow.set(false);
    for _ in 0..4 {
        p.pump();
    }
    let failures = p.take_failures();
    assert!(failures.iter().any(|f| f.contains("QuotaExceededError")), "{failures:?}");
    assert!(!locks.borrow().contains(&dir), "then the lock goes");
    assert!(p.take_failures().is_empty(), "told once");
}
