//! Settings of the project check: switch checks off, change the level of a kind of
//! message, accept single messages as checked. The command line's `check` shows the
//! codes and fingerprints these commands take, `list_checks` the checks. The checks and levels
//! are those of the check scheme the project uses ([`schemes`]).

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::checks::{Accepted, Level};
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct CheckSettings;

impl Plugin for CheckSettings {
    fn info(&self) -> Info {
        info("check_settings", tr_const!("Check settings"), tr_const!("Switch checks off, change message levels, accept messages as checked"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)?;
        add_ctx_commands(reg, schemes::CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "check_settings",
        help: tr_const!("Shows the settings of the project check: checks switched off, changed message levels and accepted messages"),
        params: &[],
        run: |c, a| show(c.project(), a),
    },
    CtxSpec {
        name: "set_check",
        help: tr_const!("Switches a check on or off, sets the level of its messages or its category in the check scheme the project uses (names as shown by list_checks)"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the check")),
            optional("enabled", Kind::Bool, tr_const!("Run the check")),
            optional("severity", Kind::Str, tr_const!("Level of all its messages: error, warning, info, off, or default for their own")),
            optional("category", Kind::Str, tr_const!("Category the message list groups its messages by (empty: none)")),
        ],
        run: set_check,
    },
    CtxSpec {
        name: "set_message_level",
        help: tr_const!("Changes the level of a kind of message (code as shown by check)"),
        params: &[
            param("code", Kind::Str, tr_const!("Message code, e.g. wires.3f9a1c")),
            param("level", Kind::Str, tr_const!("error, warning, info, off, or default to take the change back")),
        ],
        run: set_level,
    },
    CtxSpec {
        name: "accept_message",
        help: tr_const!("Accepts a message as checked, so that it is no longer counted until it changes"),
        params: &[
            param("fingerprint", Kind::Str, tr_const!("Fingerprint of the message as shown by check")),
            optional("accept", Kind::Bool, tr_const!("false takes the acceptance back (default true)")),
            optional("message", Kind::Str, tr_const!("The message text, kept for the list of accepted messages")),
            optional("note", Kind::Str, tr_const!("Why the message is accepted")),
            optional("user", Kind::Str, tr_const!("Who accepted it")),
            optional("date", Kind::Str, tr_const!("Date of the acceptance")),
        ],
        run: accept,
    },
];

fn show(prj: &Project, _: &Args) -> Result<Value, String> {
    let s = &prj.check_settings;
    Ok(json!({
        "scheme": s.scheme,
        "disabled": s.disabled_checks(),
        "levels": s.message_levels().iter().map(|(code, l)| (code.clone(), json!(l.key()))).collect::<serde_json::Map<_, _>>(),
        "accepted": s.accepted.iter().map(|a| json!({ "fingerprint": a.id, "message": a.message, "note": a.note, "user": a.user, "date": a.date })).collect::<Vec<_>>(),
    }))
}

fn set_check(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        if !crate::is_snake_case(&name) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown check: {}", name)));
        }
        let builtin = super::check_names().contains(&name);
        let severity = a.str("severity").map(level).transpose()?;
        let s = &mut prj.check_settings;
        if let Some(on) = a.value("enabled").and_then(Value::as_bool) {
            s.set_enabled(&name, on);
        }
        if severity.is_some() || a.str("category").is_some() {
            s.upgrade();
            s.active_mut().change(&name, |e| {
                if let Some(l) = severity {
                    e.severity = l;
                }
                if let Some(c) = a.str("category") {
                    e.category = c.trim().to_string();
                }
            });
        }
        let mut out = show(prj, a)?;
        // Checks of external plugins are not known here: a name that is no built-in
        // check is kept for them, but said.
        if !builtin {
            out["note"] = json!(tr_fmt!("No built-in check is named {}: it applies to a check of a plugin of that name (list_checks)", name));
        }
        Ok(out)
    })
}

/// `devices.3f9a1c` or `routing_3d`: the code of a message as `check` shows it.
fn is_code(code: &str) -> bool {
    let (name, hash) = code.split_once('.').unwrap_or((code, "0"));
    crate::is_snake_case(name) && !hash.is_empty() && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn set_level(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let code = a.req("code").trim().to_string();
        if !is_code(&code) {
            return Err(tr_fmt!("{} is not a message code as shown by check (e.g. wires.3f9a1c)", code));
        }
        let level = level(a.req("level"))?;
        prj.check_settings.set_level(&code, level);
        show(prj, a)
    })
}

/// A level as the commands take it; `default` (or nothing): none.
fn level(text: &str) -> Result<Option<Level>, String> {
    Ok(match text.trim().to_ascii_lowercase().as_str() {
        "error" => Some(Level::Error),
        "warning" => Some(Level::Warning),
        "info" => Some(Level::Info),
        "off" => Some(Level::Off),
        "default" | "" => None,
        other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown level: {}", other))),
    })
}

fn accept(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = a.req("fingerprint").trim().to_string();
        // The finding key, code:hash:items, as `check` shows it.
        let valid = openecraft_core::issue::parse_key(&id).is_some_and(|(code, _, _)| is_code(code));
        if !valid {
            return Err(tr_fmt!("{} is not a message fingerprint as shown by check (code:hash:item)", id));
        }
        let accepted = &mut prj.check_settings.accepted;
        accepted.retain(|x| x.id != id);
        if a.value("accept").and_then(Value::as_bool).unwrap_or(true) {
            let s = |n: &str| a.str(n).unwrap_or_default().to_string();
            accepted.push(Accepted { id, message: s("message"), note: s("note"), user: s("user"), date: s("date") });
        }
        show(prj, a)
    })
}

mod schemes;

#[cfg(test)]
mod tests;
