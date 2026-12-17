#![allow(unused_imports)]
use openecraft_core::identity::*;
// uses of the module
use openecraft_core::model::Project;
use std::collections::BTreeSet;
use openecraft_core::objectid::{client_of, counter_of, Clients};
use openecraft_core::archive;
use openecraft_core::geom::p;
use openecraft_core::model::NEWEST_FORMAT;
use openecraft_core::sample;

fn demo() -> Project {
    sample::demo_project()
}

fn unique(prj: &Project) -> bool {
    let ids = prj.object_ids();
    ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
}

/// A project file of an older format: no client table, no device ids.
fn old_file(prj: &Project, format: u32) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    v.as_object_mut().unwrap().remove("clients");
    v.as_object_mut().unwrap().remove("device_ids");
    v.as_object_mut().unwrap().remove("names");
    v["format"] = format.into();
    serde_json::to_string_pretty(&v).unwrap()
}

#[test]
fn a_local_install_counts_from_one_as_client_zero() {
    let prj = Project::default();
    assert_eq!(prj.clients, Clients::default());
    assert_eq!(prj.pages[0].id, 1);
    assert_eq!(client_of(prj.pages[0].id), 0);
}

#[test]
fn clients_take_the_next_number_and_never_collide() {
    let mut prj = demo();
    let before: BTreeSet<u64> = prj.object_ids().into_iter().collect();
    let first = prj.join_as("laptop").unwrap();
    let a = prj.new_id();
    let second = prj.join_as("agent").unwrap();
    let b = prj.new_id();
    assert_eq!((first, second), (1, 2));
    // The counter of every client but 0 starts at 0 (ADR 0001, roadmap 3.28).
    assert_eq!((client_of(a), counter_of(a)), (1, 0));
    assert_eq!((client_of(b), counter_of(b)), (2, 0));
    assert!(!before.contains(&a) && !before.contains(&b) && a != b);
    assert_eq!(prj.clients.get(2).map(|c| c.name.as_str()), Some("agent"));
    // Back as the local client the counter goes on after the ids of client 0.
    prj.use_client(0);
    let c = prj.new_id();
    assert_eq!(client_of(c), 0);
    assert!(!before.contains(&c));
    assert!(prj.clients.0.len() == 3 && Clients::default().join("x") == Ok(1));
}

#[test]
fn a_join_takes_the_lowest_unused_number() {
    let mut clients = Clients::default();
    clients.add(openecraft_core::objectid::Client { number: 40_000, computer: "far".into(), ..Default::default() });
    clients.add(openecraft_core::objectid::Client { number: 2, ..Default::default() });
    assert_eq!(clients.join("server").unwrap(), 1);
    assert_eq!(clients.join("agent").unwrap(), 3);
    assert_eq!(clients.0.iter().map(|c| c.number).collect::<Vec<_>>(), [0, 1, 2, 3, 40_000]);
}

#[test]
fn the_counter_goes_on_after_the_ids_of_its_own_client() {
    let mut prj = demo();
    prj.join_as("laptop").unwrap();
    let id = prj.new_id();
    prj.pages[0].texts.push(openecraft_core::model::TextItem { id, ..Default::default() });
    let mut back = Project::from_json(&prj.to_json()).unwrap();
    back.use_client(1);
    assert_eq!(counter_of(back.new_id()), counter_of(id) + 1);
}

#[test]
fn every_object_of_the_samples_has_a_unique_id() {
    let mut projects = vec![demo()];
    projects.extend(sample::EXAMPLES.iter().map(|e| (e.build)()));
    for prj in projects {
        assert!(unique(&prj), "{}", prj.info.name);
        assert!(prj.object_ids().iter().all(|id| *id != 0));
        // Every device tag has an id of its own.
        let tags: BTreeSet<&str> = prj.pages.iter().flat_map(|pg| &pg.symbols).map(|s| s.tag.as_str()).filter(|t| !t.is_empty()).collect();
        assert!(tags.iter().all(|t| prj.device_id(t).is_some()), "{}", prj.info.name);
    }
}

#[test]
fn ids_survive_saving_and_loading() {
    let prj = demo();
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert!(back == prj);
    assert_eq!(back.names, prj.names);
    assert_eq!(back.object_ids(), prj.object_ids());
    let (restored, _, _) = archive::restore(&archive::archive_with(&prj, &Default::default(), Vec::new()).unwrap()).unwrap();
    assert_eq!(restored.names, prj.names);
    assert_eq!(restored.clients, prj.clients);
    let files = openecraft_core::storage::split(&prj).unwrap();
    let (joined, conv) = openecraft_core::storage::join(&files).unwrap();
    assert!(joined.names == prj.names && !conv.converted());
}

#[test]
fn a_device_added_without_normalizing_still_gets_its_id_when_written() {
    let mut prj = demo();
    prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| !s.tag.is_empty()).unwrap().tag = "-ZZ9".into();
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert!(back.device_id("-ZZ9").is_some());
    assert!(unique(&back));
}

#[test]
fn renaming_a_tag_keeps_the_id() {
    let mut prj = demo();
    let id = prj.device_id("-K1").unwrap();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K99");
    assert_eq!(prj.device_id("-K99"), Some(id));
    assert_eq!(prj.device_id("-K1"), None);
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.device_id("-K99"), Some(id));
    assert!(unique(&back));
}

#[test]
fn pasted_objects_and_devices_get_new_ids() {
    let mut prj = demo();
    let sel: BTreeSet<u64> = prj.pages[1].symbols.iter().map(|s| s.id).collect();
    let clip = openecraft_core::ops::copy(&prj.pages[1], &sel);
    let before: BTreeSet<u64> = prj.object_ids().into_iter().collect();
    let tags: BTreeSet<String> = prj.names.keys().cloned().collect();
    let new = openecraft_core::ops::paste(&mut prj, 1, &clip, p(40., 40.));
    assert!(!new.is_empty() && new.iter().all(|id| !before.contains(id)));
    assert!(unique(&prj));
    let added: Vec<u64> = prj.names.iter().filter(|(t, _)| !tags.contains(*t)).map(|(_, id)| *id).collect();
    assert!(!added.is_empty() && added.iter().all(|id| !before.contains(id)));
}

#[test]
fn files_of_the_formats_one_and_two_convert_on_open() {
    let prj = demo();
    for format in [1, 2] {
        let (opened, conv) = archive::convert(&old_file(&prj, format)).unwrap();
        assert!(conv.converted(), "format {format}");
        assert_eq!(conv.from, format);
        assert_eq!(opened.format, NEWEST_FORMAT);
        assert!(conv.message().unwrap().contains("hidden ids"), "{:?}", conv.message());
        // Every object keeps the id it had and every device got one.
        assert_eq!(opened.names.len(), prj.names.len());
        assert!(opened.pages.iter().map(|pg| pg.id).eq(prj.pages.iter().map(|pg| pg.id)));
        assert_eq!(opened.clients, Clients::default());
        assert!(unique(&opened));
        // Only the format its numbered wires need is written.
        assert!(opened.to_json().contains(&format!("\"format\": {NEWEST_FORMAT},")));
    }
    let (current, conv) = archive::convert(&prj.to_json()).unwrap();
    assert!(!conv.converted() && current == prj);
}

#[test]
fn the_original_of_a_converted_file_is_kept_as_a_backup() {
    let dir = std::env::temp_dir().join(format!("oec-backup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plant.oec");
    let text = old_file(&demo(), 2);
    std::fs::write(&file, &text).unwrap();
    let (_, conv) = archive::convert(&text).unwrap();
    let backup = archive::backup_original(&file, text.as_bytes(), &conv).unwrap().unwrap();
    assert!(backup.ends_with("plant.oec.format2.bak"));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
    // A second open leaves the first backup alone.
    std::fs::write(&file, "changed").unwrap();
    archive::backup_original(&file, b"changed", &conv).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), text);
    // A current file needs none.
    let current = archive::convert(&demo().to_json()).unwrap().1;
    assert_eq!(archive::backup_original(&file, b"", &current).unwrap(), None);
    std::fs::remove_dir_all(&dir).ok();
}
