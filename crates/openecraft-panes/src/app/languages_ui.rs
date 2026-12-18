//! Project languages window: source and target languages of the project texts, the
//! translation dictionary (edit, collect, CSV for translators) and the export of the
//! documentation per language.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::translation::{self, language_name, normalize_code};
use egui::RichText;

#[derive(Default)]
pub struct LanguagesUi {
    pub open: bool,
    pub new_lang: String,
    pub filter: String,
    /// Show only lines without a translation into this language.
    pub untranslated: Option<String>,
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct LanguagesOut {
    /// Message about a change of the dictionary.
    pub notice: Option<String>,
    /// The dictionary as CSV to save.
    pub csv: Option<String>,
    /// Ask for a CSV file to import.
    pub import_csv: bool,
    /// Export all pages as PDF in this language.
    pub pdf: Option<String>,
    /// Reasons a click could not be done.
    pub errors: Vec<String>,
}

/// A click of the pane: one undo step each.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Adds the language (its normalised code) to the target languages.
    AddTarget(String),
    /// Removes the language from the target languages (its translations stay in the dictionary).
    RemoveTarget(String),
    /// Adds the lines of the project texts to the dictionary.
    Collect,
    /// Removes the entries of the dictionary the project no longer uses.
    RemoveUnused,
}

/// Draws the pane. The fields edit a copy of the languages that becomes an edit of the session that stays open while
/// the user types (shortcut: clones the dictionary every frame, upgrade when one is large); the clicks are steps run
/// after drawing.
pub fn languages_pane(session: &mut Session, st: &mut LanguagesUi, ui: &mut egui::Ui) -> LanguagesOut {
    let (mut export_csv, mut import_csv, mut pdf) = (false, false, None);
    let mut steps = Vec::new();
    let missing: Vec<(String, usize)> = session.prj.languages.targets.iter().map(|l| (l.clone(), translation::missing(&session.prj, l).len())).collect();
    let mut langs = session.prj.languages.clone();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.weak(tr("Project texts (function texts, page descriptions, free texts, descriptions) are written in the source language; the dictionary translates them line by line. Reports and title blocks follow the output language."));
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Source language"));
                // What is typed is kept while the field has the focus: one letter is no code yet.
                let src_id = egui::Id::unique("languages_source_edit");
                let mut src = ui.data(|d| d.get_temp::<String>(src_id)).unwrap_or_else(|| langs.source.clone());
                let resp = ui.add(egui::TextEdit::singleline(&mut src).id(src_id).desired_width(50.0));
                if resp.has_focus() {
                    ui.data_mut(|d| d.insert_temp(src_id, src.clone()));
                } else {
                    ui.data_mut(|d| d.remove_temp::<String>(src_id));
                }
                if resp.changed() {
                    if let Some(c) = normalize_code(&src) {
                        langs.source = c;
                    }
                }
                ui.separator();
                ui.label(tr("Target languages"));
                for (l, n) in &missing {
                    let text = if *n > 0 { tr_fmt!("{} ({} open)", language_name(l), n) } else { language_name(l) };
                    ui.label(RichText::new(text).strong());
                    if icons::button(ui, Icon::Close, tr("Remove the language (its translations stay in the dictionary)")).clicked() {
                        steps.push(Step::RemoveTarget(l.clone()));
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut st.new_lang).hint_text(tr("e.g. de, fr, it")).desired_width(90.0));
                let code = normalize_code(&st.new_lang).filter(|c| *c != langs.source && !langs.targets.contains(c));
                if ui.add_enabled_ui(code.is_some(), |ui| icons::text_button(ui, Icon::Plus, tr("Add"))).inner.on_hover_text(tr("ISO 639-1 language code")).clicked() {
                    steps.extend(code.map(Step::AddTarget));
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Collect texts from the project")).on_hover_text(tr("Adds all lines of the project texts to the dictionary")).clicked() {
                    steps.push(Step::Collect);
                }
                if ui.button(tr("Remove unused entries")).clicked() {
                    steps.push(Step::RemoveUnused);
                }
                export_csv = ui.button(tr("Export CSV…")).on_hover_text(tr("Dictionary for translators: one column per language")).clicked();
                import_csv = ui.button(tr("Import CSV…")).clicked();
                ui.separator();
                for l in langs.all() {
                    if ui.button(tr_fmt!("PDF {}", l)).on_hover_text(tr_fmt!("Export all pages as PDF in {}", language_name(&l))).clicked() {
                        pdf = Some(l);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Filter"));
                ui.add(egui::TextEdit::singleline(&mut st.filter).desired_width(200.0));
                let shown = st.untranslated.as_deref().map(language_name).unwrap_or_else(|| tr("all lines").to_string());
                egui::ComboBox::from_id_salt("untranslated").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.untranslated, None, tr("all lines"));
                    for l in &langs.targets {
                        ui.selectable_value(&mut st.untranslated, Some(l.clone()), tr_fmt!("not translated into {}", language_name(l)));
                    }
                });
            });
        });
        if langs.targets.is_empty() {
            ui.weak(tr("Add a target language to translate the project texts."));
        } else if langs.dictionary.is_empty() {
            ui.weak(tr("The dictionary is empty: collect the texts from the project."));
        }
        let filter = st.filter.to_lowercase();
        let targets = langs.targets.clone();
        let width = ((ui.available_width() - 40.0) / (targets.len() + 1) as f32).max(120.0);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("dictionary").striped(true).num_columns(targets.len() + 1).show(ui, |ui| {
                ui.label(RichText::new(language_name(&langs.source)).strong());
                for l in &targets {
                    ui.label(RichText::new(language_name(l)).strong());
                }
                ui.end_row();
                for (line, tr_map) in langs.dictionary.iter_mut() {
                    if !filter.is_empty() && !line.to_lowercase().contains(&filter) && !tr_map.values().any(|t| t.to_lowercase().contains(&filter)) {
                        continue;
                    }
                    if let Some(l) = &st.untranslated {
                        if tr_map.get(l).is_some_and(|t| !t.trim().is_empty()) {
                            continue;
                        }
                    }
                    ui.add_sized([width, 18.0], egui::Label::new(line.as_str()).truncate());
                    for l in &targets {
                        let mut value = tr_map.get(l).cloned().unwrap_or_default();
                        if ui.add(egui::TextEdit::singleline(&mut value).desired_width(width)).changed() {
                            if value.is_empty() {
                                tr_map.remove(l);
                            } else {
                                tr_map.insert(l.clone(), value);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
    });
    let mut out = LanguagesOut { import_csv, pdf, ..Default::default() };
    if let Err(error) = open_languages(session, langs) {
        out.errors.push(error);
    }
    for step in steps {
        match languages_step(session, st, step) {
            Ok(notice) => out.notice = notice.or(out.notice),
            Err(error) => out.errors.push(error),
        }
    }
    if export_csv {
        out.csv = Some(translation::to_csv(&session.prj));
    }
    out
}

/// The languages `after` instead of the project's, as an edit that stays open while the user types: one undo step at
/// the commit after the gesture.
pub fn open_languages(session: &mut Session, after: openecraft_core::translation::Languages) -> Result<(), String> {
    if after == session.prj.languages {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::languages(session.prj.languages.clone()), FieldValue::languages(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step named like the click did before (`edit_languages`, `collect_translations`,
/// `remove_unused_translations`); gives the message of a dictionary step. A language that was added or removed
/// meanwhile is refused with the reason and changes nothing; the field of a new language keeps its text then.
pub fn languages_step(session: &mut Session, st: &mut LanguagesUi, step: Step) -> Result<Option<String>, String> {
    match step {
        Step::AddTarget(code) => {
            edit_copy(session, "edit_languages", |prj| {
                if code == prj.languages.source || prj.languages.targets.contains(&code) {
                    return Err(tr("The target languages changed meanwhile").to_string());
                }
                prj.languages.targets.push(code);
                Ok(())
            })?;
            st.new_lang.clear();
            Ok(None)
        }
        Step::RemoveTarget(code) => edit_copy(session, "edit_languages", |prj| {
            if !prj.languages.targets.contains(&code) {
                return Err(tr("The target languages changed meanwhile").to_string());
            }
            prj.languages.targets.retain(|x| *x != code);
            Ok(())
        })
        .map(|()| None),
        Step::Collect => {
            let mut n = 0;
            edit_copy(session, "collect_translations", |prj| {
                n = translation::collect(prj);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} new texts in the dictionary", n)))
        }
        Step::RemoveUnused => {
            let mut n = 0;
            edit_copy(session, "remove_unused_translations", |prj| {
                n = translation::remove_unused(prj);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} unused entries removed", n)))
        }
    }
}
