//! Project management commands: project database, batch changes of project properties,
//! subprojects, model options, archives, version conversion, verification and maintenance.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::issue::Severity;
use openecraft_core::model::Project;
use openecraft_core::{maintenance, options, subproject, verify};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Management;

impl Plugin for Management {
    fn info(&self) -> Info {
        info("management", tr_const!("Project management"), tr_const!("Subprojects, model options and the project data check"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "share_link",
        help: tr_const!("A share link of the project: an address of the web editor that holds the whole project, compressed; whoever opens it sees the project in the browser, without a server"),
        params: &[optional("editor", Kind::Str, tr_const!("Address of the web editor (default: the public one, https://editor.openecraft.org/)"))],
        run: |c, a| share_link(c.project(), a),
    },
    CtxSpec {
        name: "list_subprojects",
        help: tr_const!("Lists the subprojects taken out of the project, or the project it was taken from"),
        params: &[],
        run: |c, a| list_subprojects(c.project(), a),
    },
    CtxSpec {
        name: "list_model_options",
        help: tr_const!("Lists the project options that show or hide model content"),
        params: &[],
        run: |c, a| list_model_options(c.project(), a),
    },
    CtxSpec {
        name: "renumber_working_copy",
        help: tr_const!("Resolves a clash of client numbers before a merge: when the other side of the merge took the client number of this working copy too, this copy takes a new number and renumbers its objects and custom properties the merge base does not have, with every reference to them; the number given up is recorded on this computer, so that the programs still working as it stop saving (not for split projects); the result lists the ids that changed (resolve_client_clash of the command line reads both sides from git)"),
        params: &[
            param("theirs", Kind::Object, tr_const!("The project of the other side, as the JSON of a project file")),
            optional("base", Kind::Object, tr_const!("The project of the merge base, as the JSON of a project file (none: nothing was shared)")),
            param("computer", Kind::Str, tr_const!("The ID this computer has in the project, as its entry in the client table holds it")),
            optional("counters", Kind::Object, tr_const!("The counters this computer kept for the project, by client number")),
            optional("project", Kind::Str, tr_const!("The key of the project in the record of this computer, under which the numbers given up are recorded (default: the project the computer ID belongs to)")),
        ],
        run: renumber_working_copy,
    },
    CtxSpec {
        name: "check_project_data",
        help: tr_const!("Verifies the project data (ids, references, options, subprojects) and runs the checks; optionally repairs what can be repaired"),
        params: &[optional("repair", Kind::Bool, tr_const!("Repair the repairable findings"))],
        run: check_project_data,
    },
    CtxSpec {
        name: "discard_subproject",
        help: tr_const!("Gives up a subproject: its pages are unlocked again"),
        params: &[param("name", Kind::Str, tr_const!("Subproject name"))],
        run: discard_subproject,
    },
    CtxSpec {
        name: "define_model_option",
        help: tr_const!("Adds a project option or changes its description and condition"),
        params: &[
            param("name", Kind::Str, tr_const!("Option name")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("condition", Kind::Str, tr_const!("Configurator condition, e.g. HEATER=yes (empty: switched by hand)")),
        ],
        run: define_model_option,
    },
    CtxSpec {
        name: "remove_model_option",
        help: tr_const!("Removes a project option; its content stays in the project"),
        params: &[param("name", Kind::Str, tr_const!("Option name"))],
        run: remove_model_option,
    },
    CtxSpec {
        name: "assign_model_option",
        help: tr_const!("Makes pages or page items content of a project option"),
        params: &[
            param("name", Kind::Str, tr_const!("Option name")),
            optional("ids", Kind::Ids, tr_const!("Ids of page items")),
            optional("pages", Kind::Str, tr_const!("Page names, separated by ','")),
        ],
        run: assign_model_option,
    },
    CtxSpec {
        name: "unassign_model_option",
        help: tr_const!("Takes pages or page items out of their project option (hidden content is shown again)"),
        params: &[optional("ids", Kind::Ids, tr_const!("Ids of page items")), optional("pages", Kind::Str, tr_const!("Page names, separated by ','"))],
        run: unassign_model_option,
    },
    CtxSpec {
        name: "set_model_option",
        help: tr_const!("Activates (shows) or deactivates (hides) the content of a project option"),
        params: &[param("name", Kind::Str, tr_const!("Option name")), param("active", Kind::Bool, tr_const!("Show the content"))],
        run: set_model_option,
    },
    CtxSpec {
        name: "set_accept_properties_from_macros",
        help: tr_const!("Sets whether macros bring their property definitions along when inserted (ask, always or never; ask counts as always here)"),
        params: &[optional("value", Kind::Str, tr_const!("ask, always or never; empty: only report the setting"))],
        run: set_accept_properties_from_macros,
    },
    CtxSpec {
        name: "compress_project",
        help: tr_const!("Removes what the project no longer uses: parts nothing names, unused structure identifiers, translations, property arrangements and unknown property values; what a revision shows stays. Only lists them unless dry_run is false"),
        params: &[
            optional("dry_run", Kind::Bool, tr_const!("Only list what would be removed (default: true)")),
            optional("parts", Kind::Bool, tr_const!("Parts nothing in the project names (default: true)")),
            optional("structure", Kind::Bool, tr_const!("Structure identifiers and page codes nothing uses (default: true)")),
            optional("translations", Kind::Bool, tr_const!("Dictionary entries of texts that are gone (default: true)")),
            optional("schemes", Kind::Bool, tr_const!("Property arrangements nothing uses (default: true)")),
            optional("unknown", Kind::Bool, tr_const!("Property values no definition explains, also those of a newer version and of removed properties (default: true)")),
        ],
        run: compress_project,
    },
    CtxSpec {
        name: "remove_resolved_state",
        help: tr_const!("Drops the accepted check messages that no finding of the built-in checks matches any more"),
        params: &[],
        run: remove_resolved_state,
    },
    CtxSpec {
        name: "apply_model_options",
        help: tr_const!("Switches the project options with a condition by the configurator options"),
        params: &[],
        run: apply_model_options,
    },
];

fn severity(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn share_link(prj: &Project, a: &Args) -> Result<Value, String> {
    let editor = a.str("editor").filter(|e| !e.trim().is_empty()).unwrap_or(openecraft_core::share::PUBLIC_EDITOR);
    let link = openecraft_core::share::link(editor.trim(), prj);
    Ok(json!({ "link": link, "characters": link.len(), "long": link.len() > openecraft_core::share::LONG }))
}

fn check_project_data(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let repaired = if a.flag("repair") { verify::repair(prj) } else { Vec::new() };
        let v = verify::verify_with(prj, &openecraft_analysis::checked_analysis(prj));
        Ok(verification_json(prj, &v, repaired))
    })
}

/// The data check of `check_project_data` alone (ids, references, options, subprojects;
/// not the other checks), read only, in its answer: what opening a project folder that
/// changed since this app wrote it (a merge, a pull) reports, in the editor too.
pub fn data_check(prj: &Project) -> Value {
    verification_json(prj, &verify::verify_data(prj), Vec::new())
}

fn verification_json(prj: &Project, v: &verify::Verification, repaired: Vec<String>) -> Value {
    let findings: Vec<Value> = v
        .findings
        .iter()
        .map(|f| json!({ "severity": severity(f.severity), "message": f.message, "page": f.target.map(|t| prj.pages[t.0].name.clone()), "id": f.target.map(|t| t.1).filter(|id| *id != 0), "repairable": f.repairable }))
        .collect();
    json!({ "passed": v.passed(), "findings": findings, "check_errors": v.check_errors, "check_warnings": v.check_warnings, "repaired": repaired })
}

fn renumber_working_copy(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let side = |name: &str| a.value(name).filter(|v| !v.is_null());
    let theirs = side("theirs").ok_or_else(|| tr_fmt!("Missing parameter: {}", "theirs"))?;
    let counters: std::collections::BTreeMap<u16, u64> = match side("counters") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Invalid value for {}: {}", "counters", e))?,
        None => Default::default(),
    };
    let project = a.str("project").filter(|p| !p.is_empty());
    ctx.edit(|prj| {
        Ok(match openecraft_core::working_copy::resolve_here(prj, theirs, side("base"), a.req("computer"), project, &counters)? {
            Some(r) => {
                let ids: Vec<Value> = r.ids.iter().map(|(old, new)| json!({ "from": openecraft_core::storage::id_key(*old), "to": openecraft_core::storage::id_key(*new) })).collect();
                let props: Vec<Value> = r.props.iter().map(|(old, new)| json!({ "from": old, "to": new })).collect();
                json!({ "clash": true, "from": r.from, "to": r.to, "renumbered": r.ids.len(), "ids": ids, "properties": props })
            }
            None => json!({ "clash": false }),
        })
    })
}

fn list_subprojects(prj: &Project, _: &Args) -> Result<Value, String> {
    let page_names = |ids: &[u64]| -> Vec<String> { ids.iter().filter_map(|id| prj.pages.iter().find(|p| p.id == *id)).map(|p| p.name.clone()).collect() };
    let children: Vec<Value> = prj
        .subprojects
        .children
        .iter()
        .map(|c| json!({ "name": c.name, "description": c.description, "pages": page_names(&c.pages), "out": c.out, "exported": c.exported, "inserted": c.inserted }))
        .collect();
    let parent = prj.subprojects.parent.as_ref().map(|p| json!({ "project": p.project, "name": p.name, "exported": p.exported }));
    Ok(json!({ "subprojects": children, "parent": parent }))
}

pub fn page_list(a: &Args) -> Vec<String> {
    a.str("pages").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn discard_subproject(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        subproject::discard(prj, a.req("name"))?;
        list_subprojects(prj, a)
    })
}

fn options_json(prj: &Project) -> Value {
    json!(prj
        .model_options
        .options
        .iter()
        .map(|o| json!({ "name": o.name, "description": o.description, "condition": o.condition, "active": o.active, "members": o.members.len(), "pages": options::page_count(prj, o) }))
        .collect::<Vec<_>>())
}

fn list_model_options(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(options_json(prj))
}

fn define_model_option(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let old = prj.model_options.get(a.req("name"));
        let description = a.str("description").map(String::from).or_else(|| old.map(|o| o.description.clone())).unwrap_or_default();
        let condition = a.str("condition").map(String::from).or_else(|| old.map(|o| o.condition.clone())).unwrap_or_default();
        options::define(prj, a.req("name"), &description, &condition)?;
        Ok(options_json(prj))
    })
}

fn remove_model_option(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        options::remove(prj, a.req("name"))?;
        Ok(options_json(prj))
    })
}

/// Item ids and the ids of the named pages.
fn targets(prj: &Project, a: &Args) -> Result<Vec<u64>, String> {
    let mut ids = a.ids("ids");
    for n in page_list(a) {
        ids.push(openecraft_core::structure::find_page(prj, &n)?.map(|i| prj.pages[i].id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page {}", n)))?);
    }
    if ids.is_empty() {
        return Err(tr("Pass ids or pages").into());
    }
    Ok(ids)
}

fn assign_model_option(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ids = targets(prj, a)?;
        let skipped = options::regions_among(prj, &ids).len();
        let n = options::assign(prj, a.req("name"), &ids)?;
        let mut v = json!({ "assigned": n, "options": options_json(prj) });
        if let Some(note) = options::regions_left_out(skipped) {
            v["skipped_regions"] = json!(skipped);
            v["note"] = json!(note);
        }
        Ok(v)
    })
}

fn unassign_model_option(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let mut ids = a.ids("ids");
        // Pages of inactive options are not in the page list: look them up in the parked content.
        for n in page_list(a) {
            let parked = prj.model_options.options.iter().flat_map(|o| &o.parked).find_map(|p| match &p.item {
                options::Item::Page(pg) if pg.name == n || openecraft_core::structure::page_full_name(pg) == n => Some(pg.id),
                _ => None,
            });
            ids.push(openecraft_core::structure::find_page(prj, &n)?.map(|i| prj.pages[i].id).or(parked).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page {}", n)))?);
        }
        if ids.is_empty() {
            return Err(tr("Pass ids or pages").into());
        }
        let n = options::unassign(prj, &ids);
        Ok(json!({ "unassigned": n, "options": options_json(prj) }))
    })
}

fn set_model_option(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let moved = options::set_active(prj, a.req("name"), a.flag("active"))?;
        Ok(json!({ "moved": moved, "options": options_json(prj) }))
    })
}

fn set_accept_properties_from_macros(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        if let Some(v) = a.str("value").filter(|v| !v.trim().is_empty()) {
            prj.accept_properties_from_macros = openecraft_core::properties::AcceptProperties::from_key(v).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting {}: use ask, always or never", v)))?;
        }
        Ok(json!({ "accept_properties_from_macros": prj.accept_properties_from_macros.key() }))
    })
}

fn apply_model_options(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let switched = options::apply_conditions(prj)?;
        let switched: Vec<Value> = switched.into_iter().map(|(name, active)| json!({ "name": name, "active": active })).collect();
        Ok(json!({ "switched": switched, "options": options_json(prj) }))
    })
}

fn compress_project(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let on = |name: &str| a.value(name).and_then(Value::as_bool).unwrap_or(true);
    let opts = maintenance::Opts { parts: on("parts"), structure: on("structure"), translations: on("translations"), schemes: on("schemes"), unknown: on("unknown") };
    let dry_run = on("dry_run");
    let p = if dry_run { maintenance::plan(ctx.project(), &opts) } else { ctx.beside_pages().edit(|prj| Ok(maintenance::compress(prj, &opts)))? };
    let items = |i: &maintenance::Items| json!({ "parts": i.parts, "structure": i.structure, "translations": i.translations, "schemes": i.schemes });
    Ok(json!({ "dry_run": dry_run, "removed": items(&p.remove), "unknown_values": p.unknown, "kept_for_revisions": items(&p.kept) }))
}

fn remove_resolved_state(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    let prj = ctx.project();
    let ran: Vec<String> = openecraft_analysis::checks::builtin().into_iter().map(|c| c.name).filter(|n| openecraft_core::checks::is_enabled(prj, n)).collect();
    let ids = maintenance::resolved_state(prj, &openecraft_analysis::checked_analysis(prj).issues, &ran);
    if !ids.is_empty() {
        ctx.beside_pages().edit(|prj| Ok(maintenance::remove_resolved_state(prj, &ids)))?;
    }
    Ok(json!({ "removed": ids, "accepted": ctx.project().check_settings.accepted.len() }))
}

#[cfg(test)]
mod tests;
