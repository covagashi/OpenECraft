use super::*;
use crate::storage::INDEX;
use crate::document::Document;
use crate::model::{Page, PageKind};
use crate::sample::demo_project;
use std::time::{Duration, SystemTime};

/// Empty directory for the files of one test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn with_document() -> Project {
    let mut prj = demo_project();
    let id = prj.new_id();
    let mut doc = Page::new(id, "8", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    prj.pages.push(doc);
    prj
}

#[test]
fn index_files_are_known_by_their_extension() {
    assert!(is_index(Path::new("plant/plant.oecp")));
    assert!(is_index(Path::new("PLANT.OECP")));
    assert!(!is_index(Path::new("plant.oec")));
    assert!(!is_index(Path::new("plant.oecz")));
    assert!(!is_index(Path::new("oecp")));
}

#[test]
fn projects_round_trip_through_a_folder() {
    let dir = temp_dir("folder-round-trip");
    let index = dir.join("plant").join("Plant.oecp");
    let prj = with_document();
    let written = save(&index, &prj).unwrap();
    assert_eq!(written, split(&prj).unwrap().len());
    assert!(dir.join("plant/pages").join(format!("{}.json", prj.pages[0].id)).is_file());
    assert!(dir.join("plant/data/layout.json").is_file());
    assert_eq!(std::fs::read_dir(dir.join("plant/files")).unwrap().count(), 1);

    let (back, conv) = open(&index).unwrap();
    assert!(back == prj);
    assert!(!conv.converted());
    assert!(read(&index).unwrap() == split(&prj).unwrap());
    // Saving the same project changes no file.
    assert_eq!(save(&index, &back).unwrap(), 0);
    // Git is told to leave the files as they are; a file of the user stays.
    let attributes = dir.join("plant").join(".gitattributes");
    assert!(std::fs::read_to_string(&attributes).unwrap().contains("*.oecp -text merge=openecraft"));
    std::fs::write(&attributes, "# mine\n").unwrap();
    save(&index, &back).unwrap();
    assert_eq!(std::fs::read_to_string(&attributes).unwrap(), "# mine\n");
    assert!(list(&fsys::Native, &index).unwrap().1.is_empty() && !dir.join("plant").join(JOURNAL).exists());
}

#[test]
fn saving_writes_only_what_changed_and_removes_what_is_gone() {
    let dir = temp_dir("folder-changes");
    let index = dir.join("p.oecp");
    let mut prj = with_document();
    save(&index, &prj).unwrap();
    // Files of others in the folder stay.
    let own = [dir.join("README.md"), dir.join("pages/.gitattributes"), dir.join("files/notes.txt"), dir.join("data/devices/readme.txt")];
    for path in &own {
        std::fs::write(path, "mine").unwrap();
    }
    // Left behind by a crash.
    let tmp = dir.join("pages/1.json.tmp");
    std::fs::write(&tmp, "{").unwrap();

    // One page changed: its file and nothing else.
    prj.pages[0].description = "Changed".into();
    assert_eq!(save(&index, &prj).unwrap(), 1);
    assert!(!tmp.exists());

    // The document page removed: its files and the embedded file go, the index changes.
    let page = prj.pages.pop().unwrap();
    assert_eq!(save(&index, &prj).unwrap(), 4);
    assert!(!dir.join("pages").join(format!("{}.json", page.id)).exists());
    assert!(!dir.join("files").read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".pdf")));
    // No device left: the folder goes too, unless it holds files of others.
    prj.devices.clear();
    prj.strips.clear();
    save(&index, &prj).unwrap();
    assert!(dir.join("data/devices/readme.txt").is_file());
    assert_eq!(dir.join("data/devices").read_dir().unwrap().count(), 1);
    assert!(!dir.join("data/strips").exists());
    for path in &own {
        assert_eq!(std::fs::read_to_string(path).unwrap(), "mine");
    }
    assert!(reads_as(&index, &prj));
}

/// The folder holds `prj`. The id counter is not in the files: a project read counts on
/// after the ids in use.
fn reads_as(index: &Path, prj: &Project) -> bool {
    Project { next_id: prj.next_id, ..open(index).unwrap().0 } == *prj
}

/// The content of every file below `dir`.
fn texts(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        match entry.path() {
            p if p.is_dir() => out.extend(texts(&p)),
            p => out.push(std::fs::read_to_string(&p).unwrap_or_default()),
        }
    }
    out
}

#[test]
fn copies_of_a_project_give_new_objects_different_ids() {
    use crate::objectid::client_of;
    use crate::working_copy::Computer;
    let dir = temp_dir("folder-ids");
    let index = dir.join("p.oecp");
    let prj = demo_project();
    save(&index, &prj).unwrap();
    // Reading does not change how ids are given: the comparison, a template or the
    // project database read projects too.
    let (mut read, _) = open(&index).unwrap();
    assert_eq!((read.client, read.new_id()), (0, prj.next_id));
    // Two computers open the same state of the project to edit it and each add objects.
    let (mut a, _) = open(&index).unwrap();
    let (mut b, _) = open(&index).unwrap();
    assert!(a.work_as(&Computer::new(|| 1), "p", 100) && b.work_as(&Computer::new(|| 2), "p", 200));
    assert!(a.client != 0 && b.client != 0 && a.client != b.client);
    let ids = |p: &mut Project| -> Vec<u64> { (0..100).map(|_| p.new_id()).collect() };
    let (ids_a, ids_b) = (ids(&mut a), ids(&mut b));
    assert!(ids_a.iter().all(|id| client_of(*id) == a.client) && ids_a.windows(2).all(|w| w[1] == w[0] + 1));
    assert!(ids_a.iter().all(|id| !ids_b.contains(id)), "{} / {}", ids_a[0], ids_b[0]);
    // A project made from one that is edited counts on as client 0.
    let new = crate::project_templates::from_template(&a, "New", "");
    assert_eq!((new.client, new.id_floor.0), (0, 0));
    // Neither the counter nor where it starts is stored in the files.
    save(&index, &a).unwrap();
    assert!(texts(&dir).iter().all(|text| !text.contains("id_floor") && !text.contains("next_id")));
    // A project file counts on as client 0, and a subproject keeps to the ids reserved
    // for it.
    let mut file = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(file.new_id(), prj.next_id);
    let mut sub = prj.clone();
    sub.subprojects.parent = Some(Default::default());
    assert!(!sub.work_as(&Computer::new(|| 3), "p", 300));
    assert_eq!(sub.new_id(), prj.next_id);
}

/// Changes a file as another program would (also its time, whatever the clock does).
fn change(path: &Path, content: &[u8]) {
    std::fs::write(path, content).unwrap();
    let later = SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(later).unwrap();
}

#[test]
fn a_save_keeps_what_another_program_changed() {
    let dir = temp_dir("folder-tracked");
    let index = dir.join("p.oecp");
    let base = with_document();
    let mut tracked = None;
    assert_eq!(save_tracked(&index, &base, &mut tracked).unwrap(), Saved { changed: split(&base).unwrap().len(), foreign: 0 });
    // Nothing changed: nothing is written, and nothing is read but the folder.
    assert_eq!(save_tracked(&index, &base, &mut tracked).unwrap(), Saved::default());

    // A colleague's changes arrive (git pull) while the project is open: a page
    // changed, a page added with its place in the index, a device removed.
    let mut theirs = base.clone();
    theirs.pages[2].description = "Theirs".into();
    let id = theirs.next_id + 5000;
    theirs.pages.push(Page::new(id, "90", "Theirs", PageKind::Schematic));
    theirs.next_id = id + 1;
    let gone = theirs.devices.keys().next().unwrap().clone();
    theirs.devices.remove(&gone);
    let files = split(&theirs).unwrap();
    let page = |p: &Project, i: usize| format!("pages/{}.json", p.pages[i].id);
    for name in [page(&theirs, 2), format!("pages/{id}.json"), "data/next_id.json".to_string()] {
        change(&dir.join(&name), &files[&name]);
    }
    change(&index, &files[INDEX]);
    let device = list(&fsys::Native, &index).unwrap().0.into_iter().find(|file| file.name.starts_with("data/devices/") && !files.contains_key(&file.name)).unwrap();
    std::fs::remove_file(&device.path).unwrap();

    // We changed another page and removed the document page with its file.
    let mut ours = base.clone();
    ours.pages[1].description = "Ours".into();
    let removed = ours.pages.pop().unwrap();
    let saved = save_tracked(&index, &ours, &mut tracked);
    // The index was changed by both (their page, our removed page): nothing is written.
    let err = saved.unwrap_err();
    assert!(err.contains("p.oecp") || err.contains(INDEX), "{err}");
    assert!(dir.join(format!("pages/{}.json", removed.id)).exists());
    assert!(!String::from_utf8(std::fs::read(dir.join(page(&ours, 1))).unwrap()).unwrap().contains("Ours"));

    // Without the change both made to the index, our changes are written next to theirs.
    let mut ours = base.clone();
    ours.pages[1].description = "Ours".into();
    let saved = save_tracked(&index, &ours, &mut tracked).unwrap();
    assert_eq!(saved, Saved { changed: 1, foreign: 5 });
    let (merged, _) = open(&index).unwrap();
    assert_eq!((merged.pages[1].description.as_str(), merged.pages[2].description.as_str()), ("Ours", "Theirs"));
    assert_eq!(merged.pages.len(), base.pages.len() + 1);
    assert!(!merged.devices.contains_key(&gone));
    // Saving again still leaves their files alone, until the project is read again.
    ours.pages[0].description = "More".into();
    assert_eq!(save_tracked(&index, &ours, &mut tracked).unwrap(), Saved { changed: 1, foreign: 5 });
    assert_eq!(open(&index).unwrap().0.pages.len(), base.pages.len() + 1);
    let mut tracked = Some(track(&index).unwrap());
    let (merged, _) = open(&index).unwrap();
    assert_eq!(save_tracked(&index, &merged, &mut tracked).unwrap(), Saved::default());

    // An embedded file we no longer use stays while files of others are unknown: a
    // page of theirs may use it. Alone we remove it.
    let mut tracked = Some(track(&index).unwrap());
    let mut alone = merged.clone();
    let doc = alone.pages.iter().position(|p| p.graphics().document().is_some()).unwrap();
    alone.pages.remove(doc);
    change(&dir.join(page(&merged, 3)), &{
        let mut p = merged.clone();
        p.pages[3].description = "Again".into();
        split(&p).unwrap()[&page(&merged, 3)].clone()
    });
    assert_eq!(save_tracked(&index, &alone, &mut tracked).unwrap().foreign, 1);
    assert_eq!(dir.join("files").read_dir().unwrap().count(), 1);
    let mut tracked = Some(track(&index).unwrap());
    let (now, _) = open(&index).unwrap();
    let mut alone = now.clone();
    alone.info.name = "Alone".into();
    assert_eq!(save_tracked(&index, &alone, &mut tracked).unwrap(), Saved { changed: 2, foreign: 0 });
    assert!(!dir.join("files").exists());

    // Another place is written as a whole.
    let other = dir.join("copy").join("p.oecp");
    assert_eq!(save_tracked(&other, &alone, &mut tracked).unwrap().changed, split(&alone).unwrap().len());
    assert!(open(&other).unwrap().0 == alone);
}

#[test]
fn a_save_stopped_by_a_crash_is_finished_or_never_happened() {
    let dir = temp_dir("folder-journal");
    let index = dir.join("p.oecp");
    let old = with_document();
    save(&index, &old).unwrap();
    let mut new = old.clone();
    new.pages[0].description = "New".into();
    new.info.name = "New".into();
    let removed = new.pages.pop().unwrap();
    let (was, wanted) = (split(&old).unwrap(), split(&new).unwrap());
    let changed: Vec<&String> = wanted.iter().filter(|(name, content)| was.get(*name) != Some(*content)).map(|(name, _)| name).collect();
    let gone: Vec<String> = was.keys().filter(|name| !wanted.contains_key(*name)).cloned().collect();
    assert!(changed.len() >= 2 && gone.len() == 3, "{changed:?} {gone:?}");
    let stage = || {
        for name in &changed {
            std::fs::write(tmp_path(&file_path(&dir, &index, name)), &wanted[*name]).unwrap();
        }
    };

    // Stopped while the files were written: the project is as it was.
    stage();
    assert!(reads_as(&index, &old));
    // The next save clears what was left.
    assert_eq!(save(&index, &old).unwrap(), 0);
    assert!(list(&fsys::Native, &index).unwrap().1.is_empty());

    // Stopped after the journal: the save is finished by the next access, also
    // when some files had taken their places already.
    stage();
    let journal = Journal { index: "p.oecp".into(), new: false, write: changed.iter().map(|name| name.to_string()).collect(), remove: gone.clone() };
    std::fs::write(dir.join(JOURNAL), serde_json::to_vec(&journal).unwrap()).unwrap();
    let first = file_path(&dir, &index, changed[0]);
    std::fs::rename(tmp_path(&first), &first).unwrap();
    assert!(reads_as(&index, &new));
    assert!(!dir.join(JOURNAL).exists() && list(&fsys::Native, &index).unwrap().1.is_empty());
    assert!(!dir.join(format!("pages/{}.json", removed.id)).exists());
    assert!(read(&index).unwrap() == wanted);
    // A journal that cannot be read is dropped.
    std::fs::write(dir.join(JOURNAL), "{").unwrap();
    assert!(reads_as(&index, &new));
    assert!(!dir.join(JOURNAL).exists());
}

#[test]
fn a_tracked_save_serializes_only_what_changed() {
    let dir = temp_dir("folder-incremental");
    let index = dir.join("p.oecp");
    let mut prj = with_document();
    let mut tracked = None;
    save_tracked(&index, &prj, &mut tracked).unwrap();
    assert!(tracked.as_ref().unwrap().last.as_ref() == Some(&prj));
    // A project that was read may differ from its files: its first save compares all.
    let (opened, _, read) = open_tracked(&index).unwrap();
    // The same files; the stamps of the read were taken later.
    let seen = |t: &Tracked| t.files.iter().map(|(name, s)| (name.clone(), s.len, s.modified, s.hash.clone())).collect::<Vec<_>>();
    assert!(read.last.is_none() && seen(&read) == seen(tracked.as_ref().unwrap()));
    let mut tracked = Some(read);
    assert_eq!(save_tracked(&index, &opened, &mut tracked).unwrap(), Saved::default());
    assert!(tracked.as_ref().unwrap().last.is_some());

    // Later saves look at what differs from the project saved before.
    prj.pages[1].description = "Changed".into();
    let tag = prj.devices.keys().next().unwrap().clone();
    prj.devices.get_mut(&tag).unwrap().description = "Changed".into();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 2);
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "9", "New", PageKind::Schematic));
    // The page, the order of the pages in the index and the id counter.
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 3);
    // A removed page goes; its embedded file stays until the project is saved as a
    // whole (other pages that were not looked at may use it).
    let doc = prj.pages.iter().position(|p| p.graphics().document().is_some()).unwrap();
    prj.pages.remove(doc);
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 3);
    assert_eq!(dir.join("files").read_dir().unwrap().count(), 1);
    assert!(reads_as(&index, &prj));
    let (opened, _, read) = open_tracked(&index).unwrap();
    assert_eq!(save_tracked(&index, &opened, &mut Some(read)).unwrap().changed, 1);
    assert!(!dir.join("files").exists());
    assert!(reads_as(&index, &prj));
}

#[test]
fn an_embedded_file_added_after_a_tracked_save_is_written() {
    // Regression: with a project saved before, every embedded file counted as left
    // out, so a new one was never written and the project could not be opened.
    let dir = temp_dir("folder-new-embedded");
    let index = dir.join("p.oecp");
    let mut prj = demo_project();
    let mut tracked = None;
    save_tracked(&index, &prj, &mut tracked).unwrap();
    let id = prj.new_id();
    let mut doc = Page::new(id, "8", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 added later"));
    prj.pages.push(doc);
    // The page and its graphics file, the embedded file, the index and the id counter.
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 5);
    assert_eq!(dir.join("files").read_dir().unwrap().count(), 1);
    let (back, _) = open(&index).unwrap();
    assert!(back == prj);
    assert_eq!(back.pages.last().unwrap().graphics().document().unwrap().bytes().unwrap(), b"%PDF-1.4 added later");
    // An image on a page that was already saved, and a second use of the same file.
    let (first, second) = (prj.new_id(), prj.new_id());
    prj.pages[0].graphics_mut().images_mut().push(crate::model::ImageItem { id: first, file: Document::new("photo.png", b"png bytes"), ..Default::default() });
    prj.pages[1].graphics_mut().images_mut().push(crate::model::ImageItem { id: second, file: Document::new("copy.pdf", b"%PDF-1.4 added later"), ..Default::default() });
    save_tracked(&index, &prj, &mut tracked).unwrap();
    assert_eq!(dir.join("files").read_dir().unwrap().count(), 2);
    assert!(reads_as(&index, &prj));
}

#[test]
fn files_of_no_project_are_neither_replaced_nor_removed() {
    let dir = temp_dir("folder-not-free");
    // A folder someone keeps other JSON files in.
    for name in ["data/measurements/a.json", "data/config.json", "pages/notes.json"] {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), "mine").unwrap();
    }
    let index = dir.join("plant.oecp");
    for result in [save(&index, &demo_project()).map(|_| ()), save_tracked(&index, &demo_project(), &mut None).map(|_| ())] {
        let err = result.unwrap_err();
        assert!(err.contains("belong to no project"), "{err}");
    }
    assert!(!index.exists());
    for name in ["data/measurements/a.json", "data/config.json", "pages/notes.json"] {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), "mine");
    }
    // Files of other kinds do not make a folder someone else's.
    let dir = temp_dir("folder-free");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/readme.txt"), "mine").unwrap();
    std::fs::write(dir.join("notes.json"), "mine").unwrap();
    save(&dir.join("plant.oecp"), &demo_project()).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("notes.json")).unwrap(), "mine");

    // A first save that was stopped before its index is finished by the next one.
    let dir = temp_dir("folder-first-save");
    let index = dir.join("plant.oecp");
    let prj = demo_project();
    let files = split(&prj).unwrap();
    let page = files.keys().find(|name| name.starts_with("pages/")).unwrap();
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    std::fs::write(dir.join(page), &files[page]).unwrap();
    std::fs::write(dir.join("pages/999999.json"), "{}").unwrap();
    std::fs::write(dir.join(JOURNAL), serde_json::to_vec(&Journal { index: "plant.oecp".into(), new: true, ..Default::default() }).unwrap()).unwrap();
    assert!(open(&index).is_err(), "no project yet");
    assert!(dir.join(JOURNAL).exists());
    save(&index, &prj).unwrap();
    assert!(reads_as(&index, &prj));
    assert!(!dir.join(JOURNAL).exists() && !dir.join("pages/999999.json").exists());
}

#[test]
fn a_journal_touches_only_the_files_of_the_project() {
    let dir = temp_dir("folder-journal-paths");
    let project = dir.join("repo").join("plant");
    let index = project.join("p.oecp");
    let prj = demo_project();
    save(&index, &prj).unwrap();
    // Files outside the project, and one inside that is not a file of the format.
    let outside = dir.join("secret.json");
    let sibling = dir.join("repo").join("other.json");
    let inside = project.join("README.md");
    for path in [&outside, &sibling, &inside] {
        std::fs::write(path, "keep").unwrap();
    }
    let page = format!("pages/{}.json", prj.pages[0].id);
    let absolute = outside.display().to_string();
    let bad: Vec<Journal> = vec![
        Journal { index: "p.oecp".into(), remove: vec!["../../secret.json".into()], ..Default::default() },
        Journal { index: "p.oecp".into(), remove: vec!["pages/../../other.json".into()], ..Default::default() },
        Journal { index: "p.oecp".into(), remove: vec![absolute.clone()], ..Default::default() },
        Journal { index: "p.oecp".into(), remove: vec!["README.md".into()], ..Default::default() },
        Journal { index: "p.oecp".into(), write: vec!["data/../../other.json".into()], ..Default::default() },
        // A good name does not carry a bad one, and the index is a file of this folder.
        Journal { index: "p.oecp".into(), remove: vec![page.clone(), "../other.json".into()], ..Default::default() },
        Journal { index: "../other.oecp".into(), remove: vec![page.clone()], ..Default::default() },
        Journal { index: "README.md".into(), remove: vec![page.clone()], ..Default::default() },
    ];
    for journal in bad {
        std::fs::write(project.join(JOURNAL), serde_json::to_vec(&journal).unwrap()).unwrap();
        std::fs::write(tmp_path(&sibling), "replaced").unwrap();
        assert!(reads_as(&index, &prj), "{:?} {:?}", journal.write, journal.remove);
        assert!(!project.join(JOURNAL).exists(), "the journal is dropped");
        for path in [&outside, &sibling, &inside] {
            assert_eq!(std::fs::read_to_string(path).unwrap(), "keep");
        }
    }
    for (name, good) in [("p.oecp", false), (INDEX, true), (page.as_str(), true), ("data/devices/a/x.json", true), ("files/x.pdf", false), ("pages/a\\b.json", false), ("C:/x/pages/1.json", false), ("/pages/1.json", false), ("pages//1.json", false)] {
        assert_eq!(confined(name), good, "{name}");
    }
    // Git is told to leave the journal and the temporary files out.
    let ignore = std::fs::read_to_string(project.join(".gitignore")).unwrap();
    assert!(ignore.contains(".oecp-save") && ignore.contains("*.tmp"));
}

#[test]
fn the_files_as_they_were_read_can_be_stored_with_a_session() {
    let dir = temp_dir("folder-stored");
    let index = dir.join("p.oecp");
    let base = demo_project();
    save(&index, &base).unwrap();
    // The editor is closed with the project open ...
    let (mut restored, _, read) = open_tracked(&index).unwrap();
    let stored = serde_json::to_string(&read).unwrap();
    assert!(!stored.contains("\"last\"") && !stored.contains("\"foreign\""));
    restored.pages[0].description = "Unsaved".into();
    // ... a pull changes the folder meanwhile ...
    let mut theirs = base.clone();
    theirs.pages[1].description = "Pulled".into();
    let name = format!("pages/{}.json", theirs.pages[1].id);
    change(&dir.join(&name), &split(&theirs).unwrap()[&name]);
    // ... and the next run saves the restored project: the pulled page stays.
    let mut tracked: Option<Tracked> = Some(serde_json::from_str(&stored).unwrap());
    assert!(tracked.as_ref().unwrap().is_for(&index) && tracked.as_ref().unwrap().files == read.files);
    let saved = save_tracked(&index, &restored, &mut tracked).unwrap();
    assert_eq!(saved, Saved { changed: 1, foreign: 1 });
    assert_eq!(tracked.as_ref().unwrap().foreign().iter().collect::<Vec<_>>(), [&name]);
    let (merged, _) = open(&index).unwrap();
    assert_eq!((merged.pages[0].description.as_str(), merged.pages[1].description.as_str()), ("Unsaved", "Pulled"));
    assert!(crate::storage::take_over(&restored, &merged, tracked.as_ref().unwrap().foreign()) == merged);

    // Without the stamps nothing is known: a file that differs is not overwritten.
    let mut stale = base.clone();
    stale.pages[2].description = "Stale".into();
    let mut unknown = Some(Tracked::unknown(&index));
    let err = save_tracked(&index, &stale, &mut unknown).unwrap_err();
    assert!(err.contains("pages/"), "{err}");
    assert!(reads_as(&index, &merged));
    // A project that is the same as its files saves, and is known from then on.
    let mut unknown = Some(Tracked::unknown(&index));
    assert_eq!(save_tracked(&index, &merged, &mut unknown).unwrap(), Saved::default());
    let mut next = merged.clone();
    next.pages[2].description = "Next".into();
    assert_eq!(save_tracked(&index, &next, &mut unknown).unwrap(), Saved { changed: 1, foreign: 0 });
}

#[test]
fn a_folder_holds_one_project() {
    let dir = temp_dir("folder-one");
    save(&dir.join("a.oecp"), &demo_project()).unwrap();
    let err = save(&dir.join("b.oecp"), &demo_project()).unwrap_err();
    assert!(err.contains("a.oecp"), "{err}");
    assert!(!dir.join("b.oecp").exists());
    save(&dir.join("a.oecp"), &Project::default()).unwrap();
}

#[test]
fn a_project_saved_among_other_files_gets_a_folder_of_its_own() {
    let dir = temp_dir("folder-place");
    // An empty or new folder is taken as it is.
    assert_eq!(place(&dir.join("plant.oecp")), dir.join("plant.oecp"));
    assert_eq!(place(&dir.join("new").join("plant.oecp")), dir.join("new").join("plant.oecp"));
    assert_eq!(place(&dir.join("plant.v2")), dir.join("plant.v2.oecp"));
    // So is the folder of the project itself.
    save(&dir.join("plant.oecp"), &demo_project()).unwrap();
    assert_eq!(place(&dir.join("plant.oecp")), dir.join("plant.oecp"));
    // Next to other files the project goes into a folder named like it.
    assert_eq!(place(&dir.join("other.oecp")), dir.join("other").join("other.oecp"));
    assert_eq!(place(&dir.join("other")), dir.join("other").join("other.oecp"));
}

#[test]
fn missing_and_broken_folders_are_reported() {
    let dir = temp_dir("folder-broken");
    assert!(open(&dir.join("none.oecp")).unwrap_err().contains("none.oecp"));
    let index = dir.join("p.oecp");
    let prj = demo_project();
    save(&index, &prj).unwrap();
    let page = dir.join("pages").join(format!("{}.json", prj.pages[0].id));
    std::fs::remove_file(&page).unwrap();
    assert!(open(&index).unwrap_err().contains(&format!("pages/{}.json", prj.pages[0].id)));
}

/// A project of 500 pages, 20 000 devices and 2 000 parts made from the demo.
fn large_project() -> Project {
    let demo = demo_project();
    let mut prj = demo.clone();
    for k in 1..(500 / demo.pages.len() + 1) {
        for pg in &demo.pages {
            let mut pg = pg.clone();
            pg.name = format!("{k}.{}", pg.name);
            prj.pages.push(pg);
        }
    }
    let _ = crate::verify::repair(&mut prj);
    let device = demo.devices.values().next().unwrap().clone();
    for i in 0..20_000 {
        prj.devices.insert(format!("=A{}+S{}-K{i}", i % 40, i % 7), device.clone());
    }
    let part = demo.parts[0].clone();
    for i in 0..2_000 {
        prj.parts.push(crate::model::Part { number: format!("GEN.SYNTH-{i}"), ..part.clone() });
    }
    prj
}

/// Timings of a large project: `cargo test -p openecraft-core --release large_project -- --ignored --nocapture`.
#[test]
#[ignore]
fn large_project_timings() {
    let dir = temp_dir("folder-large");
    let index = dir.join("large.oecp");
    let mut prj = large_project();
    let time = |what: &str, start: std::time::Instant| println!("{what:<44}{:>8.0} ms", start.elapsed().as_secs_f64() * 1000.0);
    let t = std::time::Instant::now();
    let files = split(&prj).unwrap();
    time("split", t);
    println!("{} files, {} MB of JSON, project file {} MB", files.len(), files.values().map(Vec::len).sum::<usize>() >> 20, prj.to_json().len() >> 20);
    let mut tracked = None;
    let t = std::time::Instant::now();
    save_tracked(&index, &prj, &mut tracked).unwrap();
    time("first save (all files written)", t);
    let t = std::time::Instant::now();
    let (opened, _, read) = open_tracked(&index).unwrap();
    time("open", t);
    assert!(opened == prj);
    let mut tracked = Some(read);
    let t = std::time::Instant::now();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 0);
    time("save, nothing changed (first after open)", t);
    let t = std::time::Instant::now();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 0);
    time("save, nothing changed", t);
    prj.pages[3].description = "Changed".into();
    let t = std::time::Instant::now();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 1);
    time("save, one page changed", t);
    let tag = prj.devices.keys().nth(100).unwrap().clone();
    prj.devices.get_mut(&tag).unwrap().description = "Changed".into();
    let t = std::time::Instant::now();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 1);
    time("save, one device changed", t);
    let t = std::time::Instant::now();
    save(&index, &prj).unwrap();
    time("save without tracking (reads every file)", t);
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "new", "New", PageKind::Schematic));
    let t = std::time::Instant::now();
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().changed, 3);
    time("save, a page added (3 files, journal)", t);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The files of a split project as a browser lists a picked folder.
fn picked_folder(prefix: &str, prj: &Project) -> Vec<(String, Vec<u8>)> {
    split(prj).unwrap().into_iter().map(|(name, content)| (if name == INDEX { format!("{prefix}plant.oecp") } else { format!("{prefix}{name}") }, content)).collect()
}

#[test]
fn a_picked_folder_opens_its_split_project() {
    let prj = with_document();
    let mut files = picked_folder("plant/", &prj);
    files.push(("plant/readme.md".into(), b"notes".to_vec()));
    files.push(("plant/.git/x/y.oecp".into(), b"{}".to_vec()));
    files.push(("plant/backup/plant.oecp".into(), b"{}".to_vec()));
    let (opened, _) = open_picked("plant.oecp", files.clone()).unwrap();
    assert_eq!(opened.pages.len(), prj.pages.len());
    assert_eq!(opened.to_json(), prj.to_json());

    // Only the files of the project are read.
    let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let picked = pick("plant.oecp", &paths).unwrap();
    assert_eq!(picked.len(), split(&prj).unwrap().len());
    assert!(picked.iter().all(|(at, _)| !paths[*at].contains("readme") && !paths[*at].contains(".git") && !paths[*at].contains("backup")));

    // The project picked as a file is the one opened, else any at the top.
    let mut two = picked_folder("all/a/", &prj);
    two.extend(picked_folder("all/b/", &demo_project()).into_iter().map(|(path, content)| (path.replace("plant.oecp", "other.oecp"), content)));
    assert_eq!(open_picked("other.oecp", two.clone()).unwrap().0.pages.len(), demo_project().pages.len());
    let err = open_picked("third.oecp", two).unwrap_err();
    assert!(err.contains("several"), "{err}");
    let err = open_picked("plant.oecp", vec![("docs/readme.md".into(), Vec::new())]).unwrap_err();
    assert!(err.contains(".oecp"), "{err}");
}

#[test]
fn a_picked_folder_with_a_stopped_save_is_refused() {
    let mut files = picked_folder("plant/", &with_document());
    files.push((format!("plant/sub/{JOURNAL}"), b"{}".to_vec()));
    assert!(open_picked("plant.oecp", files.clone()).is_ok(), "a journal of another folder");
    files.push((format!("plant/{JOURNAL}"), b"{}".to_vec()));
    assert_eq!(open_picked("plant.oecp", files).unwrap_err(), save_stopped());
}

#[test]
fn a_save_writes_the_changed_files_and_removes_the_gone_ones() {
    let prj = with_document();
    let (index, files) = read_picked("plant.oecp", picked_folder("plant/", &prj)).unwrap();
    assert_eq!(index, "plant/plant.oecp");
    assert_eq!(files, split(&prj).unwrap());
    assert_eq!(changes(&files, &files), (Vec::new(), Vec::new()));
    let mut edited = prj.clone();
    edited.info.description = "Changed".into();
    edited.pages.pop();
    let (writes, removes) = changes(&files, &split(&edited).unwrap());
    assert!(writes.contains(&INDEX.to_string()), "{writes:?}");
    assert!(!writes.iter().any(|name| name.starts_with("pages/")), "unchanged pages are not written: {writes:?}");
    assert!(!removes.is_empty() && removes.iter().all(|name| !split(&edited).unwrap().contains_key(name)), "{removes:?}");
}

#[test]
fn the_first_save_of_files_of_an_older_layout_keeps_what_another_program_changed() {
    let dir = temp_dir("folder-layout-2");
    let index = dir.join("p.oecp");
    let prj = with_document();
    write(&index, &crate::storage::layout_2_files(&prj)).unwrap();
    let (opened, _, tracked) = open_tracked(&index).unwrap();
    let mut tracked = Some(tracked);
    // Another program changes a record we do not touch (a git pull).
    let (theirs, other) = their_device(&opened);
    change(&dir.join(&other), &crate::storage::layout_2_files(&theirs)[&other]);
    let mut ours = opened.clone();
    ours.pages[1].description = "Ours".into();
    assert_eq!(save_tracked(&index, &ours, &mut tracked).unwrap().foreign, 1);
    let (now, _) = open(&index).unwrap();
    assert_eq!(now.pages[1].description, "Ours");
    assert!(now.devices == theirs.devices);
    // Their file stays as they wrote it, every other file is written in the form of this layout.
    let files = read(&index).unwrap();
    for (name, content) in split(&ours).unwrap() {
        assert!(name == other || files[&name] == content, "{name}");
    }
    assert!(files[&other] == crate::storage::layout_2_files(&theirs)[&other]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `prj` with the description of a device changed, and the file of the device.
fn their_device(prj: &Project) -> (Project, String) {
    let mut theirs = prj.clone();
    theirs.devices.values_mut().next().unwrap().description = "Theirs".into();
    let (before, after) = (crate::storage::layout_2_files(prj), crate::storage::layout_2_files(&theirs));
    let other = after.keys().find(|name| before.get(*name) != after.get(*name)).unwrap().clone();
    assert!(other.starts_with("data/"), "{other}");
    (theirs, other)
}

/// Files of layout 2 whose index names the format before this one: opening them is a conversion.
fn of_an_older_format(mut files: Files) -> Files {
    let mut index: serde_json::Value = serde_json::from_slice(&files[INDEX]).unwrap();
    index["project"]["format"] = (crate::model::FORMAT - 1).into();
    files.insert(INDEX.into(), format!("{index}
").into_bytes());
    files
}

#[test]
fn only_an_older_layout_of_this_format_is_another_form_of_the_same_files() {
    let prj = with_document();
    let old = crate::storage::layout_2_files(&prj);
    let (read, _) = join(&old).unwrap();
    // Not the pages, the index, the grouped records and the parts: a page file before layout 4
    // holds the graphics of the page too, a group file is read as one record before layout 5, a
    // part is looked for by another name before layout 6.
    let mut records = split(&read).unwrap();
    records.retain(|name, _| !name.starts_with("pages/") && name != INDEX && crate::storage::group_kind(name).is_none() && !name.starts_with("data/parts/"));
    assert!(!reformed(&old).is_empty() && reformed(&old) == records);
    // Files of this layout are in their form.
    assert!(reformed(&split(&prj).unwrap()).is_empty());
    // An older format is converted: its files name each other by what the conversion changed
    // and are written whole.
    let older = of_an_older_format(old);
    assert!(join(&older).unwrap().1.converted());
    assert!(reformed(&older).is_empty());
}

#[test]
fn the_first_save_of_files_of_an_older_format_keeps_no_file_the_conversion_wrote_too() {
    let dir = temp_dir("folder-format-older");
    let index = dir.join("p.oecp");
    let prj = with_document();
    write(&index, &of_an_older_format(crate::storage::layout_2_files(&prj))).unwrap();
    let (opened, _, tracked) = open_tracked(&index).unwrap();
    let mut tracked = Some(tracked);
    // Another program changes a page we do not touch.
    let mut theirs = opened.clone();
    theirs.pages[2].description = "Theirs".into();
    let other = format!("pages/{}.json", theirs.pages[2].id);
    let their_page = crate::storage::layout_2_files(&theirs)[&other].clone();
    change(&dir.join(&other), &their_page);
    let mut ours = opened.clone();
    ours.pages[1].description = "Ours".into();
    // What the conversion changed in the page is not known to be its form: changed by both.
    let err = save_tracked(&index, &ours, &mut tracked).unwrap_err();
    assert!(err.contains(&other), "{err}");
    assert!(read(&index).unwrap()[&other] == their_page, "nothing was written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_form_of_the_files_as_they_were_read_is_stored_with_a_session() {
    let dir = temp_dir("folder-layout-2-stored");
    let index = dir.join("p.oecp");
    let prj = with_document();
    write(&index, &crate::storage::layout_2_files(&prj)).unwrap();
    // The editor is closed before the first save ...
    let (opened, _, read) = open_tracked(&index).unwrap();
    let stored = serde_json::to_string(&read).unwrap();
    // ... a pull changes a record meanwhile ...
    let (theirs, other) = their_device(&opened);
    change(&dir.join(&other), &crate::storage::layout_2_files(&theirs)[&other]);
    // ... and the next run saves: the file we only wrote in another form is theirs.
    let mut tracked: Option<Tracked> = Some(serde_json::from_str(&stored).unwrap());
    let mut ours = opened.clone();
    ours.pages[1].description = "Ours".into();
    assert_eq!(save_tracked(&index, &ours, &mut tracked).unwrap().foreign, 1);
    let (now, _) = open(&index).unwrap();
    assert_eq!(now.pages[1].description, "Ours");
    assert!(now.devices == theirs.devices);
    // Files of this layout have no other form to store.
    let (_, _, read) = open_tracked(&index).unwrap();
    assert!(!serde_json::to_string(&read).unwrap().contains("\"reformed\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_over_an_index_of_a_newer_format_writes_nothing() {
    let dir = temp_dir("folder-newer");
    let index = dir.join("p.oecp");
    let base = demo_project();
    let mut tracked = None;
    save_tracked(&index, &base, &mut tracked).unwrap();
    // A pull brings the project upgraded by a newer version.
    let mut file: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    file["project"]["format"] = (crate::model::NEWEST_FORMAT + 1).into();
    change(&index, &serde_json::to_vec(&file).unwrap());
    let before = texts(&dir);
    let mut ours = base.clone();
    ours.pages[0].description = "Ours".into();
    let err = save_tracked(&index, &ours, &mut tracked).unwrap_err();
    assert!(err.contains("newer version"), "{err}");
    assert_eq!(texts(&dir), before);
    // Also without what was read: a new place over the folder.
    assert!(save_tracked(&index, &ours, &mut None).unwrap_err().contains("newer version"));
    assert_eq!(texts(&dir), before);
}

#[test]
fn a_page_file_of_layout_3_another_program_changed_is_not_hidden_by_a_graphics_file() {
    use crate::model::Shape;
    let dir = temp_dir("folder-layout-3-page");
    let index = dir.join("p.oecp");
    let mut prj = with_document();
    let id = prj.new_id();
    prj.pages[1].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    write(&index, &crate::storage::layout_3_files(&prj)).unwrap();
    let (opened, _, tracked) = open_tracked(&index).unwrap();
    assert!(opened == prj);
    let mut tracked = Some(tracked);
    // Another program changes the drawing of a page we do not touch, in the page file of layout 3.
    let mut theirs = opened.clone();
    theirs.pages[1].graphics_mut().shapes_mut()[0].dashed = true;
    let other = format!("pages/{}.json", theirs.pages[1].id);
    let their_page = crate::storage::layout_3_files(&theirs)[&other].clone();
    change(&dir.join(&other), &their_page);
    let mut ours = opened.clone();
    ours.pages[2].description = "Ours".into();
    // The page file is written whole, not only in another form: changed by both.
    let err = save_tracked(&index, &ours, &mut tracked).unwrap_err();
    assert!(err.contains(&other), "{err}");
    let files = read(&index).unwrap();
    assert!(files[&other] == their_page && !files.contains_key(&crate::storage::graphics::path(theirs.pages[1].id)), "nothing was written");
    assert!(open(&index).unwrap().0.pages[1].graphics().shapes()[0].dashed);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The demo with the cables -W1 and -W2 of client 0, both in the group file `0.0-15`.
fn with_two_cables() -> Project {
    let mut prj = demo_project();
    prj.cables.clear();
    for counter in 1..=2 {
        prj.cables.push(crate::model::Cable { id: crate::objectid::make(0, counter), tag: format!("-W{counter}"), ..Default::default() });
    }
    prj
}

#[test]
fn a_group_file_another_program_changed_is_merged_cable_by_cable() {
    let dir = temp_dir("folder-group-merge");
    let index = dir.join("p.oecp");
    let prj = with_two_cables();
    let mut tracked = None;
    save_tracked(&index, &prj, &mut tracked).unwrap();
    // Another program changes cable 2 ...
    let mut theirs = prj.clone();
    theirs.cables[1].description = "Theirs".into();
    let group = "data/cables/0.0-15.json";
    change(&dir.join(group), &split(&theirs).unwrap()[group]);
    // ... and we change cable 1 of the same file: both edits are in it, the project reads theirs again.
    let mut ours = prj.clone();
    ours.cables[0].description = "Ours".into();
    let saved = save_tracked(&index, &ours, &mut tracked).unwrap();
    assert_eq!(saved.foreign, 1);
    assert!(tracked.as_ref().unwrap().foreign().contains(group));
    let (now, _) = open(&index).unwrap();
    assert_eq!((now.cables[0].description.as_str(), now.cables[1].description.as_str()), ("Ours", "Theirs"));
    // The next save keeps their edit too.
    ours.cables[0].length = 3.0;
    save_tracked(&index, &ours, &mut tracked).unwrap();
    let (now, _) = open(&index).unwrap();
    assert_eq!((now.cables[0].length, now.cables[1].description.as_str()), (3.0, "Theirs"));
    // One cable changed by both is a file changed by both.
    let mut both = now.clone();
    both.cables[1].description = "Ours too".into();
    let mut again = now.clone();
    again.cables[1].description = "Theirs again".into();
    let (opened, _, read) = open_tracked(&index).unwrap();
    assert!(opened == now);
    let mut tracked = Some(read);
    save_tracked(&index, &opened, &mut tracked).unwrap();
    change(&dir.join(group), &split(&again).unwrap()[group]);
    assert!(save_tracked(&index, &both, &mut tracked).unwrap_err().contains(group));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_without_stamps_keeps_a_large_cable_in_the_file_of_its_own() {
    let dir = temp_dir("folder-unknown-alone");
    let index = dir.join("p.oecp");
    let mut prj = with_two_cables();
    prj.cables[1].description = "x".repeat(70 * 1024);
    save(&index, &prj).unwrap();
    let alone = crate::storage::alone_path("data/cables", prj.cables[1].id);
    assert!(dir.join(&alone).exists());
    // A session restored without its stamps knows the file of its own from the folder: the
    // project as it is saved is the same as its files.
    let mut tracked = Some(Tracked::unknown(&index));
    assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap(), Saved::default());
    // The cable shrunk to 56 KB stays in that file, not a second copy in the group file.
    prj.cables[1].description = "x".repeat(56 * 1024);
    let saved = save_tracked(&index, &prj, &mut tracked).unwrap();
    assert_eq!(saved, Saved { changed: 1, foreign: 0 });
    assert!(dir.join(&alone).exists());
    let (now, _) = open(&index).unwrap();
    assert!(now == prj, "the cable once");
    // Without the stamps, a changed cable is a file that differs: refused, named by its own file.
    prj.cables[1].description = "y".repeat(56 * 1024);
    let mut unknown = Some(Tracked::unknown(&index));
    let err = save_tracked(&index, &prj, &mut unknown).unwrap_err();
    assert!(err.contains(&alone), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file system that ignores case, as Windows and macOS do: a path names the entry whose name
/// is the same but for case, and an entry keeps the case it was made with.
#[derive(Debug, Default)]
struct Folding(fsys::MemoryFs);

impl Folding {
    fn fold(&self, path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            let name = part.as_os_str().to_string_lossy();
            let found = self.0.list(&out).ok().and_then(|entries| entries.into_iter().find(|entry| entry.name.eq_ignore_ascii_case(&name)));
            match found {
                Some(entry) => out.push(entry.name),
                None => out.push(part),
            }
        }
        out
    }
}

impl FileSystem for Folding {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.0.read(&self.fold(path))
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.0.write(&self.fold(path), bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.0.create_new(&self.fold(path), bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.0.rename(&self.fold(from), &self.fold(to))
    }
    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        self.0.remove_file(&self.fold(path))
    }
    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        self.0.remove_dir(&self.fold(path))
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        self.0.create_dir_all(&self.fold(path))
    }
    fn list(&self, dir: &Path) -> std::io::Result<Vec<fsys::Entry>> {
        self.0.list(&self.fold(dir))
    }
    fn stat(&self, path: &Path) -> std::io::Result<fsys::Stat> {
        self.0.stat(&self.fold(path))
    }
    fn flush(&self, path: &Path) -> std::io::Result<()> {
        self.0.flush(&self.fold(path))
    }
    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.0.canonicalize(&self.fold(path))
    }
}

#[test]
fn parts_of_a_prefix_of_one_hex_letter_open_after_an_upgrade_where_case_is_ignored() {
    // Layout 5 spread the part files over folders `0` to `9` and `a` to `f`: a part `A.<n>`
    // in the folder `a`, which a file system that ignores case takes for `A`.
    let fs = Folding::default();
    let index = Path::new("/p/plant.oecp");
    let mut prj = demo_project();
    let number = (0..).map(|n| format!("A.{n}")).find(|number| crate::storage::old_part_path(number).starts_with("data/parts/a/")).unwrap();
    prj.parts.push(openecraft_parts::Part { number: number.clone(), description: "In a".into(), ..Default::default() });
    let old = crate::storage::layout_5_files(&prj);
    fs.create_dir_all(Path::new("/p")).unwrap();
    write_in(&fs, index, &old).unwrap();
    assert!(fs.is_dir(Path::new("/p/data/parts/a")));
    assert!(open_in(&fs, index).unwrap().0 == prj);
    // The save of this layout, then the project opens again.
    write_in(&fs, index, &split(&prj).unwrap()).unwrap();
    let files = read_in(&fs, index).unwrap();
    assert!(files.contains_key(&format!("data/parts/{}.json", crate::storage::part_file::stem(&number))), "{:?}", files.keys().filter(|name| name.starts_with("data/parts/")).collect::<Vec<_>>());
    assert!(open_in(&fs, index).unwrap().0 == prj);
}

#[test]
fn an_old_part_file_another_program_changed_goes_or_is_changed_by_both() {
    let number = "SIE.3RT2015-1BB41";
    let prj = crate::storage::with_odd_parts(demo_project());
    let path = crate::storage::old_part_path(number);
    let described = |prj: &Project, description: &str| {
        let mut prj = prj.clone();
        prj.parts.iter_mut().find(|part| part.number == number).unwrap().description = description.into();
        prj
    };
    for (case, ours_too) in [("same", true), ("other", false)] {
        let dir = temp_dir(&format!("folder-old-part-{case}"));
        let index = dir.join("p.oecp");
        write(&index, &crate::storage::layout_5_files(&prj)).unwrap();
        let (opened, _, tracked) = open_tracked(&index).unwrap();
        let mut tracked = Some(tracked);
        // Another program changes a part in its file of layout 5 (a git pull).
        let theirs = described(&opened, "Theirs");
        change(&dir.join(&path), &crate::storage::layout_5_files(&theirs)[&path]);
        let mut ours = if ours_too { theirs.clone() } else { described(&opened, "Ours") };
        ours.pages[1].description = "Ours".into();
        let saved = save_tracked(&index, &ours, &mut tracked);
        if ours_too {
            // The same part: the old file goes, the part is read once.
            saved.unwrap();
            assert!(!dir.join(&path).exists());
            assert!(open(&index).unwrap().0 == ours);
        } else {
            // Other values: a file changed by both, nothing is written.
            assert_eq!(saved.unwrap_err(), changed_by_both(&[path.as_str()]));
            assert!(open(&index).unwrap().0 == theirs);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn an_empty_graphics_file_kept_by_a_save_without_stamps_is_not_another_programs() {
    use crate::model::Shape;
    use crate::storage::graphics;
    let dir = temp_dir("folder-empty-graphics");
    let index = dir.join("p.oecp");
    let mut prj = demo_project();
    let id = prj.new_id();
    let mut drawn = Page::new(id, "9", "Drawn", PageKind::Schematic);
    drawn.graphics_mut().shapes_mut().push(Shape { id: prj.new_id(), ..Default::default() });
    prj.pages.push(drawn);
    let mut tracked = None;
    save_tracked(&index, &prj, &mut tracked).unwrap();
    // The line erased: the graphics file stays, empty.
    prj.pages.last_mut().unwrap().graphics_mut().shapes_mut().clear();
    save_tracked(&index, &prj, &mut tracked).unwrap();
    assert_eq!(read(&index).unwrap().get(&graphics::path(id)), Some(&graphics::empty_file()));
    // Saved without stamps (a new place, a session restored without them), then again: the
    // empty file is the project's, not one another program changed.
    for mut tracked in [None, Some(Tracked::unknown(&index))] {
        assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().foreign, 0);
        prj.pages[0].description.push('x');
        assert_eq!(save_tracked(&index, &prj, &mut tracked).unwrap().foreign, 0);
    }
    assert!(open(&index).unwrap().0 == prj);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A split project saved on a coarse file system (2 s steps), and saved again 10 s later
/// with the stamps of the shared table: those of the first save were taken in the step of
/// their files and are hashed once more, after which they are older than their step.
fn coarse_split(prj: &Project) -> (fsys::MemoryFs, PathBuf, Option<Tracked>) {
    let memory = fsys::MemoryFs::coarse();
    let index = PathBuf::from("/mem/coarse/p.oecp");
    let mut tracked = None;
    save_tracked_in(&memory, &index, prj, &mut tracked).unwrap();
    memory.advance(Duration::from_secs(10));
    assert_eq!(save_tracked_in(&memory, &index, prj, &mut tracked).unwrap(), Saved::default());
    (memory, index, tracked)
}

#[test]
fn a_split_project_saved_unchanged_reads_only_its_index() {
    let prj = demo_project();
    let (memory, index, mut tracked) = coarse_split(&prj);
    let reads = memory.reads();
    assert_eq!(save_tracked_in(&memory, &index, &prj, &mut tracked).unwrap(), Saved::default());
    assert_eq!(memory.reads(), reads + 1, "the index is read for its layout, no file is hashed");
    // A file touched with the same content (a checkout) is read once and gets a new stamp.
    let name = format!("pages/{}.json", prj.pages[0].id);
    let path = index.parent().unwrap().join(&name);
    let before = tracked.as_ref().unwrap().files[&name].clone();
    memory.write(&path, &memory.read(&path).unwrap()).unwrap();
    memory.advance(Duration::from_secs(10));
    let reads = memory.reads();
    assert_eq!(save_tracked_in(&memory, &index, &prj, &mut tracked).unwrap(), Saved::default());
    assert_eq!(memory.reads(), reads + 2);
    let after = &tracked.as_ref().unwrap().files[&name];
    assert!(after.hash == before.hash && after.modified != before.modified);
}

#[test]
fn a_same_size_edit_in_the_step_of_a_split_save_is_found_when_the_stamps_are_stored_later() {
    let prj = demo_project();
    let (memory, index, mut tracked) = coarse_split(&prj);
    // Our save writes a page ...
    let mut ours = prj.clone();
    ours.pages[0].description = "Ours".into();
    assert_eq!(save_tracked_in(&memory, &index, &ours, &mut tracked).unwrap().changed, 1);
    // ... another program writes as many bytes into it in the same time step ...
    let mut theirs = prj.clone();
    theirs.pages[0].description = "Oura".into();
    let name = format!("pages/{}.json", prj.pages[0].id);
    let path = index.parent().unwrap().join(&name);
    let stat = memory.stat(&path).unwrap();
    memory.write(&path, &split(&theirs).unwrap()[&name]).unwrap();
    assert_eq!(memory.stat(&path).unwrap(), stat, "size and time stay");
    // ... and the stamps are stored with the session a minute later, then restored.
    memory.advance(Duration::from_secs(60));
    let mut restored: Option<Tracked> = Some(serde_json::from_str(&serde_json::to_string(&tracked).unwrap()).unwrap());
    assert!(restored.as_ref().unwrap().files == tracked.as_ref().unwrap().files);
    // Their change is found: kept, and our next change of the page is refused.
    assert_eq!(save_tracked_in(&memory, &index, &ours, &mut restored).unwrap(), Saved { changed: 0, foreign: 1 });
    let mut more = ours.clone();
    more.pages[0].description = "More".into();
    assert!(save_tracked_in(&memory, &index, &more, &mut restored).unwrap_err().contains(&name));
}

/// A stamp as a version before BLAKE3 stored it.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct StampBefore {
    len: u64,
    modified: Option<SystemTime>,
    hash: String,
}

/// A `Tracked` as a version before BLAKE3 stored and read it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct TrackedBefore {
    index: PathBuf,
    files: BTreeMap<String, StampBefore>,
    reformed: BTreeMap<String, String>,
}

/// The stamps a version before BLAKE3 stored for the files of the split project `index`.
fn stored_before(memory: &fsys::MemoryFs, index: &Path) -> String {
    let (listed, _) = list(memory, index).unwrap();
    let files = listed.into_iter().map(|file| {
        let hash = if embedded(&file.name) { String::new() } else { crate::storage::sha256(&memory.read(&file.path).unwrap()) };
        (file.name, StampBefore { len: file.stat.len, modified: file.stat.modified, hash })
    });
    serde_json::to_string(&TrackedBefore { index: index.to_path_buf(), files: files.collect(), reformed: BTreeMap::new() }).unwrap()
}

#[test]
fn a_split_project_restored_with_the_stamps_of_a_version_before_saves_its_edits() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/before/p.oecp");
    let prj = with_document();
    save_tracked_in(&memory, &index, &prj, &mut None).unwrap();
    // The version before stored its stamps with the unsaved project; then the upgrade.
    let mut restored: Option<Tracked> = Some(serde_json::from_str(&stored_before(&memory, &index)).unwrap());
    assert!(restored.as_ref().unwrap().files.is_empty() && !restored.as_ref().unwrap().sha256.is_empty());
    // Meanwhile another program changed another page.
    let mut theirs = prj.clone();
    theirs.pages[2].description = "Theirs".into();
    let name = format!("pages/{}.json", prj.pages[2].id);
    memory.write(&index.parent().unwrap().join(&name), &split(&theirs).unwrap()[&name]).unwrap();
    // Our edit is saved; their page is kept as theirs, as with stamps of this version.
    let mut ours = prj.clone();
    ours.pages[1].description = "Ours".into();
    assert_eq!(save_tracked_in(&memory, &index, &ours, &mut restored).unwrap(), Saved { changed: 1, foreign: 1 });
    let saved = restored.unwrap();
    assert!(saved.sha256.is_empty() && saved.files.values().all(|s| !s.hash.starts_with("sha256:")));
    let (merged, _) = open_in(&memory, &index).unwrap();
    assert_eq!((merged.pages[1].description.as_str(), merged.pages[2].description.as_str()), ("Ours", "Theirs"));
}

#[test]
fn stamps_not_yet_saved_are_stored_again_as_the_version_before_has_them() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/again/p.oecp");
    save_tracked_in(&memory, &index, &demo_project(), &mut None).unwrap();
    let before = stored_before(&memory, &index);
    let restored: Tracked = serde_json::from_str(&before).unwrap();
    let back: TrackedBefore = serde_json::from_str(&serde_json::to_string(&restored).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), before);
}

#[test]
fn a_version_before_blake3_finds_the_stamps_of_this_one_unknown() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/older/p.oecp");
    let mut tracked = None;
    save_tracked_in(&memory, &index, &demo_project(), &mut tracked).unwrap();
    let json = serde_json::to_string(&tracked).unwrap();
    assert!(json.contains("\"stamps\":{"), "{json}");
    // It reads no stamps: the files are unknown to it, never taken for SHA-256 ones.
    let older: TrackedBefore = serde_json::from_str(&json).unwrap();
    assert!(older.index == index && older.files.is_empty() && older.reformed.is_empty());
    let back: Option<Tracked> = serde_json::from_str(&json).unwrap();
    assert!(back.unwrap().files == tracked.unwrap().files);
}

#[test]
fn a_linked_page_whose_target_is_gone_counts_as_another_programs() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/gone/p.oecp");
    let prj = demo_project();
    let mut tracked = None;
    save_tracked_in(&memory, &index, &prj, &mut tracked).unwrap();
    let path = index.parent().unwrap().join(format!("pages/{}.json", prj.pages[0].id));
    memory.remove_file(&path).unwrap();
    memory.link(&path, Path::new("/mem/nowhere/page.json")).unwrap();
    assert_eq!(save_tracked_in(&memory, &index, &prj, &mut tracked).unwrap(), Saved { changed: 0, foreign: 1 });
}

#[test]
fn a_save_writes_a_linked_page_into_its_target() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/linked/p.oecp");
    let prj = demo_project();
    let mut tracked = None;
    save_tracked_in(&memory, &index, &prj, &mut tracked).unwrap();
    let name = format!("pages/{}.json", prj.pages[0].id);
    let (path, target) = (index.parent().unwrap().join(&name), PathBuf::from("/mem/shared/page.json"));
    memory.create_dir_all(target.parent().unwrap()).unwrap();
    memory.write(&target, &memory.read(&path).unwrap()).unwrap();
    memory.remove_file(&path).unwrap();
    memory.link(&path, &target).unwrap();
    let mut ours = prj.clone();
    ours.pages[0].description = "Ours".into();
    ours.pages[1].description = "Ours".into();
    assert_eq!(save_tracked_in(&memory, &index, &ours, &mut tracked).unwrap(), Saved { changed: 2, foreign: 0 });
    let listed = memory.list(path.parent().unwrap()).unwrap().into_iter().find(|e| e.path == path).unwrap();
    assert!(listed.stat.is_link, "the link stays");
    assert_eq!(memory.read(&target).unwrap(), split(&ours).unwrap()[&name]);
}

#[test]
fn opening_a_split_project_writes_nothing() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/read-only/p.oecp");
    save_tracked_in(&memory, &index, &demo_project(), &mut None).unwrap();
    let writes = memory.writes();
    open_tracked_in(&memory, &index).unwrap();
    track_in(&memory, &index).unwrap();
    assert_eq!(memory.writes(), writes);
}

#[test]
fn track_on_a_memory_file_system_takes_the_stamps_of_the_files() {
    let memory = fsys::MemoryFs::new();
    let index = PathBuf::from("/mem/track/p.oecp");
    let mut tracked = None;
    save_tracked_in(&memory, &index, &demo_project(), &mut tracked).unwrap();
    let tracked = tracked.unwrap();
    let read = track_in(&memory, &index).unwrap();
    assert!(read.files.keys().eq(tracked.files.keys()));
    assert!(read.files.iter().all(|(name, stamp)| stamp.hash == tracked.files[name].hash));
}
