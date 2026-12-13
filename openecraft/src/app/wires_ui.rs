use openecraft_i18n::tr;
use super::App;
use openecraft_core::model::{JumpStyle, JumpWire, SourceBy, TeeStyle};
use egui::RichText;
pub(crate) use openecraft_panes::app::wires_ui::*;

impl App {
    pub(super) fn wires_body(&mut self, ui: &mut egui::Ui) {
        let mut edited = self.session.prj.wire_settings.clone();
        let s = &mut edited;
        ui.label(RichText::new(tr("Wires crossing without connection")).strong());
        for v in JumpStyle::ALL {
            ui.radio_value(&mut s.jump, *v, jump_title(*v));
        }
        ui.add_enabled_ui(s.jump != JumpStyle::None, |ui| {
            ui.label(tr("Jumps over the other:"));
            ui.horizontal(|ui| {
                for v in JumpWire::ALL {
                    ui.radio_value(&mut s.jump_wire, *v, jump_wire_title(*v));
                }
            });
        });
        ui.separator();
        ui.label(RichText::new(tr("T-connections")).strong());
        ui.horizontal(|ui| {
            for v in TeeStyle::ALL {
                ui.radio_value(&mut s.tee, *v, tee_title(*v));
            }
        });
        ui.weak(tr("Connections of four or more wires always have a dot."));
        ui.separator();
        ui.label(RichText::new(tr("Preview")).strong());
        preview(ui, s);
        ui.separator();
        ui.label(RichText::new(tr("Source and target of connections")).strong());
        for v in SourceBy::ALL {
            ui.radio_value(&mut s.source_by, *v, source_by_title(*v));
        }
        ui.weak(tr("A connection point set as source or target wins; Exchange source and target on a wire turns one connection round."));
        ui.separator();
        ui.label(RichText::new(tr("Moving")).strong());
        ui.checkbox(&mut s.reroute, tr("Route the connections of moved items anew"));
        if let Err(e) = open_wire_settings(&mut self.session, edited) {
            self.notify_error(ui.ctx(), e);
        }
        ui.weak(tr("Takes the way with the least weight: its length in grid steps, 1.2 per bend and 1.5 per wire crossed. Off: the wires stretch and keep their corners."));
        self.setting_row(ui, openecraft_core::settings::WARN_MOVED, tr("List a warning per line instead of reconnecting moved devices"));
        ui.weak(tr("Moving a device leaves its lines where they are; the check \"Lines left by a move\" lists each one that still ends open."));
    }
}

#[cfg(test)]
mod tests;
