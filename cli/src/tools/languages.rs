//! Project language tools: source and target languages of the project texts and the
//! translation dictionary. Output per language: `export` with `language`.

use super::{edit_copy, optional, Args, Kind, Param, Tool};
use openecraft_client::places;
use openecraft_core::translation::Dictionary;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::PathBuf;
use crate::session::Session;
use openecraft_core::translation::{self};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::Value;
use openecraft_api::builtin::languages::{list};

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "import_dictionary",
        help: tr_const!("Reads translations from CSV: first column the source line, one column per language code"),
        params: &[
            optional("path", Kind::Str, tr_const!("CSV file")),
            optional("csv", Kind::Str, tr_const!("CSV content instead of a file")),
        ],
        needs_project: true,
        run: import_dictionary,
    },
    Tool {
        name: "import_system_dictionary",
        help: tr_const!("Reads translations from CSV into the system dictionary that all projects share: first column the source line, one column per language code, separated by semicolons or tabs"),
        params: &[
            optional("path", Kind::Str, tr_const!("CSV file")),
            optional("csv", Kind::Str, tr_const!("CSV content instead of a file")),
            FILE,
        ],
        needs_project: false,
        run: import_system_dictionary,
    },
    Tool {
        name: "system_dictionary",
        help: tr_const!("Shows the system dictionary that all projects share: its file, number of entries and languages"),
        params: &[FILE],
        needs_project: false,
        run: system_dictionary,
    },
];

const FILE: Param = optional("file", Kind::Str, tr_const!("Dictionary file instead of the system dictionary's (OPENECRAFT_DICTIONARY or dictionary.csv in the data folder)"));

/// The CSV of `csv` or of the file `path`.
fn csv_text(a: &Args) -> Result<String, String> {
    match (a.str("csv"), a.str("path")) {
        (Some(csv), _) => Ok(csv.to_string()),
        (None, Some(path)) => std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e))),
        (None, None) => Err(tr_fmt!("Missing parameter: {}", "path")),
    }
}

/// The dictionary file of `file`, else the system dictionary's (`true`: put it in place after a change).
fn dictionary_file(a: &Args) -> Result<(PathBuf, bool), String> {
    match a.str("file") {
        Some(f) => Ok((PathBuf::from(f), false)),
        None => places::system_dictionary_file().map(|p| (p, true)),
    }
}

fn dictionary_json(path: &std::path::Path, dict: &Dictionary) -> Value {
    let languages: BTreeSet<&String> = dict.values().flat_map(|t| t.keys()).collect();
    json!({ "file": path.display().to_string(), "entries": dict.len(), "languages": languages })
}

fn import_system_dictionary(_: &mut Session, a: &Args) -> Result<Value, String> {
    let other = translation::dictionary_from_csv(&csv_text(a)?)?;
    let (path, system) = dictionary_file(a)?;
    let mut dict = places::read_dictionary(&path)?;
    let n = translation::merge(&mut dict, other);
    places::write_dictionary(&path, &dict)?;
    let mut v = dictionary_json(&path, &dict);
    if system {
        translation::install_system(dict);
    }
    v["imported"] = n.into();
    Ok(v)
}

fn system_dictionary(_: &mut Session, a: &Args) -> Result<Value, String> {
    let (path, _) = dictionary_file(a)?;
    Ok(dictionary_json(&path, &places::read_dictionary(&path)?))
}

fn import_dictionary(s: &mut Session, a: &Args) -> Result<Value, String> {
    let text = csv_text(a)?;
    let n = edit_copy(s, "import_dictionary", |prj| translation::from_csv(prj, &text))?;
    let mut v = list(s.project()?)?;
    v["imported"] = n.into();
    Ok(v)
}

#[cfg(test)]
mod tests;
