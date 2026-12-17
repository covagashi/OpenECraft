use super::*;
use crate::model::{Page, ReportKind};
use crate::sample::demo_project;

/// The demo project with a report page, a drilling pattern and a model view added.
fn project() -> Project {
    let mut prj = demo_project();
    for (name, kind) in [("90", PageKind::Report(ReportKind::BillOfMaterials.into())), ("91", PageKind::Drilling(1)), ("92", PageKind::Model(1))] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", kind));
    }
    prj.info.properties.insert("customer".into(), "ACME".into());
    prj
}

fn opts() -> archive::ArchiveOptions {
    archive::ArchiveOptions { date: "2026-12-08".into(), ..Default::default() }
}

fn kinds(prj: &Project) -> Vec<PageKind> {
    prj.pages.iter().map(|p| p.kind).collect()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-copy-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_four_scopes_hold_only_what_they_take() {
    let prj = project();
    assert_eq!(copy(&prj, Scope::Full), prj);

    let without = copy(&prj, Scope::WithoutReports);
    assert!(!kinds(&without).iter().any(|k| matches!(k, PageKind::Report(_))));
    assert_eq!(without.pages.len(), prj.pages.len() - prj.pages.iter().filter(|p| matches!(p.kind, PageKind::Report(_))).count());
    assert!(kinds(&without).contains(&PageKind::Drilling(1)) && kinds(&without).contains(&PageKind::Model(1)));
    assert_eq!((without.devices.len(), without.cables.len()), (prj.devices.len(), prj.cables.len()));

    let interactive = copy(&prj, Scope::InteractivePages);
    assert!(interactive.pages.iter().all(|p| is_interactive(p.kind)));
    assert_eq!(interactive.pages.len(), prj.pages.iter().filter(|p| is_interactive(p.kind)).count());
    assert!(interactive.pages.iter().any(|p| !p.symbols.is_empty()));
    assert_eq!(interactive.devices.len(), prj.devices.len());

    let header = copy(&prj, Scope::HeaderOnly);
    assert_eq!(header.pages.len(), 1, "every project has a page");
    assert!(header.pages[0].symbols.is_empty() && header.pages[0].wires.is_empty());
    assert!(header.devices.is_empty() && header.cables.is_empty() && header.sections.is_empty() && header.layout == Default::default());
    assert_eq!(header.info, prj.info);
    assert_eq!((&header.forms, &header.potentials, &header.structures, &header.parts), (&prj.forms, &prj.potentials, &prj.structures, &prj.parts));
    assert!(!prj.devices.is_empty() && !prj.cables.is_empty());
}

#[test]
fn a_header_copy_keeps_the_standards_of_the_project() {
    let mut prj = project();
    prj.standards.order = vec!["acme".into()];
    let header = copy(&prj, Scope::HeaderOnly);
    assert_eq!(header.standards, prj.standards);
}

#[test]
fn a_copy_without_any_page_left_has_an_empty_one() {
    let mut prj = Project::new_default();
    prj.pages[0].kind = PageKind::Report(ReportKind::DeviceList.into());
    let c = copy(&prj, Scope::WithoutReports);
    assert_eq!(kinds(&c), vec![PageKind::Schematic]);
}

#[test]
fn scopes_have_keys_titles_and_tips() {
    for s in Scope::ALL {
        assert_eq!(Scope::parse(s.key()), Ok(s));
        assert!(!s.title().is_empty() && !s.tip().is_empty());
    }
    assert_eq!(Scope::parse(" Header "), Ok(Scope::HeaderOnly));
    assert!(Scope::parse("pages").unwrap_err().contains("pages"));
}

#[test]
fn copies_go_into_a_folder_stored_as_the_original() {
    let dir = temp_dir("files");
    let to = dir.join("copies");
    std::fs::create_dir_all(&to).unwrap();
    let prj = project();
    let file = dir.join("plant.oec");
    std::fs::write(&file, prj.to_json()).unwrap();

    let same = copy_into(&file, &to, Scope::Full, None, &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(same, to.join("plant.oec"));
    assert_eq!(projects::read_path(&same).unwrap().0.info.name, prj.info.name);
    let again = copy_into(&file, &to, Scope::Full, None, &opts(), &|_| Vec::new()).unwrap_err();
    assert!(again.contains("plant.oec"), "{again}");

    let header = copy_into(&file, &to, Scope::HeaderOnly, Some("Line 2"), &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(header, to.join("Line 2.oec"));
    let read = projects::read_path(&header).unwrap().0;
    assert_eq!((read.info.name.as_str(), read.pages.len(), read.devices.len()), ("Line 2", 1, 0));

    // A project folder becomes a folder of its own.
    let manifest = dir.join("Folder").join("Folder.oecproj");
    crate::store::ProjectFolderStore::create(&manifest, &prj).unwrap();
    let folder = copy_into(&manifest, &to, Scope::WithoutReports, Some("Line 3"), &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(folder, to.join("Line 3").join("Line 3.oecproj"));
    let read = projects::read_path(&folder).unwrap().0;
    assert_eq!(read.info.name, "Line 3");
    assert!(!kinds(&read).iter().any(|k| matches!(k, PageKind::Report(_))));
    let twice = copy_into(&manifest, &to, Scope::Full, Some("Line 3"), &opts(), &|_| Vec::new());
    assert!(twice.is_err());

    // A name with forbidden characters is refused, nothing is written.
    let bad = copy_into(&file, &to, Scope::Full, Some("A/B:C"), &opts(), &|_| Vec::new()).unwrap_err();
    assert!(bad.contains("/ :"), "{bad}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_leaves_pages_out_of_a_subproject_cannot_be_inserted() {
    let mut main = project();
    let (first, report) = (main.pages[0].id, main.pages.iter().find(|p| p.name == "90").unwrap().id);
    let sub = crate::subproject::extract(&mut main, "Cabinet A", "", &[first, report], "2026-12-08").unwrap();
    assert!(copy(&sub, Scope::Full).subprojects.parent.is_some());
    for scope in [Scope::WithoutReports, Scope::InteractivePages, Scope::HeaderOnly] {
        let reduced = copy(&sub, scope);
        assert!(reduced.subprojects.parent.is_none(), "{scope:?}");
        let mut into = main.clone();
        assert!(crate::subproject::insert(&mut into, &reduced, "2026-12-09").is_err(), "{scope:?}");
        assert!(into.pages.iter().any(|p| p.id == first) && into.pages.iter().any(|p| p.id == report), "{scope:?}: the pages taken out stay");
    }
}

#[test]
fn the_copy_of_an_archive_is_dated_today_and_says_whose_copy_it_is() {
    let dir = temp_dir("archive");
    let file = dir.join("plant.oecz");
    let original = archive::ArchiveOptions { comment: "As built".into(), date: "2026-03-01".into(), ..Default::default() };
    std::fs::write(&file, archive::archive_with(&project(), &original, Vec::new()).unwrap()).unwrap();
    let copied = copy_into(&file, &dir.join("copies"), Scope::WithoutReports, None, &opts(), &|_| Vec::new()).unwrap();
    let manifest = archive::manifest(&std::fs::read(&copied).unwrap()).unwrap();
    assert_eq!(manifest.archived, "2026-12-08");
    assert_eq!(manifest.comment, "Copy (Entire project without reports) of the archive of 2026-03-01: As built");
    // Without a comment the copy still says what it is.
    let bare = archive::ArchiveOptions { date: "2026-03-01".into(), ..Default::default() };
    let opts = archive_of(&archive::archive_with(&project(), &bare, Vec::new()).unwrap(), Scope::HeaderOnly, &opts());
    assert_eq!((opts.comment.as_str(), opts.date.as_str()), ("Copy (Header data only) of the archive of 2026-03-01", "2026-12-08"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_given_with_a_project_extension_has_it_once() {
    let dir = temp_dir("name-ext");
    let file = dir.join("plant.oec");
    std::fs::write(&file, project().to_json()).unwrap();
    let copied = copy_into(&file, &dir.join("copies"), Scope::Full, Some("Line C.oec"), &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(copied, dir.join("copies").join("Line C.oec"));
    assert_eq!(projects::read_path(&copied).unwrap().0.info.name, "Line C");
    let manifest = dir.join("Folder").join("Folder.oecproj");
    crate::store::ProjectFolderStore::create(&manifest, &project()).unwrap();
    let folder = copy_into(&manifest, &dir.join("copies"), Scope::Full, Some("Line D.OECPROJ"), &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(folder, dir.join("copies").join("Line D").join("Line D.oecproj"));
    // A name of a hidden file is refused.
    assert!(copy_into(&file, &dir.join("copies"), Scope::Full, Some(".Plant"), &opts(), &|_| Vec::new()).unwrap_err().contains("dot"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_of_a_project_folder_keeps_its_models_and_the_entire_one_its_history() {
    let dir = temp_dir("beside");
    let manifest = dir.join("Plant").join("Plant.oecproj");
    crate::store::ProjectFolderStore::create(&manifest, &project()).unwrap();
    let plant = dir.join("Plant");
    std::fs::create_dir_all(plant.join("models")).unwrap();
    std::fs::create_dir_all(plant.join("history")).unwrap();
    std::fs::write(plant.join("models").join("part.stl"), "solid part").unwrap();
    std::fs::write(plant.join("history").join("log.jsonl"), "{}").unwrap();
    let to = dir.join("copies");
    let full = copy_into(&manifest, &to, Scope::Full, Some("Full"), &opts(), &|_| Vec::new()).unwrap();
    let full = full.parent().unwrap();
    assert_eq!(std::fs::read_to_string(full.join("models").join("part.stl")).unwrap(), "solid part");
    assert!(full.join("history").join("log.jsonl").is_file());
    let header = copy_into(&manifest, &to, Scope::HeaderOnly, Some("Header"), &opts(), &|_| Vec::new()).unwrap();
    let header = header.parent().unwrap();
    assert!(header.join("models").join("part.stl").is_file() && !header.join("history").exists());

    // A folder archive stays one and keeps them too, under a project ID of its own.
    let folder = crate::store::layout::ProjectFolder::open(&manifest).unwrap();
    let packed = dir.join("plant.oecz");
    std::fs::write(&packed, folder.archive_with(&project(), &opts(), Vec::new()).unwrap()).unwrap();
    let copied = copy_into(&packed, &to, Scope::Full, Some("Packed"), &opts(), &|_| Vec::new()).unwrap();
    let entries = crate::zip::read_zip(&std::fs::read(&copied).unwrap()).unwrap();
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"models/part.stl") && names.contains(&"history/log.jsonl") && names.contains(&"Packed.oecproj"), "{names:?}");
    let id = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).unwrap()["id"].clone();
    let copy_manifest = &entries.iter().find(|(n, _)| n == "Packed.oecproj").unwrap().1;
    assert_ne!(id(copy_manifest), id(&std::fs::read(&manifest).unwrap()));
    assert_eq!(projects::read_path(&copied).unwrap().0.info.name, "Packed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_of_the_header_data_keeps_no_safety_function_over_devices_left_out() {
    let mut prj = project();
    prj.electrical.safety.push(crate::model::safety::SafetyFunction { name: "SF1".into(), ..Default::default() });
    prj.electrical.coordination.push(crate::model::electrical::Coordination { upstream: "PART-1".into(), downstream: "PART-2".into(), ..Default::default() });
    let header = copy(&prj, Scope::HeaderOnly);
    assert!(header.electrical.safety.is_empty());
    assert_eq!(header.electrical.coordination, prj.electrical.coordination, "by part number: master data");
    assert_eq!(copy(&prj, Scope::InteractivePages).electrical.safety, prj.electrical.safety);
}

#[test]
fn a_copy_made_in_memory_is_written_beside_the_others_without_writing_over_one() {
    let dir = temp_dir("memory");
    let mut prj = project();
    prj.info.name = "Line 1/2".into();
    // Without a name the file is named after the original; its name may hold any character.
    let src = dir.join(format!("{}.oecproj", projects::file_stem(&prj.info.name)));
    let original = Original { path: &src, archive: None };
    let first = write_copy(copy(&prj, Scope::InteractivePages), &original, Scope::InteractivePages, &dir, None, &opts(), &[]).unwrap();
    assert_eq!(first, dir.join("Line 1_2").join("Line 1_2.oecproj"));
    assert_eq!(projects::read_path(&first).unwrap().0.info.name, "Line 1/2");
    // A folder holding files already is not written into, though no copy is in it.
    std::fs::create_dir_all(dir.join("Line 3")).unwrap();
    std::fs::write(dir.join("Line 3").join("notes.txt"), "x").unwrap();
    let err = write_copy(copy(&prj, Scope::Full), &original, Scope::Full, &dir, Some("Line 3"), &opts(), &[]).unwrap_err();
    assert!(err.contains("Line 3"), "{err}");
    assert!(write_copy(copy(&prj, Scope::Full), &original, Scope::Full, &dir, Some("Line 1/3"), &opts(), &[]).unwrap_err().contains('/'));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_archive_without_a_manifest_is_copied_too() {
    let dir = temp_dir("no-manifest");
    let file = dir.join("hand.oecz");
    let mut zip = crate::zip::ZipWriter::new("2026-12-08");
    zip.add("project.oec", project().to_json().as_bytes());
    std::fs::write(&file, zip.finish()).unwrap();
    let copied = copy_into(&file, &dir.join("copies"), Scope::Full, None, &opts(), &|_| Vec::new()).unwrap();
    assert_eq!(projects::read_path(&copied).unwrap().0.info.name, project().info.name);
    assert_eq!(archive::manifest(&std::fs::read(&copied).unwrap()).unwrap().archived, "2026-12-08");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copying_a_project_folder_leaves_what_a_session_read_of_it() {
    let dir = temp_dir("peek").join("plant");
    let folder = crate::store::layout::ProjectFolder::create(&dir, &project()).unwrap();
    let mut mine = folder.load().unwrap().project;
    let mut pages: Vec<PathBuf> = std::fs::read_dir(dir.join("pages")).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    pages.sort();
    // Another program changes a page; the project is copied meanwhile.
    let changed = std::fs::read_to_string(&pages[0]).unwrap().replacen("\"name\"", "\"name\": \"x\", \"name_was\"", 1);
    std::fs::write(&pages[0], &changed).unwrap();
    let manifest = dir.join(format!("{}.oecproj", projects::file_stem(&mine.info.name)));
    copy_into(&manifest, &dir.parent().unwrap().join("copies"), Scope::Full, None, &opts(), &|_| Vec::new()).unwrap();
    // The save of the session still keeps the change of the other program.
    mine.info.name.push_str(" (mine)");
    assert_eq!(folder.save(&mine).unwrap().foreign, 1);
    assert_eq!(std::fs::read_to_string(&pages[0]).unwrap(), changed);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn a_copy_keeps_no_link_of_the_original_to_pdm_or_erp() {
    use crate::model::integration::{DocLink, ItemLink};
    let mut prj = project();
    let link = |n: &str| DocLink { number: n.into(), ..Default::default() };
    prj.integration.project = link("DOC-100");
    let report = prj.pages.iter().find(|p| p.name == "90").unwrap().id;
    prj.integration.page_links.insert(prj.pages[0].id, link("DOC-101"));
    prj.integration.page_links.insert(report, link("DOC-102"));
    prj.integration.documents.insert("1".into(), link("DOC-103"));
    prj.integration.baseline.entry("pdm".into()).or_default().insert("a|b|c".into(), "v".into());
    prj.integration.items.insert("GEN.1".into(), ItemLink { erp_number: "4711".into(), ..Default::default() });
    for scope in Scope::ALL {
        let c = copy(&prj, scope).integration;
        assert!(c.project.is_default() && c.page_links.is_empty() && c.documents.is_empty() && c.baseline.is_empty() && c.log.is_empty(), "{scope:?}");
        assert_eq!(c.items, prj.integration.items, "{scope:?}: the links of the parts are master data");
    }
}
