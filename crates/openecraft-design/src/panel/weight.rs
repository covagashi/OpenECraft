//! Total weight of an enclosure (roadmap F24B.6): its own parts (the body and the
//! components of its system, [`components`]; none for an open mounting assembly or a
//! room) and what is mounted in it, in kg as the parts store their weight. Devices count
//! with the parts the bill of materials gives them ([`strips::device_parts`]: a terminal
//! strip its terminals, end plates, end brackets and jumpers), once per device however
//! many items show it; accessories and mounting plates count their part; rails, ducts
//! and busbars their cut length, by the metre for a part sold by the metre
//! (`quantity_unit` "m") or else by pieces of the part's width (its length), fractions
//! included. Every item counts, also those left out of the bill of materials: they weigh
//! all the same. A part without a weight (0) or not found counts as 0 and is listed, so
//! is an item without a part and an enclosure whose body has no part. Not counted:
//! fastening hardware, rail standoffs, busbar holders and the wires and cables inside;
//! a device placed in several enclosures counts in full in each.

use super::{components, item_name, part_by_number, Enclosure, ItemKind, Role};
use crate::model::Project;
use crate::strips;
use std::collections::BTreeSet;

/// The weight of an enclosure, kg.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weight {
    /// The enclosure's own parts: body, walls, plinth, ….
    pub own: f32,
    /// The parts mounted in it.
    pub mounted: f32,
    /// Part numbers without a weight, each once.
    pub without_weight: Vec<String>,
    /// Devices and items without a part, each once (device tag or what the item is).
    pub without_part: Vec<String>,
}

impl Weight {
    pub fn total(&self) -> f32 {
        self.own + self.mounted
    }
}

fn once(list: &mut Vec<String>, name: &str) {
    if !list.iter().any(|n| n == name) {
        list.push(name.to_string());
    }
}

/// The weight of the enclosure `e` of `prj`.
pub fn enclosure_weight(prj: &Project, e: &Enclosure) -> Weight {
    let mut w = Weight::default();
    let add = |w: &mut Weight, own: bool, number: &str, qty: f32| {
        if qty <= 0.0 {
            return;
        }
        match part_by_number(prj, number).map(|p| p.weight).filter(|kg| *kg > 0.0) {
            Some(kg) if own => w.own += kg * qty,
            Some(kg) => w.mounted += kg * qty,
            None => once(&mut w.without_weight, number),
        }
    };
    if !e.is_assembly() && !e.is_room() {
        let own = components(e);
        // A body without a part weighs nothing: the enclosure is named like an item without a part.
        if !own.iter().any(|c| c.role == Role::Body && !c.part.is_empty()) {
            once(&mut w.without_part, &e.name);
        }
        for c in own.iter().filter(|c| !c.part.is_empty()) {
            add(&mut w, true, &c.part, c.count as f32);
        }
    }
    // The parts an item or the enclosure itself stands for are weighed there, not again with the device.
    let mut physical: BTreeSet<(&str, &str)> = e.items.iter().filter(|i| i.kind != ItemKind::Device).map(|i| (i.tag.as_str(), i.part.as_str())).collect();
    if !e.is_assembly() && !e.is_room() {
        physical.insert((e.device_tag.as_str(), e.part.as_str()));
    }
    let mut devices: Vec<&str> = Vec::new();
    for it in &e.items {
        let item = |w: &mut Weight, qty: f32| match it.part.is_empty() {
            true => once(&mut w.without_part, &item_name(e, it.id)),
            false => add(w, false, &it.part, qty),
        };
        match it.kind {
            ItemKind::Device => match prj.devices.get(&it.tag).filter(|d| !d.parts.is_empty()) {
                Some(_) if devices.contains(&it.tag.as_str()) => {}
                Some(_) => {
                    devices.push(&it.tag);
                    let tag = it.tag.as_str();
                    for (part, qty) in strips::device_parts(prj, tag, strips::is_strip(prj, tag), &|n| physical.contains(&(tag, n))) {
                        add(&mut w, false, &part, qty);
                    }
                }
                None => item(&mut w, 1.0),
            },
            ItemKind::Rail | ItemKind::Duct | ItemKind::Busbar => {
                let pieces = match part_by_number(prj, &it.part) {
                    Some(p) if p.quantity_unit != "m" && p.width > 0.0 => it.length() / p.width,
                    _ => it.length() / 1000.0,
                };
                item(&mut w, pieces);
            }
            ItemKind::Accessory | ItemKind::MountingPlate => item(&mut w, 1.0),
            ItemKind::Cutout => {}
        }
    }
    w
}

#[cfg(test)]
mod tests;
