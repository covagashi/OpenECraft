//! Settings schemes (in the spirit of EPLAN's settings schemes): the settings of a
//! project – wire numbering, potentials and wire defaults, wire colours, wire crossings
//! and connections, marking, hose defaults, cross references, the check scheme and the
//! layers – as one file to start other projects with the same settings. Every part is
//! optional, so a file may carry only some of them.

use crate::model::checks::Level;
use crate::model::graphics::{DefaultLayers, Layer, LineTypeDef};
use crate::model::potentials::{PotentialDef, WireDefaults};
use crate::model::{CrossRefs, Project, WireNumbering, WireSettings};
use openecraft_i18n::{tr_const, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsScheme {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire_numbering: Option<WireNumbering>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub potentials: Option<Vec<PotentialDef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire_defaults: Option<WireDefaults>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire_colors: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire_settings: Option<WireSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marking: Option<crate::model::marking::Settings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fluid: Option<crate::model::fluid::FluidSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cross_references: Option<CrossRefs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks_off: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_levels: Option<BTreeMap<String, Level>>,
    /// Layers with their settings (visible, locked, printed, colour).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<Layer>>,
    /// The line-type table the layers may name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_types: Option<Vec<LineTypeDef>>,
    /// The default layer of each kind of object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_layers: Option<DefaultLayers>,
    /// The project's values of the settings (`crate::settings`), by key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<BTreeMap<String, serde_json::Value>>,
}

/// The settings of the project as a scheme file (JSON).
pub fn export(prj: &Project) -> String {
    let s = SettingsScheme {
        wire_numbering: Some(prj.wire_numbering.clone()),
        potentials: Some(prj.potentials.clone()),
        wire_defaults: Some(prj.wire_defaults.clone()),
        wire_colors: Some(prj.wire_colors),
        // The settings of older versions are in `settings`.
        wire_settings: Some(WireSettings { warn_moved: false, ..prj.wire_settings.clone() }),
        marking: Some(prj.marking.clone()),
        fluid: Some(prj.fluid.clone()),
        cross_references: Some(prj.xref.clone()),
        checks_off: Some(prj.check_settings.disabled_checks()),
        message_levels: Some(prj.check_settings.message_levels()),
        layers: Some(prj.layers.clone()),
        line_types: (!prj.line_types.is_empty()).then(|| prj.line_types.clone()),
        default_layers: Some(prj.default_layers.clone()),
        settings: Some(crate::settings::project_values(prj).into_iter().map(|(k, v)| (k, v.into())).collect()),
    };
    serde_json::to_string_pretty(&s).unwrap_or_default()
}

/// The layers of the project alone as a scheme file (JSON).
pub fn export_layers(prj: &Project) -> String {
    let s = SettingsScheme { layers: Some(prj.layers.clone()), line_types: (!prj.line_types.is_empty()).then(|| prj.line_types.clone()), default_layers: Some(prj.default_layers.clone()), ..Default::default() };
    serde_json::to_string_pretty(&s).unwrap_or_default()
}

/// Takes the settings a scheme file carries; returns the names of the parts taken
/// (English, translate where shown).
pub fn apply(prj: &mut Project, json: &str) -> Result<Vec<&'static str>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| tr_fmt!("Not a settings scheme: {}", e))?;
    if !value.is_object() {
        return Err(tr_fmt!("Not a settings scheme: {}", "JSON object expected"));
    }
    let s: SettingsScheme = serde_json::from_value(value).map_err(|e| tr_fmt!("Not a settings scheme: {}", e))?;
    // The settings are checked before anything is taken, so a value they refuse leaves the
    // project as it was; keys that are no setting are left out (a newer program may have
    // written them), as unknown parts of the file are.
    let file_settings = s.settings;
    let mut settings = Vec::new();
    for (key, v) in file_settings.clone().unwrap_or_default() {
        // JSON null: no value, as in a settings file.
        if let Some(d) = crate::settings::def(&key).filter(|_| !v.is_null()) {
            let text = crate::settings::value_text(v);
            crate::settings::check_project(&d.key, &text)?;
            let checked = d.check(&text)?;
            crate::settings::check_range(&d.key, &checked)?;
            settings.push((d.key.as_str(), checked));
        }
    }
    let mut taken = Vec::new();
    if let Some(v) = s.wire_numbering {
        prj.wire_numbering = v;
        taken.push(tr_const!("Wire numbering"));
    }
    if let Some(v) = s.potentials {
        prj.potentials = v;
        taken.push(tr_const!("Potentials"));
    }
    if let Some(v) = s.wire_defaults {
        prj.wire_defaults = v;
        taken.push(tr_const!("Wire defaults"));
    }
    if let Some(v) = s.wire_colors {
        prj.wire_colors = v;
        taken.push(tr_const!("Wire colours"));
    }
    if let Some(v) = s.wire_settings {
        let (warn_moved, own) = (v.warn_moved, prj.wire_settings.warn_moved);
        prj.wire_settings = v;
        // A file of an older version has the setting in this field alone, off as well as on;
        // a file of this version has it in `settings`, and the project keeps its own field.
        if file_settings.is_none() {
            crate::settings::set(prj, crate::settings::WARN_MOVED, if warn_moved { "true" } else { "false" })?;
        } else {
            prj.wire_settings.warn_moved = own;
        }
        taken.push(tr_const!("Wire crossings and connections"));
    }
    if let Some(v) = s.marking {
        prj.marking = v;
        taken.push(tr_const!("Marking"));
    }
    if let Some(v) = s.fluid {
        prj.fluid = v;
        taken.push(tr_const!("Hose defaults"));
    }
    if let Some(v) = s.cross_references {
        prj.xref = v;
        taken.push(tr_const!("Cross references"));
    }
    if let Some(v) = s.checks_off {
        prj.check_settings.set_disabled(&v);
        taken.push(tr_const!("Checks"));
    }
    if let Some(v) = s.message_levels {
        prj.check_settings.set_levels(v);
        taken.push(tr_const!("Message levels"));
    }
    // Line types of the file likewise (before the layers that name them), defined as by the
    // command: what uses them takes the look of older versions anew, one it refuses is left out.
    if let Some(v) = s.line_types {
        for t in v {
            _ = crate::graphics::define_line_type(prj, t);
        }
        taken.push(tr_const!("Line types"));
    }
    // Layers of the file are added or take its settings; the project's others stay,
    // its items may be on them.
    if let Some(v) = s.layers {
        for l in v.into_iter().filter(|l| !l.name.trim().is_empty()) {
            match prj.layers.iter_mut().find(|x| x.name == l.name) {
                Some(x) => *x = l,
                None => prj.layers.push(l),
            }
        }
        taken.push(tr_const!("Layers"));
    }
    if let Some(v) = s.default_layers {
        prj.default_layers = v;
    }
    // After the wire settings: a value of the file wins over the field of older versions.
    if !settings.is_empty() {
        for (key, value) in settings {
            crate::settings::set(prj, key, &value)?;
        }
        taken.push(tr_const!("Settings"));
    }
    Ok(taken)
}

#[cfg(test)]
mod tests;
