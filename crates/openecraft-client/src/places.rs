//! Folders of the user on the desktop: the data folder of an app, where eframe keeps
//! its storage, the folder of the user's project templates and the settings files of
//! the levels of this computer, which the editor and the command line share.

use openecraft_core::model::properties::Values;
use openecraft_core::settings::{self, Levels, SettingLevel};
use openecraft_i18n::tr_fmt;
use std::collections::BTreeMap;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};

/// Environment variable naming the folder of the project templates.
pub const TEMPLATES_VAR: &str = "OPENECRAFT_TEMPLATES";

fn env(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Folder for the data of the app `app`, as eframe chooses it for its own storage;
/// `None` without a home folder (in the browser).
pub fn data_dir(app: &str) -> Option<PathBuf> {
    let home = env("HOME").or_else(|| env("USERPROFILE"));
    let base = if cfg!(target_os = "windows") {
        env("APPDATA").or_else(|| home.map(|h| h.join("AppData").join("Roaming")))?
    } else if cfg!(target_os = "macos") {
        home?.join("Library").join("Application Support")
    } else {
        env("XDG_DATA_HOME").or_else(|| home.map(|h| h.join(".local").join("share")))?
    };
    Some(base.join(app).join("data"))
}

/// Folder for the data of the app `app` that belongs to this computer, which a roaming
/// profile does not carry to the other computers of the user: on Windows in the local
/// application data (`%LOCALAPPDATA%`), elsewhere [`data_dir`]; `None` without a home
/// folder (in the browser).
pub fn machine_data_dir(app: &str) -> Option<PathBuf> {
    if !cfg!(target_os = "windows") {
        return data_dir(app);
    }
    let home = env("USERPROFILE").or_else(|| env("HOME"));
    let base = env("LOCALAPPDATA").or_else(|| home.map(|h| h.join("AppData").join("Local")))?;
    Some(base.join(app).join("data"))
}

/// Folder of the project templates: [`TEMPLATES_VAR`], otherwise `templates` in the
/// data folder of the editor.
pub fn templates_dir() -> Option<PathBuf> {
    templates_dir_from(env(TEMPLATES_VAR), data_dir("OpenECraft"))
}

fn templates_dir_from(var: Option<PathBuf>, data: Option<PathBuf>) -> Option<PathBuf> {
    var.or_else(|| data.map(|d| d.join("templates")))
}

/// Environment variable naming the file of the system dictionary (a company's, shared).
pub const DICTIONARY_VAR: &str = "OPENECRAFT_DICTIONARY";

/// The file of the system dictionary shared by all projects (`openecraft_core::translation::Dictionary`, the CSV
/// of `dictionary_to_csv`): [`DICTIONARY_VAR`], otherwise `dictionary.csv` in the data folder of the editor.
pub fn dictionary_file() -> Option<PathBuf> {
    env(DICTIONARY_VAR).or_else(|| data_dir("OpenECraft").map(|d| d.join("dictionary.csv")))
}

/// Reads the system dictionary from its file; none while the file is missing.
pub fn read_system_dictionary() -> Result<openecraft_core::translation::Dictionary, String> {
    match dictionary_file() {
        Some(path) => read_dictionary(&absolute_dictionary(path)?),
        None => Ok(Default::default()),
    }
}

/// [`DICTIONARY_VAR`] is shared by programs started in different folders, so a relative
/// path, read against each one's own, is refused (as the company settings file is).
fn absolute_dictionary(path: PathBuf) -> Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(tr_fmt!("{} must name an absolute path: {}", DICTIONARY_VAR, path.display()))
    }
}

/// Reads a dictionary file (the CSV of `dictionary_to_csv`); none while the file is missing.
pub fn read_dictionary(path: &Path) -> Result<openecraft_core::translation::Dictionary, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => openecraft_core::translation::dictionary_from_csv(&text).map_err(|e| tr_fmt!("{}: {}", path.display(), e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e))),
    }
}

/// Writes a dictionary file, with its folder: to a file of its own beside it, renamed over
/// it, so that a program reading the shared file meanwhile sees the old or the new
/// dictionary, never a part, and a failed write leaves the old one.
pub fn write_dictionary(path: &Path, dict: &openecraft_core::translation::Dictionary) -> Result<(), String> {
    let failed = |e: std::io::Error| tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{:016x}.tmp", std::collections::hash_map::RandomState::new().hash_one(path)));
    let tmp = PathBuf::from(tmp);
    let written = std::fs::write(&tmp, openecraft_core::translation::dictionary_to_csv(dict, "source")).and_then(|_| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written.map_err(failed)
}

/// The file of the system dictionary, or an error that says how to name one.
pub fn system_dictionary_file() -> Result<PathBuf, String> {
    absolute_dictionary(dictionary_file().ok_or_else(|| tr_fmt!("No file for the system dictionary: set {}", DICTIONARY_VAR))?)
}

/// The settings file of a level of this computer (`openecraft_core::settings`): the user's
/// in the data folder, the workstation's in the local data folder, the company's named by
/// [`settings::COMPANY_VAR`]; `None` for the other levels and without a folder.
pub fn settings_file(level: SettingLevel) -> Option<PathBuf> {
    match level {
        SettingLevel::User => data_dir("OpenECraft").map(|d| d.join("settings").join("user.json")),
        SettingLevel::Workstation => machine_data_dir("OpenECraft").map(|d| d.join("settings").join("workstation.json")),
        SettingLevel::Company => env(settings::COMPANY_VAR),
        SettingLevel::Default | SettingLevel::Project => None,
    }
}

/// Reads the settings files of this computer and puts their levels in place. A file of
/// the user or the workstation that is missing gives no values; a missing company file, one
/// that cannot be read, and values it holds that are no setting give a note each and are
/// left out. The system dictionary is put in place too ([`dictionary_file`]); one that cannot be
/// read gives a note.
pub fn install_settings() -> Vec<String> {
    let (mut levels, mut notes, mut all_read) = (Levels::default(), Vec::new(), true);
    for level in SettingLevel::OUTER {
        let Some(path) = settings_file(level) else { continue };
        let before = notes.len();
        match read_level(level, &path, &mut notes) {
            Some(values) => levels = with_level(levels, level, values),
            None => all_read &= notes.len() == before,
        }
    }
    settings::install(levels);
    settings::set_all_read(all_read);
    match read_system_dictionary() {
        Ok(dict) => openecraft_core::translation::install_system(dict),
        Err(e) => notes.push(e),
    }
    notes
}

/// The values of the settings file `path` of `level`; `None` with a note when it cannot
/// be read, `None` alone when the file of the user or the workstation is missing.
fn read_level(level: SettingLevel, path: &Path, notes: &mut Vec<String>) -> Option<Values> {
    if let Err(e) = usable(level, path) {
        notes.push(e);
        return None;
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        // The company file was named on purpose, so its absence is told.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && level != SettingLevel::Company => return None,
        Err(e) => {
            notes.push(tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e)));
            return None;
        }
    };
    match settings::parse(&text, level) {
        Ok((values, skipped)) => {
            notes.extend(skipped.into_iter().map(|n| format!("{}: {n}", path.display())));
            Some(values)
        }
        Err(e) => {
            notes.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

/// The company file is named by a variable: a relative path would be read against the
/// folder each program happens to start in, so only an absolute one is taken.
fn usable(level: SettingLevel, path: &Path) -> Result<(), String> {
    if level == SettingLevel::Company && !path.is_absolute() {
        return Err(tr_fmt!("{} must name an absolute path: {}", settings::COMPANY_VAR, path.display()));
    }
    Ok(())
}

/// `levels` with the values of `level` replaced.
fn with_level(mut levels: Levels, level: SettingLevel, values: Values) -> Levels {
    if let Some(at) = levels.of_mut(level) {
        *at = values;
    }
    levels
}

/// Sets a setting in the settings file `path` ("" removes it), checked as the setting checks
/// it; what else the file holds stays, also keys this version does not know. An entry of
/// the setting under its short name is replaced too. Returns the settings of the file.
pub fn write_settings_file(path: &Path, level: SettingLevel, key: &str, value: &str) -> Result<Values, String> {
    let mut raw: BTreeMap<String, serde_json::Value> = match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| tr_fmt!("Not a settings file: {}", e))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e))),
    };
    let mut checked = Values::new();
    settings::check_level(level, key, value)?;
    let key = settings::set_in(&mut checked, key, value)?;
    raw.retain(|k, _| settings::def(k).is_none_or(|d| d.key != key));
    if let Some(v) = checked.remove(key) {
        raw.insert(key.to_string(), v.into());
    }
    let text = serde_json::to_string_pretty(&raw).unwrap_or_default();
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, &text));
    written.map_err(|e| tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
    Ok(settings::parse(&text, level)?.0)
}

/// Writes a setting to the file of a level of this computer and puts the new values in
/// place at once. Returns the file.
pub fn set_setting_level(level: SettingLevel, key: &str, value: &str) -> Result<PathBuf, String> {
    let path = settings_file(level).ok_or_else(|| tr_fmt!("No settings file for the level {}", level.key()))?;
    usable(level, &path)?;
    let values = write_settings_file(&path, level, key, value)?;
    settings::install(with_level(settings::installed(), level, values));
    Ok(path)
}

#[cfg(test)]
mod tests;
