use openecraft_i18n::tr;
use super::App;
use openecraft_core::model::{JumpStyle, JumpWire, SourceBy, TeeStyle};
pub(crate) use openecraft_panes::app::wires_ui::*;

impl App {
    pub(super) fn wires_body(&mut self, ui: &mut egui::Ui) {
        let mut edited = self.session.prj.wire_settings.clone();
        let s = &mut edited;
        openecraft_panes::ui_kit::card(ui, |ui| {
            openecraft_panes::ui_kit::card_header(ui, tr("Wires crossing without connection"));
            for v in JumpStyle::ALL {
                ui.radio_value(&mut s.jump, *v, jump_title(*v));
            }
            ui.add_enabled_ui(s.jump != JumpStyle::None, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Jumps over the other:"));
                    for v in JumpWire::ALL {
                        ui.radio_value(&mut s.jump_wire, *v, jump_wire_title(*v));
                    }
                });
            });
            openecraft_panes::ui_kit::hairline(ui);
            openecraft_panes::ui_kit::card_header(ui, tr("T-connections"));
            ui.horizontal_wrapped(|ui| {
                for v in TeeStyle::ALL {
                    ui.radio_value(&mut s.tee, *v, tee_title(*v));
                }
            });
            ui.weak(tr("Connections of four or more wires always have a dot."));
            openecraft_panes::ui_kit::hairline(ui);
            openecraft_panes::ui_kit::card_header(ui, tr("Preview"));
            preview(ui, s);
        });
        openecraft_panes::ui_kit::card(ui, |ui| {
            openecraft_panes::ui_kit::card_header(ui, tr("Source and target of connections"));
            for v in SourceBy::ALL {
                ui.radio_value(&mut s.source_by, *v, source_by_title(*v));
            }
            ui.weak(tr("A connection point set as source or target wins; Exchange source and target on a wire turns one connection round."));
        });
        let mut reroute_changed = false;
        openecraft_panes::ui_kit::card(ui, |ui| {
            openecraft_panes::ui_kit::card_header(ui, tr("Moving"));
            reroute_changed = ui.checkbox(&mut s.reroute, tr("Route the connections of moved items anew")).changed();
            ui.weak(tr("Takes the way with the least weight: its length in grid steps, 1.2 per bend and 1.5 per wire crossed. Off: the wires stretch and keep their corners."));
        });
        let _ = reroute_changed;
        if let Err(e) = open_wire_settings(&mut self.session, edited) {
            self.notify_error(ui.ctx(), e);
        }
        openecraft_panes::ui_kit::card(ui, |ui| {
            self.setting_row(ui, openecraft_core::settings::WARN_MOVED, tr("List a warning per line instead of reconnecting moved devices"));
            ui.weak(tr("Moving a device leaves its lines where they are; the check \"Lines left by a move\" lists each one that still ends open."));
        });
    }
}

#[cfg(test)]
mod tests;
