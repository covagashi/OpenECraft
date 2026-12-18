//! Configurator tools: options, rules, macro library files (saving, listing and removing
//! macros) and generating pages from them.

use super::{common, edit_copy, optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_core::config::{self};
use openecraft_core::preplanning;
use openecraft_core::macros::{self, Macro, MacroKind, MacroLibrary, FIRST_VARIANT};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use std::collections::BTreeSet;
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "generate_pages",
        help: tr_const!("Replaces the pages generated before by the page macros of the rules whose condition holds"),
        params: &[param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)"))],
        needs_project: true,
        run: generate_pages,
    },
    Tool {
        name: "export_settings",
        help: tr_const!("Writes the settings of the project (wire numbering, potentials, wire defaults and colours, marking, hose defaults, cross references, check scheme) to a file"),
        params: &[param("path", Kind::Str, tr_const!("Output file (JSON)"))],
        needs_project: true,
        run: export_settings,
    },
    Tool {
        name: "import_settings",
        help: tr_const!("Takes the settings a settings scheme file carries"),
        params: &[param("path", Kind::Str, tr_const!("Settings scheme file (JSON)"))],
        needs_project: true,
        run: import_settings,
    },
    Tool {
        name: "set_setting_level",
        help: tr_const!("Sets a setting for every project on this computer: in the settings file of the user, the workstation or the company (OPENECRAFT_COMPANY_SETTINGS); a project's own value wins, except for settings of this computer"),
        params: &[
            param("key", Kind::Str, tr_const!("Key of the setting, e.g. project.warn_moved or warn_moved")),
            param("value", Kind::Str, tr_const!("The value; empty removes the value of the level")),
            param("level", Kind::Str, tr_const!("user, workstation or company")),
        ],
        needs_project: false,
        run: set_setting_level,
    },
    Tool {
        name: "import_plot_styles",
        help: tr_const!("Takes a plot style table (AutoCAD .ctb or .stb) for the PDF, SVG and HTML output of the project"),
        params: &[param("path", Kind::Str, tr_const!("Plot style table file (CTB or STB)"))],
        needs_project: true,
        run: import_plot_styles,
    },
    Tool {
        name: "export_check_scheme",
        help: tr_const!("Writes the check scheme of the project (checks switched off, message levels) to a file"),
        params: &[param("path", Kind::Str, tr_const!("Output file (JSON)"))],
        needs_project: true,
        run: export_check_scheme,
    },
    Tool {
        name: "import_check_scheme",
        help: tr_const!("Takes the checks switched off and the message levels of a check scheme file into a check scheme of the project, which the project then uses"),
        params: &[param("path", Kind::Str, tr_const!("Check scheme file (JSON)")), optional("name", Kind::Str, tr_const!("Name of the check scheme (default: the one the project uses)"))],
        needs_project: true,
        run: import_check_scheme,
    },
    Tool {
        name: "update_macro_boxes",
        help: tr_const!("Replaces the content of the macro boxes whose macro changed in a macro library file"),
        params: &[param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)"))],
        needs_project: true,
        run: update_macro_boxes,
    },
    Tool {
        name: "save_macro",
        help: tr_const!("Saves items of a page (window macro) or the whole page (page macro) with the project data they use as a macro or a variant of one in a macro library file"),
        params: &[
            param("macros", Kind::Str, tr_const!("Macro library file (JSON; created if missing)")),
            param("page", Kind::Str, tr_const!("Page name as shown by list_pages")),
            optional("ids", Kind::Ids, tr_const!("Item ids (default: the whole page as a page macro)")),
            param("name", Kind::Str, tr_const!("Macro name")),
            optional("variant", Kind::Str, tr_const!("Variant (default A): another variant of a macro of this name")),
            optional("category", Kind::Str, tr_const!("Category; \" / \" separates its levels, e.g. Motors / Star-delta")),
            optional("description", Kind::Str, tr_const!("Description (page macros: default the page description)")),
        ],
        needs_project: true,
        run: save_macro,
    },
    Tool {
        name: "list_macros",
        help: tr_const!("Lists the macros of a macro library file with their item number, kind, variants and placeholders"),
        params: &[param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)"))],
        needs_project: false,
        run: list_macros,
    },
    Tool {
        name: "delete_macro",
        help: tr_const!("Removes a macro, or one of its further variants, from a macro library file"),
        params: &[
            param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)")),
            param("name", Kind::Str, tr_const!("Macro name")),
            optional("variant", Kind::Str, tr_const!("Only this further variant (default: the whole macro)")),
        ],
        needs_project: false,
        run: delete_macro,
    },
    Tool {
        name: "insert_library_macro",
        help: tr_const!("Inserts a macro of a macro library file: a window macro on a page as a macro box, a page macro as a new page after it"),
        params: &[
            param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)")),
            param("page", Kind::Str, tr_const!("Page name as shown by list_pages")),
            optional("name", Kind::Str, tr_const!("Macro of the library (default: its only macro)")),
            optional("variant", Kind::Str, tr_const!("Variant of the macro (default: its first)")),
            optional("values", Kind::Object, tr_const!("Macro placeholder values by name")),
            optional("x", Kind::Num, tr_const!("X position in mm (window macros)")),
            optional("y", Kind::Num, tr_const!("Y position in mm, downwards (window macros)")),
        ],
        needs_project: true,
        run: insert_library_macro,
    },
    Tool {
        name: "import_preplanning",
        help: tr_const!("Imports pre-planning segments and planned devices from CSV or Excel (columns Segment, Tag, Kind, Description, Power (kW), Voltage, Part, Macro)"),
        params: &[param("path", Kind::Str, tr_const!("CSV or Excel file"))],
        needs_project: true,
        run: import_preplanning,
    },
    Tool {
        name: "generate_preplanning_pages",
        help: tr_const!("Generates a schematic page per planned device that has a page macro and is not in the schematic yet"),
        params: &[
            param("macros", Kind::Str, tr_const!("Macro library file (JSON, exported by the editor)")),
            optional("segment", Kind::Str, tr_const!("Segment path (default: all segments)")),
        ],
        needs_project: true,
        run: generate_preplanning_pages,
    },
];

fn export_settings(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    std::fs::write(path, openecraft_core::settings_scheme::export(s.project()?)).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))?;
    Ok(json!({ "path": path }))
}

fn set_setting_level(s: &mut Session, a: &Args) -> Result<Value, String> {
    let level = openecraft_core::settings::SettingLevel::parse(a.req("level"))?;
    let path = openecraft_client::places::set_setting_level(level, a.req("key"), a.req("value"))?;
    s.follow_undo_steps();
    s.follow_author();
    Ok(json!({ "level": level.key(), "path": path.display().to_string() }))
}

fn import_settings(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let taken = edit_copy(s, "import_settings", |prj| openecraft_core::settings_scheme::apply(prj, &text))?;
    Ok(json!({ "taken": taken }))
}

fn import_plot_styles(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let table = openecraft_core::plotstyle::parse(&bytes)?;
    let styles = table.styles.len();
    let color_dependent = table.color_dependent;
    s.project()?.refuse_shadowed("plot_style_table", openecraft_core::model::standards::ONE)?;
    edit_copy(s, "import_plot_styles", |prj| {
        prj.plot_table = Some(table);
        Ok(())
    })?;
    Ok(json!({ "styles": styles, "color_dependent": color_dependent }))
}

fn export_check_scheme(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    std::fs::write(path, openecraft_core::checks::scheme_json(s.project()?)).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))?;
    Ok(json!({ "path": path }))
}

fn import_check_scheme(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let name = a.str("name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    edit_copy(s, "import_check_scheme", |prj| {
        match &name {
            Some(name) => openecraft_core::checks::import_scheme(prj, name, &text)?,
            None => openecraft_core::checks::apply_scheme(prj, &text)?,
        }
        let cs = &prj.check_settings;
        Ok(json!({ "scheme": cs.scheme, "disabled": cs.disabled_checks(), "levels": cs.message_levels().len() }))
    })
}

fn update_macro_boxes(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let lib = read_library(path)?;
    let r = edit_copy(s, "update_macro_boxes", |prj| Ok(openecraft_core::macro_boxes::update(prj, &lib)))?;
    Ok(json!({ "updated": r.updated, "locked": r.locked, "macros_not_found": r.missing }))
}

fn read_library(path: &str) -> Result<MacroLibrary, String> {
    let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    MacroLibrary::from_json(&text).map_err(|e| tr_fmt!("Not a macro file: {}", e))
}

fn write_library(path: &str, lib: &MacroLibrary) -> Result<(), String> {
    let json = serde_json::to_string_pretty(lib).unwrap_or_default();
    std::fs::write(path, json).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))
}

fn kind_name(m: &Macro) -> &'static str {
    if m.kind == MacroKind::Page { "page" } else { "window" }
}

fn save_macro(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let mut lib = if std::path::Path::new(path).exists() { read_library(path)? } else { MacroLibrary::default() };
    let name = a.req("name").trim();
    if name.is_empty() {
        return Err(tr("The macro needs a name").into());
    }
    let prj = s.project()?;
    let i = common::page_index(prj, a.req("page"))?;
    let ids: BTreeSet<u64> = a.ids("ids").into_iter().collect();
    let mut m = macros::capture(prj, i, (!ids.is_empty()).then_some(&ids), name)?;
    m.category = a.str("category").unwrap_or_default().trim().to_string();
    if let Some(d) = a.str("description") {
        m.description = d.to_string();
    }
    if let Some(old) = lib.get(name).filter(|old| old.kind != m.kind) {
        return Err(if old.kind == MacroKind::Page { tr_fmt!("Macro {} is a page macro", name) } else { tr_fmt!("Macro {} is a window macro", name) });
    }
    let variant = a.str("variant").unwrap_or_default().trim().to_string();
    let (kind, placeholders) = (kind_name(&m), m.placeholders());
    let existed = lib.get(name).is_some();
    let replaced = lib.upsert_variant(m, &variant);
    write_library(path, &lib)?;
    let variant = if variant.is_empty() { FIRST_VARIANT.to_string() } else { variant };
    Ok(json!({ "macro": name, "variant": variant, "kind": kind, "new_macro": !existed, "replaced": replaced, "placeholders": placeholders }))
}

fn list_macros(_: &mut Session, a: &Args) -> Result<Value, String> {
    let lib = read_library(a.req("macros"))?;
    let list: Vec<Value> = lib
        .macros
        .iter()
        .map(|m| {
            json!({
                "name": m.name,
                "category": m.category,
                "number": openecraft_core::item_numbers::macro_number(&m.category, &m.name).map(|n| n.to_string()),
                "description": m.description,
                "kind": kind_name(m),
                "variants": m.variant_names(),
                "placeholders": m.placeholders(),
                "value_sets": m.value_sets.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
                "symbols": m.clip.symbols.len(),
                "wires": m.clip.wires.len(),
            })
        })
        .collect();
    Ok(json!({ "macros": list }))
}

fn delete_macro(_: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let mut lib = read_library(path)?;
    let name = a.req("name");
    lib.remove(name, a.str("variant").unwrap_or_default())?;
    write_library(path, &lib)?;
    Ok(json!({ "deleted": name, "variant": a.str("variant").map(str::trim).filter(|v| !v.is_empty()), "macros": lib.macros.len() }))
}

/// The macro by the library file: the command `insert_macro` takes its content.
fn insert_library_macro(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let mut args = a.0.clone();
    args.remove("macros");
    args.insert("macro".into(), json!(text));
    edit_copy(s, "insert_library_macro", |prj| openecraft_api::builtin::drawing::insert_macro(prj, &Args(&args)))
}

fn import_preplanning(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let rows = if bytes.starts_with(b"PK") {
        openecraft_core::xlsx::read(&bytes)?.into_iter().next().map(|(_, rows)| rows).unwrap_or_default()
    } else {
        openecraft_core::xlsx::rows_of_csv(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}'))
    };
    let (segments, added, updated) = edit_copy(s, "import_preplanning", |prj| preplanning::import_rows(prj, &rows))?;
    Ok(json!({ "segments_created": segments, "devices_added": added, "devices_updated": updated }))
}

fn generate_preplanning_pages(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let lib = read_library(path)?;
    edit_copy(s, "generate_preplanning_pages", |prj| {
        let roots: Vec<u64> = match a.str("segment") {
            Some(p) => {
                let want = p.trim().trim_matches('/');
                vec![prj.preplanning.segments.iter().map(|x| x.id).find(|id| preplanning::path(prj, *id) == want).ok_or_else(|| tr_fmt!("No segment {}", p))?]
            }
            None => prj.preplanning.segments.iter().filter(|x| x.parent == 0).map(|x| x.id).collect(),
        };
        let (mut pages, mut missing) = (Vec::new(), Vec::new());
        for r in roots {
            let (p, m) = preplanning::generate(prj, r, &lib);
            pages.extend(p);
            missing.extend(m.into_iter().filter(|x| !missing.contains(x)).collect::<Vec<_>>());
        }
        Ok(json!({ "pages": pages, "macros_not_found": missing }))
    })
}

fn generate_pages(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("macros");
    let lib = read_library(path)?;
    let g = edit_copy(s, "generate_pages", |prj| config::generate(prj, &lib))?;
    Ok(json!({ "removed": g.removed, "pages": g.pages }))
}

#[cfg(test)]
mod tests;
