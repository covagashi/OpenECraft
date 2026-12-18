//! Single-line and multi-line engineering: the devices of the single-line diagram and
//! the schematic with their status, and the transformation between both.

use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_core::singleline::{self, Status};
use egui::{Color32, RichText};

#[derive(Default)]
pub struct SingleLineUi {
    pub open: bool,
    /// Result of the last action.
    pub message: String,
}

pub fn status_color(s: Status) -> Color32 {
    match s {
        Status::Planned => crate::style::neutral(),
        Status::Engineered => crate::style::ok(),
        Status::NotInSingleLine => crate::style::warning(),
        Status::Mismatch => crate::style::error(),
    }
}

/// A click of the pane: one undo step each.
pub enum Step {
    /// The schematic of the single-line symbols of the page of the row and the id, on a new page.
    ToMultiline(usize, u64),
    /// The single-line diagram of the power devices after the page of the row and the id, on a new page.
    ToSingleline(usize, u64),
    /// Copies the function texts between both representations where one is empty.
    Synchronize,
}

/// What a step did.
#[derive(Debug, PartialEq)]
pub enum Done {
    /// A page was generated: its index, the symbols and the wires on it.
    Generated(usize, usize, usize),
    /// How many function texts were copied.
    Synchronized(usize),
}

/// Runs the click `step` as one undo step; a refusal gives the reason and changes nothing.
pub fn singleline_step(session: &mut Session, step: Step) -> Result<Done, String> {
    let generate = |session: &mut Session, name: &str, page: usize, id: u64, run: fn(&mut openecraft_core::model::Project, usize) -> Result<singleline::Generated, String>| {
        let mut done = None;
        edit_copy(session, name, |prj| {
            if prj.pages.get(page).map(|p| p.id) != Some(id) {
                return Err(tr("No such page").to_string());
            }
            let g = run(prj, page)?;
            done = Some(Done::Generated(g.page, g.symbols, g.wires));
            Ok(())
        })?;
        Ok(done.unwrap_or(Done::Generated(page, 0, 0)))
    };
    match step {
        Step::ToMultiline(page, id) => generate(session, "singleline_to_multiline", page, id, singleline::to_multiline),
        Step::ToSingleline(page, id) => generate(session, "singleline_to_singleline", page, id, singleline::to_singleline),
        Step::Synchronize => {
            let mut n = 0;
            edit_copy(session, "singleline_synchronize", |prj| {
                n = singleline::synchronize(prj);
                Ok(())
            })?;
            Ok(Done::Synchronized(n))
        }
    }
}

/// The sentence for what a step did; a generated page becomes the current one.
pub fn report(session: &mut Session, done: Result<Done, String>) -> String {
    match done {
        Ok(Done::Generated(page, symbols, wires)) => {
            session.page = page;
            tr_fmt!("{} symbols and {} wires generated on page {}", symbols, wires, session.prj.pages[page].name)
        }
        Ok(Done::Synchronized(n)) => tr_fmt!("{} function texts copied", n),
        Err(e) => e,
    }
}

/// Draws the pane; returns the item a click asked to jump to.
pub fn singleline_pane(session: &mut Session, st: &mut SingleLineUi, ui: &mut egui::Ui) -> Option<(usize, u64)> {
    let mut jump = None;
    let mut step = None;
    ui.scope(|ui| {
        let page = session.page;
        let page_id = session.prj.pages[page].id;
        let page_name = session.prj.pages[page].name.clone();
        let can_edit = !session.prj.pages[page].locked;
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                openecraft_ui::ui_kit::chip_mono(ui, &page_name);
                let multi = ui
                    .add_enabled(can_edit, egui::Button::new(tr("Generate schematic from this page")))
                    .on_hover_text(tr("Multi-line power symbols and conductors for the single-line symbols of the current page, on a new page"));
                if multi.clicked() {
                    step = Some(Step::ToMultiline(page, page_id));
                }
                let single = ui.button(tr("Generate single-line diagram")).on_hover_text(tr("Single-line symbols for the power devices of the schematic that have none yet, on a new overview page"));
                if single.clicked() {
                    step = Some(Step::ToSingleline(page, page_id));
                }
                if ui.button(tr("Synchronize function texts")).on_hover_text(tr("Copies function texts between both representations where one is empty")).clicked() {
                    step = Some(Step::Synchronize);
                }
            });
            ui.weak(tr("Devices are planned with single-line symbols and engineered in the multi-line schematic; both share the device tag."));
            if !st.message.is_empty() {
                ui.label(RichText::new(&st.message).small());
            }
        });
        let idx = openecraft_core::index::Index::build(&session.prj);
        let devices = singleline::devices(&session.prj, &idx);
        if devices.is_empty() {
            ui.weak(tr("No single-line symbols and no power devices in the schematic."));
            return;
        }
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("singleline").striped(true).num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
                for h in [tr("Device"), tr("Single-line"), tr("Schematic"), tr("Status")] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for d in &devices {
                    ui.label(&d.tag);
                    for side in [&d.single, &d.multi] {
                        match side {
                            Some((key, at)) => {
                                let name = session.prj.symbol(key).map(|s| tr(s.name)).unwrap_or_default();
                                let text = format!("{} ({})", name, session.prj.pages[at.0].name);
                                if ui.link(text).clicked() {
                                    jump = Some(*at);
                                }
                            }
                            None => {
                                ui.weak("–");
                            }
                        }
                    }
                    ui.colored_label(status_color(d.status), d.status.title());
                    ui.end_row();
                }
            });
        });
    });
    if let Some(step) = step {
        let done = singleline_step(session, step);
        st.message = report(session, done);
        ui.ctx().request_repaint();
    }
    jump
}
