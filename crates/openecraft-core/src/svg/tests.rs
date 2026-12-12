use super::*;
use crate::geom::p;
use crate::model::*;

#[test]
fn symbol_bitmap_preserves_affine_corners_in_svg() {
    let image = ImageItem {
        file: crate::document::Document { name: "sample.png".into(), data: "AA==".to_string().into() },
        ..Default::default()
    };
    let corners = [p(12., 20.), p(12., 26.), p(8., 26.), p(8., 20.)];
    let svg = drawing_svg(30., 30., |draw| draw.image_quad(&image, &corners));
    assert!(svg.contains("matrix(0.000000 6.000000 -4.000000 0.000000 12.000000 20.000000)"));
    assert!(svg.contains("data:image/png;base64,AA=="));
}

/// The demo with a note on a layer that is not printed on the page of the main function
/// of a device whose contacts are on other pages, that page and the symbol of the main function.
fn page_with_cross_references() -> (Project, usize, u64) {
    let mut prj = crate::sample::demo_project();
    let index = crate::index::Index::build(&prj);
    let (page, id) = index.devices.values().find_map(|d| d.mains.first().filter(|_| !d.auxs.is_empty()).map(|m| (m.page, m.sym_id))).expect("a device with contacts");
    prj.layers.push(crate::model::graphics::Layer { print: false, ..crate::model::graphics::Layer::new("Notes") });
    let note = prj.new_id();
    prj.pages[page].texts.push(TextItem { id: note, pos: p(40., 40.), text: "hidden note".into(), layer: "Notes".into(), ..Default::default() });
    (prj, page, id)
}

#[test]
fn a_preview_shows_each_option() {
    let (prj, page, id) = page_with_cross_references();
    let an = crate::analysis::Analysis::build(&prj);
    let base = Preview { cross_references: true, selected: vec![id], ..Preview::default() };
    let shown = |change: fn(&mut Preview)| {
        let mut preview = base.clone();
        change(&mut preview);
        page_preview(&prj, &an, page, &preview)
    };
    let plain = shown(|_| {});
    assert!(plain.contains("viewBox=\"0 0 420 297\"") && plain.contains("#1a3d8f") && !plain.contains("hidden note"), "the whole page with its cross references");
    let black = shown(|p| p.black_white = true);
    assert!(black != plain && !black.contains("#1a3d8f"), "black and white");
    let centred = shown(|p| p.centre_view = true);
    assert!(!centred.contains("viewBox=\"0 0 420 297\"") && centred.contains("viewBox="), "the area around the selection");
    let invisible = shown(|p| p.invisible_objects = true);
    assert!(invisible.contains("hidden note"), "the items of a layer that is not printed");
    let no_refs = shown(|p| p.cross_references = false);
    assert!(no_refs != plain && !no_refs.contains("#1a3d8f"), "without cross references");
    let both = shown(|p| {
        p.black_white = true;
        p.cross_references = false;
    });
    assert!(both.matches("<text").count() < black.matches("<text").count(), "without cross references in black and white too (a plot style changes their ink)");
    let nothing = page_preview(&prj, &an, page, &Preview { centre_view: true, ..Preview::default() });
    assert!(nothing.contains("viewBox=\"0 0 420 297\""), "nothing selected: the whole page");
}
