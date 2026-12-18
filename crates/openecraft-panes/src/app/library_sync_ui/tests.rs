use super::*;
use openecraft_core::model::symlib::UserSymbol;
use openecraft_core::sample::demo_project;
use openecraft_core::storage::library;
use openecraft_core::store::{history, ProjectFolder};

/// A project folder with the symbols `user:x`, `user:z`, `user:w` and `user:v`, and a copy of
/// it made by hand: the manifests of both.
fn pair(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("openecraft-library-sync-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut prj = demo_project();
    for key in ["user:x", "user:z", "user:w", "user:v"] {
        prj.symbols.push(UserSymbol { key: key.into(), name: key.into(), ..Default::default() });
    }
    ProjectFolder::create(&dir.join("original"), &prj).unwrap();
    copy_tree(&dir.join("original"), &dir.join("copy"));
    let manifest = |d: &str| std::fs::read_dir(dir.join(d)).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    (manifest("original"), manifest("copy"), dir)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn open(manifest: &Path, now: fn() -> u64) -> Session {
    let mut s = Session::new(Project::default(), None);
    let loaded = ProjectFolder::open(manifest).unwrap().load().unwrap();
    s.replace(loaded.project, Some(manifest.display().to_string()), None);
    s.writer.now_ms = now;
    s
}

fn rename(s: &mut Session, key: &str, name: &str) {
    super::super::edit_copy(s, "rename_symbol", |p| {
        p.symbols.iter_mut().find(|x| x.key == key).unwrap().name = name.into();
        Ok(())
    })
    .unwrap();
}

fn name(prj: &Project, key: &str) -> Option<String> {
    prj.symbols.iter().find(|s| s.key == key).map(|s| s.name.clone())
}

fn row<'a>(d: &'a SyncDialog, key: &str) -> &'a Row {
    d.rows().find(|r| r.key == key).unwrap_or_else(|| panic!("no row {key}: {:?}", d.plan))
}

#[test]
fn the_dialog_shows_the_cases_proposes_the_newer_date_and_takes_only_the_chosen_rows() {
    let (original, copy, dir) = pair("cases");
    // w: changed in the copy first, then in the original (the project is newer).
    let mut c = open(&copy, || 1_000_000);
    rename(&mut c, "user:w", "W theirs");
    // A revision is dated when the journal is folded into the folder.
    c.fold_now();
    let mut o = open(&original, || 2_000_000);
    rename(&mut o, "user:z", "Z ours");
    rename(&mut o, "user:w", "W ours");
    // x newer in the copy, z changed later in the copy, y new, v removed.
    c.writer.now_ms = || 3_000_000;
    rename(&mut c, "user:x", "X 2");
    rename(&mut c, "user:z", "Z theirs");
    // Two steps: in one, the edit would take the removal and the addition for a rename.
    super::super::edit_copy(&mut c, "delete_symbol", |p| {
        p.symbols.retain(|s| s.key != "user:v");
        Ok(())
    })
    .unwrap();
    super::super::edit_copy(&mut c, "add_symbol", |p| {
        p.symbols.push(UserSymbol { key: "user:y".into(), name: "Y".into(), ..Default::default() });
        Ok(())
    })
    .unwrap();
    drop(c);

    let mut d = SyncDialog::read(openecraft_core::fsys::native(), &mut o, copy.parent().unwrap()).unwrap();
    assert_eq!(d.source, copy.parent().unwrap());
    let cases: Vec<(&str, Case, bool)> = ["user:x", "user:y", "user:z", "user:w", "user:v"].iter().map(|k| (*k, row(&d, k).case, d.is_chosen(row(&d, k)))).collect();
    assert_eq!(
        cases,
        vec![
            ("user:x", Case::SourceNewer, true),
            ("user:y", Case::New, true),
            ("user:z", Case::BothChanged, true),
            ("user:w", Case::BothChanged, false),
            ("user:v", Case::RemovedInSource, false),
        ]
    );
    assert_eq!((row(&d, "user:z").proposed, row(&d, "user:w").proposed), (Some("source"), Some("project")));
    assert_eq!(proposal_text(row(&d, "user:z")), tr("Source (newer)"));
    assert!(row(&d, "user:z").source_changed.as_deref().and_then(history::parse_time) > row(&d, "user:z").project_changed.as_deref().and_then(history::parse_time));
    assert!(d.same() > 0 && d.rows().all(|r| r.case != Case::Same));
    assert_eq!(d.taken(), 3);

    // The user leaves y out; only x and z are taken.
    d.choose("symbol:user:y", false);
    o.writer.now_ms = || 4_000_000;
    assert_eq!(d.apply(&mut o), Ok(2));
    assert_eq!((name(&o.prj, "user:x"), name(&o.prj, "user:z"), name(&o.prj, "user:w")), (Some("X 2".into()), Some("Z theirs".into()), Some("W ours".into())));
    assert_eq!((name(&o.prj, "user:y"), name(&o.prj, "user:v")), (None, Some("user:v".into())));
    // Written to the folder with the sync's entries.
    assert_eq!(ProjectFolder::open(&original).unwrap().load().unwrap().project.symbols, o.prj.symbols);
    let h = history::library(&openecraft_core::fsys::Native, original.parent().unwrap());
    let x = library::items(&o.prj).unwrap().items.into_iter().find(|i| i.key == "user:x").unwrap();
    assert_eq!(h.revisions("symbol", &x.id).last().map(|r| r.command.as_str()), Some("sync_library"));
    assert!(o.writer.synced().is_empty());

    // One undo step.
    o.undo();
    assert_eq!((name(&o.prj, "user:x"), name(&o.prj, "user:z")), (Some("user:x".into()), Some("Z ours".into())));
    drop(o);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_plan_made_before_a_change_is_made_again_and_nothing_is_taken() {
    let (original, copy, dir) = pair("stale");
    let mut c = open(&copy, || 1_000_000);
    rename(&mut c, "user:x", "X 2");
    drop(c);
    let mut o = open(&original, || 2_000_000);
    let mut d = SyncDialog::read(openecraft_core::fsys::native(), &mut o, &copy).unwrap();
    assert_eq!(row(&d, "user:x").case, Case::SourceNewer);
    d.choose("symbol:user:x", false);
    rename(&mut o, "user:z", "Z ours");
    assert_eq!(d.apply(&mut o), Err(super::super::stale_list().to_string()));
    assert_eq!(name(&o.prj, "user:x"), Some("user:x".into()));
    // The choice is kept; with nothing chosen nothing is taken.
    assert!(!d.is_chosen(row(&d, "user:x")));
    assert_eq!(d.apply(&mut o), Ok(0));
    d.reset();
    assert!(d.is_chosen(row(&d, "user:x")));
    assert_eq!(d.apply(&mut o), Ok(1));
    assert_eq!(name(&o.prj, "user:x"), Some("X 2".into()));
    drop(o);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_folder_without_library_is_refused() {
    let mut o = Session::new(demo_project(), None);
    let dir = std::env::temp_dir().join(format!("openecraft-library-sync-empty-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(SyncDialog::read(openecraft_core::fsys::native(), &mut o, &dir).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_project_outside_a_folder_takes_the_rows_but_leaves_no_notes_for_a_later_save() {
    let (original, copy, dir) = pair("nofolder");
    let mut c = open(&copy, || 1_000_000);
    rename(&mut c, "user:x", "X 2");
    drop(c);
    // The project of the original, not in its folder (as opened from a file).
    let mut o = Session::new(ProjectFolder::open(&original).unwrap().load().unwrap().project, None);
    let mut d = SyncDialog::read(openecraft_core::fsys::native(), &mut o, &copy).unwrap();
    assert!(d.folder.is_none());
    assert!(d.is_chosen(row(&d, "user:x")));
    assert_eq!(d.apply(&mut o), Ok(1));
    assert_eq!(name(&o.prj, "user:x"), Some("X 2".into()));
    // Nothing left for a Save as a folder to record after an undo.
    assert!(o.writer.synced().is_empty());
    o.undo();
    assert!(o.writer.synced().is_empty());
    drop(o);
    let _ = std::fs::remove_dir_all(dir);
}
