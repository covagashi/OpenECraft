//! Page sections in the editor: the section tree of the Pages navigator (pages and
//! sections are dragged within it, `page_dnd`) and the section properties window.

use super::*;
use openecraft_core::{engine, ops, sections};

/// What the section tree or the section properties ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum SectionAction {
    NewPage(u64),
    NewSubsection(u64),
    Properties(u64),
    Move(u64, bool),
    Delete(u64),
    MovePage(usize, u64),
    /// A page into a section before one of its pages (`None`: after them).
    MovePageTo(usize, u64, Option<usize>),
    /// A section into a section before one of its subsections (`None`: after them).
    MoveSectionTo(u64, u64, Option<u64>),
    Number(u64, String),
    Parent(u64, u64),
    /// What stands between the section and the page number of every section's pages.
    Separator(String),
}

/// The Section row of the page properties: the section chosen instead of `current`.
pub fn section_row(ui: &mut egui::Ui, choices: &[(u64, String)], current: u64, enabled: bool) -> Option<u64> {
    let mut out = None;
    ui.label(tr("Section"));
    let shown = choices.iter().find(|(id, _)| *id == current).map(|(_, t)| t.trim().to_string()).unwrap_or_default();
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt("pgsection").selected_text(shown).show_ui(ui, |ui| {
            for (id, title) in choices {
                if ui.selectable_label(*id == current, title).clicked() && *id != current {
                    out = Some(*id);
                }
            }
        })
    })
    .response
    .on_hover_text(tr("The page name gets the section number"));
    ui.end_row();
    out
}

/// What a section step made: the page to show, the section whose properties to open.
#[derive(Debug, Default, PartialEq)]
pub struct Made {
    pub page: Option<usize>,
    pub section: Option<u64>,
}

/// Runs the section action `a` as one undo step, an edit still open committed first; `Properties` writes nothing. A
/// section or page that is not there any more, or a number, parent or move refused, changes nothing and makes no step.
pub fn section_step(session: &mut Session, a: &SectionAction) -> Result<Made, String> {
    let prj = &session.prj;
    // The sections of the action (0 the top level where one may be given) and its page rows must be there.
    let section = |id: u64, top: bool| if (top && id == 0) || sections::get(prj, id).is_some() { Ok(()) } else { Err("No such section") };
    let row = |page: usize, end: bool| if page < prj.pages.len() + usize::from(end) { Ok(()) } else { Err("No such page") };
    let checked = match a {
        SectionAction::Properties(_) => return Ok(Made::default()),
        SectionAction::Separator(_) => Ok(()),
        SectionAction::NewPage(id) | SectionAction::NewSubsection(id) => section(*id, true),
        SectionAction::Move(id, _) | SectionAction::Delete(id) | SectionAction::Number(id, _) => section(*id, false),
        SectionAction::Parent(id, parent) => section(*id, false).and(section(*parent, true)),
        SectionAction::MoveSectionTo(id, parent, before) => section(*id, false).and(section(*parent, true)).and(before.map_or(Ok(()), |b| section(b, false))),
        SectionAction::MovePage(page, id) => row(*page, false).and(section(*id, true)),
        SectionAction::MovePageTo(page, id, before) => row(*page, false).and(section(*id, true)).and(before.map_or(Ok(()), |b| row(b, true))),
    };
    checked.map_err(|e| tr(e).to_string())?;
    let mut made = Made::default();
    let refused = |e: &'static str| tr(e).to_string();
    match a {
        SectionAction::Properties(_) => {}
        SectionAction::NewPage(id) => edit_copy(session, "add_page_in_section", |prj| {
            made.page = Some(ops::add_page_in(prj, PageKind::Schematic, *id));
            Ok(())
        })?,
        SectionAction::NewSubsection(id) => edit_copy(session, "add_subsection", |prj| {
            made.section = Some(sections::add(prj, *id, ""));
            Ok(())
        })?,
        SectionAction::Move(id, up) => edit_copy(session, "move_section", |prj| {
            sections::move_section(prj, *id, *up);
            Ok(())
        })?,
        SectionAction::Delete(id) => edit_copy(session, "remove_section", |prj| sections::delete(prj, *id).map_err(refused))?,
        SectionAction::MovePage(page, id) => edit_copy(session, "move_page_to_section", |prj| sections::move_page(prj, *page, *id).map(drop).map_err(refused))?,
        SectionAction::MovePageTo(page, id, before) => edit_copy(session, "move_page_to_section", |prj| sections::move_page_to(prj, *page, *id, *before).map(drop).map_err(refused))?,
        SectionAction::MoveSectionTo(id, parent, before) => edit_copy(session, "move_section", |prj| sections::move_section_to(prj, *id, *parent, *before).map_err(refused))?,
        SectionAction::Number(id, n) => edit_copy(session, "number_section", |prj| sections::set_number(prj, *id, n).map_err(refused))?,
        SectionAction::Parent(id, parent) => edit_copy(session, "set_section_parent", |prj| sections::set_parent(prj, *id, *parent).map_err(refused))?,
        SectionAction::Separator(sep) => edit_copy(session, "set_section_separator", |prj| sections::set_page_separator(prj, sep.trim()).map_err(refused))?,
    }
    Ok(made)
}

/// Adds a section beside the one of the page of the row `page` (the top level where there is no such page) with a
/// first page in it, as one undo step named `new_section`. Gives the new page and section.
pub fn new_section_step(session: &mut Session, page: usize) -> Result<Made, String> {
    let mut made = Made::default();
    edit_copy(session, "new_section", |prj| {
        let parent = sections::get(prj, sections::of_page(prj, page)).map_or(0, |s| s.parent);
        let id = sections::add(prj, parent, "");
        made = Made { page: Some(ops::add_page_in(prj, PageKind::Schematic, id)), section: Some(id) };
        Ok(())
    })?;
    Ok(made)
}

/// The description `text` for the section `id`, as an edit that stays open while the user types: one undo step at
/// the commit after the typing. A section that is not there any more is refused.
pub fn open_section_description(session: &mut Session, id: u64, text: String) -> Result<(), String> {
    let Some(i) = session.prj.sections.iter().position(|s| s.id == id) else { return Err(tr("No such section").to_string()) };
    if session.prj.sections[i].description == text {
        return Ok(());
    }
    let mut after = session.prj.sections.clone();
    after[i].description = text;
    // Made from the project's own field: the op fits.
    let op = engine::TypedOp::set_field(engine::FieldValue::sections(session.prj.sections.clone()), engine::FieldValue::sections(after));
    session.apply_ops(vec![engine::Op::Typed(op)]).map_err(|e| e.to_string())
}
