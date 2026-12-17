//! Report block and scheme commands: report pages generated per strip, plug, cable or
//! device, named report forms (filter, sort order, grouping) and the output of report
//! pages into other projects.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::forms::ReportDef;
use openecraft_core::model::{Page, PageKind, Project};
use openecraft_core::report_blocks::{self, BlockLevel, ReportBlock};
use openecraft_core::structure::Aspect;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct ReportBlocks;

impl Plugin for ReportBlocks {
    fn info(&self) -> Info {
        info("report_blocks", tr_const!("Report blocks"), tr_const!("Report blocks and report schemes"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "set_report_page",
        help: tr_const!("Sets how a report page shows its rows: the groups (boards, strips …), hidden columns, the aspects of the device tags, the tree, the graphical form and its colours"),
        params: &[
            super::common::PAGE,
            optional("groups", Kind::Str, tr_const!("Only these groups of the first column (e.g. +UV1 or -X*, several separated by commas); empty: all")),
            optional("hidden_columns", Kind::Str, tr_const!("Columns not shown, comma separated (their headers); empty: all shown")),
            optional("tag_parts", Kind::Str, tr_const!("Aspects of the device tags shown, comma separated (assignment, function, installation, location, other, product or ==, =, ++, +, #, -); all: the full tags")),
            optional("tree", Kind::Bool, tr_const!("The report's tree (e.g. the devices below the residual current device they are fed from) instead of a plain table")),
            optional("graphic", Kind::Str, tr_const!("graphic, table or auto (as the report form says)")),
            optional("colors", Kind::Bool, tr_const!("The graphic draws the conductors in the colours of IEC 60445; without, black as printed")),
            optional("direct", Kind::Bool, tr_const!("Terminal diagram: only the devices wired directly to each terminal, with cable and core (the default); false: every device of its potential")),
            optional("jumper_numbers", Kind::Bool, tr_const!("Graphical terminal diagram: the numbers of the jumpers (shown by default)")),
            optional("per_group", Kind::Bool, tr_const!("Page of a report block: every group (board, strip …) on pages of its own, or all together")),
            optional("follow", Kind::Bool, tr_const!("Page of a report block: pages added and removed with the rows after every change")),
        ],
        run: |c, a| c.edit(|prj| set_report_page(prj, a)),
    },
    CtxSpec {
        name: "continue_report_page",
        help: tr_const!("Continues a report page on following pages added and removed with its rows (it becomes a report block that follows the project)"),
        params: &[
            super::common::PAGE,
            optional("per_group", Kind::Bool, tr_const!("Every group (board, strip …) on pages of its own")),
        ],
        run: |c, a| c.edit(|prj| continue_report_page(prj, a)),
    },
    CtxSpec {
        name: "list_report_blocks",
        help: tr_const!("Lists the report blocks with their report, scheme, groups and generated pages"),
        params: &[],
        run: |c, a| list_report_blocks(c.project(), a),
    },
    CtxSpec {
        name: "list_report_schemes",
        help: tr_const!("Lists the report schemes (named report forms) with their settings"),
        params: &[],
        run: |c, a| list_report_schemes(c.project(), a),
    },
    CtxSpec {
        name: "remove_report_block",
        help: tr_const!("Removes a report block; the pages it generated stay"),
        params: &[param("name", Kind::Str, tr_const!("Name of the block"))],
        run: remove_report_block,
    },
    CtxSpec {
        name: "list_report_tree",
        help: tr_const!("Lists the report blocks as a tree by structure level (function, then location) with their pages; fixed pages output from another project are marked frozen"),
        params: &[LEVEL_FUNCTION, LEVEL_LOCATION],
        run: |c, a| list_report_tree(c.project(), a),
    },
    CtxSpec {
        name: "update_report_level",
        help: tr_const!("Generates the pages of the report blocks at and below a structure level again; the other blocks and fixed pages stay as they are"),
        params: &[LEVEL_FUNCTION, LEVEL_LOCATION],
        run: |c, a| {
            let level = block_level(a);
            c.edit(|prj| update_report_level(prj, &level))
        },
    },
    CtxSpec {
        name: "delete_report_level",
        help: tr_const!("Deletes the report blocks at and below a structure level with the pages they generated; fixed pages output from another project stay"),
        params: &[LEVEL_FUNCTION, LEVEL_LOCATION],
        run: |c, a| {
            let level = block_level(a);
            c.edit(|prj| delete_report_level(prj, &level))
        },
    },
    CtxSpec {
        name: "move_report_column",
        help: tr_const!("Moves a shown column of a report form before another shown column; hidden columns stay hidden"),
        params: &[
            param("kind", Kind::Str, tr_const!("Built-in report, e.g. device_list")),
            optional("scheme", Kind::Str, tr_const!("Name of the report scheme (empty: the standard form of the report)")),
            param("column", Kind::Str, tr_const!("Column to move (its header)")),
            optional("before", Kind::Str, tr_const!("Column to put it before; without it: at the end")),
        ],
        run: move_report_column,
    },
    CtxSpec {
        name: "run_report_definition",
        help: tr_const!("Runs a report definition without storing it: the objects of one kind that a filter keeps, sorted, with a column per format"),
        params: &[param("definition", Kind::Str, tr_const!("The definition as JSON: root (page, device, function, cable, part, net, plc_channel, hose, tubing, pct_loop, marker, connection, terminal, plug_pin, connection_point or cable_core), filter, each, sorts (format, descending) and columns (header, format, width, optional, aggregate, tags, device_links), groups, total"))],
        run: |c, a| run_report_definition(c.project(), a),
    },
    CtxSpec {
        name: "define_report",
        help: tr_const!("Stores a report definition in the project, a report of its name beside the built-in ones; a definition of the same name is replaced"),
        params: &[param("definition", Kind::Str, tr_const!("The definition as JSON with its name (snake_case) and title: root (page, device, function, cable, part, net, plc_channel, hose, tubing, pct_loop, marker, connection, terminal, plug_pin, connection_point or cable_core), filter, each, sorts (format, descending) and columns (header, format, width, optional, aggregate, tags, device_links), groups, total, code (a step of list_report_steps)"))],
        run: define_report,
    },
    CtxSpec {
        name: "list_report_definitions",
        help: tr_const!("Lists the report definitions stored in the project"),
        params: &[],
        run: |c, _| Ok(json!(c.project().forms.report_defs)),
    },
    CtxSpec {
        name: "delete_report",
        help: tr_const!("Deletes a report definition of the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the report definition"))],
        run: delete_report,
    },
];

/// Stores a definition after running it once, so that one which does not parse or names an
/// unknown property is refused before it is kept.
fn define_report(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let def: ReportDef = serde_json::from_str(a.req("definition")).map_err(|e| tr_fmt!("Invalid report definition: {}", e))?;
    check_definition(ctx.project(), &def)?;
    ctx.edit(|prj| {
        let name = def.name.clone();
        store_definition(prj, &name, def.clone())?;
        Ok(json!({ "name": def.name, "definitions": prj.forms.report_defs.len() }))
    })
}

/// Whether `def` may be stored and runs on the project as it is.
fn check_definition(prj: &Project, def: &ReportDef) -> Result<(), String> {
    check_item(prj, def)?;
    openecraft_analysis::report_def::run_alone(prj, def).map(|_| ())
}

/// Whether `def` may be stored: a snake_case name that no built-in report has, formats that parse. Makes no rows: the
/// report designer asks on the thread of the window.
pub fn check_item(prj: &Project, def: &ReportDef) -> Result<(), String> {
    if !crate::is_snake_case(&def.name) {
        return Err(tr_fmt!("The name of a report definition must be snake_case: {}", def.name));
    }
    if openecraft_core::model::ReportId::new(&def.name).builtin().is_some() || is_fixed(&def.name) {
        return Err(tr_fmt!("{} is the name of a built-in report", def.name));
    }
    // Whether a plugin has the step is not known here: the report says so while none has it.
    if !def.code.is_empty() && !crate::is_snake_case(&def.code) {
        return Err(tr_fmt!("Unknown report step: {}", def.code));
    }
    openecraft_analysis::report_def::check(prj, def)
}

/// Stores a checked definition in the place of the one named `replacing` (`define_report`, the report designer):
/// that one renamed and changed, else a definition of the same name, else a new one at the end. Another
/// definition of the new name is refused, and so is renaming one that report blocks or pages use.
pub fn store_definition(prj: &mut Project, replacing: &str, def: ReportDef) -> Result<(), String> {
    if def.name != replacing && prj.forms.report_defs.iter().any(|d| d.name == replacing) {
        unused(prj, replacing)?;
    }
    let defs = &mut prj.forms.report_defs;
    if def.name != replacing && defs.iter().any(|d| d.name == def.name) {
        return Err(tr_fmt!("A report definition named {} exists already", def.name));
    }
    match defs.iter().position(|d| d.name == replacing).or_else(|| defs.iter().position(|d| d.name == def.name)) {
        Some(i) => defs[i] = def,
        None => defs.push(def),
    }
    Ok(())
}

/// Whether a report of the built-in plugins has this name: it would hide a definition of the project.
fn is_fixed(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        let mut reg = Registry::default();
        for p in super::plugins() {
            let _ = p.register(&mut reg);
        }
        reg.reports.into_iter().map(|r| r.name).collect()
    });
    names.iter().any(|n| n == name)
}

/// The report blocks of a report and the pages of it that no block made (not those with a fixed table).
fn users_of_report(prj: &Project, name: &str) -> Vec<String> {
    let blocks = prj.report_blocks.iter().filter(|b| b.kind.as_str() == name).map(|b| b.name.clone());
    let pages = prj.pages.iter().filter(|p| matches!(p.kind, PageKind::Report(id) if id.as_str() == name));
    let own = |p: &&Page| p.report.as_ref().is_none_or(|r| r.frozen.is_none() && !prj.report_blocks.iter().any(|b| b.name == r.block));
    blocks.chain(pages.filter(own).map(|p| p.name.clone())).collect()
}

/// Refuses to take away the name of a report that report blocks or pages use.
fn unused(prj: &Project, name: &str) -> Result<(), String> {
    let users = users_of_report(prj, name);
    if users.is_empty() {
        Ok(())
    } else {
        Err(tr_fmt!("{} is used by: {}", name, users.join(", ")))
    }
}

/// Deletes the definition `name` (`delete_report`, the report designer); one that report blocks or pages use is refused.
pub fn delete_definition(prj: &mut Project, name: &str) -> Result<(), String> {
    unused(prj, name)?;
    let i = prj.forms.report_defs.iter().position(|d| d.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No report definition named {}", name)))?;
    prj.forms.report_defs.remove(i);
    Ok(())
}

fn delete_report(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        delete_definition(prj, name)?;
        Ok(json!({ "removed": name }))
    })
}

fn run_report_definition(prj: &Project, a: &Args) -> Result<Value, String> {
    let def: ReportDef = serde_json::from_str(a.req("definition")).map_err(|e| tr_fmt!("Invalid report definition: {}", e))?;
    let t = openecraft_analysis::report_def::run_alone(prj, &def)?;
    Ok(json!({ "headers": t.headers, "rows": t.rows }))
}

pub fn block_json(prj: &openecraft_core::model::Project, b: &ReportBlock) -> Value {
    let pages: Vec<String> = report_blocks::report_pages(prj, Some(&b.name)).into_iter().map(|i| prj.pages[i].name.clone()).collect();
    json!({
        "name": b.name,
        "kind": b.kind.as_str(),
        "scheme": b.scheme,
        "per_group": b.per_group,
        "groups": b.groups,
        "function": b.function,
        "location": b.location,
        "section": openecraft_core::sections::get(prj, b.section).map(|s| openecraft_core::sections::full_number(prj, s.id)).unwrap_or_default(),
        "auto": b.auto,
        "pages": pages,
    })
}

fn list_report_blocks(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(Value::Array(prj.report_blocks.iter().map(|b| block_json(prj, b)).collect()))
}

fn remove_report_block(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        let i = prj.report_blocks.iter().position(|b| b.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No report block named {}", name)))?;
        prj.report_blocks.remove(i);
        Ok(json!({ "removed": name }))
    })
}

const LEVEL_FUNCTION: crate::params::Param = optional("function", Kind::Str, tr_const!("Function (=) of the level, e.g. A1; its levels below (A1.P2) belong to it; empty: any"));
const LEVEL_LOCATION: crate::params::Param = optional("location", Kind::Str, tr_const!("Location (+) of the level, e.g. CAB1; empty: any"));

/// The level the arguments name (an omitted aspect: any).
fn block_level(a: &Args) -> BlockLevel {
    BlockLevel::new(a.str("function").unwrap_or_default(), a.str("location").unwrap_or_default())
}

fn node_json(prj: &Project, node: &report_blocks::BlockNode) -> Value {
    let l = &node.level;
    let description = [(Aspect::Location, &l.location), (Aspect::Function, &l.function)].into_iter().find(|(_, id)| !id.is_empty()).and_then(|(a, id)| prj.structures.entry(a, id)).map(|e| e.description.clone()).unwrap_or_default();
    let page = |i: usize| {
        let p = &prj.pages[i];
        json!({ "name": p.name, "frozen": p.report.as_ref().is_some_and(|r| r.frozen.is_some()), "locked": p.locked })
    };
    let blocks: Vec<Value> = node
        .blocks
        .iter()
        .map(|&i| {
            let b = &prj.report_blocks[i];
            let pages: Vec<Value> = report_blocks::report_pages(prj, Some(&b.name)).into_iter().map(page).collect();
            json!({ "name": b.name, "kind": b.kind.as_str(), "scheme": b.scheme, "auto": b.auto, "pages": pages })
        })
        .collect();
    json!({
        "designation": l.designation(),
        "function": l.function,
        "location": l.location,
        "description": description,
        "blocks": blocks,
        "frozen_pages": node.fixed.iter().map(|&i| page(i)).collect::<Vec<_>>(),
        "children": node.children.iter().map(|c| node_json(prj, c)).collect::<Vec<_>>(),
    })
}

fn list_report_tree(prj: &Project, a: &Args) -> Result<Value, String> {
    Ok(node_json(prj, &report_blocks::block_tree(prj, &block_level(a))))
}

fn update_report_level(prj: &mut Project, level: &BlockLevel) -> Result<Value, String> {
    let an = openecraft_analysis::builtin_analysis(prj);
    let done = report_blocks::generate_at(prj, &an, level)?;
    let blocks: Vec<Value> = done.blocks.iter().map(|(name, pages)| json!({ "name": name, "pages": pages })).collect();
    Ok(json!({ "level": level.designation(), "blocks": blocks, "skipped": done.skipped }))
}

fn delete_report_level(prj: &mut Project, level: &BlockLevel) -> Result<Value, String> {
    let (blocks, pages) = report_blocks::delete_at(prj, level)?;
    Ok(json!({ "level": level.designation(), "blocks": blocks, "pages": pages }))
}

fn move_report_column(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    use openecraft_core::forms;
    use openecraft_core::model::{ReportId, ReportKind};
    let name = a.req("kind").trim().to_ascii_lowercase().replace('-', "_");
    // The headers of a report of a plugin are not known here: built-in reports only.
    let kind = ReportKind::from_name(&name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown report: {}", name)))?;
    let id = ReportId::from(kind);
    let table = openecraft_analysis::builtin_analysis(ctx.project()).report(ctx.project(), id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown report: {}", name)))?;
    let scheme = a.str("scheme").map(str::trim).unwrap_or_default().to_string();
    let before = a.str("before").map(str::trim).filter(|b| !b.is_empty());
    ctx.edit(|prj| {
        let form = if scheme.is_empty() {
            prj.forms.reports.entry(id).or_default()
        } else {
            &mut prj.forms.schemes.iter_mut().find(|s| s.kind == id && s.name == scheme).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown report scheme: {}", scheme)))?.form
        };
        forms::move_report_column(form, &table, a.req("column").trim(), before)?;
        let columns = form.columns.clone();
        if scheme.is_empty() && prj.forms.reports.get(&id) == Some(&forms::ReportForm::default()) {
            prj.forms.reports.remove(&id);
        }
        Ok(json!({ "kind": id.as_str(), "scheme": scheme, "columns": columns }))
    })
}

fn list_report_schemes(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(Value::Array(prj.forms.schemes.iter().map(|s| json!({ "name": s.name, "kind": s.kind.as_str(), "form": s.form })).collect()))
}

fn report_page(prj: &Project, a: &Args) -> Result<(usize, openecraft_core::model::ReportId), String> {
    let i = super::common::page_index(prj, a.req("page"))?;
    match prj.pages[i].kind {
        openecraft_core::model::PageKind::Report(k) => Ok((i, k)),
        _ => Err(tr_fmt!("Page {} is no report page", prj.pages[i].name)),
    }
}

fn view_json(prj: &Project, i: usize) -> Value {
    let part = prj.pages[i].report.clone().unwrap_or_default();
    let v = &part.view;
    let parts: Option<Vec<&str>> = v.tag_parts.map(|t| openecraft_core::structure::Aspect::ALL.into_iter().filter(|a| t.get(*a)).map(|a| a.key()).collect());
    json!({
        "page": prj.pages[i].name,
        "groups": part.groups,
        "group": part.group,
        "block": part.block,
        "hidden_columns": v.hidden,
        "tag_parts": parts,
        "tree": v.tree,
        "graphic": v.graphic,
        "colors": v.colors,
        "direct": !v.potential,
        "jumper_numbers": !v.hide_jumper_numbers,
        "per_group": prj.report_blocks.iter().find(|b| !part.block.is_empty() && b.name == part.block).map(|b| b.per_group),
        "follow": prj.report_blocks.iter().find(|b| !part.block.is_empty() && b.name == part.block).map(|b| b.auto),
    })
}

fn set_report_page(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use openecraft_core::model::TagParts;
    use openecraft_core::structure::Aspect;
    let (i, kind) = report_page(prj, a)?;
    let page_id = prj.pages[i].id;
    let mut part = prj.pages[i].report.clone().unwrap_or_default();
    if part.frozen.is_some() {
        return Err(tr_fmt!("Page {} is a fixed page output from another project", prj.pages[i].name));
    }
    // Every value checked before the page changes.
    if let Some(g) = a.str("groups") {
        part.groups = g.trim().to_string();
    }
    if let Some(h) = a.str("hidden_columns") {
        // The columns of a report of a plugin are not known here: their names are kept.
        let an = openecraft_analysis::builtin_analysis(prj);
        let table = an.report(prj, kind);
        let mut hidden = Vec::new();
        for name in h.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            hidden.push(match &table {
                Some(t) => t.header_keys()[t.column(name).ok_or_else(|| tr_fmt!("The report has no column {}", name))?].to_string(),
                None => name.to_string(),
            });
        }
        part.view.hidden = hidden;
    }
    if let Some(t) = a.str("tag_parts") {
        let t = t.trim();
        part.view.tag_parts = if t.is_empty() || t.eq_ignore_ascii_case("all") {
            None
        } else {
            let mut parts = TagParts::NONE;
            for k in t.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                *parts.get_mut(Aspect::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown aspect: {}", k)))?) = true;
            }
            Some(parts)
        };
    }
    if let Some(v) = a.value("tree").and_then(Value::as_bool) {
        part.view.tree = v;
    }
    if let Some(v) = a.value("colors").and_then(Value::as_bool) {
        part.view.colors = v;
    }
    if let Some(v) = a.value("direct").and_then(Value::as_bool) {
        part.view.potential = !v;
    }
    if let Some(v) = a.value("jumper_numbers").and_then(Value::as_bool) {
        part.view.hide_jumper_numbers = !v;
    }
    if let Some(g) = a.str("graphic") {
        part.view.graphic = match g.trim().to_ascii_lowercase().as_str() {
            "graphic" | "true" => {
                if !report_blocks::has_graphic(kind) {
                    return Err(tr_fmt!("The report {} has no graphical form", kind.title()));
                }
                Some(true)
            }
            "table" | "false" => Some(false),
            "auto" | "" => None,
            other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown form: {} (graphic, table or auto)", other))),
        };
    }
    // A page of a report block: every group on pages of its own, following the project.
    let block = prj.report_blocks.iter().position(|b| !part.block.is_empty() && b.name == part.block);
    let per_group = a.value("per_group").and_then(Value::as_bool);
    let follow = a.value("follow").and_then(Value::as_bool);
    if block.is_none() && (per_group.is_some() || follow.is_some()) {
        return Err(tr_fmt!("Page {} is no page of a report block (continue_report_page)", prj.pages[i].name));
    }
    // The groups of a block page are the block's: all its pages show them.
    let groups = a.str("groups").map(|g| g.trim().to_string());
    prj.pages[i].report = Some(part);
    if let Some(bi) = block.filter(|_| per_group.is_some() || follow.is_some() || groups.is_some()) {
        let b = &mut prj.report_blocks[bi];
        b.per_group = per_group.unwrap_or(b.per_group);
        b.auto = follow.unwrap_or(b.auto);
        if let Some(g) = groups {
            b.groups = g;
        }
        let an = openecraft_analysis::builtin_analysis(prj);
        report_blocks::generate(prj, &an, bi)?;
    }
    let i = prj.pages.iter().position(|p| p.id == page_id).unwrap_or(i.min(prj.pages.len().saturating_sub(1)));
    Ok(view_json(prj, i))
}

fn continue_report_page(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (i, _) = report_page(prj, a)?;
    let per_group = a.value("per_group").and_then(Value::as_bool).unwrap_or(false);
    let an = openecraft_analysis::builtin_analysis(prj);
    let name = report_blocks::continue_page(prj, &an, i, per_group)?;
    let b = prj.report_blocks.iter().find(|b| b.name == name).cloned().ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No report block {}", name)))?;
    Ok(block_json(prj, &b))
}
#[cfg(test)]
mod tests;
