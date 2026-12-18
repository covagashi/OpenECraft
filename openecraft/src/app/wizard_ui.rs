use super::{App, Replace};
use openecraft_core::project_wizard::{self as wizard};
use openecraft_i18n::{tr, tr_fmt};
pub(crate) use openecraft_panes::app::wizard_ui::*;

impl App {
    pub(super) fn wizard_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.wizard_ui.state.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Meter cabinet wizard"), "meter_cabinet_wizard", None);
        let mut open = !esc;
        let (mut create, mut cancel) = (false, false);
        // The steps scroll in what the screen leaves beside the title and the buttons.
        let height = (ctx.content_rect().height() - 240.0).clamp(160.0, 420.0);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.horizontal_wrapped(|ui| {
                for (i, t) in steps().into_iter().enumerate() {
                    if ui.selectable_label(s.step == i, format!("{} {t}", i + 1)).clicked() {
                        s.step = i;
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().min_scrolled_height(height).max_height(height).auto_shrink([false, false]).show(ui, |ui| match s.step {
                0 => location(ui, &mut s.w, &mut s.new_operator),
                1 => building(ui, &mut s.w),
                2 => makers(ui, &mut s.w, &s.makers, &s.plan),
                3 => cabinet_step(ui, &mut s.w, &s.plan, &s.parts),
                4 => circuits(ui, &mut s.w, &s.plan),
                _ => summary(ui, &mut s.w, &s.plan),
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.weak(tr_fmt!("{} meter places, {} cabinets", s.plan.meters.len(), s.plan.cabinets.len()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel = ui.button(tr("Cancel")).clicked();
                    if s.step + 1 < steps().len() {
                        if ui.button(tr("Next")).clicked() {
                            s.step += 1;
                        }
                    } else {
                        create = ui.add_enabled(!s.plan.cabinets.is_empty(), egui::Button::new(tr("Create project"))).clicked();
                    }
                    if s.step > 0 && ui.button(tr("Back")).clicked() {
                        s.step -= 1;
                    }
                });
            });
        });
        // The name and the address do not change the plan: typing them plans nothing.
        if planned(&s.w) != s.planned {
            s.plan = wizard::plan(&s.w, &s.parts);
            s.planned = planned(&s.w);
        }
        if create {
            let prj = self.signed(wizard::project(&s.w, &s.plan, &s.parts));
            self.request_replace(ctx, Replace::Project(Box::new(prj), None));
        } else if open && !cancel {
            self.wizard_ui.state = Some(s);
        }
    }
}
