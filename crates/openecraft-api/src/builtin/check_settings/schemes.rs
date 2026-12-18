//! Check schemes (roadmap 2.34, library kind `check_scheme`): per check whether it runs, the
//! level of its messages and its category, per kind of message its level. The project uses
//! one of them; `set_check` and `set_message_level` change that one.

use crate::params::{optional, param, Args, Kind};
use crate::Ctx;
use super::super::CtxSpec;
use openecraft_core::model::checks::CheckScheme;
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_check_schemes",
        help: tr_const!("Lists the check schemes of the project with their checks and message levels, and the one the project uses"),
        params: &[],
        run: |c, _| Ok(list(c.project())),
    },
    CtxSpec {
        name: "define_check_scheme",
        help: tr_const!("Adds a check scheme or changes its description; a new one may start as a copy of another"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the check scheme")),
            optional("description", Kind::Str, tr_const!("Description of the check scheme")),
            optional("copy_of", Kind::Str, tr_const!("Check scheme a new one copies")),
        ],
        run: define,
    },
    CtxSpec {
        name: "use_check_scheme",
        help: tr_const!("Lets the project use a check scheme (empty name: none, every check as it is)"),
        params: &[param("name", Kind::Str, tr_const!("Name of the check scheme"))],
        run: use_scheme,
    },
    CtxSpec {
        name: "delete_check_scheme",
        help: tr_const!("Deletes a check scheme; a project that used it uses none"),
        params: &[param("name", Kind::Str, tr_const!("Name of the check scheme"))],
        run: delete,
    },
];

fn scheme_json(s: &CheckScheme) -> Value {
    let checks: serde_json::Map<String, Value> = s
        .checks
        .iter()
        .map(|(name, e)| (name.clone(), json!({ "enabled": e.enabled, "severity": e.severity.map(|l| l.key()), "category": e.category })))
        .collect();
    let levels: serde_json::Map<String, Value> = s.levels.iter().map(|(code, l)| (code.clone(), json!(l.key()))).collect();
    json!({ "name": s.name, "description": s.description, "checks": checks, "levels": levels })
}

fn list(prj: &Project) -> Value {
    let s = &prj.check_settings;
    json!({ "scheme": s.active().map(|a| a.name.as_str()).unwrap_or_default(), "schemes": s.schemes.iter().map(scheme_json).collect::<Vec<_>>() })
}

fn name_of(a: &Args) -> Result<String, String> {
    let name = a.req("name").trim().to_string();
    if name.is_empty() {
        return Err(openecraft_i18n::tr("A check scheme needs a name").to_string());
    }
    Ok(name)
}

fn unknown(name: &str) -> String {
    crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No check scheme is named {}", name))
}

fn define(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = name_of(a)?;
        let s = &mut prj.check_settings;
        s.upgrade();
        let copy_of = a.str("copy_of").map(str::trim).filter(|c| !c.is_empty());
        let exists = s.schemes.iter().any(|x| x.name == name);
        if let Some(from) = copy_of {
            if exists {
                return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("A check scheme named {} exists already", name)));
            }
            let mut copy = s.schemes.iter().find(|x| x.name == from).cloned().ok_or_else(|| unknown(from))?;
            copy.name = name.clone();
            s.schemes.push(copy);
        } else if !exists {
            s.schemes.push(CheckScheme { name: name.clone(), ..CheckScheme::default() });
        }
        let scheme = s.schemes.iter_mut().find(|x| x.name == name).expect("added above");
        if let Some(d) = a.str("description") {
            scheme.description = d.trim().to_string();
        }
        Ok(scheme_json(scheme))
    })
}

fn use_scheme(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        let s = &mut prj.check_settings;
        s.upgrade();
        if !name.is_empty() && !s.schemes.iter().any(|x| x.name == name) {
            return Err(unknown(&name));
        }
        s.scheme = name;
        Ok(list(prj))
    })
}

fn delete(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = name_of(a)?;
        let s = &mut prj.check_settings;
        s.upgrade();
        if !s.schemes.iter().any(|x| x.name == name) {
            return Err(unknown(&name));
        }
        s.schemes.retain(|x| x.name != name);
        if s.scheme == name {
            s.scheme.clear();
        }
        Ok(list(prj))
    })
}

#[cfg(test)]
mod tests;
