//! Report designer (roadmap 3.20, PR 2): edits a report definition of the project – its kind of
//! object, filter, rows per element, groups, sorts and columns as formats – with a live preview
//! of its first rows. Saving stores the same item `define_report` stores, as one undo step.

use super::edit_copy;
use super::electrical_ui::table_grid;
use crate::session::Session;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot, ReportSort};
use openecraft_core::model::Project;
use openecraft_core::table::Table;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use std::borrow::Cow;

/// The rows the preview shows at most.
pub const PREVIEW_ROWS: usize = 50;

/// The state of the pane: the definition being edited and the name it was loaded under.
#[derive(Default)]
pub struct ReportDesignerUi {
    pub draft: ReportDef,
    /// The name of the stored definition the draft replaces; empty for a new one.
    pub from: String,
    pub error: Option<String>,
    /// The preview of the draft as it was last computed, with the draft it was computed for.
    preview: Option<(ReportDef, Result<Table, String>)>,
}

impl ReportDesignerUi {
    /// Edits the stored definition `name`, or a new one when there is none.
    pub fn load(&mut self, prj: &Project, name: &str) {
        match prj.forms.report_defs.iter().find(|d| d.name == name) {
            Some(d) => (self.draft, self.from) = (d.clone(), d.name.clone()),
            None => (self.draft, self.from) = (new_definition(prj), String::new()),
        }
        self.error = None;
    }

    /// The first rows of the draft's table, computed again when the draft changed.
    pub fn preview(&mut self, prj: &Project) -> &Result<Table, String> {
        if self.preview.as_ref().is_none_or(|(d, _)| *d != self.draft) {
            let t = openecraft_analysis::report_def::run(prj, &self.draft).map(|mut t| {
                t.rows.truncate(PREVIEW_ROWS);
                t.targets.truncate(PREVIEW_ROWS);
                t
            });
            self.preview = Some((self.draft.clone(), t));
        }
        &self.preview.as_ref().expect("computed above").1
    }
}

/// A new definition: a free name, a list of the pages with their names.
pub fn new_definition(prj: &Project) -> ReportDef {
    let name = (1..).map(|i| format!("report_{i}")).find(|n| !prj.forms.report_defs.iter().any(|d| &d.name == n)).unwrap_or_default();
    ReportDef { name, columns: vec![ReportColumn { header: Cow::Owned(tr("Page").to_string()), format: "page.name".into(), ..ReportColumn::default() }], ..ReportDef::default() }
}

/// Stores the draft in the place of the definition it was loaded from, as `define_report` does.
pub fn save(prj: &mut Project, st: &ReportDesignerUi) -> Result<(), String> {
    openecraft_api::builtin::reports::check_definition(prj, &st.draft)?;
    openecraft_api::builtin::reports::store_definition(prj, &st.from, st.draft.clone())
}

/// Deletes the stored definition the draft was loaded from.
pub fn delete(prj: &mut Project, name: &str) -> Result<(), String> {
    let i = prj.forms.report_defs.iter().position(|d| d.name == name).ok_or_else(|| tr_fmt!("No report definition named {}", name))?;
    prj.forms.report_defs.remove(i);
    Ok(())
}

const ROOTS: [(ReportRoot, &str); 5] = [
    (ReportRoot::Page, tr_const!("Pages")),
    (ReportRoot::Device, tr_const!("Devices")),
    (ReportRoot::Function, tr_const!("Functions")),
    (ReportRoot::Cable, tr_const!("Cables")),
    (ReportRoot::Part, tr_const!("Parts")),
];

const AGGREGATES: [(Option<Aggregate>, &str); 7] = [
    (None, tr_const!("First value")),
    (Some(Aggregate::Count), tr_const!("Count")),
    (Some(Aggregate::Sum), tr_const!("Sum")),
    (Some(Aggregate::Min), tr_const!("Minimum")),
    (Some(Aggregate::Max), tr_const!("Maximum")),
    (Some(Aggregate::Avg), tr_const!("Average")),
    (Some(Aggregate::List), tr_const!("List of values")),
];

/// Draws the pane; gives the page and item of a preview row the user jumps to.
pub fn report_designer_pane(session: &mut Session, st: &mut ReportDesignerUi, ui: &mut egui::Ui) -> Option<(usize, u64)> {
    let names: Vec<String> = session.prj.forms.report_defs.iter().map(|d| d.name.clone()).collect();
    if st.draft.name.is_empty() && st.from.is_empty() {
        st.load(&session.prj, names.first().map(String::as_str).unwrap_or_default());
    }
    ui.horizontal(|ui| {
        let shown = if st.from.is_empty() { tr("New report definition").to_string() } else { st.from.clone() };
        egui::ComboBox::from_id_salt("report_designer_pick").selected_text(shown).show_ui(ui, |ui| {
            for n in &names {
                if ui.selectable_label(*n == st.from, n.as_str()).clicked() {
                    st.load(&session.prj, n);
                }
            }
        });
        if icons::text_button(ui, Icon::Plus, tr("New")).clicked() {
            st.load(&session.prj, "");
        }
        if icons::text_button(ui, Icon::Check, tr("Save")).on_hover_text(tr("Stores the definition in the project: a report of its name beside the built-in ones")).clicked() {
            st.error = edit_copy(session, "define_report", |prj| save(prj, st)).err();
            if st.error.is_none() {
                st.from = st.draft.name.clone();
            }
        }
        let stored = !st.from.is_empty();
        if ui.add_enabled_ui(stored, |ui| icons::button(ui, Icon::Delete, tr("Delete report definition"))).inner.clicked() {
            let name = st.from.clone();
            st.error = edit_copy(session, "delete_report", |prj| delete(prj, &name)).err();
            if st.error.is_none() {
                st.load(&session.prj, "");
            }
        }
    });
    if let Some(e) = &st.error {
        ui.colored_label(ui.visuals().error_fg_color, e.as_str());
    }
    ui.separator();
    egui::ScrollArea::vertical().id_salt("report_designer_scroll").show(ui, |ui| {
        definition_ui(ui, &mut st.draft);
        ui.separator();
        ui.strong(tr("Preview"));
        let mut jump = None;
        match st.preview(&session.prj) {
            Ok(t) => table_grid(ui, "report_designer_preview", t, &mut jump),
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e.as_str());
            }
        }
        jump
    })
    .inner
}

fn definition_ui(ui: &mut egui::Ui, d: &mut ReportDef) {
    egui::Grid::new("report_designer_def").num_columns(2).show(ui, |ui| {
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut d.name);
        ui.end_row();
        ui.label(tr("Title"));
        ui.text_edit_singleline(&mut d.title);
        ui.end_row();
        ui.label(tr("A row for"));
        let shown = ROOTS.iter().find(|(r, _)| *r == d.root).map(|(_, t)| tr(t)).unwrap_or_default();
        egui::ComboBox::from_id_salt("report_designer_root").selected_text(shown).show_ui(ui, |ui| {
            for (r, t) in ROOTS {
                ui.selectable_value(&mut d.root, r, tr(t));
            }
        });
        ui.end_row();
        ui.label(tr("Filter"));
        ui.text_edit_singleline(&mut d.filter).on_hover_text(tr("A format that gives true for the objects listed; empty: all of them"));
        ui.end_row();
        ui.label(tr("A row per element of"));
        ui.text_edit_singleline(&mut d.each).on_hover_text(tr("A set of each object, such as connection_points or device_parts; empty: a row per object"));
        ui.end_row();
        ui.label(tr("Groups"));
        let mut groups = d.groups.join("\n");
        if ui.add(egui::TextEdit::multiline(&mut groups).desired_rows(2)).on_hover_text(tr("One format per line: objects equal in all of them share a row")).changed() {
            d.groups = groups.lines().map(str::to_string).filter(|g| !g.trim().is_empty()).collect();
        }
        ui.end_row();
        ui.label(tr("Total row"));
        ui.checkbox(&mut d.total, "");
        ui.end_row();
        ui.label(tr("Code step"));
        ui.text_edit_singleline(&mut d.code).on_hover_text(tr("A step of a plugin that changes the table (list_report_steps); empty: none"));
        ui.end_row();
    });
    ui.separator();
    ui.strong(tr("Sort by"));
    let mut remove = None;
    egui::Grid::new("report_designer_sorts").num_columns(3).show(ui, |ui| {
        for (i, s) in d.sorts.iter_mut().enumerate() {
            ui.text_edit_singleline(&mut s.format);
            ui.checkbox(&mut s.descending, tr("Descending"));
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        d.sorts.remove(i);
    }
    if icons::text_button(ui, Icon::Plus, tr("Sort")).clicked() {
        d.sorts.push(ReportSort::default());
    }
    ui.separator();
    ui.strong(tr("Columns"));
    columns_ui(ui, &mut d.columns);
}

fn columns_ui(ui: &mut egui::Ui, columns: &mut Vec<ReportColumn>) {
    let (mut remove, mut up) = (None, None);
    egui::Grid::new("report_designer_columns").num_columns(9).striped(true).show(ui, |ui| {
        for h in [tr_const!("Header"), tr_const!("Format"), tr_const!("Width"), tr_const!("Aggregate"), tr_const!("Optional"), tr_const!("Device tags"), tr_const!("Device links")] {
            ui.strong(tr(h));
        }
        ui.label("");
        ui.label("");
        ui.end_row();
        for (i, c) in columns.iter_mut().enumerate() {
            let mut header = c.header.to_string();
            if ui.text_edit_singleline(&mut header).changed() {
                c.header = Cow::Owned(header);
            }
            ui.add(egui::TextEdit::singleline(&mut c.format).code_editor().desired_width(220.0));
            ui.add(egui::DragValue::new(&mut c.width).range(0.0..=20.0).clamp_existing_to_range(false).speed(0.1));
            let shown = AGGREGATES.iter().find(|(a, _)| *a == c.aggregate).map(|(_, t)| tr(t)).unwrap_or_default();
            egui::ComboBox::from_id_salt(("report_designer_aggregate", i)).selected_text(shown).show_ui(ui, |ui| {
                for (a, t) in AGGREGATES {
                    ui.selectable_value(&mut c.aggregate, a, tr(t));
                }
            });
            ui.checkbox(&mut c.optional, "").on_hover_text(tr("Left out when it is empty in every row"));
            ui.checkbox(&mut c.tags, "").on_hover_text(tr("The column holds device tags"));
            ui.checkbox(&mut c.device_links, "").on_hover_text(tr("Each device tag of the column links to its device on a report page"));
            if ui.add_enabled_ui(i > 0, |ui| icons::button(ui, Icon::Previous, tr("Move up"))).inner.clicked() {
                up = Some(i);
            }
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = up {
        columns.swap(i - 1, i);
    }
    if let Some(i) = remove {
        columns.remove(i);
    }
    if icons::text_button(ui, Icon::Plus, tr("Column")).clicked() {
        columns.push(ReportColumn::default());
    }
}

#[cfg(test)]
mod tests;
