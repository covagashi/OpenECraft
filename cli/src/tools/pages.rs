//! Page tools: list, show, add, change and delete pages.

use super::common::*;
use super::{edit_copy, optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_dwg::dwg;
use openecraft_pdf::pdf_comments;
use openecraft_dxf::dxf_import;
use openecraft_core::ref_drawing;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "import_dxf",
        help: tr_const!("Imports a DXF drawing as graphics (lines, arcs, texts, blocks) on a new schematic page"),
        params: &[
            param("path", Kind::Str, tr_const!("DXF file")),
            optional("after", Kind::Str, tr_const!("Insert after this page (default: at the end)")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("fit", Kind::Bool, tr_const!("Scale drawings down that do not fit on the page (default: true)")),
            optional("symbols", Kind::Bool, tr_const!("Turn blocks into symbols and their attributes into device tag and properties (default: false)")),
            optional("attributes", Kind::Str, tr_const!("Attribute mapping for symbols, e.g. NAME=tag,DESC=function_text,PN=part,RATING=device.technical (default: TAG/NAME to the tag, DESC to the function text, …)")),
        ],
        needs_project: true,
        run: import_drawing,
    },
    Tool {
        name: "import_dwg",
        help: tr_const!("Imports a DWG drawing (AutoCAD R12 … 2018) as graphics (lines, arcs, texts, blocks) on a new schematic page"),
        params: &[
            param("path", Kind::Str, tr_const!("DWG file")),
            optional("after", Kind::Str, tr_const!("Insert after this page (default: at the end)")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("fit", Kind::Bool, tr_const!("Scale drawings down that do not fit on the page (default: true)")),
            optional("symbols", Kind::Bool, tr_const!("Turn blocks into symbols and their attributes into device tag and properties (default: false)")),
            optional("attributes", Kind::Str, tr_const!("Attribute mapping for symbols, e.g. NAME=tag,DESC=function_text,PN=part,RATING=device.technical (default: TAG/NAME to the tag, DESC to the function text, …)")),
        ],
        needs_project: true,
        run: import_drawing,
    },
    Tool {
        name: "add_reference_drawing",
        help: tr_const!("Puts a DXF or DWG drawing of another trade under a page or a level as a reference drawing: linked to the file, kept as an embedded copy, placed by the drawing's origin at the page's scale"),
        params: &[
            param("path", Kind::Str, tr_const!("DXF or DWG file")),
            optional("page", Kind::Str, tr_const!("Page to put it under")),
            optional("building", Kind::Str, tr_const!("Building (location, e.g. +B1)")),
            optional("level", Kind::Str, tr_const!("Level: its name or number (1 = the lowest)")),
            optional("name", Kind::Str, tr_const!("Name (default: the name of the file)")),
        ],
        needs_project: true,
        run: add_reference_drawing,
    },
    Tool {
        name: "reload_reference_drawings",
        help: tr_const!("Reads the linked files of reference drawings again: their drawing is replaced, the placement and the layers switched stay"),
        params: &[
            optional("reference", Kind::Str, tr_const!("Reference drawing: its id, or its name if no other has it (default: all)")),
            optional("changed", Kind::Bool, tr_const!("Only those whose file changed since it was read (default: false)")),
        ],
        needs_project: true,
        run: reload_reference_drawings,
    },
    Tool {
        name: "import_pdf_comments",
        help: tr_const!("Imports the comments a reviewer made in a PDF export of the project (notes, text boxes, highlights, shapes, replies) into the review layer; comments imported before are skipped"),
        params: &[
            param("path", Kind::Str, tr_const!("PDF file with comments")),
            optional("author", Kind::Str, tr_const!("Author of comments without one (default: the setting project.identity, else the user name)")),
        ],
        needs_project: true,
        run: import_pdf_comments,
    },
];

fn import_pdf_comments(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let author = a.str("author").map(String::from).unwrap_or_else(|| openecraft_core::settings::signer(&[], &openecraft_core::settings::account_name()));
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let r = edit_copy(s, "import_pdf_comments", |prj| pdf_comments::import(prj, &bytes, &author, &openecraft_core::settings::default_names(), &openecraft_parts::date_from_unix(secs)))?;
    Ok(json!({ "comments": r.comments, "replies": r.replies, "markups": r.markups, "skipped": r.skipped, "outside": r.outside }))
}

/// The folder the linked files of the open project are found relative to.
fn base_folder(s: &Session) -> Option<std::path::PathBuf> {
    s.path.as_deref().and_then(ref_drawing::base_folder)
}

/// Runs the command `name` of the plugin `sheets` with `args`.
fn run_sheets(s: &mut Session, name: &str, args: Value) -> Result<Value, String> {
    let command = s.plugins.command(name).cloned().ok_or_else(|| tr("The plugin Sheets is switched off").to_string())?;
    s.run_command(&command, args.as_object().unwrap_or(&serde_json::Map::new()))
}

/// Reads the file and runs `insert_reference_drawing` on its drawing.
fn add_reference_drawing(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = std::path::Path::new(a.req("path"));
    let (dxf, modified, size) = dwg::read_linked(path)?;
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let file = ref_drawing::stored_path(&full, base_folder(s).as_deref());
    let mut args = json!({ "dxf": dxf, "file": file, "modified": modified, "size": size });
    for key in ["page", "building", "level", "name"] {
        if let Some(v) = a.str(key) {
            args[key] = json!(v);
        }
    }
    run_sheets(s, "insert_reference_drawing", args)
}

/// Reads the linked files again and runs `update_reference_drawing` for each.
fn reload_reference_drawings(s: &mut Session, a: &Args) -> Result<Value, String> {
    let folder = base_folder(s);
    let prj = s.project()?;
    let only = match a.str("reference") {
        Some(key) => Some(openecraft_api::builtin::sheets::ref_arg(prj, key)?),
        None => None,
    };
    let todo: Vec<(u64, String, Option<std::path::PathBuf>, bool)> = ref_drawing::all(prj)
        .into_iter()
        .filter(|(_, r)| only.is_none_or(|id| id == r.id))
        .map(|(_, r)| {
            let file = ref_drawing::file_path(r, folder.as_deref());
            let (modified, size) = file.as_deref().map_or((0, 0), dwg::file_stamp);
            (r.id, r.name.clone(), file, ref_drawing::changed(r, modified, size))
        })
        .collect();
    let mut out = Vec::new();
    for (id, name, file, changed) in todo {
        if a.flag("changed") && !changed {
            continue;
        }
        let read = file.ok_or_else(|| tr_fmt!("The reference drawing {} has no linked file", name)).and_then(|f| dwg::read_linked(&f));
        match read.and_then(|(dxf, modified, size)| run_sheets(s, "update_reference_drawing", json!({ "reference": id.to_string(), "dxf": dxf, "modified": modified, "size": size }))) {
            Ok(v) => out.push(v),
            Err(e) => out.push(json!({ "id": id, "name": name, "error": e })),
        }
    }
    Ok(json!(out))
}

/// `import_dxf` and `import_dwg`: the format is told apart by the content.
fn import_drawing(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let step = if dwg::is_dwg(&bytes) { "import_dwg" } else { "import_dxf" };
    edit_copy(s, step, |prj| {
        let after = match a.str("after") {
            Some(n) => page_index(prj, n)?,
            None => prj.pages.len() - 1,
        };
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let description = a.str("description").map(String::from).unwrap_or_else(|| file.rsplit_once('.').map(|x| x.0).unwrap_or(file).to_string());
        let fit = a.0.get("fit").and_then(Value::as_bool).unwrap_or(true);
        let symbols = match (a.0.get("symbols").and_then(Value::as_bool).unwrap_or(false), a.str("attributes")) {
            (_, Some(map)) => Some(dxf_import::AttMap::parse(map)?),
            (true, None) => Some(dxf_import::AttMap::default()),
            (false, None) => None,
        };
        let r = dwg::import_drawing(prj, &bytes, &description, after, dxf_import::DxfOptions { fit, symbols })?;
        let mut v = page_json(&prj.pages[r.page]);
        v["lines"] = json!(r.lines);
        v["shapes"] = json!(r.shapes);
        v["texts"] = json!(r.texts);
        v["symbols"] = json!(r.symbols);
        v["layers"] = json!(r.layers);
        v["scale"] = json!(r.scale);
        v["source_bounds"] = json!({ "min": r.source_min, "max": r.source_max });
        v["page_origin"] = json!(r.page_origin);
        v["not_imported"] = json!(r.skipped);
        Ok(v)
    })
}

#[cfg(test)]
mod tests;
