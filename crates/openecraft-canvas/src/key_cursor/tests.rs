use super::*;
use openecraft_core::model::{Shape, SymbolInst, Wire};

#[test]
fn arrows_move_the_selection_only_while_the_cursor_is_hidden() {
    assert_eq!(arrows(false, true), Arrows::Selection);
    assert_eq!(arrows(false, false), Arrows::Cursor, "nothing selected: the arrows show the cursor");
    assert_eq!(arrows(true, true), Arrows::Cursor, "the cursor shown keeps the arrows");
    assert_eq!(arrows(true, false), Arrows::Cursor);
}

#[test]
fn the_cursor_steps_by_the_increment_and_stays_on_the_page() {
    let size = p(420.0, 297.0);
    assert_eq!(step(p(40.0, 40.0), Dir::Right, 4.0, size), p(44.0, 40.0));
    assert_eq!(step(p(40.0, 40.0), Dir::Left, 2.5, size), p(37.5, 40.0));
    assert_eq!(step(p(40.0, 40.0), Dir::Up, 4.0, size), p(40.0, 36.0), "up is towards y 0");
    assert_eq!(step(p(40.0, 40.0), Dir::Down, 4.0, size), p(40.0, 44.0));
    assert_eq!(step(p(4.0, 0.0), Dir::Left, 4.0, size), p(0.0, 0.0));
    assert_eq!(step(p(0.0, 0.0), Dir::Left, 4.0, size), p(0.0, 0.0));
    assert_eq!(step(p(416.0, 296.0), Dir::Right, 4.0, size), p(420.0, 296.0));
}

/// Review of #848: the edge of an A3 page at 297 mm took the cursor off the grid of 4 mm.
#[test]
fn the_edge_of_the_page_keeps_the_cursor_on_the_steps() {
    let size = p(420.0, 297.0);
    let down = step(p(40.0, 296.0), Dir::Down, 4.0, size);
    assert_eq!(down, p(40.0, 296.0));
    assert_eq!(step(down, Dir::Up, 4.0, size), p(40.0, 292.0));
    assert_eq!(on_page(p(40.0, 400.0), P::default(), 4.0, size), p(40.0, 296.0), "started beside the page");
    assert_eq!(on_page(p(-12.0, 40.0), p(1.0, 1.0), 4.0, size), p(1.0, 40.0), "steps from the base point");
    assert_eq!(on_page(p(40.0, 40.5), P::default(), 4.0, size), p(40.0, 40.5), "on the page it stays");
    assert_eq!(on_page(p(500.0, 40.0), P::default(), 0.0, size), p(420.0, 40.0));
}

#[test]
fn texts_on_hidden_layers_are_no_points() {
    use openecraft_core::model::TextItem;
    let mut prj = Project::default();
    prj.layers.push(graphics::Layer { name: "Hidden notes".into(), visible: false, ..Default::default() });
    let texts = [("", p(50.0, 50.0)), ("Hidden notes", p(60.0, 60.0))].map(|(layer, pos)| TextItem { layer: layer.into(), pos, ..Default::default() });
    prj.pages[0].texts.extend(texts);
    assert_eq!(page_points(&prj, &prj.pages[0]), vec![p(50.0, 50.0)]);
}

#[test]
fn the_cursor_starts_on_the_steps_of_the_increment_from_the_base_point() {
    let middle = p(210.0, 148.5);
    assert_eq!(start(Some(p(41.3, 38.9)), None, middle, P::default(), 4.0), p(40.0, 40.0));
    assert_eq!(start(Some(p(41.3, 38.9)), None, middle, p(1.0, 1.0), 4.0), p(41.0, 37.0), "steps counted from the base point");
    assert_eq!(start(None, Some(p(10.0, 12.0)), middle, P::default(), 4.0), p(12.0, 12.0), "the last point without a pointer");
    assert_eq!(start(None, None, middle, P::default(), 4.0), p(212.0, 148.0), "the middle of the page at last");
    assert_eq!(start(None, None, middle, P::default(), 0.0), middle);
}

#[test]
fn a_jump_takes_the_nearest_point_ahead_in_each_direction() {
    let from = p(100.0, 100.0);
    let points = [p(140.0, 100.0), p(120.0, 104.0), p(60.0, 100.0), p(100.0, 80.0), p(104.0, 160.0), p(100.0, 100.0)];
    assert_eq!(jump(from, Dir::Right, &points), Some(p(120.0, 104.0)));
    assert_eq!(jump(from, Dir::Left, &points), Some(p(60.0, 100.0)));
    assert_eq!(jump(from, Dir::Up, &points), Some(p(100.0, 80.0)));
    assert_eq!(jump(from, Dir::Down, &points), Some(p(104.0, 160.0)));
}

#[test]
fn a_jump_prefers_points_in_the_direction_to_nearer_ones_aside() {
    let from = p(100.0, 100.0);
    // (110, 70) is nearer but more aside than ahead; (150, 100) lies straight ahead.
    assert_eq!(jump(from, Dir::Right, &[p(110.0, 70.0), p(150.0, 100.0)]), Some(p(150.0, 100.0)));
    // With nothing in the cone, the point aside is taken.
    assert_eq!(jump(from, Dir::Right, &[p(110.0, 70.0)]), Some(p(110.0, 70.0)));
    // Within the cone, a point aside counts twice its distance aside.
    assert_eq!(jump(from, Dir::Right, &[p(110.0, 9.0 + 100.0), p(125.0, 100.0)]), Some(p(125.0, 100.0)));
}

#[test]
fn no_jump_without_a_point_ahead() {
    let from = p(100.0, 100.0);
    assert_eq!(jump(from, Dir::Right, &[]), None);
    assert_eq!(jump(from, Dir::Right, &[p(80.0, 100.0), p(100.0, 100.0), p(100.0, 140.0)]), None, "behind, on it, beside");
}

#[test]
fn the_points_of_a_page_are_insertion_and_element_points() {
    let mut prj = Project::default();
    let page = &mut prj.pages[0];
    page.symbols.push(SymbolInst { id: 1, sym: "coil".into(), pos: p(100.0, 100.0), ..Default::default() });
    page.wires.push(Wire { id: 2, a: p(10.0, 20.0), b: p(30.0, 20.0), ..Default::default() });
    page.graphics_mut().shapes_mut().push(Shape { id: 3, kind: ShapeKind::Polyline, pts: vec![p(50.0, 50.0), p(60.0, 70.0)], ..Default::default() });
    let points = page_points(&prj, &prj.pages[0]);
    for q in [p(100.0, 100.0), p(10.0, 20.0), p(30.0, 20.0), p(50.0, 50.0), p(60.0, 70.0)] {
        assert!(points.contains(&q), "{q:?} in {points:?}");
    }
    let def = prj.symbol("coil").expect("coil symbol");
    assert!(def.pins.len() >= 2);
    for i in 0..def.pins.len() {
        assert!(points.contains(&def.pin_world(i, p(100.0, 100.0), 0, false)), "connection point {i}");
    }
}

#[test]
fn the_cursor_is_toggled_and_belongs_to_one_page() {
    let mut c = KeyCursor::default();
    assert!(!c.active());
    c.toggle();
    assert!(c.active() && c.on(1).is_none(), "shown on the page drawn next");
    c.at = Some((1, p(4.0, 8.0)));
    c.show = false;
    assert_eq!(c.on(1), Some(p(4.0, 8.0)));
    assert_eq!(c.on(2), None);
    c.toggle();
    assert_eq!(c, KeyCursor::default());
}

/// Review of #849: the cursor crept along a spline half a millimetre a jump.
#[test]
fn a_spline_gives_the_points_it_runs_through() {
    let mut prj = Project::default();
    let pts = vec![p(50.0, 50.0), p(60.0, 70.0), p(90.0, 50.0)];
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id: 3, kind: ShapeKind::Polyline, pts: pts.clone(), spline: true, ..Default::default() });
    assert_eq!(page_points(&prj, &prj.pages[0]), pts);
}
