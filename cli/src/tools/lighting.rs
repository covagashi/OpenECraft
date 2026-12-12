//! Lighting tools: the light distribution of a luminaire from the file of its
//! manufacturer and the year of weather of the plot from a weather file. What the
//! lighting calculation knows of rooms and luminaires is set by the commands of the
//! plugin `lighting` (`openecraft_api::builtin::lighting`).

use super::{edit_copy, Args, Tool};
use crate::session::Session;
use openecraft_api::params::{param, Kind};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "import_photometry",
        help: tr_const!("Gives a part of the project the light distribution of its manufacturer from an EULUMDAT (.ldt) or IES (.ies) file; the lighting calculation uses it for every luminaire with this part"),
        params: &[param("path", Kind::Str, tr_const!("LDT or IES file")), param("part", Kind::Str, tr_const!("Part number of the luminaire"))],
        needs_project: true,
        run: import_photometry,
    },
    Tool {
        name: "import_weather",
        help: tr_const!("Gives the plot the year of weather of a weather file (EPW) for the daylight of the rooms over a year (calculate_daylight_year); gives the daylight of the plot as set_weather does"),
        params: &[param("path", Kind::Str, tr_const!("Weather file (EPW)"))],
        needs_project: true,
        run: import_weather,
    },
];

/// Reads the file and runs the command `set_weather` of the plugin `lighting` on its text.
fn import_weather(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let name = std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let command = s.plugins.command("set_weather").cloned().ok_or_else(|| tr("The plugin of the lighting calculation is switched off").to_string())?;
    let args = json!({ "content": String::from_utf8_lossy(&bytes), "file": name }).as_object().cloned().unwrap_or_default();
    s.run_command(&command, &args)
}

fn import_photometry(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let name = std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let light = openecraft_core::parts::parse_photometry(&name, &bytes)?;
    edit_copy(s, "import_photometry", |prj| {
        let number = a.req("part");
        openecraft_core::lighting::set_part_light(prj, number, Some(light))?;
        Ok(openecraft_api::builtin::lighting::part_json(prj, number))
    })
}

#[cfg(test)]
mod tests;
