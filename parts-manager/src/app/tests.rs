use super::*;
use openecraft_parts::portal::Attachment;

#[test]
fn a_long_file_name_keeps_the_remove_button_in_the_row() {
    // The name was laid out on one line before the size and the button and pushed them
    // out of the window (#774).
    let name = format!("{}.pdf", "Operating_instructions_contactor_3RT2015_all_variants_".repeat(4));
    let file = Attachment { id: "f1".into(), name, kind: AttachmentKind::Manual, size: 2_345_678 };
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|s| s.debug.show_interactive_widgets = true);
    let mut row = egui::Rect::NOTHING;
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            row = ui.allocate_ui(egui::vec2(320.0, 40.0), |ui| file_row(ui, 0, &file, "https://example.com/f1".into(), true)).response.rect;
        });
        out.textures_delta.clear();
    }
    let remove = ctx.viewport(|v| {
        let w = &v.this_pass.widgets;
        w.layers().flat_map(|(_, l)| l.iter()).find(|r| w.info(r.id).and_then(|i| i.label.as_deref()) == Some("🗑")).map(|r| r.rect)
    });
    let remove = remove.expect("remove button shown");
    assert!(row.width() <= 321.0 && remove.right() <= row.right() + 1.0 && remove.left() >= row.left(), "{remove:?} in {row:?}");
}
