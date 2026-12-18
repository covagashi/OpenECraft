use super::*;
use crate::style::Density;

/// The heights of an entry of File's left column and of a row of the recent projects in `d`.
fn heights(d: Density) -> (f32, f32) {
    let ctx = egui::Context::default();
    crate::style::apply(&ctx);
    crate::style::density(&ctx, d);
    let recent = crate::recent::Recent { path: "/projects/plant.oecproj".into(), date: "2026-12-17".into(), pinned: true };
    let mut h = (0.0, 0.0);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        h.0 = backstage_entry(ui, Icon::File, "Open", Some('O'), false, false).rect.height();
        h.1 = ui.scope(|ui| recent_row(ui, &recent, false)).response.rect.height();
    })
    .textures_delta
    .clear();
    h
}

#[test]
fn the_rows_of_file_grow_from_compact_to_touch() {
    assert_eq!(heights(Density::Compact), (30.0, 44.0), "the desktop as before");
    let all = Density::ALL.map(heights);
    for pair in all.windows(2) {
        assert!(pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1, "{all:?}");
    }
}
