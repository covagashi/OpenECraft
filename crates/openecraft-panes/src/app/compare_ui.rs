//! Compare window: differences of the project to a baseline, a revision or another
//! project file; selected differences are taken over. Baselines are created and
//! deleted here.

use openecraft_ui::icons::{self, Icon};
use super::edit_copy;
use crate::session::Session;
use openecraft_core::compare::{self, Difference, Item};
use openecraft_core::model::Project;
use openecraft_core::revision::ChangeKind;
use egui::{Color32, RichText};
use openecraft_i18n::{tr, tr_fmt};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct CompareUi {
    pub open: bool,
    /// Name and project compared with.
    pub source: Option<(String, Project)>,
    pub diffs: Vec<Difference>,
    /// History revision the differences were computed for.
    pub diff_rev: u64,
    /// The differences ticked, by the element: a tick follows its difference when the differences are found again.
    pub checked: BTreeSet<Item>,
    pub baseline_name: String,
    pub baseline_description: String,
}

impl CompareUi {
    /// Compares with a project file that finished loading.
    pub fn set_file(&mut self, name: &str, prj: Project) {
        self.set_source(tr_fmt!("File {}", name), prj);
        self.open = true;
    }

    /// Compares with a kept version of local changes of a shared project.
    pub fn set_kept(&mut self, name: String, prj: Project) {
        self.set_source(name, prj);
        self.open = true;
    }

    pub fn set_source(&mut self, name: String, prj: Project) {
        self.source = Some((name, prj));
        self.diff_rev = 0;
        self.checked.clear();
    }
}

pub fn kind_color(k: ChangeKind) -> Color32 {
    match k {
        ChangeKind::Added => crate::style::ok(),
        ChangeKind::Removed => crate::style::error(),
        ChangeKind::Modified => Color32::from_rgb(70, 130, 220),
    }
}

/// What taking a difference over does to the current project.
pub fn take_text(k: ChangeKind) -> &'static str {
    match k {
        ChangeKind::Added => tr("only here: taking over removes it"),
        ChangeKind::Removed => tr("only there: taking over adds it"),
        ChangeKind::Modified => tr("different: taking over replaces it"),
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct CompareOut {
    /// Message about a baseline or a take-over.
    pub notice: Option<String>,
    /// Ask for a project file to compare with.
    pub open_file: bool,
    /// Select the page (index).
    pub jump: Option<usize>,
    /// Reasons a click could not be done.
    pub errors: Vec<String>,
}

/// A click of the pane: one undo step each.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// A baseline of the name, the date, the author and the description.
    AddBaseline { name: String, date: String, author: String, description: String },
    /// Deletes the baseline of the row, the name and the date.
    DeleteBaseline(usize, String, String),
    /// Takes the items over from the source; the number is the revision of the history the differences were found at.
    TakeOver(u64, Vec<Item>),
}

/// Draws the pane; `user` is the author of a new baseline.
#[allow(clippy::too_many_lines)]
pub fn compare_pane(session: &mut Session, st: &mut CompareUi, user: &str, ui: &mut egui::Ui) -> CompareOut {
    if let Some((_, other)) = &st.source {
        if st.diff_rev != session.history.rev {
            st.diffs = compare::diff(&session.prj, other);
            st.diff_rev = session.history.rev;
            let items: BTreeSet<&Item> = st.diffs.iter().map(|d| &d.item).collect();
            st.checked.retain(|i| items.contains(i));
        }
    }
    let mut source = None;
    let mut open_file = false;
    let mut steps = Vec::new();
    let mut jump = None;
    ui.scope(|ui| {
        crate::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Compare with")).strong());
                let current_name = st.source.as_ref().map(|s| s.0.clone());
                let shown = current_name.clone().unwrap_or_else(|| tr("(choose)").to_string());
                let combo_w = (ui.available_width() - 180.0).clamp(140.0, 260.0);
                egui::ComboBox::from_id_salt("compare_source").selected_text(shown).width(combo_w).show_ui(ui, |ui| {
                    for (i, b) in session.prj.baselines.iter().enumerate() {
                        let label = tr_fmt!("Baseline {}", b.name);
                        if ui.selectable_label(current_name.as_deref() == Some(label.as_str()), tr_fmt!("Baseline {} {}", b.name, b.date)).clicked() {
                            source = Some((label, Some(i), None));
                        }
                    }
                    for (i, r) in session.prj.revisions.iter().enumerate() {
                        let label = tr_fmt!("Pages of revision {}", r.name);
                        if ui.selectable_label(current_name.as_deref() == Some(label.as_str()), &label).clicked() {
                            source = Some((label, None, Some(i)));
                        }
                    }
                });
                if icons::text_button(ui, Icon::FolderOpen, tr("Project file…")).clicked() {
                    open_file = true;
                }
            });
        });
        crate::ui_kit::card(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Baselines ({})", session.prj.baselines.len())).strong()).id_salt("baselines").show(ui, |ui| {
                ui.weak(tr("A baseline stores the whole project (pages, devices, parts, settings). Releasing a revision stores one."));
                egui::ScrollArea::horizontal().id_salt("baseline_list_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("baseline_list").striped(true).num_columns(5).spacing([10.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Name"), tr("Date"), tr("Author"), tr("Description"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (i, b) in session.prj.baselines.iter().enumerate() {
                            ui.label(&b.name);
                            ui.label(&b.date);
                            ui.label(&b.author);
                            ui.label(&b.description);
                            if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                                steps.push(Step::DeleteBaseline(i, b.name.clone(), b.date.clone()));
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.baseline_name).hint_text(tr("Name")).desired_width(120.0));
                    ui.add(egui::TextEdit::singleline(&mut st.baseline_description).hint_text(tr("Description")).desired_width(200.0));
                    if ui.add_enabled(!st.baseline_name.trim().is_empty(), egui::Button::new(tr("Create baseline"))).clicked() {
                        let (name, description) = (st.baseline_name.trim().to_string(), st.baseline_description.trim().to_string());
                        steps.push(Step::AddBaseline { name, date: openecraft_ui::io::today(), author: user.to_string(), description });
                    }
                });
            });
        });
        ui.add_space(6.0);
        let Some((name, _)) = &st.source else {
            ui.weak(tr("Choose a baseline, a revision or a project file to compare the project with."));
            return;
        };
        let diffs = &st.diffs;
        if diffs.is_empty() {
            ui.label(tr_fmt!("No differences to {}.", name));
            return;
        }
        crate::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::ui_kit::card_header(ui, &tr_fmt!("{} differences to {}", diffs.len(), name));
                if ui.small_button(tr("All")).clicked() {
                    st.checked = diffs.iter().map(|d| d.item.clone()).collect();
                }
                if ui.small_button(tr("None")).clicked() {
                    st.checked.clear();
                }
                let n = st.checked.len();
                let take = ui
                    .add_enabled(n > 0, egui::Button::new(tr_fmt!("Take over selected ({})", n)))
                    .on_hover_text(tr("Make the selected elements of this project equal to the compared ones"))
                    .clicked();
                if take {
                    let items = diffs.iter().map(|d| d.item.clone()).filter(|i| st.checked.contains(i)).collect();
                    steps.push(Step::TakeOver(st.diff_rev, items));
                }
            });
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (i, d) in diffs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut on = st.checked.contains(&d.item);
                        if ui.checkbox(&mut on, "").on_hover_text(take_text(d.kind)).changed() {
                            if on {
                                st.checked.insert(d.item.clone());
                            } else {
                                st.checked.remove(&d.item);
                            }
                        }
                        ui.label(RichText::new(d.kind.title()).color(kind_color(d.kind)));
                        ui.label(RichText::new(d.item.kind_title()).weak());
                        if let Item::Page(id) = d.item {
                            match session.prj.pages.iter().position(|p| p.id == id) {
                                Some(pi) => {
                                    if ui.link(&d.name).clicked() {
                                        jump = Some(pi);
                                    }
                                }
                                None => {
                                    ui.label(&d.name);
                                }
                            }
                        } else {
                            ui.label(&d.name);
                        }
                    });
                    if !d.details.is_empty() {
                        egui::CollapsingHeader::new(tr_fmt!("{} details", d.details.len())).id_salt(("diff", i)).show(ui, |ui| {
                            for t in &d.details {
                                ui.label(t);
                            }
                        });
                    }
                }
            });
        });
    });
    if let Some((name, baseline, rev)) = source {
        let prj = match (baseline, rev) {
            (Some(i), _) => session.prj.baselines[i].project.0.as_ref().clone(),
            (_, Some(i)) => compare::with_revision_pages(&session.prj, &session.prj.revisions[i].pages),
            _ => return CompareOut::default(),
        };
        st.set_source(name, prj);
    }
    let mut out = CompareOut { open_file, jump, ..Default::default() };
    for step in steps {
        match compare_step(session, st, step) {
            Ok(notice) => out.notice = notice.or(out.notice),
            Err(error) => out.errors.push(error),
        }
    }
    out
}

/// Runs the click `step` as one undo step named like the click did before (`add_baseline`, `delete_baseline`,
/// `take_over_differences`); gives the message of a baseline created or of a take-over. A step whose row changed
/// meanwhile is refused with the reason and changes nothing; the pane keeps its fields and ticks then.
pub fn compare_step(session: &mut Session, st: &mut CompareUi, step: Step) -> Result<Option<String>, String> {
    match step {
        Step::AddBaseline { name, date, author, description } => {
            if name.trim().is_empty() {
                return Err(tr("A baseline needs a name").to_string());
            }
            edit_copy(session, "add_baseline", |prj| {
                compare::add_baseline(prj, &name, &date, &author, &description);
                Ok(())
            })?;
            st.baseline_name.clear();
            st.baseline_description.clear();
            Ok(Some(tr_fmt!("Baseline {} created", name)))
        }
        Step::DeleteBaseline(i, name, date) => edit_copy(session, "delete_baseline", |prj| {
            if !prj.baselines.get(i).is_some_and(|b| b.name == name && b.date == date) {
                return Err(tr("The baselines changed meanwhile").to_string());
            }
            prj.baselines.remove(i);
            Ok(())
        })
        .map(|()| None),
        Step::TakeOver(rev, items) => {
            let Some((_, other)) = &st.source else { return Err(tr("The differences changed meanwhile").to_string()) };
            if rev != st.diff_rev || st.diff_rev != session.history.rev || !items.iter().all(|i| st.diffs.iter().any(|d| d.item == *i)) {
                return Err(tr("The differences changed meanwhile").to_string());
            }
            let mut msg = String::new();
            edit_copy(session, "take_over_differences", |prj| {
                msg = compare::take_all(prj, other, &items);
                Ok(())
            })?;
            st.checked.clear();
            session.page = session.page.min(session.prj.pages.len().saturating_sub(1));
            Ok(Some(msg))
        }
    }
}
