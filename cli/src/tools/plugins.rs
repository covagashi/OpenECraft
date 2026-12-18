//! Plugins: the loaded plugins with what they add (their commands are tools of their own).

use super::{optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_api::Origin;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[Tool {
    name: "plugins",
    help: tr_const!("Loaded plugins (built-in and from the plugin folders of --plugins / OPENECRAFT_PLUGINS) with their commands, checks, reports and exports; enables or disables one for this session"),
    params: &[
        optional("enable", Kind::Str, tr_const!("Id of the plugin to enable")),
        optional("disable", Kind::Str, tr_const!("Id of the plugin to disable")),
    ],
    needs_project: false,
    run: plugins,
}, Tool {
    name: "plugin_pane",
    help: tr_const!("The table a pane of a plugin shows of the open project (the panes: plugins)"),
    params: &[param("name", Kind::Str, tr_const!("Name of the pane"))],
    needs_project: true,
    run: plugin_pane,
}];

fn plugin_pane(s: &mut Session, a: &Args) -> Result<Value, String> {
    let pane = s.plugins.pane(a.req("name")).ok_or_else(|| tr_fmt!("Unknown pane: {}", a.req("name")))?.clone();
    let t = (pane.run)(s.project()?)?;
    let headers: Vec<&str> = t.headers.iter().map(openecraft_api::params::text).collect();
    Ok(json!({ "name": pane.name, "title": openecraft_api::params::text(&pane.title), "headers": headers, "rows": t.rows }))
}

fn plugins(s: &mut Session, a: &Args) -> Result<Value, String> {
    for (name, on) in [("enable", true), ("disable", false)] {
        if let Some(id) = a.str(name) {
            if !s.plugins.list().iter().any(|l| l.info.id == id) {
                return Err(tr_fmt!("Unknown plugin: {}", id));
            }
            s.plugins.set_enabled(id, on);
        }
    }
    let names = |v: Vec<&str>| json!(v);
    let list: Vec<Value> = s
        .plugins
        .list()
        .iter()
        .map(|l| {
            let r = &l.registry;
            json!({
                "id": l.info.id,
                "name": l.info.name,
                "version": l.info.version,
                "description": l.info.description,
                "folder": match &l.origin { Origin::BuiltIn => None, Origin::External(dir) => Some(dir.display().to_string()) },
                "enabled": l.enabled,
                "commands": names(r.commands.iter().map(|x| x.name.as_str()).collect()),
                "checks": names(r.checks.iter().map(|x| x.name.as_str()).collect()),
                "reports": names(r.reports.iter().map(|x| x.name.as_str()).collect()),
                "report_steps": names(r.report_steps.iter().map(|x| x.name.as_str()).collect()),
                // The areas of the steps that declare them ([`openecraft_api::output::step_reads`]).
                "report_step_reads": r.report_steps.iter().filter_map(|x| Some((x.name.clone(), openecraft_api::output::step_reads(x)?))).collect::<serde_json::Map<_, _>>(),
                "exports": names(r.exporters.iter().map(|x| x.name.as_str()).collect()),
                "events": r.events.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
                "symbols": r.symbols.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
                "panes": r.panes.iter().map(|p| json!({ "name": p.name, "title": openecraft_api::params::text(&p.title), "help": openecraft_api::params::text(&p.help) })).collect::<Vec<_>>(),
                "ribbon": r.ribbon.iter().map(|b| json!({ "command": b.command, "title": openecraft_api::params::text(&b.title), "group": openecraft_api::params::text(&b.group) })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "plugins": list, "errors": s.plugins.errors }))
}

#[cfg(test)]
mod tests;
