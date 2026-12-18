//! The engineering and the graphics of a page apart (plan 3.25): `pages/<id>.json` holds
//! what a check, report, connection or cross-reference reads, `pages/<id>.graphics.json`
//! what is only drawn. A page that never had drawn content has no graphics file. In memory a
//! page stays one [`Page`]; the split of its fields is in `docs/architecture/storage.md`.

use super::{Fields, Files};
use crate::document::Document;
use crate::model::page_graphics::{layers_of, Drawing, Summary};
use crate::model::{Dimension, ImageItem, Page, PageGraphics, RefDrawing, Shape};
use openecraft_i18n::tr_fmt;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::borrow::Cow;

/// Ending of the graphics file of a page.
pub const EXT: &str = ".graphics.json";

/// The graphics file of a page (path as in [`super::Files`]).
pub fn path(id: u64) -> String {
    format!("{}/{id}{EXT}", super::PAGES)
}

/// The page file of the graphics file `path`; none for another file.
pub(crate) fn page_file(path: &str) -> Option<String> {
    let stem = path.strip_prefix(super::PAGES)?.strip_prefix('/')?.strip_suffix(EXT)?;
    (!stem.contains('/')).then(|| format!("{}/{stem}.json", super::PAGES))
}

/// What is only drawn of a page: the content of its graphics file.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Graphics<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    document: Option<Cow<'a, Document>>,
    #[serde(skip_serializing_if = "none")]
    shapes: Cow<'a, [Shape]>,
    #[serde(skip_serializing_if = "none")]
    dimensions: Cow<'a, [Dimension]>,
    #[serde(skip_serializing_if = "none")]
    images: Cow<'a, [ImageItem]>,
    #[serde(skip_serializing_if = "none")]
    ref_drawings: Cow<'a, [RefDrawing]>,
}

/// An empty list is left out of the split files only: the merge driver reads a list emptied
/// by one side as a list, not as a field removed.
fn none<T>(list: &[T]) -> bool {
    crate::model::stored_default(&()) && list.is_empty()
}

/// The graphics file of a page; none for a page whose graphics stay on disk in the save of
/// their folder, which leaves the file as it is and never loads it (`Page::graphics_stay`, plan
/// 3.27, section 6). Any other save (Save as, `.oecp`, archives) reads a drawing on disk for the
/// call and keeps nothing loaded (`Page::try_with_graphics`, PR 9), so that writing every page
/// holds one drawing at a time. A drawing whose file cannot be read is an error: it is not
/// written empty.
pub(crate) fn file_of(pg: &Page) -> Result<Option<Vec<u8>>, String> {
    if pg.graphics_stay() {
        return Ok(None);
    }
    pg.try_with_graphics(|g| crate::model::structure_refs::pages_scope(|| super::canonical(&Graphics::from(g))))?.map(Some)
}

/// Whether `pg` holds the drawing `was` held (the last save of the store), each read for the
/// call: false when `was` stays on disk or cannot be read; an error when `pg` cannot be read.
pub(crate) fn same_drawing(pg: &Page, was: &Page) -> Result<bool, String> {
    if was.graphics_stay() {
        return Ok(false);
    }
    if pg.same_drawing_on_disk(was) {
        return Ok(true);
    }
    pg.try_with_graphics(|g| was.try_with_graphics(|w| g == w).unwrap_or(false))
}

impl<'a> Graphics<'a> {
    /// The drawing of the file.
    pub(crate) fn into_drawing(self) -> Drawing {
        let Graphics { document, shapes, dimensions, images, ref_drawings } = self;
        Drawing { document: document.map(Cow::into_owned), shapes: shapes.into_owned(), dimensions: dimensions.into_owned(), images: images.into_owned(), ref_drawings: ref_drawings.into_owned() }
    }
}

impl<'a> From<PageGraphics<'a>> for Graphics<'a> {
    fn from(g: PageGraphics<'a>) -> Graphics<'a> {
        let (document, shapes, dimensions, images, ref_drawings) = g.parts();
        Graphics {
            document: document.map(Cow::Borrowed),
            shapes: Cow::Borrowed(shapes),
            dimensions: Cow::Borrowed(dimensions),
            images: Cow::Borrowed(images),
            ref_drawings: Cow::Borrowed(ref_drawings),
        }
    }
}

/// Gives `pg` the graphics of its graphics file `content` (the open cache: a page section
/// holds the engineering only). A field that is none of the graphics is an error: reading the
/// files joins it with the page ([`join_into`]), which keeps one it does not know.
pub(crate) fn read_into(pg: &mut Page, content: &[u8]) -> Result<(), String> {
    #[derive(Default, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    struct Drawn {
        document: Option<Document>,
        shapes: Vec<Shape>,
        dimensions: Vec<Dimension>,
        images: Vec<ImageItem>,
        ref_drawings: Vec<RefDrawing>,
    }
    let Drawn { document, shapes, dimensions, images, ref_drawings } = serde_json::from_slice(content).map_err(|e| e.to_string())?;
    *pg.graphics_mut().document_mut() = document;
    *pg.graphics_mut().shapes_mut() = shapes;
    *pg.graphics_mut().dimensions_mut() = dimensions;
    *pg.graphics_mut().images_mut() = images;
    *pg.graphics_mut().ref_drawings_mut() = ref_drawings;
    Ok(())
}

/// What a page on disk knows of its graphics file `content` without loading it: the IDs and
/// counts of the drawn items, their layers and whether it holds a document. Reads the IDs and
/// layers only.
pub(crate) fn summary(content: &[u8]) -> Result<Summary, String> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Id {
        id: u64,
        layer: String,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Ids {
        document: Option<serde::de::IgnoredAny>,
        shapes: Vec<Id>,
        dimensions: Vec<Id>,
        images: Vec<Id>,
        ref_drawings: Vec<Id>,
    }
    let Ids { document, shapes, dimensions, images, ref_drawings } = serde_json::from_slice(content).map_err(|e| e.to_string())?;
    let counts = [shapes.len(), dimensions.len(), images.len(), ref_drawings.len()];
    let layers = [&shapes, &dimensions, &images].map(|items| layers_of(items.iter().map(|item| &item.layer)));
    let ids = [shapes, dimensions, images, ref_drawings].into_iter().flatten().map(|item| item.id).collect();
    Ok(Summary { ids, counts, document: document.is_some(), layers, unread: false })
}

/// Whether the graphics file `content` holds a field that is none of the graphics, one of a later
/// version or of another program: it is joined with its page, which keeps the field
/// ([`join_into`]), instead of staying on disk. A damaged file holds none.
pub(crate) fn unknown_fields(content: &[u8]) -> bool {
    serde_json::from_slice::<Fields>(content).is_ok_and(|fields| fields.keys().any(|key| !PageGraphics::FIELDS.contains(&key.as_str())))
}

/// The id of the page of the page file `content` when the file holds its engineering only:
/// none for one that is no page or still holds a field of the graphics
/// ([`PageGraphics::FIELDS`]: a page file of layout 3, or the merge of one, whose reading
/// joins it with the graphics file, [`join_into`]).
pub(crate) fn engineering_only(content: &[u8]) -> Option<u64> {
    let fields: Fields = serde_json::from_slice(content).ok()?;
    if PageGraphics::FIELDS.iter().any(|field| fields.contains_key(*field)) {
        return None;
    }
    serde_json::from_str(fields.get("id")?.get()).ok()
}

/// The graphics file of a page without drawn content.
pub(crate) fn empty_file() -> Vec<u8> {
    crate::model::split_form(|| super::canonical(&Graphics::default())).unwrap_or_default()
}

/// The engineering file of a page: the page without what [`Graphics`] holds.
pub(crate) fn engineering_file(pg: &Page) -> Result<Vec<u8>, String> {
    crate::model::graphics_apart(|| super::canonical(pg))
}

/// Whether the engineering of two pages is the same ([`Page::same_engineering`], which names
/// every field, so a new field of [`Page`] does not compile until it has a side).
pub(crate) fn engineering_eq(a: &Page, b: &Page) -> bool {
    a.same_engineering(b)
}

/// The page of `own` (its engineering) with the graphics of `drawn`.
pub(crate) fn combined(own: &Page, drawn: &Page) -> Page {
    let mut pg = own.clone();
    pg.graphics_mut().assign(drawn.graphics());
    pg
}

/// The graphics files of `old` that `new` (all files of a project) lacks while it has their
/// page, as empty files: a graphics file stays until its page goes, so that a branch that
/// erases the last drawing of a page and one that draws on it merge in git (which stops at
/// a file one side removed and the other changed).
pub fn stay<'a>(old: impl IntoIterator<Item = &'a String>, new: &Files) -> Files {
    old.into_iter()
        .filter(|name| !new.contains_key(*name) && page_file(name).is_some_and(|page| new.contains_key(&page)))
        .map(|name| (name.clone(), empty_file()))
        .collect()
}

/// Joins the graphics file `drawn` (path `drawn_path`) into the fields of its page file
/// (`page_path`). A page file of layout 3, or the merge of one, may still hold graphics of its
/// own: of a list, its entries whose id the graphics file lacks are kept; a document that
/// differs from that of the graphics file is a conflict.
pub(crate) fn join_into(page: &mut Fields, drawn: Fields, page_path: &str, drawn_path: &str) -> Result<(), String> {
    use serde_json::Value;
    let parse = |raw: &RawValue| serde_json::from_str::<Value>(raw.get()).map_err(|e| e.to_string());
    for (key, value) in drawn {
        let Some(own) = page.remove(&key) else {
            page.insert(key, value);
            continue;
        };
        let joined = match (parse(&own)?, parse(&value)?) {
            (Value::Array(own), Value::Array(mut list)) => {
                let ids: Vec<Value> = list.iter().filter_map(|item| item.get("id").cloned()).collect();
                list.extend(own.into_iter().filter(|item| item.get("id").is_none_or(|id| !ids.contains(id))));
                Value::Array(list)
            }
            (own, theirs) if own.is_null() || own == theirs => theirs,
            _ => return Err(tr_fmt!("{} and {} hold different values of {}: the merge of a page file of an earlier version. Remove it from one of the two files, then open the project again", page_path, drawn_path, key)),
        };
        page.insert(key, serde_json::value::to_raw_value(&joined).map_err(|e| e.to_string())?);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
