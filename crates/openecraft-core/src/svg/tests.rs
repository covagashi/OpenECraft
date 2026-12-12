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

#[test]
fn designations_on_the_preferred_side_are_written_where_the_editor_draws_them() {
    use crate::symbols::{LabelSide, Prim};
    use crate::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    let x = [0.0, 5.0, 10.0, 15.0];
    prj.symbols.push(UserSymbol {
        key: "user:four_pole".into(),
        prims: x.iter().map(|x| Prim::Line { a: p(*x, 0.0), b: p(*x, 5.0), dashed: false }).collect(),
        pins: x.iter().enumerate().map(|(k, x)| UserPin { pos: p(*x, 0.0), label: (2 * k + 1).to_string(), internal: false }).collect(),
        pin_label_sides: (0..4).map(|i| (i, LabelSide::Right)).collect(),
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:four_pole".into(), pos: p(100.0, 100.0), rot: 1, pins: ["1", "3", "5", "7"].map(String::from).to_vec(), ..Default::default() });
    let an = crate::analysis::Analysis::build(&prj);
    let def = prj.symbol("user:four_pole").unwrap();
    let places = crate::render::pin_label_places(&prj, &an.index, 0, &def, &prj.pages[0].symbols[0]);
    assert_eq!(places.len(), 4);
    let svg = page_svg_with(&prj, &an, 0);
    for l in places {
        assert_eq!(l.side, LabelSide::Right);
        let at = format!("<text x=\"{:.2}\" y=\"{:.2}\"", l.pos.x, l.pos.y + crate::render::SMALL_SIZE * crate::render::baseline(l.v));
        assert!(svg.lines().any(|line| line.starts_with(&at) && line.ends_with(&format!(">{}</text>", l.text))), "{at} {}", l.text);
    }
}
