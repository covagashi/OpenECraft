//! Sheet tools: document pages with embedded files, pictures of title blocks and title
//! blocks from DXF or DWG files.

use super::common::*;
use super::{edit_copy, optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_dwg::dwg;
use openecraft_api::output::ADD_TITLE_BLOCK_IMAGE;
use openecraft_core::forms::{self, Picture};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "add_document_page",
        help: tr_const!("Embeds a file (PDF, Office document, image …) as a document page; the PDF export attaches it to the page"),
        params: &[
            param("path", Kind::Str, tr_const!("File to embed")),
            optional("after", Kind::Str, tr_const!("Insert after this page (default: at the end)")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        needs_project: true,
        run: add_document_page,
    },
    Tool {
        name: "export_document",
        help: tr_const!("Writes the embedded file of a document page"),
        params: &[PAGE, param("path", Kind::Str, tr_const!("Output file"))],
        needs_project: true,
        run: export_document,
    },
    Tool { name: ADD_TITLE_BLOCK_IMAGE.name, help: ADD_TITLE_BLOCK_IMAGE.help, params: ADD_TITLE_BLOCK_IMAGE.params, needs_project: true, run: add_title_block_image },
    Tool {
        name: "title_block_from_file",
        help: tr_const!("Makes a title block of the project from a DXF or DWG file (as title_block_from_dxf, which takes the content of a DXF file)"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the title block (one of the project's own is replaced)")),
            param("path", Kind::Str, tr_const!("DXF or DWG file")),
            optional("block", Kind::Str, tr_const!("Block of the drawing that holds the title block (default: the drawing itself)")),
            optional("map", Kind::Str, tr_const!("Attribute tags or texts with their placeholders: TAG={placeholder};… (attributes without one are left out)")),
            optional("area", Kind::Str, tr_const!("Rectangle of the title block in drawing units: x1,y1,x2,y2 (default: the extents of what is read)")),
        ],
        needs_project: true,
        run: title_block_from_file,
    },
];

/// A PNG or JPEG file as a picture of a title block or the project logo.
pub fn read_picture(path: &str) -> Result<Picture, String> {
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    forms::picture(name, &bytes).ok_or_else(|| tr_fmt!("{} is not a PNG or JPEG image", name))
}

fn add_title_block_image(s: &mut Session, a: &Args) -> Result<Value, String> {
    let picture = a.str("path").filter(|p| !p.is_empty()).map(read_picture).transpose()?;
    edit_copy(s, "add_title_block_image", |prj| openecraft_api::builtin::sheets::add_title_block_image(prj, a, picture))
}

/// A DXF or DWG file by its content: the command of the sheets plugin takes the
/// content of a DXF file, this tool the file.
fn title_block_from_file(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    let text = if dwg::is_dwg(&bytes) { dwg::to_dxf(&bytes)? } else { String::from_utf8_lossy(&bytes).into_owned() };
    let mut args = a.0.clone();
    args.remove("path");
    args.insert("content".into(), json!(text));
    edit_copy(s, "title_block_from_dxf", |prj| openecraft_api::builtin::sheets::title_block_from_dxf(prj, &Args(&args)))
}

fn add_document_page(s: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    edit_copy(s, "add_document_page", |prj| {
        let after = match a.str("after") {
            Some(n) => page_index(prj, n)?,
            None => prj.pages.len() - 1,
        };
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let i = openecraft_core::ops::add_document_page(prj, after, file, &bytes);
        if let Some(d) = a.str("description") {
            prj.pages[i].description = d.into();
        }
        let mut v = page_json(&prj.pages[i]);
        v["bytes"] = json!(bytes.len());
        Ok(v)
    })
}

fn export_document(s: &mut Session, a: &Args) -> Result<Value, String> {
    let prj = s.project()?;
    let pg = &prj.pages[page_index(prj, a.req("page"))?];
    let doc = pg.graphics().document().ok_or_else(|| tr_fmt!("Page {} has no embedded document", pg.name))?;
    let bytes = doc.bytes()?;
    let path = a.req("path");
    std::fs::write(path, &bytes).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))?;
    Ok(json!({ "path": path, "name": doc.name, "bytes": bytes.len() }))
}

#[cfg(test)]
mod tests;
