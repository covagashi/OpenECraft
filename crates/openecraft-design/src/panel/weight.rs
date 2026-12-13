//! Total weight of an enclosure (roadmap F24B.6): its own parts (the body and the
//! components of its system, [`components`]) and what is mounted in it, in kg as the
//! parts store their weight. Devices count once per device with all their parts,
//! however many items show them (terminals placed one by one); accessories and mounting
//! plates count their part; rails, ducts and busbars their cut length, by the metre for
//! a part sold by the metre (`quantity_unit` "m") or else by pieces of the part's width
//! (its length), fractions included. Every item counts, also those left out of the bill
//! of materials: they weigh all the same. A part without a weight (0) or not found counts
//! as 0 and is listed. Not counted: fastening hardware, rail standoffs and busbar holders.

use super::{components, part_by_number, Enclosure, ItemKind};
use crate::model::Project;

/// The weight of an enclosure, kg.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weight {
    /// The enclosure's own parts: body, walls, plinth, ….
    pub own: f32,
    /// The parts mounted in it.
    pub mounted: f32,
    /// Part numbers without a weight, each once.
    pub without_weight: Vec<String>,
}

impl Weight {
    pub fn total(&self) -> f32 {
        self.own + self.mounted
    }
}

/// The weight of the enclosure `e` of `prj`.
pub fn enclosure_weight(prj: &Project, e: &Enclosure) -> Weight {
    let mut w = Weight::default();
    let add = |w: &mut Weight, own: bool, number: &str, qty: f32| {
        if number.is_empty() || qty <= 0.0 {
            return;
        }
        match part_by_number(prj, number).map(|p| p.weight).filter(|kg| *kg > 0.0) {
            Some(kg) if own => w.own += kg * qty,
            Some(kg) => w.mounted += kg * qty,
            None if !w.without_weight.iter().any(|n| n == number) => w.without_weight.push(number.to_string()),
            None => {}
        }
    };
    let own: Vec<(String, u32)> = components(e).into_iter().map(|c| (c.part, c.count)).filter(|(p, _)| !p.is_empty()).collect();
    if own.is_empty() {
        add(&mut w, true, &e.part, 1.0);
    }
    for (part, n) in own {
        add(&mut w, true, &part, n as f32);
    }
    let mut devices: Vec<&str> = Vec::new();
    for it in &e.items {
        match it.kind {
            ItemKind::Device => match prj.devices.get(&it.tag).filter(|d| !d.parts.is_empty()) {
                Some(d) => {
                    if !devices.contains(&it.tag.as_str()) {
                        devices.push(&it.tag);
                        for r in &d.parts {
                            add(&mut w, false, &r.number, r.quantity() as f32);
                        }
                    }
                }
                None => add(&mut w, false, &it.part, 1.0),
            },
            ItemKind::Rail | ItemKind::Duct | ItemKind::Busbar => {
                let pieces = match part_by_number(prj, &it.part) {
                    Some(p) if p.quantity_unit != "m" && p.width > 0.0 => it.length() / p.width,
                    _ => it.length() / 1000.0,
                };
                add(&mut w, false, &it.part, pieces);
            }
            ItemKind::Accessory | ItemKind::MountingPlate => add(&mut w, false, &it.part, 1.0),
            ItemKind::Cutout => {}
        }
    }
    w
}

#[cfg(test)]
mod tests;
