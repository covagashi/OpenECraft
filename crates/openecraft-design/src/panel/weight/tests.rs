use super::*;
use crate::model::DeviceData;
use crate::panel::PanelItem;
use crate::parts::{Part, PartRef};

fn part(number: &str, weight: f32) -> Part {
    Part { number: number.into(), weight, ..Default::default() }
}

fn device(id: u64, tag: &str) -> PanelItem {
    PanelItem { id, kind: ItemKind::Device, tag: tag.into(), w: 50.0, h: 80.0, d: 70.0, ..Default::default() }
}

/// An enclosure of 12 kg with five devices of 0.5, 1, 1.5, 2 and 2.5 kg.
fn project() -> Project {
    let mut prj = Project::new_default();
    prj.parts.push(part("BODY", 12.0));
    let mut items = Vec::new();
    for k in 1..=5u64 {
        let (tag, number) = (format!("-K{k}"), format!("P{k}"));
        prj.parts.push(part(&number, k as f32 * 0.5));
        prj.devices.insert(tag.clone(), DeviceData { parts: vec![PartRef { number, count: 1, total: false }], ..Default::default() });
        items.push(device(k, &tag));
    }
    prj.layout.enclosures.push(Enclosure { part: "BODY".into(), items, ..Default::default() });
    prj
}

fn weight(prj: &Project) -> Weight {
    enclosure_weight(prj, &prj.layout.enclosures[0])
}

#[test]
fn five_parts_add_up_with_the_enclosure() {
    let w = weight(&project());
    assert_eq!(w.own, 12.0);
    assert_eq!(w.mounted, 7.5);
    assert_eq!(w.total(), 19.5);
    assert!(w.without_weight.is_empty());
}

#[test]
fn swapping_a_part_changes_the_total() {
    let mut prj = project();
    prj.parts.push(part("HEAVY", 10.0));
    prj.devices.get_mut("-K1").unwrap().parts[0].number = "HEAVY".into();
    assert_eq!(weight(&prj).total(), 19.5 - 0.5 + 10.0);
}

#[test]
fn a_device_counts_once_with_all_its_parts_and_their_counts() {
    let mut prj = project();
    prj.devices.get_mut("-K2").unwrap().parts.push(PartRef { number: "P1".into(), count: 3, total: false });
    // A terminal of the device placed on its own is the same device.
    prj.layout.enclosures[0].items.push(PanelItem { terminal: "1".into(), ..device(6, "-K2") });
    assert_eq!(weight(&prj).mounted, 7.5 + 3.0 * 0.5);
}

#[test]
fn parts_without_a_weight_count_as_nothing_and_are_listed() {
    let mut prj = project();
    prj.parts.push(part("LIGHT", 0.0));
    prj.devices.get_mut("-K3").unwrap().parts[0].number = "LIGHT".into();
    prj.devices.get_mut("-K4").unwrap().parts[0].number = "UNKNOWN".into();
    prj.devices.get_mut("-K5").unwrap().parts.push(PartRef { number: "LIGHT".into(), count: 1, total: false });
    let w = weight(&prj);
    assert_eq!(w.mounted, 0.5 + 1.0 + 2.5);
    assert_eq!(w.without_weight, ["LIGHT", "UNKNOWN"]);
}

#[test]
fn profiles_count_their_cut_length_and_accessories_their_part() {
    let mut prj = project();
    prj.parts.push(Part { quantity_unit: "m".into(), ..part("RAIL", 0.4) });
    prj.parts.push(Part { width: 2000.0, ..part("DUCT", 1.0) });
    prj.parts.push(part("FAN", 0.8));
    let e = &mut prj.layout.enclosures[0];
    e.items.push(PanelItem { id: 10, kind: ItemKind::Rail, part: "RAIL".into(), w: 500.0, h: 35.0, ..Default::default() });
    e.items.push(PanelItem { id: 11, kind: ItemKind::Duct, part: "DUCT".into(), w: 40.0, h: 600.0, ..Default::default() });
    e.items.push(PanelItem { id: 12, kind: ItemKind::Accessory, part: "FAN".into(), w: 100.0, h: 100.0, ..Default::default() });
    let w = weight(&prj);
    assert!((w.mounted - (7.5 + 0.2 + 0.3 + 0.8)).abs() < 1e-4, "{}", w.mounted);
}

#[test]
fn a_device_without_parts_counts_the_part_of_its_item() {
    let mut prj = project();
    prj.parts.push(part("LOOSE", 4.0));
    prj.layout.enclosures[0].items.push(PanelItem { part: "LOOSE".into(), ..device(7, "-X9") });
    assert_eq!(weight(&prj).mounted, 7.5 + 4.0);
}

#[test]
fn an_open_assembly_and_a_room_have_no_parts_of_their_own() {
    let mut prj = project();
    // Converted from a cabinet: the body part stays behind.
    prj.layout.enclosures[0].kind = crate::panel::EnclosureKind::Assembly;
    assert_eq!(weight(&prj).own, 0.0);
    assert_eq!(weight(&prj).total(), 7.5);
    prj.layout.enclosures[0].kind = crate::panel::EnclosureKind::Room;
    assert_eq!(weight(&prj).own, 0.0);
}

#[test]
fn devices_and_items_without_a_part_are_listed() {
    let mut prj = project();
    prj.devices.get_mut("-K5").unwrap().parts.clear();
    let e = &mut prj.layout.enclosures[0];
    e.items.push(device(8, "-K8"));
    e.items.push(PanelItem { id: 9, kind: ItemKind::Rail, w: 300.0, h: 35.0, ..Default::default() });
    let w = weight(&prj);
    assert_eq!(w.mounted, 5.0);
    assert_eq!(w.without_part, ["-K5".to_string(), "-K8".into(), ItemKind::Rail.title().into()]);
    assert!(w.without_weight.is_empty());
}

#[test]
fn an_enclosure_without_a_part_is_listed() {
    let mut prj = project();
    let e = &mut prj.layout.enclosures[0];
    (e.name, e.part) = ("+CAB9".into(), String::new());
    let w = weight(&prj);
    assert_eq!(w.own, 0.0);
    assert_eq!(w.mounted, 7.5);
    assert_eq!(w.without_part, ["+CAB9"]);
    // An open assembly has no body to miss.
    prj.layout.enclosures[0].kind = crate::panel::EnclosureKind::Assembly;
    assert!(weight(&prj).without_part.is_empty());
}

#[test]
fn a_part_an_item_stands_for_is_not_weighed_again_with_its_device() {
    let mut prj = project();
    prj.parts.push(part("PLATE", 6.0));
    prj.devices.get_mut("-K1").unwrap().parts.push(PartRef { number: "PLATE".into(), count: 1, total: false });
    prj.layout.enclosures[0].items.push(PanelItem { id: 20, kind: ItemKind::MountingPlate, tag: "-K1".into(), part: "PLATE".into(), w: 100.0, h: 100.0, ..Default::default() });
    assert_eq!(weight(&prj).mounted, 7.5 + 6.0);
}
