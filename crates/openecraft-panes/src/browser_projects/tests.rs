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
    let paths: Vec<String> = ["Plant/Plant.oecproj", "Plant/pages/1.json", "Plant/.git/HEAD", "Plant/Old/Old.oecproj", "Plant/Old/pages/2.json"].map(String::from).to_vec();
    let picked = picked_files("Plant.oecproj", &paths).unwrap();
    let names: Vec<&str> = picked.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["Plant.oecproj", "pages/1.json", "Old/Old.oecproj", "Old/pages/2.json"], "the folder of the manifest picked, without hidden folders");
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
fn the_session_saves_the_folder_per_operation_and_counts_it_saved_once_the_worker_made_it() {
    let (disk, held) = (Arc::new(MemoryFs::new()), Rc::new(Cell::new(true)));
    let mut p = projects(&disk, &held);
    p.copy_in("Plant.oecproj", picked_folder("Plant")).unwrap();
    let Event::Opened(opened) = pumped(&mut p) else { panic!("not opened") };
    let mut s = openecraft_session::session::Session::new(Project::default(), None);
    s.replace_in(Some(opened.fs.clone()), opened.project, Some(opened.manifest.display().to_string()), None);
    s.journal(true).unwrap();
    s.prj.test_edit().info.name = "Edited".into();
    s.commit(true);
    assert!(s.dirty() && s.awaiting_disk(), "the worker has not made it yet");
    p.sync();
    assert!(s.poll_disk() && !s.dirty());
    let on_disk: Fs = disk.clone();
    assert_eq!(ProjectFolderStore::open_in(&on_disk, &opened.manifest).unwrap().load().unwrap().project.info.name, "Edited");
    let journal = openecraft_core::store::journal::segments(&*on_disk, opened.manifest.parent().unwrap()).unwrap();
    assert_eq!(journal.segments.iter().map(|seg| seg.lines.len()).sum::<usize>(), 1, "the journal's line on the disk");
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
