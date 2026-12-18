//! Project-wide find and replace window (Edit › Find, Ctrl+F).

use openecraft_i18n::{tr, tr_fmt};
use crate::session::Session;
use super::edit_copy;
use crate::dock::{LeftTab, Pane, ToolPane};
use openecraft_core::search::{self, Hit, Kind, Query};
use egui::RichText;

#[derive(Default)]
pub struct FindUi {
    pub open: bool,
    pub query: Query,
    pub with: String,
    pub hits: Vec<Hit>,
    /// Revision of the history the hits were found in.
    pub rev: u64,
    pub searched: bool,
}

impl FindUi {
    pub fn clear_results(&mut self) {
        self.hits.clear();
        self.rev = 0;
        self.searched = false;
    }
}

pub fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Page => tr("Pages"),
        Kind::Device => tr("Devices"),
        Kind::FunctionText => tr("Function texts"),
        Kind::Text => tr("Texts"),
        Kind::WireNumber => tr("Wire numbers"),
        Kind::Terminal => tr("Terminals and pins"),
        Kind::Cable => tr("Cables"),
        Kind::Part => tr("Parts"),
        Kind::Description => tr("Descriptions"),
        Kind::Property => tr("Properties"),
    }
}

/// The pane that shows a hit without a page: parts in the parts management, cables
/// in the cables, devices and descriptions in the device navigator.
pub fn pane_of(kind: Kind) -> Option<Pane> {
    match kind {
        Kind::Part => Some(Pane::Tool(ToolPane::Parts)),
        Kind::Cable => Some(Pane::Tool(ToolPane::Cables)),
        Kind::Device | Kind::Description => Some(Pane::Navigator(LeftTab::Devices)),
        _ => None,
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct FindOut {
    /// Message about a replacement.
    pub notice: Option<String>,
    /// Select the item (page, id).
    pub jump: Option<(usize, u64)>,
    /// Show the pane of a hit without a page.
    pub show: Option<Pane>,
}

/// A click of the pane that writes: one undo step.
pub enum Step {
    /// Replaces the text of the query by the second text in the project.
    ReplaceAll(Query, String),
}

/// Runs the click `step` as one undo step (an edit still open is committed first); gives how many texts changed. A
/// replacement that finds nothing writes nothing.
pub fn find_step(session: &mut Session, step: Step) -> Result<usize, String> {
    match step {
        Step::ReplaceAll(query, with) => {
            let mut n = 0;
            edit_copy(session, "replace_all", |prj| {
                n = search::replace(prj, &query, &with);
                Ok(())
            })?;
            Ok(n)
        }
    }
}

pub fn find_pane(session: &mut Session, st: &mut FindUi, ui: &mut egui::Ui) -> FindOut {
    let mut search_now = false;
    let mut replace = false;
    let mut jump = None;
    let mut show = None;
    let rev = session.history.rev;
    let mut notice = None;
    ui.scope(|ui| {
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::row_from_right(ui, |ui| {
                search_now |= ui.button(tr("Find")).clicked();
                let w = ui.available_width().max(100.0);
                let r = ui.add(egui::TextEdit::singleline(&mut st.query.text).hint_text(tr("Text to find")).desired_width(w));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    search_now = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut st.query.case_sensitive, tr("Match case"));
                ui.checkbox(&mut st.query.whole_word, tr("Whole words"));
            });
            ui.horizontal_wrapped(|ui| {
                for k in Kind::ALL {
                    let mut on = st.query.kinds.is_empty() || st.query.kinds.contains(&k);
                    if ui.checkbox(&mut on, kind_title(k)).changed() {
                        if st.query.kinds.is_empty() {
                            st.query.kinds = Kind::ALL.to_vec();
                        }
                        st.query.kinds.retain(|x| *x != k);
                        if on {
                            st.query.kinds.push(k);
                        }
                        if st.query.kinds.len() == Kind::ALL.len() {
                            st.query.kinds.clear();
                        }
                    }
                }
            });
            openecraft_ui::ui_kit::hairline(ui);
            openecraft_ui::ui_kit::row_from_right(ui, |ui| {
                replace = ui
                    .add_enabled(!st.query.text.is_empty(), egui::Button::new(tr("Replace all")))
                    .on_hover_text(tr("Replaces in free texts, function texts, page, device and cable descriptions; released pages stay"))
                    .clicked();
                let w = ui.available_width().max(100.0);
                ui.add(egui::TextEdit::singleline(&mut st.with).hint_text(tr("Replace with")).desired_width(w));
            });
        });
        ui.add_space(6.0);
        if st.searched && st.rev != rev {
            ui.weak(tr("The project changed since the search."));
        }
        if st.searched {
            ui.label(if st.hits.len() == 1 { tr("1 found").to_string() } else { tr_fmt!("{} found", st.hits.len()) });
        }
        egui::ScrollArea::both().id_salt("find_hits").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("hits").striped(true).num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
                if !st.hits.is_empty() {
                    ui.label(RichText::new(tr("Type")).strong());
                    ui.label(RichText::new(tr("Page")).strong());
                    ui.label(RichText::new(tr("Text")).strong());
                    ui.end_row();
                }
                for h in &st.hits {
                    ui.weak(kind_title(h.kind));
                    let page = h.page.map(|p| openecraft_core::structure::page_full_name(&session.prj.pages[p])).unwrap_or_default();
                    ui.label(RichText::new(page).monospace());
                    match (h.page, pane_of(h.kind)) {
                        (Some(p), _) => {
                            if ui.link(&h.text).clicked() {
                                jump = Some((p, h.item));
                            }
                        }
                        (None, Some(pane)) => {
                            if ui.link(&h.text).on_hover_text(tr("Not on a page: shows it in its pane")).clicked() {
                                show = Some(pane);
                            }
                        }
                        (None, None) => {
                            ui.label(&h.text).on_hover_text(tr("Not on a page"));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
    if replace {
        notice = Some(match find_step(session, Step::ReplaceAll(st.query.clone(), st.with.clone())) {
            Ok(1) => tr("1 text changed").to_string(),
            Ok(n) => tr_fmt!("{} texts changed", n),
            Err(error) => error,
        });
        search_now = true;
    }
    if search_now {
        st.hits = search::find(&session.prj, &st.query);
        st.rev = session.history.rev;
        st.searched = true;
    }
    FindOut { notice, jump, show }
}
