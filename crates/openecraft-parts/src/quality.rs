//! The quality gate of parts: the automated checks a part passes before it reaches the
//! users of a parts database. The parts server runs them on the suggestions of its users;
//! the other ways parts come in (catalogs, imports, pull requests) are to run the same
//! ones (#1071), so a new check belongs here and not at one of the callers.

use crate::Part;

/// The units a voltage, a current and a power may be given in.
const VOLTAGE: &[&str] = &["V", "mV", "kV", "VAC", "VDC", "Vac", "Vdc"];
const CURRENT: &[&str] = &["A", "mA", "µA", "kA", "AAC", "ADC"];
const POWER: &[&str] = &["W", "mW", "kW", "MW", "VA", "kVA", "MVA", "var", "kvar", "Mvar", "hp", "HP", "PS"];

/// Longest edge (mm), weight (kg) that can be meant.
const MAX_SIZE: f32 = 20_000.0;
const MAX_WEIGHT: f32 = 20_000.0;

/// What keeps `part` from being accepted, in English; empty if nothing does.
/// `manufacturers`: the names in use, for one spelling of each.
pub fn problems(part: &Part, manufacturers: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, value) in [("part number", &part.number), ("description", &part.description), ("manufacturer", &part.manufacturer), ("licence or source", &part.licence)] {
        if value.trim().is_empty() {
            out.push(format!("the {name} is missing"));
        }
    }
    if let Some(known) = other_spelling(&part.manufacturer, manufacturers) {
        out.push(format!("the manufacturer '{}' is spelled '{known}' in the other parts", part.manufacturer));
    }
    let numbers = [
        ("width", part.width, MAX_SIZE),
        ("height", part.height, MAX_SIZE),
        ("depth", part.depth, MAX_SIZE),
        ("weight", part.weight, MAX_WEIGHT),
        ("price", part.price, f32::MAX),
    ];
    for (name, value, max) in numbers {
        if !(0.0..=max).contains(&value) {
            out.push(format!("the {name} {value} is not plausible"));
        }
    }
    for (name, value, units) in [("voltage", &part.voltage, VOLTAGE), ("current", &part.current, CURRENT), ("power", &part.power, POWER)] {
        if value.chars().any(|c| c.is_ascii_digit()) && !names_unit(value, units) {
            out.push(format!("the {name} '{value}' needs its unit, e.g. {}", units[0]));
        }
    }
    let sheet = part.datasheet.trim();
    if !sheet.is_empty() && !is_web_address(sheet) && !part.attachments.iter().any(|a| a.name == sheet) {
        out.push(format!("the datasheet '{sheet}' is neither a web address nor a file of the part"));
    }
    out
}

/// The spelling of `name` the `known` names have, if it differs.
fn other_spelling<'a>(name: &str, known: &'a [String]) -> Option<&'a str> {
    let lower = name.trim().to_lowercase();
    if lower.is_empty() || known.iter().any(|k| k == name) {
        return None;
    }
    known.iter().find(|k| k.trim().to_lowercase() == lower).map(String::as_str)
}

/// Whether one of the words of `text` (`24 V DC`, `230V/400V`) is one of `units`.
fn names_unit(text: &str, units: &[&str]) -> bool {
    text.split(|c: char| !c.is_alphabetic()).any(|word| units.contains(&word))
}

fn is_web_address(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

#[cfg(test)]
mod tests;
