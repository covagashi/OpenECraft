//! Integration commands: exchange with ERP, PDM, PLM, ECAD, MCAD, procurement and wiring
//! machines through the connectors of the integration layer, with profiles (column
//! mapping), a preview of imported changes and conflict detection; boards and symbols
//! of KiCad.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::engine::TypedOp;
use openecraft_integration::integration::{self, Profile, Unplaced};
use openecraft_kicad::kicad;
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct Integration;

impl Plugin for Integration {
    fn info(&self) -> Info {
        info("integration", tr_const!("Integration"), tr_const!("Integration profiles and status"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "import_kicad_board",
        help: tr_const!("Adds a board designed in KiCad as a device: a device box on a new schematic page with a connection point for every pin of its connectors (J1.1), named with the nets of the board, and a part for it"),
        params: &[
            param("netlist", Kind::Str, tr_const!("KiCad netlist of the board: the content of its .net export")),
            optional("pcb", Kind::Str, tr_const!("KiCad board: the content of its .kicad_pcb, whose outline gives the size of the part")),
            optional("tag", Kind::Str, tr_const!("Device tag of the board (default: the next free one)")),
            optional("connectors", Kind::Str, tr_const!("References (J1) or reference prefixes (J) of the components whose pins become connection points, separated by commas (default: the connectors)")),
            optional("after", Kind::Str, tr_const!("Insert after this page (default: at the end)")),
        ],
        run: |c, a| c.edit(|prj| import_kicad_board(prj, a)),
    },
    CtxSpec {
        name: "import_kicad_symbols",
        help: tr_const!("Adds the symbols of a KiCad symbol library to the symbols of the project; symbols read before are replaced"),
        params: &[
            param("symbols", Kind::Str, tr_const!("KiCad symbol library: the content of a .kicad_sym")),
            optional("library", Kind::Str, tr_const!("Library the symbols are listed under (default: KiCad)")),
        ],
        run: |c, a| c.edit(|prj| import_kicad_symbols(prj, a)),
    },
    CtxSpec {
        name: "integration_status",
        help: tr_const!("Shows the data of the other systems stored in the project (part links, documents) and the exchange log"),
        params: &[],
        run: |c, a| status(c.project(), a),
    },
    CtxSpec {
        name: "set_integration_profile",
        help: tr_const!("Adds, replaces or removes a profile: a connector with the column names the other system uses"),
        params: &[
            param("name", Kind::Str, tr_const!("Profile name, e.g. SAP")),
            optional("connector", Kind::Str, tr_const!("Connector id (required unless removing)")),
            optional("mapping", Kind::Object, tr_const!("Column mapping {field code: column name}")),
            optional("remove", Kind::Bool, tr_const!("Remove the profile")),
        ],
        run: set_profile,
    },
    CtxSpec {
        name: "list_foreign_keys",
        help: tr_const!("Lists the IDs other systems gave the objects of the project (foreign keys), by system"),
        params: &[
            optional("system", Kind::Str, tr_const!("Only the keys of this system, e.g. eplan")),
            optional("object", Kind::Int, tr_const!("Only the keys of this object (hidden id)")),
        ],
        run: list_foreign_keys,
    },
    CtxSpec {
        name: "set_foreign_key",
        help: tr_const!("Gives an object the ID another system knows it by (foreign key); a key of that system the object had before is replaced"),
        params: &[
            param("system", Kind::Str, tr_const!("Name of the other system, e.g. eplan")),
            param("foreign", Kind::Str, tr_const!("ID of the object in the other system")),
            param("object", Kind::Int, tr_const!("Hidden id of the object")),
        ],
        run: set_foreign_key,
    },
    CtxSpec {
        name: "remove_foreign_key",
        help: tr_const!("Removes the ID another system knows an object by (foreign key)"),
        params: &[param("system", Kind::Str, tr_const!("Name of the other system, e.g. eplan")), param("foreign", Kind::Str, tr_const!("ID of the object in the other system"))],
        run: remove_foreign_key,
    },
    CtxSpec {
        name: "list_import_schemes",
        help: tr_const!("Lists the import schemes of the project: how the columns of a file of another system become devices (import_into scheme)"),
        params: &[],
        run: |c, _| Ok(json!({ "schemes": c.project().integration.import_schemes })),
    },
    CtxSpec {
        name: "set_import_scheme",
        help: tr_const!("Adds an import scheme to the project, or replaces the one of its name: the columns of the device tag, the ID and the fields, each with a conversion, and what happens to a device of the system the file no longer names"),
        params: &[param(
            "scheme",
            Kind::Object,
            tr_const!("The scheme as JSON: name, system, key and id (each column and convert), fields (each field description or part, column and convert), missing (leave, mark or delete); conversion steps separated by |: trim, upper, lower, prefix:text, suffix:text, strip:text, replace:old=new"),
        )],
        run: set_import_scheme,
    },
    CtxSpec {
        name: "remove_import_scheme",
        help: tr_const!("Removes an import scheme from the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the import scheme"))],
        run: |c, a| {
            let name = a.req("name").to_string();
            c.edit(|prj| if openecraft_core::interchange::remove_scheme(prj, &name) { Ok(json!({ "removed": name })) } else { Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No import scheme named {}", name))) })
        },
    },
    CtxSpec {
        name: "list_export_profiles",
        help: tr_const!("Lists the export profiles of the project: an export with its language, parameters and the characters its target accepts (export profile)"),
        params: &[],
        run: |c, _| Ok(json!({ "profiles": c.project().integration.export_profiles })),
    },
    CtxSpec {
        name: "set_export_profile",
        help: tr_const!("Adds an export profile to the project, or replaces the one of its name"),
        params: &[param(
            "profile",
            Kind::Object,
            tr_const!("The profile as JSON: name, exporter (list_exports), language, options (parameter names and values as text), charset (extra, replacement, unicode, max_len, no_leading_digit, collapse)"),
        )],
        run: set_export_profile,
    },
    CtxSpec {
        name: "remove_export_profile",
        help: tr_const!("Removes an export profile from the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the export profile"))],
        run: |c, a| {
            let name = a.req("name").to_string();
            c.edit(|prj| if openecraft_core::interchange::remove_profile(prj, &name) { Ok(json!({ "removed": name })) } else { Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No export profile named {}", name))) })
        },
    },
];

fn set_export_profile(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let value = a.value("profile").cloned().unwrap_or_default();
    let profile: openecraft_core::model::integration::ExportProfile = serde_json::from_value(value).map_err(|e| tr_fmt!("Parameter {} has the wrong type", format!("profile: {e}")))?;
    let name = profile.name.trim().to_string();
    ctx.edit(|prj| openecraft_core::interchange::put_profile(prj, profile).map(|()| json!({ "profile": name, "profiles": prj.integration.export_profiles.len() })))
}

fn set_import_scheme(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let value = a.value("scheme").cloned().unwrap_or_default();
    let scheme: openecraft_core::model::integration::ImportScheme = serde_json::from_value(value).map_err(|e| tr_fmt!("Parameter {} has the wrong type", format!("scheme: {e}")))?;
    let name = scheme.name.clone();
    ctx.edit(|prj| openecraft_core::interchange::put_scheme(prj, scheme).map(|()| json!({ "scheme": name, "schemes": prj.integration.import_schemes.len() })))
}

pub fn connector(a: &Args) -> Result<&'static integration::Connector, String> {
    let id = a.req("connector");
    integration::connector(id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown connector: {}", id)))
}

pub fn mapping(a: &Args) -> BTreeMap<String, String> {
    a.value("mapping").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}

fn set_profile(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        let profiles = &mut prj.integration.profiles;
        if a.flag("remove") {
            let before = profiles.len();
            profiles.retain(|p| p.name != name);
            return Ok(json!({ "removed": before - profiles.len() }));
        }
        let id = a.str("connector").ok_or_else(|| tr_fmt!("Missing parameter: {}", "connector"))?;
        integration::connector(id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown connector: {}", id)))?;
        let map = mapping(a);
        if let Some(bad) = map.keys().find(|k| integration::Field::from_code(k).is_none()) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown field: {}", bad)));
        }
        let p = Profile { name: name.clone(), connector: id.to_string(), mapping: map };
        match profiles.iter_mut().find(|p| p.name == name) {
            Some(old) => *old = p,
            None => profiles.push(p),
        }
        Ok(json!({ "profiles": profiles.len() }))
    })
}

fn list_foreign_keys(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let object = a.int("object").map(|i| i as u64);
    let keys: Vec<Value> = ctx
        .project()
        .foreign_keys
        .iter()
        .filter(|k| a.str("system").is_none_or(|s| s == k.system) && object.is_none_or(|o| o == k.object))
        .map(|k| json!({ "system": k.system, "foreign": k.foreign, "object": k.object }))
        .collect();
    Ok(json!({ "keys": keys }))
}

/// The system and foreign ID of a command, trimmed and not empty.
fn key_args(a: &Args) -> Result<(String, String), String> {
    let (system, foreign) = (a.req("system").trim(), a.req("foreign").trim());
    if system.is_empty() || foreign.is_empty() {
        return Err(tr_fmt!("Missing parameter: {}", if system.is_empty() { "system" } else { "foreign" }));
    }
    Ok((system.to_string(), foreign.to_string()))
}

fn set_foreign_key(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let (system, foreign) = key_args(a)?;
    let object = a.int("object").filter(|i| *i > 0).map(|i| i as u64).ok_or_else(|| tr_fmt!("Missing parameter: {}", "object"))?;
    let keys = &ctx.project().foreign_keys;
    let (now, old) = (keys.object(&system, &foreign), keys.foreign(&system, object).map(str::to_string));
    if now == Some(object) {
        return Ok(json!({ "changed": false }));
    }
    if !ctx.project().object_ids().contains(&object) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No object has the id {}", object)));
    }
    let op = |foreign: &str, before, after| TypedOp::ForeignKey { system: system.clone(), foreign: foreign.to_string(), before, after };
    if let Some(old) = &old {
        ctx.apply(op(old, Some(object), None))?;
    }
    ctx.apply(op(&foreign, now, Some(object)))?;
    Ok(json!({ "changed": true, "replaced": old, "moved_from": now }))
}

fn remove_foreign_key(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let (system, foreign) = key_args(a)?;
    let Some(object) = ctx.project().foreign_keys.object(&system, &foreign) else {
        return Ok(json!({ "removed": false }));
    };
    ctx.apply(TypedOp::ForeignKey { system, foreign, before: Some(object), after: None })?;
    Ok(json!({ "removed": true, "object": object }))
}

fn status(prj: &Project, _: &Args) -> Result<Value, String> {
    let i = &prj.integration;
    // In page order with the id (full names of pages may be the same); links of older
    // files by page name that belong to no page stay apart.
    let documents: Vec<Value> = prj
        .pages
        .iter()
        .zip(i.links_of_pages(&prj.pages))
        .filter_map(|(p, d)| d.map(|d| json!({"page": openecraft_core::structure::page_full_name(p), "page_id": p.id, "number": d.number, "revision": d.revision, "state": d.state})))
        .collect();
    let unplaced: Vec<Value> = i
        .unplaced_links(&prj.pages)
        .into_iter()
        .map(|(name, d, why)| {
            let reason = match why {
                Unplaced::NoPage => "no_page",
                Unplaced::SeveralPages => "several_pages",
                Unplaced::Replaced => "replaced",
            };
            json!({"name": name, "reason": reason, "number": d.number, "revision": d.revision, "state": d.state})
        })
        .collect();
    Ok(json!({
        "items": i.items,
        "documents": documents,
        "unplaced_documents": unplaced,
        "project": i.project,
        "profiles": i.profiles,
        "log": i.log,
    }))
}

pub fn import_kicad_board(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let netlist = kicad::net::read(a.req("netlist"))?;
    let outline = a.str("pcb").filter(|t| !t.trim().is_empty()).map(kicad::board::outline).transpose()?;
    let after = match a.str("after") {
        Some(name) => super::common::page_index(prj, name)?,
        None => prj.pages.len().saturating_sub(1),
    };
    let opts = kicad::board::Options { tag: a.str("tag").unwrap_or_default().to_string(), connectors: a.str("connectors").unwrap_or_default().to_string(), after, outline };
    let r = kicad::board::import(prj, &netlist, &opts)?;
    let pages: Vec<&str> = prj.pages[r.page..r.page + r.pages].iter().map(|p| p.name.as_str()).collect();
    Ok(json!({ "tag": r.tag, "pages": pages, "connectors": r.connectors, "connection_points": r.points, "part": r.part }))
}

pub fn import_kicad_symbols(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let kicad::sym::Imported { symbols, mut lost, scale } = kicad::sym::read(a.req("symbols"), a.str("library").unwrap_or_default())?;
    let keys: Vec<String> = symbols.iter().map(|u| u.key.clone()).collect();
    // What the symbol editor would report: a symbol with a problem needs a look there;
    // and what the symbol does not keep of the one of KiCad (a dotted line).
    let problems: Vec<Value> = symbols
        .iter()
        .map(|u| (u, [openecraft_core::symlib::problems(u), lost.remove(&u.key).unwrap_or_default()].concat()))
        .filter(|(_, p)| !p.is_empty())
        .map(|(u, p)| json!({ "key": u.key, "problems": p }))
        .collect();
    let (added, replaced) = openecraft_core::symlib::merge(&mut prj.symbols, openecraft_core::symlib::SymbolLibrary { symbols });
    // Millimetres here for a millimetre of the library: pins on KiCad's 1.27 mm grid land on the 4 mm grid.
    let scale = (f64::from(scale) * 1e4).round() / 1e4;
    Ok(json!({ "added": added, "replaced": replaced, "keys": keys, "problems": problems, "scale": scale }))
}

#[cfg(test)]
mod tests;
