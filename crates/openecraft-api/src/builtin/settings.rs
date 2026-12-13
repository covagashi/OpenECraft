//! Settings levels: list, show, set and reset the settings of the project
//! (`openecraft_core::settings`). The levels of this computer are written by the command
//! line's `set_setting_level` and the editor, which have the machine.

use crate::params::{optional, param, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::settings::{self, SettingLevel};
use openecraft_i18n::{tr, tr_const};
use serde_json::{json, Value};

pub struct Settings;

impl Plugin for Settings {
    fn info(&self) -> Info {
        info("settings", tr_const!("Settings levels"), tr_const!("Settings of the project resolved through the program default, company, workstation, user and project levels"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_settings",
        help: tr_const!("Lists the settings with their value and the level it comes from"),
        params: &[optional("level", Kind::Str, tr_const!("Only the settings that come from this level: default, company, workstation, user or project"))],
        run: |c, a| list(c.project(), a),
    },
    CtxSpec {
        name: "get_setting",
        help: tr_const!("Shows a setting, the level it resolves from and the value at each level"),
        params: &[param("key", Kind::Str, tr_const!("Key of the setting, e.g. project.warn_moved or warn_moved"))],
        run: |c, a| get(c.project(), a.req("key")),
    },
    CtxSpec {
        name: "set_setting",
        help: tr_const!("Sets a setting for the project; the project level wins over user, workstation and company (settings of this computer such as project.reopen_last_project excepted)"),
        params: &[
            param("key", Kind::Str, tr_const!("Key of the setting, e.g. project.warn_moved or warn_moved")),
            param("value", Kind::Str, tr_const!("The value; empty removes the project's value")),
        ],
        run: |c, a| {
            let key = c.edit(|p| settings::set(p, a.req("key"), a.req("value")))?;
            get(c.project(), key)
        },
    },
    CtxSpec {
        name: "reset_setting",
        help: tr_const!("Removes the project's value, so the setting resolves from the level above"),
        params: &[param("key", Kind::Str, tr_const!("Key of the setting, e.g. project.warn_moved or warn_moved"))],
        run: |c, a| {
            let key = c.edit(|p| settings::reset(p, a.req("key")))?;
            get(c.project(), key)
        },
    },
];

/// A setting as the commands show it.
pub fn shown(prj: &Project, key: &str) -> Value {
    let (value, level) = settings::resolve(prj, key);
    let name = settings::def(key).map_or("", |d| d.name.as_str());
    json!({ "key": key, "name": tr(name), "value": value, "level": level.key() })
}

fn list(prj: &Project, a: &Args) -> Result<Value, String> {
    let only = a.str("level").map(SettingLevel::parse).transpose()?;
    let list: Vec<Value> = settings::defs().map(|d| shown(prj, &d.key)).filter(|v| only.is_none_or(|l| v["level"] == l.key())).collect();
    Ok(json!({ "settings": list }))
}

fn get(prj: &Project, key: &str) -> Result<Value, String> {
    let d = settings::def(key).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, openecraft_i18n::tr_fmt!("Unknown setting: {}", key)))?;
    let mut v = shown(prj, &d.key);
    v["levels"] = settings::at_levels(prj, &d.key).into_iter().map(|(l, v)| (l.key().to_string(), json!(v))).collect::<serde_json::Map<_, _>>().into();
    Ok(v)
}

#[cfg(test)]
mod tests;
