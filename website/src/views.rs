//! The canvases of the website: the page editor and the panel layout view of the
//! editor (`openecraft-canvas`), each as an application of its own on the project of
//! the shared [`Studio`].

use crate::studio::Studio;
use openecraft_canvas::simulation::reading_ui;
use openecraft_core::engine::{CopyOnWrite, Origin};
use openecraft_i18n::tr;
use openecraft_shell::{shortcuts, style};

/// What a canvas shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The page editor with the page chosen on the website.
    Schematic,
    /// The panel layout: front view or 3D.
    Layout,
}

impl Kind {
    /// The kind by its name on the page.
    pub fn from_name(name: &str) -> Option<Kind> {
        match name {
            "schematic" => Some(Kind::Schematic),
            "layout" => Some(Kind::Layout),
            _ => None,
        }
    }
}

/// Fonts, spacing and the dark theme of the website.
pub fn setup(ctx: &egui::Context) {
    openecraft_ui::fonts::install(ctx, &[]);
    openecraft_ui::fonts::follow_language(ctx);
    style::apply(ctx);
    ctx.set_theme(egui::Theme::Dark);
}

/// Draws a canvas: what the editor does around its views every frame (keys and
/// gestures, the analysis before, the undo step after) with the view in between.
pub fn show(ui: &mut egui::Ui, kind: Kind, studio: &mut Studio, gl: bool) {
    let ctx = ui.ctx().clone();
    style::set_dark(ui.visuals().dark_mode);
    openecraft_ui::nav::set(&ctx, studio.editor.gestures.nav(Default::default()));
    shortcuts::set(&ctx, &studio.editor.shortcuts);
    let pointer_down = ctx.input(|i| i.pointer.any_down());
    let busy = studio.editor.busy() || studio.panel.busy();
    studio.session.refresh(&studio.plugins, pointer_down || busy);
    egui::CentralPanel::default().show(ui, |ui| {
        if studio.session.opening().is_some() {
            ui.centered_and_justified(|ui| ui.label(tr("Loading…")));
            studio.session.opening_shown();
            ctx.request_repaint();
            return;
        }
        match kind {
            Kind::Schematic => schematic(ui, studio),
            Kind::Layout => {
                studio.panel.gpu_3d = gl;
                studio.panel.keys_active = true;
                let s = &mut studio.session;
                let mut prj = CopyOnWrite::new(&s.prj);
                studio.panel.canvas_on(ui, &mut prj, &s.analysis, &studio.parts);
                let ops = prj.ops();
                if let Err(e) = s.apply_typed(ops) {
                    studio.panel.status = e.to_string();
                }
                // The context menus only ask for Delete completely: the step of the editor's command.
                if studio.panel.take_delete_request() {
                    delete_completely(s, &mut studio.panel);
                }
            }
        }
    });
    let idle = !ctx.input(|i| i.pointer.any_down()) && ctx.memory(|m| m.focused().is_none());
    if studio.session.commit(idle && !studio.editor.busy() && !studio.panel.busy()) {
        studio.repaint();
    }
}

/// Delete completely of the layout's context menus, as one undo step (`delete_layout_completely`, as in the
/// editor); its status line says what was deleted, or why nothing was.
fn delete_completely(s: &mut openecraft_session::session::Session, panel: &mut openecraft_canvas::panel_ui::PanelUi) {
    let step = s.edit_typed(Origin::Editor, "delete_layout_completely", |prj| {
        let mut next = prj.clone();
        panel.delete_selection_completely(&mut next);
        Ok(openecraft_core::engine::diff(prj, &next))
    });
    if let Err(e) = step {
        panel.status = e;
    }
}

fn schematic(ui: &mut egui::Ui, studio: &mut Studio) {
    studio.session.clamp_page();
    let (seconds, phase, hold) = ui.input(|i| (f64::from(i.stable_dt.min(0.1)), i.time.fract() as f32, i.modifiers.shift));
    studio.simulation_frame(seconds, phase);
    let simulating = studio.sim.running();
    if simulating {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    let s = &mut studio.session;
    studio.editor.keys_active = true;
    let index = std::mem::take(&mut s.index);
    // As in the editor: a frame that writes the page gives its change as an edit that stays open.
    let mut prj = CopyOnWrite::with_copy(&s.prj, studio.page_copy.take(&s.prj));
    let out = studio.editor.ui(ui, &mut prj, s.page, &index, &s.analysis);
    let ops = prj.ops();
    let copy = prj.into_copy().filter(|_| studio.editor.busy());
    s.index = index;
    if let Some(message) = out.message {
        studio.message = message;
    }
    match s.apply_typed(ops) {
        Ok(()) => studio.page_copy.keep(&s.prj, copy),
        Err(e) => studio.message = e.to_string(),
    }
    if let Some(url) = out.open_url {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
    if let Some((page, id)) = out.goto {
        studio.goto(page, id);
    }
    if !simulating {
        return;
    }
    // The pointer reads like an instrument, a click operates what is there.
    if let Some(resp) = out.response.filter(|r| r.hovered()) {
        if let Some(reading) = studio.reading() {
            resp.on_hover_ui_at_pointer(|ui| reading_ui(ui, &reading));
        }
    }
    if let Some(at) = out.clicked {
        studio.simulation_click(at, hold);
    }
}

#[cfg(test)]
mod tests;
