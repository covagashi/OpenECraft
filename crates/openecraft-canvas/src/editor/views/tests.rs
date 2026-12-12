use super::*;
use egui::{Pos2, RawInput, Rect};
use openecraft_core::analysis::Analysis;
use openecraft_core::index::Index;
use openecraft_core::sample::demo_project;

/// A frame of the page editor in a window of `size` at `time` seconds.
fn draw(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, size: Vec2, time: f64) {
    let idx = Index::build(prj);
    let an = Analysis::build(prj);
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(time), ..Default::default() };
    ctx.run_ui(input, |ui| {
        ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, &idx, &an);
    })
    .textures_delta
    .clear();
}

/// The point of the page in the middle of the canvas.
fn middle(ed: &Editor) -> Vec2 {
    (ed.canvas_size / 2.0 - ed.offset) / ed.zoom
}

const BIG: Vec2 = vec2(1200.0, 800.0);

#[test]
fn view_back_goes_to_the_page_and_the_zoom_left() {
    let (ctx, mut prj) = (egui::Context::default(), demo_project());
    assert!(prj.pages.len() >= 2);
    let mut e = Editor::default();
    draw(&mut e, &ctx, &mut prj, 0, BIG, 0.0);
    assert!(!e.can_step_view(&prj, false), "the first fit is no view left");
    e.zoom_center(2.0);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.0);
    let zoomed = e.zoom;
    // A jump to another page.
    draw(&mut e, &ctx, &mut prj, 1, BIG, 3.0);
    assert!(e.can_step_view(&prj, false));
    assert_eq!(e.step_view(&prj, false), Some(0));
    // The view is set once its page is drawn, and that is no new entry.
    draw(&mut e, &ctx, &mut prj, 0, BIG, 3.1);
    assert_eq!(e.zoom, zoomed);
    assert!(e.can_step_view(&prj, false), "the fit before the zoom");
    assert!(e.can_step_view(&prj, true));
    assert_eq!(e.step_view(&prj, true), Some(1));
    draw(&mut e, &ctx, &mut prj, 1, BIG, 3.2);
    assert!(!e.can_step_view(&prj, true));
}

#[test]
fn two_steps_before_a_draw_lose_no_view() {
    let (ctx, mut prj) = (egui::Context::default(), demo_project());
    let mut e = Editor::default();
    draw(&mut e, &ctx, &mut prj, 0, BIG, 0.0);
    // Views a (the fit), b, c, d, each zoom step after a pause.
    let mut zooms = vec![e.zoom];
    for t in 1..=3 {
        e.zoom_center(1.5);
        draw(&mut e, &ctx, &mut prj, 0, BIG, t as f64);
        zooms.push(e.zoom);
    }
    // Back twice from d without a draw between: b.
    assert_eq!(e.step_view(&prj, false), Some(0));
    assert_eq!(e.step_view(&prj, false), Some(0));
    draw(&mut e, &ctx, &mut prj, 0, BIG, 5.0);
    assert_eq!(e.zoom, zooms[1]);
    // Forward: c, then d, each once.
    for (i, t) in [(2, 5.1), (3, 5.2)] {
        assert_eq!(e.step_view(&prj, true), Some(0));
        draw(&mut e, &ctx, &mut prj, 0, BIG, t);
        assert_eq!(e.zoom, zooms[i]);
    }
    assert!(!e.can_step_view(&prj, true));
}

#[test]
fn nothing_is_kept_while_the_page_waits_for_a_canvas_to_fit_in() {
    let (ctx, mut prj) = (egui::Context::default(), demo_project());
    let mut e = Editor::default();
    // A canvas too small to fit the page in: the zoom steps are no views.
    for t in 0..5 {
        draw(&mut e, &ctx, &mut prj, 0, vec2(180.0, 120.0), t as f64 * 0.05);
        e.zoom_center(1.25);
    }
    assert!(e.fit_pending);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.0);
    assert!(!e.fit_pending);
    assert!(!e.can_step_view(&prj, false), "the view before the first fit was never seen");
    // Zoom steps 0.1 s apart: one entry.
    for t in 1..=3 {
        e.zoom_center(1.25);
        draw(&mut e, &ctx, &mut prj, 0, BIG, 2.0 + 0.1 * t as f64);
    }
    e.step_view(&prj, false);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 3.0);
    assert!(!e.can_step_view(&prj, false));
}

#[test]
fn a_fit_on_the_same_page_is_kept_apart_from_the_zoom_around_it() {
    let (ctx, mut prj) = (egui::Context::default(), demo_project());
    let mut e = Editor::default();
    draw(&mut e, &ctx, &mut prj, 0, BIG, 0.0);
    let fitted = e.zoom;
    e.zoom_center(1.25);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.0);
    let before = e.zoom;
    // The page is fitted again (another frame size, Fit page) 0.1 s later, then zoomed.
    e.fit_pending = true;
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.1);
    e.zoom_center(1.25);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.2);
    let mut seen = Vec::new();
    let mut t = 2.0;
    while e.step_view(&prj, false).is_some() {
        draw(&mut e, &ctx, &mut prj, 0, BIG, t);
        seen.push(e.zoom);
        t += 1.0;
    }
    assert_eq!(seen, [fitted, before, fitted]);
}

#[test]
fn a_view_comes_back_with_its_middle_in_a_canvas_of_another_size() {
    let (ctx, mut prj) = (egui::Context::default(), demo_project());
    let mut e = Editor::default();
    draw(&mut e, &ctx, &mut prj, 0, BIG, 0.0);
    e.zoom_center(3.0);
    draw(&mut e, &ctx, &mut prj, 0, BIG, 1.0);
    let (zoom, centre) = (e.zoom, middle(&e));
    draw(&mut e, &ctx, &mut prj, 1, BIG, 2.0);
    assert_eq!(e.step_view(&prj, false), Some(0));
    draw(&mut e, &ctx, &mut prj, 0, vec2(700.0, 500.0), 3.0);
    assert_eq!(e.zoom, zoom);
    assert!((middle(&e) - centre).length() < 1e-2, "{:?} {centre:?}", middle(&e));
    // A smaller window alone is no change of the view.
    draw(&mut e, &ctx, &mut prj, 0, vec2(600.0, 400.0), 4.0);
    assert_eq!(e.step_view(&prj, true), Some(1));
    assert_eq!(e.step_view(&prj, false), Some(0), "forward and back again: no entry of the smaller window between");
}

#[test]
fn views_of_a_deleted_page_are_skipped_and_a_new_project_forgets_them() {
    let mut prj = demo_project();
    let mut e = Editor { fit_pending: false, ..Default::default() };
    e.track_view(&prj, 0, 0.0);
    e.track_view(&prj, 1, 1.0);
    e.track_view(&prj, 2, 2.0);
    prj.pages.remove(1);
    assert_eq!(e.step_view(&prj, false), Some(0), "page 2 went: back to the first page");
    assert!(!e.can_step_view(&prj, false));
    assert!(e.can_step_view(&prj, true));
    e.project_replaced();
    assert!(!e.can_step_view(&prj, true) && !e.can_step_view(&prj, false));
}
