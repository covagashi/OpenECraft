use super::*;
use crate::sample::demo_project;

fn project(name: &str, company: &str) -> Project {
    let mut prj = Project::new_default();
    prj.info.name = name.into();
    prj.info.company = company.into();
    prj
}

#[test]
fn entries_are_read_from_files_and_archives() {
    let prj = demo_project();
    let e = Entry::read("/p/demo.oec", prj.to_json().as_bytes(), Some(crate::analysis::Analysis::build));
    assert_eq!((e.name.as_str(), e.pages, e.format, e.archive), ("Demo conveyor", prj.pages.len(), crate::model::FORMAT, false));
    assert!(e.devices > 3);
    assert_eq!(e.verified, Some((0, 0)));
    let z = archive::archive_with(&prj, &Default::default(), Vec::new()).unwrap();
    let a = Entry::read("/p/demo.oecz", &z, None);
    assert!(a.archive && a.verified.is_none() && a.error.is_empty());
    let bad = Entry::read("/p/bad.oec", b"nope", None);
    assert!(!bad.error.is_empty());
    assert!(is_project_file("/x/A.OEC") && is_project_file("b.oecz") && is_project_file("d/Plant.OECPROJ") && !is_project_file("c.json"));
}

#[test]
fn queries_match_text_fields_and_properties() {
    let mut prj = project("Line 4 conveyor", "ACME");
    prj.info.properties.insert("customer".into(), "Big Plant Ltd".into());
    let e = Entry::of("/jobs/2026/line4.oec", &prj, None);
    assert!(e.matches(""));
    assert!(e.matches("conveyor"));
    assert!(e.matches("plant"));
    assert!(e.matches("company=acme"));
    assert!(!e.matches("company=AC"));
    assert!(e.matches("company~AC; customer~big"));
    assert!(e.matches("path~2026"));
    assert!(!e.matches("conveyor; company=Other"));
}

#[test]
fn database_keeps_one_entry_per_file() {
    let mut db = Database::default();
    db.update_folder("/a", vec![Entry::of("/a/2.oec", &project("B", ""), None), Entry::of("/a/1.oec", &project("A", ""), None)]);
    db.upsert(Entry::of("/b/3.oec", &project("A", "X"), None));
    assert_eq!(db.entries.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), vec!["/a/1.oec", "/b/3.oec", "/a/2.oec"]);
    db.update_folder("/a", vec![Entry::of("/a/1.oec", &project("A2", ""), None)]);
    assert_eq!(db.entries.len(), 2);
    assert_eq!(db.folders, vec!["/a"]);
    assert_eq!(db.search("company=x").len(), 1);
    let back = Database::from_json(&db.to_json()).unwrap();
    assert_eq!(back, db);
    db.remove_folder("/a");
    assert_eq!(db.entries.len(), 1);
    assert!(Database::from_json("[").is_err());
}

#[test]
fn batch_sets_removes_replaces_and_renames() {
    let mut prj = project("Line 1", "ACME GmbH");
    prj.info.properties.insert("plant".into(), "North".into());
    prj.info.properties.insert("old".into(), "x".into());
    let mut b = Batch::default();
    assert!(b.is_empty());
    b.set.insert("creator".into(), "NS".into());
    b.set.insert("project.customer".into(), "Big Plant".into());
    b.remove.push("plant".into());
    b.replace.push(("*".into(), "ACME".into(), "Acme".into()));
    b.rename.push(("old".into(), "legacy".into()));
    let changes = b.apply(&mut prj).unwrap();
    assert_eq!(prj.info.creator, "NS");
    assert_eq!(prj.info.company, "Acme GmbH");
    assert_eq!(get(&prj, "project.customer"), "Big Plant");
    assert!(!prj.info.properties.contains_key("plant"));
    assert_eq!(prj.info.properties.get("legacy").map(String::as_str), Some("x"));
    assert!(changes.iter().any(|c| c.key == "company" && c.old == "ACME GmbH" && c.new == "Acme GmbH"));
    assert_eq!(changes.len(), 6);
    // Nothing changes the second time.
    assert!(b.apply(&mut prj).unwrap().len() <= 1);

    let bad = |f: fn(&mut Batch)| {
        let mut b = Batch::default();
        f(&mut b);
        b.apply(&mut project("A", "")).is_err()
    };
    assert!(bad(|b| b.remove.push("name".into())));
    assert!(bad(|b| b.rename.push(("name".into(), "x".into()))));
    assert!(bad(|b| b.replace.push(("name".into(), String::new(), "x".into()))));
}

#[test]
fn batch_rewrites_files_only_when_something_changes() {
    let prj = project("A", "ACME");
    let mut b = Batch::default();
    b.set.insert("company".into(), "ACME".into());
    let (changes, out) = b.apply_to_file(prj.to_json().as_bytes(), "", None).unwrap();
    assert!(changes.is_empty() && out.is_none());
    b.set.insert("company".into(), "Other".into());
    let (_, out) = b.apply_to_file(prj.to_json().as_bytes(), "", None).unwrap();
    assert_eq!(Project::from_json(&String::from_utf8(out.unwrap()).unwrap()).unwrap().info.company, "Other");
    let z = archive::archive_with(&prj, &archive::ArchiveOptions { comment: "c".into(), ..Default::default() }, Vec::new()).unwrap();
    let (_, out) = b.apply_to_file(&z, "2026-10-24", None).unwrap();
    let out = out.unwrap();
    assert!(archive::is_archive(&out));
    assert_eq!(archive::manifest(&out).unwrap().comment, "c");
}

#[test]
fn the_backup_of_a_project_folder_is_no_project() {
    let dir = std::env::temp_dir().join(format!("openecraft-projects-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plant")).unwrap();
    std::fs::create_dir_all(dir.join("loose")).unwrap();
    std::fs::write(dir.join("plant/Plant.oecproj"), "{}").unwrap();
    let in_folder = dir.join("plant").join(crate::store::integrity::BACKUP);
    let loose = dir.join("loose").join(crate::store::integrity::BACKUP);
    assert!(!is_project_file(&in_folder.to_string_lossy()));
    assert!(is_project_file(&loose.to_string_lossy()), "an archive of that name elsewhere is one");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_refuses_to_rewrite_a_file_of_an_older_format() {
    let old = br#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#;
    let mut b = Batch::default();
    // Nothing to change: nothing is written, so nothing is refused.
    b.set.insert("name".into(), "Old".into());
    assert!(b.apply_to_file(old, "", None).unwrap().1.is_none());
    b.set.insert("company".into(), "Other".into());
    let e = b.apply_to_file(old, "", None).unwrap_err();
    assert!(e.contains("older file format 0") && !e.contains("convert_project"), "{e}");
}

#[test]
fn names_with_forbidden_characters_are_refused_with_a_list() {
    assert_eq!(forbidden_chars("Line 4: A/B*A"), vec![':', '/', '*']);
    assert!(forbidden_chars("Linie 4 – Förderband (neu)").is_empty());
    assert!(check_name("Linie 4 – Förderband (neu)").is_ok());
    let e = check_name("a<b>c|d?\"e\\f").unwrap_err();
    assert!(e.ends_with("< > | ? \" \\"), "{e}");
    assert!(check_name("tab\there").unwrap_err().contains("\\u{9}"));
    assert!(check_name("  ").is_err());
    assert!(check_name("Plant.").is_err() && check_name("Plant ").is_err());
    // A file starting with a dot is hidden; ';' separates the files of a list.
    assert!(check_name(".Plant").unwrap_err().contains("dot") && check_name(" .Plant").is_err());
    assert!(check_name("Line A; B").unwrap_err().ends_with(';'));
    assert!(check_name("nul").is_err() && check_name("COM1.old").is_err() && check_name("Console").is_ok());
    for reserved in ["COM0", "lpt0", "COM\u{b9}", "LPT\u{b3}.oec", "CONIN$", "conout$"] {
        assert!(check_name(reserved).is_err(), "{reserved}");
    }
}

#[test]
fn a_file_name_is_made_from_any_project_name() {
    assert_eq!(file_stem("Line 1/2"), "Line 1_2");
    assert_eq!(file_stem("Plant: Hall A <new>."), "Plant_ Hall A _new_");
    assert_eq!(file_stem("Linie 4 (neu)"), "Linie 4 (neu)");
    assert_eq!(file_stem("  "), "project");
    assert_eq!(file_stem("nul"), "_nul");
    assert_eq!(file_stem(".Plant"), "Plant");
    assert_eq!(file_stem(" . Plant 1.2 ."), "Plant 1.2");
    assert_eq!(file_stem("Line A; B"), "Line A_ B");
    assert_eq!(file_name("Plant 1.2", "xml"), "Plant 1.2.xml");
    for name in ["Line 1/2", "a\tb?", "CON.x", "...", "COM\u{b9}", ".Plant", "x;y"] {
        assert!(check_name(&file_stem(name)).is_ok(), "{name}");
    }
}

#[test]
fn a_project_extension_is_added_once_and_a_dot_in_a_name_is_none() {
    assert_eq!(with_ext("out/Line 4.2", "oec"), "out/Line 4.2.oec");
    assert_eq!(with_ext("out/Plant.OECPROJ", "oec"), "out/Plant.OECPROJ");
    assert_eq!(with_ext("out/Plant.oecz", "oecz"), "out/Plant.oecz");
    assert_eq!(without_ext("Line C.oec"), "Line C");
    assert_eq!(without_ext("Line C.OecProj"), "Line C");
    assert_eq!(without_ext("Line 4.2"), "Line 4.2");
    assert_eq!(without_ext(".oec"), ".oec");
}

#[test]
fn nothing_is_written_over_or_into_a_folder_holding_files() {
    let dir = std::env::temp_dir().join(format!("openecraft-projects-free-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    std::fs::create_dir_all(dir.join("used")).unwrap();
    std::fs::write(dir.join("used/notes.txt"), "x").unwrap();
    std::fs::write(dir.join("plant.oec"), "{}").unwrap();
    assert!(check_free(&dir.join("plant.oec")).unwrap_err().contains("plant.oec"));
    assert!(check_free(&dir.join("other.oec")).is_ok());
    assert!(check_free(&dir.join("empty/plant.oecproj")).is_ok() && check_free(&dir.join("missing/plant.oecp")).is_ok());
    assert!(check_free(&dir.join("used/plant.oecproj")).is_err() && check_free(&dir.join("used/plant.oecp")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_dropped_file_or_folder_names_the_project_to_open() {
    let dir = std::env::temp_dir().join(format!("openecraft-projects-drop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("folder")).unwrap();
    std::fs::create_dir_all(dir.join("split")).unwrap();
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    let file = dir.join("plant.oec");
    std::fs::write(&file, "{}").unwrap();
    std::fs::write(dir.join("folder/Plant.oecproj"), "{}").unwrap();
    std::fs::write(dir.join("folder/project.json"), "{}").unwrap();
    std::fs::write(dir.join("split/plant.oecp"), "{}").unwrap();
    // The companions macOS writes on other volumes sort first, but are no project.
    std::fs::write(dir.join("folder/._Plant.oecproj"), "x").unwrap();
    std::fs::write(dir.join("split/._plant.oecp"), "x").unwrap();
    let none = |_: &str| false;
    assert_eq!(dropped_project(&file, none), Some(file.clone()));
    assert_eq!(dropped_project(&dir.join("folder"), none), Some(dir.join("folder/Plant.oecproj")));
    assert_eq!(dropped_project(&dir.join("split"), none), Some(dir.join("split/plant.oecp")));
    assert_eq!(dropped_project(&dir.join("empty"), none), None);
    assert_eq!(dropped_project(&dir.join("picture.png"), none), None);
    // The file of another program that an importer reads.
    let epr = dir.join("job.epr");
    assert_eq!(dropped_project(&epr, |name: &str| name.ends_with(".epr")), Some(epr.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn projects_are_read_from_and_written_to_every_kind_of_file() {
    let dir = std::env::temp_dir().join(format!("openecraft-projects-rw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let prj = project("Rw", "ACME");
    for (path, archived) in [(dir.join("a.oec"), false), (dir.join("b.oecz"), true), (dir.join("c").join("c.oecproj"), false), (dir.join("d").join("d.oecp"), false)] {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        write_new(&path, &prj, &archive::ArchiveOptions { date: "2026-12-08".into(), ..Default::default() }, &[]).unwrap();
        let (read, _, is_archive) = read_path(&path).unwrap();
        assert_eq!((read.info.name.as_str(), is_archive), ("Rw", archived), "{}", path.display());
    }
    assert!(read_path(&dir.join("missing.oec")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
