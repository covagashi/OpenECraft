//! The views OpenECraft ships: the devices by structure and by type.

use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef, ViewInput, ViewLevel};
use openecraft_core::structure::FURTHER_DESIGNATIONS;
use openecraft_i18n::tr_const;

/// The shipped views; their titles and labels are English, translated where they are shown.
pub fn shipped() -> Vec<ViewDef> {
    let devices = |name: &str, title: &'static str, by: LevelKey| ViewDef {
        name: name.into(),
        title: title.into(),
        root: ReportRoot::Device,
        levels: vec![ViewLevel { by }],
        inputs: vec![ViewInput { name: "text".into(), label: tr_const!("Filter devices…").into(), of: vec!["device.tag".into(), FURTHER_DESIGNATIONS.into()] }],
        ..Default::default()
    };
    vec![
        devices("devices_by_structure", tr_const!("Devices by structure"), LevelKey::Structure),
        devices("devices_by_type", tr_const!("Devices by type"), LevelKey::Type),
    ]
}
