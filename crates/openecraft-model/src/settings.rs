//! Settings levels (roadmap 3.23, AG-24 of `docs/architecture/storage.md`): a setting is a
//! built-in property of the project (`PropDef::setting`) that resolves through the program
//! default, the company, the workstation, the user and the project; the most specific level
//! wins. The project level is the project's own value (`info.properties`, saved in the project
//! file); the outer levels are files of this computer the front ends read at start and
//! [`install`] here, never a field of the project.

use crate::model::properties::{PropDef, Values};
use crate::model::Project;
use crate::properties::{self, Object, Origin};
use openecraft_i18n::{tr_const, tr_fmt};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::RwLock;

/// Moving a device leaves its lines and lists a warning per line (roadmap 1.25).
pub const WARN_MOVED: &str = "project.warn_moved";

/// The editor reopens the project of the last session when it starts (roadmap F01.1).
/// Asked before a project is open: only the levels of this computer count ([`outer`]).
pub const REOPEN_PROJECT: &str = "project.reopen_last_project";

/// A project reopened at the start shows the page that was shown when the editor ended.
pub const REOPEN_PAGE: &str = "project.reopen_last_page";

/// A setting of this computer alone: it is asked before a project is open, so the project
/// level neither takes nor gives a value ([`REOPEN_PROJECT`], [`REOPEN_PAGE`]).
pub fn machine_only(key: &str) -> bool {
    matches!(key, REOPEN_PROJECT | REOPEN_PAGE)
}

/// Refuses a value of a setting of this computer for the project (`key` the full key; ""
/// removes nothing and passes). Every path that writes project settings asks it before it
/// writes anything.
pub fn check_project(key: &str, value: &str) -> Result<(), String> {
    if machine_only(key) && !value.trim().is_empty() {
        return Err(tr_fmt!("{} is a setting of this computer: set it in Settings › On startup or with set_setting_level", key));
    }
    Ok(())
}

/// Environment variable naming the settings file of the company level.
pub const COMPANY_VAR: &str = "OPENECRAFT_COMPANY_SETTINGS";

/// A level a setting may come from, least specific first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingLevel {
    Default,
    Company,
    Workstation,
    User,
    Project,
}

impl SettingLevel {
    pub const ALL: [SettingLevel; 5] = [SettingLevel::Default, SettingLevel::Company, SettingLevel::Workstation, SettingLevel::User, SettingLevel::Project];
    /// The levels of this computer, in the order they are asked.
    pub const OUTER: [SettingLevel; 3] = [SettingLevel::User, SettingLevel::Workstation, SettingLevel::Company];

    pub fn key(self) -> &'static str {
        match self {
            SettingLevel::Default => "default",
            SettingLevel::Company => "company",
            SettingLevel::Workstation => "workstation",
            SettingLevel::User => "user",
            SettingLevel::Project => "project",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SettingLevel::Default => tr_const!("Program default"),
            SettingLevel::Company => tr_const!("Company"),
            SettingLevel::Workstation => tr_const!("Workstation"),
            SettingLevel::User => tr_const!("User"),
            SettingLevel::Project => tr_const!("Project"),
        }
    }

    pub fn parse(text: &str) -> Result<SettingLevel, String> {
        SettingLevel::ALL.into_iter().find(|l| l.key() == text.trim()).ok_or_else(|| tr_fmt!("Unknown settings level: {}", text))
    }
}

/// The values of the levels of this computer, by setting key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    pub company: Values,
    pub workstation: Values,
    pub user: Values,
}

impl Levels {
    /// The values of an outer level; `None` for the default and the project.
    pub fn of(&self, level: SettingLevel) -> Option<&Values> {
        match level {
            SettingLevel::Company => Some(&self.company),
            SettingLevel::Workstation => Some(&self.workstation),
            SettingLevel::User => Some(&self.user),
            SettingLevel::Default | SettingLevel::Project => None,
        }
    }

    pub fn of_mut(&mut self, level: SettingLevel) -> Option<&mut Values> {
        match level {
            SettingLevel::Company => Some(&mut self.company),
            SettingLevel::Workstation => Some(&mut self.workstation),
            SettingLevel::User => Some(&mut self.user),
            SettingLevel::Default | SettingLevel::Project => None,
        }
    }
}

/// The values of a level file: a JSON object of setting keys and texts. Keys that are no
/// setting and values the setting refuses are left out (a newer program may have written
/// them), with a note each. A setting given both by its key and by its last part takes
/// the key's value, with a note.
pub fn parse(text: &str) -> Result<(Values, Vec<String>), String> {
    let map: BTreeMap<String, serde_json::Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| tr_fmt!("Not a settings file: {}", e))?;
    let (mut values, mut notes) = (Values::new(), Vec::new());
    for (key, v) in &map {
        if let Some(d) = def(key).filter(|d| d.key != *key && map.contains_key(&d.key)) {
            notes.push(tr_fmt!("Setting {} is given twice: its full key counts", d.key));
            continue;
        }
        if let Err(e) = set_in(&mut values, key, &value_text(v.clone())) {
            notes.push(e);
        }
    }
    Ok((values, notes))
}

/// The text of a value of a settings file: a JSON text as it is, anything else as JSON.
pub fn value_text(v: serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    }
}

/// Sets `key` to `value` in the values of a level ("" removes it), checked as the setting
/// checks it. Returns the full key.
pub fn set_in(values: &mut Values, key: &str, value: &str) -> Result<&'static str, String> {
    let d = def(key).ok_or_else(|| tr_fmt!("Unknown setting: {}", key))?;
    let v = d.check(value)?;
    if v.is_empty() {
        values.remove(&d.key);
    } else {
        values.insert(d.key.clone(), v);
    }
    Ok(&d.key)
}

static LEVELS: RwLock<Levels> = RwLock::new(Levels { company: BTreeMap::new(), workstation: BTreeMap::new(), user: BTreeMap::new() });

thread_local! {
    /// The levels of [`with_levels`], which win over the installed ones on this thread.
    static OVERRIDE: RefCell<Option<Levels>> = const { RefCell::new(None) };
}

/// Puts the levels of this computer in place for every project of the program.
pub fn install(levels: Levels) {
    *LEVELS.write().unwrap_or_else(|e| e.into_inner()) = levels;
}

/// The levels in place.
pub fn installed() -> Levels {
    OVERRIDE.with(|o| o.borrow().clone()).unwrap_or_else(|| LEVELS.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// Runs `f` with `levels` in place of the installed ones on this thread alone (tests: the
/// installed levels are shared by every thread).
#[doc(hidden)]
pub fn with_levels<R>(levels: Levels, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Levels>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.with(|o| *o.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(OVERRIDE.with(|o| o.borrow_mut().replace(levels)));
    f()
}

/// The value of the most specific level of this computer that has one, and that level.
pub fn outer(key: &str) -> Option<(String, SettingLevel)> {
    let find = |l: &Levels| SettingLevel::OUTER.into_iter().find_map(|level| Some((l.of(level)?.get(key)?.clone(), level)));
    match OVERRIDE.with(|o| o.borrow().as_ref().map(find)) {
        Some(found) => found,
        None => find(&LEVELS.read().unwrap_or_else(|e| e.into_inner())),
    }
}

/// The project's value of a setting from the field older versions kept it in, asked while
/// the project has no value of its own. The field is cleared when the setting is written
/// (`properties::set`), so nothing is written to it again.
pub fn legacy(prj: &Project, key: &str) -> Option<String> {
    (key == WARN_MOVED && prj.wire_settings.warn_moved).then(|| "true".to_string())
}

/// Clears the field an older version kept the setting `key` in.
pub fn clear_legacy(prj: &mut Project, key: &str) {
    if key == WARN_MOVED {
        prj.wire_settings.warn_moved = false;
    }
}

/// The settings: the built-in properties marked as one.
pub fn defs() -> impl Iterator<Item = &'static PropDef> {
    properties::builtin().iter().filter(|d| d.setting)
}

/// A setting by its key or its last part (`warn_moved`).
pub fn def(name: &str) -> Option<&'static PropDef> {
    let name = name.trim();
    defs().find(|d| d.key == name).or_else(|| defs().find(|d| d.key.rsplit('.').next() == Some(name)))
}

fn known(name: &str) -> Result<&'static PropDef, String> {
    def(name).ok_or_else(|| tr_fmt!("Unknown setting: {}", name))
}

/// The value of a setting for the project and the level it comes from.
pub fn resolve(prj: &Project, key: &str) -> (String, SettingLevel) {
    let (value, origin) = properties::get_origin(prj, &Object::Project, key);
    let level = match origin {
        Origin::User => SettingLevel::User,
        Origin::Workstation => SettingLevel::Workstation,
        Origin::Company => SettingLevel::Company,
        Origin::Default | Origin::None => SettingLevel::Default,
        _ => SettingLevel::Project,
    };
    (value, level)
}

/// A yes / no setting; no value is no.
pub fn get_bool(prj: &Project, key: &str) -> bool {
    resolve(prj, key).0 == "true"
}

/// The value of each level, least specific first ("" = none).
pub fn at_levels(prj: &Project, key: &str) -> Vec<(SettingLevel, String)> {
    let levels = installed();
    SettingLevel::ALL
        .into_iter()
        .map(|l| {
            let v = match l {
                SettingLevel::Default => def(key).map(|d| d.default.clone()),
                SettingLevel::Project => project_value(prj, key),
                _ => levels.of(l).and_then(|v| v.get(key).cloned()),
            };
            (l, v.unwrap_or_default())
        })
        .collect()
}

/// Sets a setting for the project ("" removes the project's value). Returns the full key.
pub fn set(prj: &mut Project, key: &str, value: &str) -> Result<&'static str, String> {
    let d = known(key)?;
    properties::set(prj, &Object::Project, &d.key, value)?;
    Ok(&d.key)
}

/// Removes the project's value: the setting resolves from the level above.
pub fn reset(prj: &mut Project, key: &str) -> Result<&'static str, String> {
    set(prj, key, "")
}

/// The project's own values of the settings (the project level), with those of the fields
/// of older versions.
pub fn project_values(prj: &Project) -> Values {
    defs().filter_map(|d| Some((d.key.clone(), project_value(prj, &d.key)?))).collect()
}

/// The project's own value of a setting (the project level), else that of the field of
/// older versions.
pub fn project_value(prj: &Project, key: &str) -> Option<String> {
    if machine_only(key) {
        return None;
    }
    properties::stored(prj, &Object::Project, key).map(|v| v.into_owned()).or_else(|| legacy(prj, key))
}

#[cfg(test)]
mod tests;
