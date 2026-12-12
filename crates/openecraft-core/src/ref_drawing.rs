//! Reference drawings: the DXF / DWG drawing of another trade under a page or a level
//! of a building, placed by the drawing's origin at the scale of the page. The project
//! keeps the path of the linked file and an embedded copy (the drawing as DXF in a ZIP
//! archive), so that it opens without the file; reading the file again replaces the
//! copy and keeps the placement and the layers the user switched. The drawing is
//! decoded once ([`geometry`]) and kept while a project holds its copy.

use crate::dxf_geometry::{self, Geo};
use crate::geom::{p, P, R};
use crate::model::document::Document;
use crate::model::Project;
use crate::symbols::Anchor;
pub use crate::model::{RefDrawing, RefLayer};
use openecraft_i18n::tr;
use openecraft_parts::Shared;
use std::sync::{Arc, Mutex, OnceLock};

/// An element of a reference drawing in millimetres of the drawing (y up).
#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    /// From, to, dashed.
    Line(P, P, bool),
    /// Straight segments (arcs, ellipses and splines along their curve): points,
    /// closed, dashed.
    Path(Vec<P>, bool, bool),
    Circle(P, f32),
    /// A line of text: the middle of its left, centre or right end, height, angle in
    /// degrees counter-clockwise.
    Text { pos: P, text: String, height: f32, angle: f32, align: Anchor },
}

/// An element with its layer (index into [`Geometry::layers`]) and its extent.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub layer: usize,
    pub bounds: R,
    pub element: Element,
}

/// A decoded reference drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub items: Vec<Item>,
    /// The layers of its layer table with the state the drawing gives them, then the
    /// layers its elements use without an entry there.
    pub layers: Vec<RefLayer>,
    /// The extent of all elements (of texts: their anchors).
    pub bounds: R,
    /// Entity types that are not shown (hatches, images, …).
    pub skipped: Vec<String>,
}

impl Geometry {
    /// The elements of the DXF drawing `text`.
    pub fn decode(text: &str) -> Result<Geometry, String> {
        let (geo, table, skipped) = dxf_geometry::geometry(text)?;
        let mut layers: Vec<RefLayer> = Vec::new();
        let index = |name: &str, layers: &mut Vec<RefLayer>| match layers.iter().position(|l| l.name.eq_ignore_ascii_case(name)) {
            Some(i) => i,
            None => {
                layers.push(RefLayer { name: name.to_string(), ..Default::default() });
                layers.len() - 1
            }
        };
        for l in &table {
            let i = index(&l.name, &mut layers);
            layers[i] = RefLayer { name: l.name.clone(), visible: l.visible, print: l.print, color: l.color };
        }
        let mut bounds = R::nothing();
        let mut items = Vec::with_capacity(geo.len());
        for (layer, g) in geo {
            let element = match g {
                Geo::Line(a, b, dash) => Element::Line(a, b, dash),
                Geo::Poly(pts, closed, dash) => Element::Path(pts, closed, dash),
                Geo::Circle(c, r, _) => Element::Circle(c, r),
                Geo::Arc(c, r, start, sweep, dash) => Element::Path(dxf_geometry::arc_points(c, r, start, start + sweep), false, dash),
                Geo::Ellipse(c, m, ratio, dash) => {
                    let mut pts = dxf_geometry::ellipse_points(c, m, ratio, 0.0, std::f32::consts::TAU);
                    pts.pop();
                    Element::Path(pts, true, dash)
                }
                Geo::Text { pos, text, height, angle, align } => Element::Text { pos, text, height, angle, align },
            };
            let r = extent(&element);
            if !r.is_valid() {
                continue;
            }
            match &element {
                Element::Text { pos, .. } => bounds.extend(*pos),
                _ => bounds.union(r),
            }
            items.push(Item { layer: index(if layer.is_empty() { "0" } else { &layer }, &mut layers), bounds: r, element });
        }
        if items.is_empty() {
            return Err(tr("The DXF file contains nothing that can be imported").into());
        }
        Ok(Geometry { items, layers, bounds, skipped })
    }
}

/// The extent of an element (of a text: its height around its anchor, its width
/// estimated from its length).
fn extent(e: &Element) -> R {
    let mut r = R::nothing();
    match e {
        Element::Line(a, b, _) => {
            r.extend(*a);
            r.extend(*b);
        }
        Element::Path(pts, ..) => pts.iter().for_each(|q| r.extend(*q)),
        Element::Circle(c, rad) => {
            r.extend(p(c.x - rad, c.y - rad));
            r.extend(p(c.x + rad, c.y + rad));
        }
        Element::Text { pos, text, height, .. } => {
            let w = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * height * 0.7 + height;
            r.extend(p(pos.x - w, pos.y - w));
            r.extend(p(pos.x + w, pos.y + w));
        }
    }
    r
}

/// The embedded copy of the DXF drawing `dxf` read from the file `file_name`: a ZIP
/// archive with the drawing as `<name>.dxf`.
pub fn embed(file_name: &str, dxf: &str) -> Document {
    let short = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = short.rsplit_once('.').map_or(short, |x| x.0);
    let stem = if stem.trim().is_empty() { "drawing" } else { stem };
    let mut zip = openecraft_base::zip::ZipWriter::new("");
    zip.add(&format!("{stem}.dxf"), dxf.as_bytes());
    Document { name: format!("{stem}.zip"), data: openecraft_parts::base64::encode(&zip.finish()).into() }
}

/// The DXF drawing of an embedded copy.
pub fn dxf(doc: &Document) -> Result<String, String> {
    let damaged = || tr("The embedded copy of the reference drawing is damaged").to_string();
    let bytes = openecraft_parts::base64::decode(&doc.data).ok_or_else(damaged)?;
    let files = openecraft_base::zip::read_zip(&bytes)?;
    let (_, dxf) = files.into_iter().find(|(name, _)| name.to_ascii_lowercase().ends_with(".dxf")).ok_or_else(damaged)?;
    String::from_utf8(dxf).map_err(|_| damaged())
}

type Decoded = Arc<Result<Geometry, String>>;

/// Decoded drawings by their embedded copy.
fn cache() -> &'static Mutex<Vec<(Shared<String>, Decoded)>> {
    type Cache = Mutex<Vec<(Shared<String>, Decoded)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Notes the geometry of a copy; drawings no project holds any more are forgotten.
fn keep(data: &Shared<String>, g: Decoded) {
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    c.retain(|(d, _)| d.holders() > 1);
    c.push((data.clone(), g));
}

/// The drawing of a reference, decoded the first time it is asked for.
pub fn geometry(r: &RefDrawing) -> Decoded {
    let data = &r.file.data;
    {
        let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, g)) = c.iter().find(|(d, _)| d.ptr_eq(data)) {
            return g.clone();
        }
        // The same copy read again (an undo, a project opened twice).
        if let Some(g) = c.iter().find(|(d, _)| d.len() == data.len() && d == data).map(|(_, g)| g.clone()) {
            c.push((data.clone(), g.clone()));
            return g;
        }
    }
    let g: Decoded = Arc::new(dxf(&r.file).and_then(|text| Geometry::decode(&text)));
    keep(data, g.clone());
    g
}

/// What reading a drawing found.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub elements: usize,
    pub layers: usize,
    /// Entity types that are not shown.
    pub skipped: Vec<String>,
    /// The extent of the drawing in its millimetres (y up).
    pub bounds: R,
}

/// Reads the DXF drawing `dxf` of the file `file_name` into `r`: the embedded copy
/// and its layers. Layers `r` had keep the state the user gave them, new ones take the
/// drawing's; the placement stays.
pub fn load(r: &mut RefDrawing, file_name: &str, dxf: &str) -> Result<Read, String> {
    let g = Geometry::decode(dxf)?;
    let read = Read { elements: g.items.len(), layers: g.layers.len(), skipped: g.skipped.clone(), bounds: g.bounds };
    r.layers = g.layers.iter().map(|l| r.layer(&l.name).map_or_else(|| l.clone(), |old| RefLayer { name: l.name.clone(), color: l.color, ..old.clone() })).collect();
    r.file = embed(file_name, dxf);
    keep(&r.file.data, Arc::new(Ok(g)));
    Ok(read)
}

/// Where a reference drawing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// On the page with this index.
    Page(usize),
    /// Under the level with this id.
    Level(u64),
}

/// All reference drawings of the project: those of the pages, then those of the levels.
pub fn all(prj: &Project) -> Vec<(Owner, &RefDrawing)> {
    // Only the pages that have one are loaded (`Page::drawn_counts`, as by `any`).
    let pages = prj.pages.iter().enumerate().filter(|(_, pg)| pg.drawn_unread() || pg.drawn_counts()[3] > 0).flat_map(|(i, pg)| pg.graphics().ref_drawings().iter().map(move |r| (Owner::Page(i), r)));
    let levels = prj.layout.buildings.iter().flat_map(|b| b.levels.iter()).flat_map(|l| l.ref_drawings.iter().map(move |r| (Owner::Level(l.id), r)));
    pages.chain(levels).collect()
}

/// Whether the project has a reference drawing, without loading the drawings of the pages on
/// disk (`Page::drawn_counts`): what a command asks every frame.
pub fn any(prj: &Project) -> bool {
    prj.pages.iter().any(|pg| pg.drawn_counts()[3] > 0) || prj.layout.buildings.iter().flat_map(|b| b.levels.iter()).any(|l| !l.ref_drawings.is_empty())
}

/// The reference drawings of a page or a level.
pub fn of(prj: &Project, owner: Owner) -> &[RefDrawing] {
    match owner {
        Owner::Page(i) => prj.pages.get(i).map_or(&[], |pg| pg.graphics().ref_drawings()),
        Owner::Level(id) => prj.layout.buildings.iter().flat_map(|b| b.levels.iter()).find(|l| l.id == id).map_or(&[], |l| &l.ref_drawings),
    }
}

/// The reference drawings of a page or a level to change.
pub fn of_mut(prj: &mut Project, owner: Owner) -> Option<&mut Vec<RefDrawing>> {
    match owner {
        Owner::Page(i) => prj.pages.get_mut(i).map(|pg| pg.graphics_mut().ref_drawings_mut()),
        Owner::Level(id) => prj.layout.buildings.iter_mut().flat_map(|b| b.levels.iter_mut()).find(|l| l.id == id).map(|l| &mut l.ref_drawings),
    }
}

/// The reference drawing `id` with where it is.
pub fn find(prj: &Project, id: u64) -> Option<(Owner, &RefDrawing)> {
    all(prj).into_iter().find(|(_, r)| r.id == id)
}

/// The reference drawing of a page named `key` (its name in any case, or its id): on
/// the page `page`, or on the first page that has one.
pub fn on_page(prj: &Project, page: Option<usize>, key: &str) -> Result<(usize, u64), String> {
    let key = key.trim();
    let hit = |r: &RefDrawing| r.name.eq_ignore_ascii_case(key) || key.parse::<u64>().is_ok_and(|id| id == r.id);
    all(prj)
        .into_iter()
        .find_map(|(owner, r)| match owner {
            Owner::Page(i) if page.is_none_or(|p| p == i) && hit(r) => Some((i, r.id)),
            _ => None,
        })
        .ok_or_else(|| openecraft_i18n::tr_fmt!("No reference drawing {} on the page", key))
}

/// The reference drawing `id` to change.
pub fn find_mut(prj: &mut Project, id: u64) -> Option<&mut RefDrawing> {
    let (owner, _) = find(prj, id)?;
    of_mut(prj, owner)?.iter_mut().find(|r| r.id == id)
}

/// Scales of plans, 1 : n.
const SCALES: [f32; 17] = [1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 2500.0, 5000.0, 10000.0, 20000.0];

/// Adds a reference drawing of the file `path` (its DXF `dxf`) to a page or a level.
/// It takes the placement of the first reference drawing there, so that the drawings
/// of all trades share their coordinates. The first one under a level lies with its
/// origin at the building's; the first one on a page is drawn at the page's scale (a
/// scale that fits it into the drawing area when the page has none, which the page
/// then takes), its extent in the middle of the drawing area.
pub fn add(prj: &mut Project, owner: Owner, path: &str, dxf: &str) -> Result<(u64, Read), String> {
    if of_mut(prj, owner).is_none() {
        return Err(tr("No such page or level").into());
    }
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let mut r = RefDrawing { name: file.rsplit_once('.').map_or(file, |x| x.0).to_string(), path: path.replace('\\', "/"), ..Default::default() };
    let read = load(&mut r, file, dxf)?;
    match (of(prj, owner).first(), owner) {
        (Some(first), _) => (r.at, r.scale, r.angle) = (first.at, first.scale, first.angle),
        (None, Owner::Level(_)) => {}
        (None, Owner::Page(i)) => {
            let area = crate::frame::of_page(prj, i).area();
            let (w, h) = (read.bounds.width().max(1.0), read.bounds.height().max(1.0));
            let page = &mut prj.pages[i];
            if page.scale <= 1.0 {
                let fit = (w / (area.width() - 10.0).max(1.0)).max(h / (area.height() - 10.0).max(1.0));
                page.scale = SCALES.into_iter().find(|s| *s >= fit).unwrap_or(fit.ceil());
            }
            r.scale = page.scale;
            let c = read.bounds.center();
            r.at = p(area.center().x - c.x / r.scale, area.center().y + c.y / r.scale);
        }
    }
    r.id = prj.new_id();
    let id = r.id;
    of_mut(prj, owner).expect("checked above").push(r);
    Ok((id, read))
}

/// The folder linked files are found relative to: a project folder itself, else the
/// folder of the project file.
pub fn base_folder(project: &std::path::Path) -> Option<std::path::PathBuf> {
    if project.is_dir() {
        Some(project.to_path_buf())
    } else {
        project.parent().map(std::path::Path::to_path_buf)
    }
}

/// Whether the linked file changed since it was read: its modification time or size
/// differ from those noted then (an unknown one never counts).
pub fn changed(r: &RefDrawing, modified: u64, size: u64) -> bool {
    (modified != 0 && r.modified != 0 && modified != r.modified) || (size != 0 && r.size != 0 && size != r.size)
}

/// The path of the linked file of `r` for a project in the folder `folder` (none: a
/// project without a folder, only absolute paths are found).
pub fn file_path(r: &RefDrawing, folder: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let path = std::path::Path::new(&r.path);
    if r.path.is_empty() {
        None
    } else if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        folder.map(|f| f.join(path))
    }
}

/// The path to store for the file `file` of a project in the folder `folder`: relative
/// to it where the file lies inside it or beside it, else as it is.
pub fn stored_path(file: &std::path::Path, folder: Option<&std::path::Path>) -> String {
    let plain = || file.to_string_lossy().replace('\\', "/");
    let Some(folder) = folder else { return plain() };
    let mut up = String::new();
    for base in folder.ancestors().take(3) {
        if let Ok(rest) = file.strip_prefix(base) {
            return format!("{up}{}", rest.to_string_lossy().replace('\\', "/"));
        }
        up.push_str("../");
    }
    plain()
}

#[cfg(test)]
mod tests;
