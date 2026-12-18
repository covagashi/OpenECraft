//! Structure management window (IEC 81346): aspects of the pages, templates, the
//! letter codes of the device tags, the defined and used identifiers as a tree with
//! project-wide renaming, the codes of the page aspects (document kinds) in their
//! order, the page tree and the work areas.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::{edit_copy, plugins_ui};
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::letter_codes::{self, LetterScheme};
use openecraft_core::page_tree::{self, Level};
use openecraft_core::structure::{self, Aspect, PageAspectKind, PageNumbers, Structures, PAGE_ASPECTS, TEMPLATES};
use egui::RichText;
use serde_json::json;
use std::collections::BTreeSet;

pub struct StructureUi {
    pub open: bool,
    pub template: usize,
    pub filter: String,
    pub new_aspect: Aspect,
    pub new_id: String,
    pub new_description: String,
    /// Identifier being renamed and the new name.
    pub renaming: Option<(Aspect, String, String)>,
    /// Identifiers whose levels below are hidden.
    pub collapsed: BTreeSet<(Aspect, String)>,
    /// Code of a page aspect being renamed and the new name.
    pub renaming_code: Option<(&'static PageAspectKind, String, String)>,
    pub new_code: String,
    pub new_code_description: String,
    /// Letter-code class whose code is being typed and the text so far.
    pub letter_code: Option<(String, String)>,
    pub letter_filter: String,
}

impl Default for StructureUi {
    fn default() -> Self {
        StructureUi {
            open: false,
            template: 0,
            filter: String::new(),
            new_aspect: Aspect::Function,
            new_id: String::new(),
            new_description: String::new(),
            renaming: None,
            collapsed: BTreeSet::new(),
            renaming_code: None,
            new_code: String::new(),
            new_code_description: String::new(),
            letter_code: None,
            letter_filter: String::new(),
        }
    }
}

pub enum Action {
    LoadTemplate,
    SaveTemplate,
    SortPages,
    /// A change of the project.
    Edit(Step),
}

/// A click of the pane that changes the project: one undo step each.
pub enum Step {
    /// Applies the template of the index: the aspects of the pages and its identifiers.
    Template(usize),
    /// Defines the identifiers used on pages and in device tags.
    DefineUsed,
    /// Removes the definitions no page or device uses.
    RemoveUnused,
    /// The aspects of the pages.
    Aspects(Vec<Aspect>),
    /// Switches a page aspect on or off (off removes its codes).
    PageAspect(&'static PageAspectKind, bool),
    /// Defines an identifier with the description, or gives a defined one the description.
    Define(Aspect, String, String),
    /// Removes the definition of an identifier.
    Remove(Aspect, String),
    /// Moves an identifier before another one of its level (None: to its end).
    Move(Aspect, String, Option<String>),
    /// Renames an identifier and the levels below it in the whole project.
    Rename(Aspect, String, String),
    /// Chooses the letter codes (none: the letters of the symbols).
    Letters(Option<LetterScheme>),
    /// Renames the devices whose letters do not fit the scheme.
    ConvertLetters(LetterScheme),
    /// Sets the code of a letter-code class (empty: none).
    LetterCode(String, String),
    /// Defines a code of a page aspect with the description.
    DefineCode(&'static PageAspectKind, String, String),
    /// Removes the definition of a code of a page aspect.
    RemoveCode(&'static PageAspectKind, String),
    /// Moves a code before another one (None: to the end).
    MoveCode(&'static PageAspectKind, String, Option<String>),
    /// Renames a code of a page aspect on all pages.
    RenameCode(&'static PageAspectKind, String, String),
    /// The levels of the page tree.
    PageTree(Vec<Level>),
    /// What page numbers count in.
    PageNumbers(PageNumbers),
    /// A new work area with a free name.
    AddWorkArea,
    /// Deletes the work area of the row and the name.
    DeleteWorkArea(usize, String),
    /// Adds the aspects, identifiers and work areas of a template file.
    MergeTemplate(Box<Structures>),
}

/// Sets the aspects and page aspects of `keys` by the command `set_structure_aspects`.
fn set_aspects(session: &mut Session, plugins: &Plugins, keys: Vec<&str>) -> Result<Option<String>, String> {
    let keys = keys.join(",");
    plugins_ui::run_named(session, plugins, "set_structure_aspects", json!({ "aspects": keys })).map(|_| None)
}

/// The structures `after` (the project's, edited) instead of the project's, as an edit that stays open while the
/// user types: one undo step at the commit after the gesture.
pub fn open_structures(session: &mut Session, after: Structures) -> Result<(), String> {
    if after == session.prj.structures {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::structures(session.prj.structures.clone()), FieldValue::structures(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step; gives the message to show, if any. A step refused (a rename onto
/// released pages, a code that is not valid) gives the reason and changes nothing. A click that a command of the
/// structure plugin covers runs that command; renames (the released-pages prompt), templates, the choice of the
/// letter codes and deleting the work area of a row are steps of the pane.
pub fn structure_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Option<String>, String> {
    let mut n = 0;
    match step {
        Step::Template(i) => {
            let Some(t) = TEMPLATES.get(i) else { return Ok(None) };
            edit_copy(session, "apply_structure_template", |prj| {
                n = structure::apply_template(&mut prj.structures, t);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} structure identifiers added", n)))
        }
        Step::DefineUsed => {
            let answer = plugins_ui::run_named(session, plugins, "tidy_structure", json!({ "define_used": true }))?;
            Ok(Some(tr_fmt!("{} structure identifiers added", answer["defined"].as_u64().unwrap_or(0))))
        }
        Step::RemoveUnused => {
            let answer = plugins_ui::run_named(session, plugins, "tidy_structure", json!({ "define_used": false, "remove_unused": true }))?;
            Ok(Some(tr_fmt!("{} unused structure identifiers removed", answer["removed"].as_u64().unwrap_or(0))))
        }
        Step::Aspects(aspects) => {
            // The page aspects stay as they are: the command sets both.
            let s = &session.prj.structures;
            let keys: Vec<&str> = aspects.iter().map(|a| a.key()).chain(PAGE_ASPECTS.iter().filter(|k| s.page_aspect(k.key).is_some()).map(|k| k.key)).collect();
            set_aspects(session, plugins, keys)
        }
        Step::PageAspect(kind, on) => {
            // The aspects as stored (none: function and location) and the page aspects with `kind` switched.
            let s = &session.prj.structures;
            let pages = PAGE_ASPECTS.iter().filter(|k| if k.key == kind.key { on } else { s.page_aspect(k.key).is_some() });
            let keys: Vec<&str> = s.aspects.iter().map(|a| a.key()).chain(pages.map(|k| k.key)).collect();
            set_aspects(session, plugins, keys)
        }
        Step::Define(aspect, id, description) => plugins_ui::run_named(session, plugins, "define_structure", json!({ "aspect": aspect.key(), "id": id, "description": description })).map(|_| None),
        Step::Remove(aspect, id) => plugins_ui::run_named(session, plugins, "remove_structure", json!({ "aspect": aspect.key(), "id": id })).map(|_| None),
        Step::Move(aspect, id, before) => plugins_ui::run_named(session, plugins, "move_structure", plugins_ui::move_args(json!({ "aspect": aspect.key(), "id": id }), before)).map(|_| None),
        Step::Rename(aspect, old, new) => {
            edit_copy(session, "rename_structure", |prj| {
                n = openecraft_core::ops::rename_level(prj, aspect, &old, &new)?;
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} renamed: {} pages and devices", aspect.format(&old), n)))
        }
        Step::Letters(scheme) => edit_copy(session, "set_letter_codes", |prj| {
            prj.structures.letters = scheme.as_ref().map(letter_codes::stored);
            Ok(())
        })
        .map(|_| None),
        Step::ConvertLetters(scheme) => {
            edit_copy(session, "convert_letter_codes", |prj| {
                n = letter_codes::convert(prj, &scheme)?.len();
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} devices renamed", n)))
        }
        Step::LetterCode(class, code) => plugins_ui::run_named(session, plugins, "set_letter_code", json!({ "class": class, "code": code })).map(|_| None),
        Step::DefineCode(kind, id, description) => plugins_ui::run_named(session, plugins, "define_structure", json!({ "aspect": kind.key, "id": id, "description": description })).map(|_| None),
        Step::RemoveCode(kind, id) => plugins_ui::run_named(session, plugins, "remove_structure", json!({ "aspect": kind.key, "id": id })).map(|_| None),
        Step::MoveCode(kind, id, before) => plugins_ui::run_named(session, plugins, "move_structure", plugins_ui::move_args(json!({ "aspect": kind.key, "id": id }), before)).map(|_| None),
        Step::RenameCode(kind, old, new) => {
            let new = structure::check_code(kind, &new)?;
            edit_copy(session, "rename_structure", |prj| {
                n = structure::rename_code(prj, kind, &old, &new)?;
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} renamed: {} pages and devices", kind.format(&old), n)))
        }
        Step::PageTree(levels) => {
            let levels: Vec<&str> = levels.iter().map(|l| l.key()).collect();
            plugins_ui::run_named(session, plugins, "set_page_tree", json!({ "levels": levels.join(",") })).map(|_| None)
        }
        Step::PageNumbers(numbers) => {
            let numbers = match numbers {
                PageNumbers::PerSection => "per_section",
                PageNumbers::PerDesignation => "per_designation",
            };
            plugins_ui::run_named(session, plugins, "set_page_tree", json!({ "numbers": numbers })).map(|_| None)
        }
        Step::AddWorkArea => {
            let s = &session.prj.structures;
            let name = (1..).map(|n| tr_fmt!("Work area {}", n)).find(|n| s.work_area(n).is_none()).unwrap_or_default();
            plugins_ui::run_named(session, plugins, "set_work_area", json!({ "name": name })).map(|_| None)
        }
        Step::MergeTemplate(file) => {
            edit_copy(session, "apply_structure_template", |prj| {
                n = prj.structures.merge(&file);
                Ok(())
            })?;
            Ok(Some(tr_fmt!("{} structure identifiers added", n)))
        }
        // Not the command delete_work_area: it deletes every work area of the name, and old files may repeat names.
        Step::DeleteWorkArea(i, name) => edit_copy(session, "delete_work_area", |prj| {
            // The row clicked, unless the work areas changed since: then the first of the name.
            let areas = &mut prj.structures.work_areas;
            if let Some(i) = areas.get(i).is_some_and(|w| w.name == name).then_some(i).or_else(|| areas.iter().position(|w| w.name == name)) {
                areas.remove(i);
            }
            Ok(())
        })
        .map(|_| None),
    }
}

/// The code of every letter-code class in the project's scheme, editable: a changed code
/// makes the scheme the project's own.
pub fn letter_code_table(ui: &mut egui::Ui, st: &mut StructureUi, rows: &[letter_codes::CodeRow], action: &mut Option<Action>) {
    egui::CollapsingHeader::new(tr("Codes of the classes")).id_salt("letter_code_table").show(ui, |ui| {
        ui.weak(tr("A changed code makes the scheme the project's own; a project template passes it on. Devices keep their tags until they are renamed."));
        ui.add(egui::TextEdit::singleline(&mut st.letter_filter).hint_text(tr("Filter…")).desired_width(160.0));
        let f = st.letter_filter.to_lowercase();
        egui::ScrollArea::vertical().id_salt("letter_codes").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("letter_code_grid").num_columns(3).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.strong(tr("Class"));
                ui.strong(tr("Letters of the symbols"));
                ui.strong(tr("Code"));
                ui.end_row();
                for r in rows.iter().filter(|r| f.is_empty() || r.title.to_lowercase().contains(&f) || r.class.contains(&f)) {
                    ui.label(&r.title).on_hover_text(&r.class);
                    ui.label(RichText::new(&r.symbols).monospace());
                    let typing = st.letter_code.as_ref().filter(|(c, _)| *c == r.class).map(|(_, t)| t.clone());
                    let mut text = typing.clone().unwrap_or_else(|| r.code.clone().unwrap_or_default());
                    let resp = ui.add(egui::TextEdit::singleline(&mut text).font(egui::TextStyle::Monospace).desired_width(110.0).hint_text(tr("none")));
                    let resp = resp.on_hover_text(tr("Letters A to Z, further accepted codes after | (QA|FC); empty: the letters of the symbols"));
                    if resp.changed() {
                        st.letter_code = Some((r.class.clone(), text.clone()));
                    }
                    if resp.lost_focus() && typing.is_some() {
                        st.letter_code = None;
                        *action = Some(Action::Edit(Step::LetterCode(r.class.clone(), text)));
                    }
                    ui.end_row();
                }
            });
        });
    });
}

/// The codes of a page aspect: defined ones in their order (the order of the pages),
/// then the undefined ones in use.
/// Typing edits `structures`, the clicks become steps of `action`.
pub fn code_list(ui: &mut egui::Ui, st: &mut StructureUi, structures: &mut Structures, kind: &'static PageAspectKind, codes: &[structure::CodeUsage], action: &mut Option<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{} {}", kind.title(), kind.prefix)).strong());
        ui.label(tr("Classification"));
        // Read without adding the page aspect: a kind in use need not be switched on.
        let mut scheme = structures.page_aspect(kind.key).map(|p| p.scheme.clone()).unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut scheme).hint_text(tr("e.g. IEC 61355-1 (DCC)")).desired_width(160.0)).changed() {
            structures.page_aspect_mut(kind.key).scheme = scheme;
        }
    });
    let rows: Vec<&structure::CodeUsage> = codes.iter().filter(|u| u.kind == kind).collect();
    let defined: Vec<String> = rows.iter().filter(|u| u.defined).map(|u| u.id.clone()).collect();
    egui::ScrollArea::horizontal().id_salt(("structure_codes_scroll", kind.key)).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new(("structure_codes", kind.key)).num_columns(4).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.strong(tr("Code"));
            ui.strong(tr("Description"));
            ui.strong(tr("Pages"));
            ui.label("");
            ui.end_row();
            for r in rows {
                match &mut st.renaming_code {
                    Some((k, old, new)) if *k == kind && *old == r.id => {
                        ui.horizontal(|ui| {
                            ui.label(kind.prefix);
                            ui.add(egui::TextEdit::singleline(new).desired_width(70.0));
                        });
                    }
                    _ => {
                        ui.label(RichText::new(kind.format(&r.id)).monospace().strong());
                    }
                }
                match structures.page_aspects.iter_mut().find(|p| p.key == kind.key).and_then(|p| p.entries.iter_mut().find(|c| c.id == r.id)) {
                    Some(c) => {
                        ui.add(egui::TextEdit::singleline(&mut c.description).min_size(egui::vec2(220.0, 0.0)));
                    }
                    None => {
                        ui.colored_label(crate::style::lock(), tr("not defined"));
                    }
                }
                ui.label(r.pages.to_string());
                ui.horizontal(|ui| {
                    if st.renaming_code.as_ref().is_some_and(|(k, old, _)| *k == kind && *old == r.id) {
                        if ui.button(tr("Rename")).on_hover_text(tr("Renames the code on all pages")).clicked() {
                            if let Some((k, old, new)) = st.renaming_code.take() {
                                *action = Some(Action::Edit(Step::RenameCode(k, old, new)));
                            }
                        }
                        if icons::button(ui, Icon::Close, tr("Cancel")).clicked() {
                            st.renaming_code = None;
                        }
                        return;
                    }
                    if icons::button(ui, Icon::Markup, tr("Rename in the whole project")).clicked() {
                        st.renaming_code = Some((kind, r.id.clone(), r.id.clone()));
                    }
                    if !r.defined {
                        if icons::button(ui, Icon::Plus, tr("Define")).clicked() {
                            *action = Some(Action::Edit(Step::DefineCode(kind, r.id.clone(), String::new())));
                        }
                        return;
                    }
                    let at = defined.iter().position(|d| *d == r.id).unwrap_or(0);
                    if ui.add_enabled_ui(at > 0, |ui| icons::button(ui, Icon::ChevronUp, tr("Earlier in the order of the pages"))).inner.clicked() {
                        *action = Some(Action::Edit(Step::MoveCode(kind, r.id.clone(), Some(defined[at - 1].clone()))));
                    }
                    if ui.add_enabled_ui(at + 1 < defined.len(), |ui| icons::button(ui, Icon::ChevronDown, tr("Later in the order of the pages"))).inner.clicked() {
                        *action = Some(Action::Edit(Step::MoveCode(kind, r.id.clone(), defined.get(at + 2).cloned())));
                    }
                    if icons::button(ui, Icon::Delete, tr("Remove the definition (pages and devices keep the identifier)")).clicked() {
                        *action = Some(Action::Edit(Step::RemoveCode(kind, r.id.clone())));
                    }
                });
                ui.end_row();
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.new_code).hint_text(tr("Code")).desired_width(70.0));
        ui.add(egui::TextEdit::singleline(&mut st.new_code_description).hint_text(tr("Description")).desired_width(200.0));
        let checked = structure::check_code(kind, &st.new_code);
        let id = checked.clone().unwrap_or_default();
        let free = !id.is_empty() && structures.code(kind.key, &id).is_none();
        if let Err(e) = &checked {
            ui.colored_label(crate::style::error(), e);
        }
        if ui.add_enabled_ui(free, |ui| icons::text_button(ui, Icon::Plus, tr("Add"))).inner.clicked() {
            *action = Some(Action::Edit(Step::DefineCode(kind, id, st.new_code_description.clone())));
            st.new_code.clear();
            st.new_code_description.clear();
        }
    });
}

/// The levels of the page tree, what page numbers count in and the sorting.
pub fn page_tree_settings(ui: &mut egui::Ui, structures: &Structures, action: &mut Option<Action>) {
    ui.label(RichText::new(tr("Page tree")).strong());
    ui.weak(tr("The levels of the pages grouped by structure: navigator, PDF bookmarks, table of contents and sorting. Without levels the pages are grouped by their whole designation."));
    let mut levels = page_tree::levels(structures);
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let n = levels.len();
        let mut swap = None;
        let mut remove = None;
        for (i, l) in levels.iter().enumerate() {
            ui.group(|ui| {
                ui.label(format!("{} {}", l.prefix(), l.title()));
                if ui.add_enabled_ui(i > 0, |ui| icons::button(ui, Icon::Previous, tr("One level up"))).inner.clicked() {
                    swap = Some(i - 1);
                }
                if ui.add_enabled_ui(i + 1 < n, |ui| icons::button(ui, Icon::Next, tr("One level down"))).inner.clicked() {
                    swap = Some(i);
                }
                if icons::button(ui, Icon::Close, tr("Remove the level")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = swap {
            levels.swap(i, i + 1);
            changed = true;
        }
        if let Some(i) = remove {
            levels.remove(i);
            changed = true;
        }
        let free: Vec<Level> = Level::all().into_iter().filter(|l| !levels.contains(l)).collect();
        ui.add_enabled_ui(!free.is_empty(), |ui| {
            let r = icons::text_button(ui, Icon::Plus, tr("Add a level"));
            egui::Popup::menu(&r).show(|ui| {
                for l in free {
                    if ui.button(format!("{} {}", l.prefix(), l.title())).clicked() {
                        levels.push(l);
                        changed = true;
                        ui.close();
                    }
                }
            });
        });
    });
    if changed {
        *action = Some(Action::Edit(Step::PageTree(levels)));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Page numbers count"));
        let mut numbers = structures.page_numbers;
        ui.radio_value(&mut numbers, PageNumbers::PerSection, tr("per section"));
        ui.radio_value(&mut numbers, PageNumbers::PerDesignation, tr("per designation (&EFS/1 and &EMA/1)"));
        if numbers != structures.page_numbers {
            *action = Some(Action::Edit(Step::PageNumbers(numbers)));
        }
        if icons::text_button(ui, Icon::Structure, tr("Sort pages by designation")).clicked() {
            *action = Some(Action::SortPages);
        }
    });
}
