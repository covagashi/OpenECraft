use super::*;
use crate::model::panel::{Building, Level};
use crate::model::Page;

/// A DXF file from `code value` pairs (one per line).
fn drawing(tables: &str, entities: &str) -> String {
    let body = |s: &str| s.trim().lines().flat_map(|l| l.trim().splitn(2, ' ').map(str::to_string).collect::<Vec<_>>()).collect::<Vec<_>>().join("\n");
    let mut out = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    for (name, content) in [("TABLES", tables), ("ENTITIES", entities)] {
        out.push_str(&format!("0\nSECTION\n2\n{name}\n"));
        if !content.trim().is_empty() {
            out.push_str(&body(content));
            out.push('\n');
        }
        out.push_str("0\nENDSEC\n");
    }
    out.push_str("0\nEOF\n");
    out
}

/// An architect's floor plan, 10 m wide: walls (red), furniture (off) and a room name.
fn plan() -> String {
    drawing(
        "0 TABLE\n2 LAYER\n0 LAYER\n2 WALLS\n70 0\n62 1\n0 LAYER\n2 FURNITURE\n70 0\n62 -3\n0 ENDTAB",
        "0 LINE\n8 WALLS\n10 0\n20 0\n11 10000\n21 0\n\
         0 LINE\n8 WALLS\n10 10000\n20 0\n11 10000\n21 6000\n\
         0 CIRCLE\n8 FURNITURE\n10 5000\n20 3000\n40 500\n\
         0 TEXT\n8 WALLS\n10 1000\n20 1000\n40 250\n1 Kitchen",
    )
}

#[test]
fn a_drawing_decodes_with_its_layers_and_extent() {
    let g = Geometry::decode(&plan()).unwrap();
    assert_eq!(g.items.len(), 4);
    let walls = g.layers.iter().find(|l| l.name == "WALLS").unwrap();
    assert!(walls.visible && walls.print);
    assert_eq!(walls.color, Some([255, 0, 0]));
    assert!(!g.layers.iter().find(|l| l.name == "FURNITURE").unwrap().visible, "a layer switched off in the drawing starts hidden");
    assert!(g.bounds.min.x.abs() < 1e-3 && (g.bounds.max.x - 10000.0).abs() < 1e-3 && (g.bounds.max.y - 6000.0).abs() < 1e-3);
    assert!(Geometry::decode(&drawing("", "")).is_err(), "an empty drawing is refused");
}

#[test]
fn the_embedded_copy_holds_the_drawing() {
    let doc = embed("C:/plans/Ground floor.dwg", &plan());
    assert_eq!(doc.name, "Ground floor.zip");
    assert_eq!(dxf(&doc).unwrap(), plan());
}

#[test]
fn points_of_the_drawing_land_at_the_origin_plus_their_scaled_coordinates() {
    let r = RefDrawing { at: p(100.0, 200.0), scale: 50.0, angle: 30.0, ..Default::default() };
    let q = r.place(p(5000.0, 0.0));
    let (sin, cos) = 30f32.to_radians().sin_cos();
    assert!((q.x - (100.0 + 100.0 * cos)).abs() < 1e-3 && (q.y - (200.0 - 100.0 * sin)).abs() < 1e-3, "{q:?}");
    let back = r.unplace(q);
    assert!((back.x - 5000.0).abs() < 1e-2 && back.y.abs() < 1e-2, "{back:?}");
    assert_eq!(RefDrawing::default().place(p(10.0, 20.0)), p(10.0, -20.0), "y runs up in the drawing, down on the page");
}

fn project() -> Project {
    let mut prj = Project::default();
    prj.pages.clear();
    prj.pages.push(Page::new(1, "1", "Ground floor", crate::model::PageKind::Schematic));
    prj
}

#[test]
fn the_first_drawing_on_a_page_fits_at_a_standard_scale_and_the_next_shares_its_coordinates() {
    let mut prj = project();
    let (id, read) = add(&mut prj, Owner::Page(0), "../architect/Ground floor.dwg", &plan()).unwrap();
    assert_eq!((read.elements, read.layers), (4, 2));
    let scale = prj.pages[0].scale;
    assert!(SCALES.contains(&scale) && scale > 1.0, "the page takes a scale: {scale}");
    let r = &prj.pages[0].graphics().ref_drawings()[0];
    assert_eq!((r.id, r.name.as_str(), r.path.as_str(), r.scale), (id, "Ground floor", "../architect/Ground floor.dwg", scale));
    // The middle of the drawing lies in the middle of the drawing area.
    let area = crate::frame::of_page(&prj, 0).area();
    let c = r.place(p(5000.0, 3000.0));
    assert!((c.x - area.center().x).abs() < 1e-2 && (c.y - area.center().y).abs() < 1e-2, "{c:?}");
    // Every corner of the drawing is inside the area.
    for q in [p(0.0, 0.0), p(10000.0, 6000.0)] {
        assert!(area.contains(r.place(q)), "{q:?} at {:?}", r.place(q));
    }
    prj.pages[0].graphics_mut().ref_drawings_mut()[0].at = p(30.0, 40.0);
    let (other, _) = add(&mut prj, Owner::Page(0), "hvac.dxf", &plan()).unwrap();
    let r2 = prj.pages[0].graphics().ref_drawings().iter().find(|r| r.id == other).unwrap();
    assert_eq!((r2.at, r2.scale, r2.name.as_str()), (p(30.0, 40.0), scale, "hvac"));
}

#[test]
fn a_page_with_a_scale_keeps_it() {
    let mut prj = project();
    prj.pages[0].scale = 20.0;
    add(&mut prj, Owner::Page(0), "plan.dxf", &plan()).unwrap();
    assert_eq!((prj.pages[0].scale, prj.pages[0].graphics().ref_drawings()[0].scale), (20.0, 20.0));
}

#[test]
fn reading_a_new_revision_keeps_the_placement_and_the_switched_layers() {
    let mut prj = project();
    let (id, _) = add(&mut prj, Owner::Page(0), "plan.dxf", &plan()).unwrap();
    let r = find_mut(&mut prj, id).unwrap();
    r.at = p(12.0, 34.0);
    r.layers.iter_mut().find(|l| l.name == "WALLS").unwrap().print = false;
    r.layers.iter_mut().find(|l| l.name == "FURNITURE").unwrap().visible = true;
    let before = r.file.clone();
    let revision = drawing(
        "0 TABLE\n2 LAYER\n0 LAYER\n2 WALLS\n70 0\n62 3\n0 LAYER\n2 FURNITURE\n70 0\n62 -3\n0 LAYER\n2 DOORS\n70 0\n62 5\n0 ENDTAB",
        "0 LINE\n8 WALLS\n10 0\n20 0\n11 12000\n21 0\n0 LINE\n8 DOORS\n10 0\n20 0\n11 900\n21 900",
    );
    let read = load(r, "plan.dxf", &revision).unwrap();
    assert_eq!(read.elements, 2);
    assert_eq!(r.at, p(12.0, 34.0));
    assert_ne!(r.file, before);
    let walls = r.layer("walls").unwrap();
    assert!(walls.visible && !walls.print, "the user's state stays");
    assert_eq!(walls.color, Some([0, 255, 0]), "the colour is the drawing's");
    assert!(r.layer("FURNITURE").unwrap().visible, "shown by the user, though off in the drawing");
    assert!(r.layer("DOORS").unwrap().visible, "a new layer takes the drawing's state");
    assert_eq!(geometry(r).as_ref().as_ref().unwrap().items.len(), 2, "the new revision is drawn");
}

#[test]
fn a_drawing_under_a_level_lies_at_the_building_origin() {
    let mut prj = project();
    prj.layout.buildings.push(Building { levels: vec![Level { id: 77, name: "GF".into(), ..Default::default() }], ..Default::default() });
    let (id, _) = add(&mut prj, Owner::Level(77), "plan.dxf", &plan()).unwrap();
    let (owner, r) = find(&prj, id).unwrap();
    assert_eq!(owner, Owner::Level(77));
    assert_eq!((r.at, r.scale), (p(0.0, 0.0), 1.0));
    assert_eq!(r.place(p(5000.0, 3000.0)), p(5000.0, -3000.0));
    assert_eq!(all(&prj).len(), 1);
    assert!(add(&mut prj, Owner::Level(78), "plan.dxf", &plan()).is_err(), "no such level");
}

#[test]
fn the_geometry_is_decoded_once() {
    let mut r = RefDrawing::default();
    load(&mut r, "plan.dxf", &plan()).unwrap();
    let copy = RefDrawing { file: crate::model::document::Document { name: r.file.name.clone(), data: r.file.data.to_string().into() }, ..r.clone() };
    let (a, b) = (geometry(&r), geometry(&r));
    assert!(Arc::ptr_eq(&a, &b));
    // The same copy read again (by another test too) is not decoded again.
    let c = geometry(&copy);
    assert!(Arc::ptr_eq(&c, &geometry(&copy)) && *a == *c);
    let broken = RefDrawing { file: crate::model::document::Document { name: "x.zip".into(), data: "not base64!".to_string().into() }, ..Default::default() };
    assert!(geometry(&broken).is_err());
}

#[test]
fn linked_files_are_found_relative_to_the_project_folder() {
    let folder = std::path::Path::new("/work/hall.oecproj");
    assert_eq!(stored_path(std::path::Path::new("/work/hall.oecproj/refs/a.dwg"), Some(folder)), "refs/a.dwg");
    assert_eq!(stored_path(std::path::Path::new("/work/architect/a.dwg"), Some(folder)), "../architect/a.dwg");
    assert_eq!(stored_path(std::path::Path::new("/work/architect/a.dwg"), None), "/work/architect/a.dwg");
    let r = RefDrawing { path: "../architect/a.dwg".into(), ..Default::default() };
    assert_eq!(file_path(&r, Some(folder)), Some(folder.join("../architect/a.dwg")));
    assert_eq!(file_path(&r, None), None);
    assert_eq!(file_path(&RefDrawing::default(), Some(folder)), None);
}

/// A source that counts its loads and hands out a reference drawing on page 2 alone.
#[derive(Default)]
struct Counted(std::sync::atomic::AtomicUsize);

impl crate::model::page_graphics::GraphicsSource for Counted {
    fn load(&self, page: u64, hash: &str) -> Result<(crate::model::page_graphics::Drawing, String), String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut pg = Page::default();
        if page == 2 {
            pg.graphics_mut().ref_drawings_mut().push(RefDrawing { id: 7, ..Default::default() });
        }
        Ok((pg.graphics().to_drawing(), hash.to_string()))
    }
}

/// Review of PR 9: the list of the reference drawings loads only the pages on disk that have
/// one (their summary), not every drawing of the project.
#[test]
fn the_list_loads_only_the_pages_with_a_reference_drawing() {
    let source = std::sync::Arc::new(Counted::default());
    let mut with = Page::default();
    with.graphics_mut().ref_drawings_mut().push(RefDrawing { id: 7, ..Default::default() });
    let summary = with.graphics().summary();
    let mut prj = Project { pages: vec![Page::default(); 3], ..Default::default() };
    for (i, pg) in prj.pages.iter_mut().enumerate() {
        pg.id = i as u64 + 1;
        let summary = if i == 1 { summary.clone() } else { Default::default() };
        pg.put_on_disk(source.clone(), "h".into(), summary);
    }
    assert_eq!(all(&prj).iter().map(|(owner, r)| (*owner, r.id)).collect::<Vec<_>>(), [(Owner::Page(1), 7)]);
    assert_eq!(source.0.load(std::sync::atomic::Ordering::SeqCst), 1, "only the page with a reference drawing is loaded");
}
