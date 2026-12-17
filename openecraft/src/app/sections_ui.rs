use super::*;
use super::navigator::PageAction;
use super::page_dnd::{Dragged, Probe};
use openecraft_core::sections;
pub(crate) use openecraft_panes::app::sections_ui::*;

impl App {
    /// The pages of the top level, then the sections with their pages and subsections.
    pub(super) fn section_tree(&self, ui: &mut egui::Ui, shown: &[usize], probe: &mut Probe) -> PageAction {
        let prj = &self.session.prj;
        let mut action = PageAction::None;
        let pages: Vec<usize> = shown.iter().copied().filter(|&i| sections::of_page(prj, i) == 0).collect();
        action = action.or(self.page_rows(ui, &pages, probe));
        for id in sections::children(prj, 0) {
            action = action.or(self.section_node(ui, id, shown, probe));
        }
        action
    }

    fn section_node(&self, ui: &mut egui::Ui, id: u64, shown: &[usize], probe: &mut Probe) -> PageAction {
        let prj = &self.session.prj;
        let title = RichText::new(sections::title(prj, id));
        let title = if probe.dragged == Some(Dragged::Section(id)) { title.weak() } else { title.strong() };
        let header = egui::CollapsingHeader::new(title).id_salt(("section", id)).default_open(true).show(ui, |ui| {
            let mut action = PageAction::None;
            let pages: Vec<usize> = shown.iter().copied().filter(|&i| sections::of_page(prj, i) == id).collect();
            action = action.or(self.page_rows(ui, &pages, probe));
            for c in sections::children(prj, id) {
                action = action.or(self.section_node(ui, c, shown, probe));
            }
            action
        });
        let mut action = header.body_returned.unwrap_or(PageAction::None);
        let r = header.header_response.interact(egui::Sense::drag());
        r.dnd_set_drag_payload(Dragged::Section(id));
        let bottom = header.body_response.as_ref().map_or(r.rect.bottom(), |b| b.rect.bottom());
        probe.section(prj, &header.header_response, bottom, id);
        let siblings = sections::get(prj, id).map(|s| sections::children(prj, s.parent)).unwrap_or_default();
        let (first, last) = (siblings.first() == Some(&id), siblings.last() == Some(&id));
        r.context_menu(|ui| {
            let mut pick = |ui: &mut egui::Ui, enabled: bool, text: &str, a: SectionAction| {
                if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
                    action = std::mem::replace(&mut action, PageAction::None).or(PageAction::Section(a));
                    ui.close();
                }
            };
            pick(ui, true, tr("New page in this section"), SectionAction::NewPage(id));
            pick(ui, true, tr("New subsection"), SectionAction::NewSubsection(id));
            pick(ui, true, tr("Section properties…"), SectionAction::Properties(id));
            ui.separator();
            pick(ui, !first, tr("Move up"), SectionAction::Move(id, true));
            pick(ui, !last, tr("Move down"), SectionAction::Move(id, false));
            pick(ui, true, tr("Delete section"), SectionAction::Delete(id));
        });
        action
    }

    /// The sections a page can move to: (id, indented title); 0 is the top level.
    pub(super) fn section_choices(&self) -> Vec<(u64, String)> {
        let prj = &self.session.prj;
        let mut out = vec![(0, tr("(top level)").to_string())];
        out.extend(sections::tree(prj).into_iter().map(|(id, depth)| (id, format!("{}{}", "    ".repeat(depth), sections::title(prj, id)))));
        out
    }

    /// Carries out a section action as one undo step ([`section_step`]); the current page stays the same page.
    pub(super) fn section_action(&mut self, ctx: &egui::Context, a: SectionAction) {
        if let SectionAction::Properties(id) = a {
            self.section_props = Some(id);
            return;
        }
        // It moves pages: the panes still to be drawn read the net list and the index of the order before.
        if self.in_dock {
            self.deferred.push(super::Deferred::Section(self.current, a));
            return;
        }
        let prj = &self.session.prj;
        let id_of = |prj: &Project, i: Option<usize>| i.and_then(|i| prj.pages.get(i)).map(|p| p.id);
        let (current, props) = (id_of(prj, Some(self.session.page)), id_of(prj, self.page_props));
        // The page or section that moves and its name before, for the message after it.
        let moved = match a {
            SectionAction::MovePage(p, _) | SectionAction::MovePageTo(p, _, _) => prj.pages.get(p).map(|pg| (false, pg.id, pg.name.clone())),
            SectionAction::MoveSectionTo(id, _, _) => Some((true, id, sections::full_number(prj, id))),
            _ => None,
        };
        let result = section_step(&mut self.session, &a);
        match result {
            Ok(Made { page: Some(at), .. }) => {
                self.goto_page(at, 0);
                return;
            }
            Ok(Made { section: Some(id), .. }) => self.section_props = Some(id),
            _ => {}
        }
        let prj = &self.session.prj;
        let index = |id: Option<u64>| id.and_then(|id| prj.pages.iter().position(|p| p.id == id));
        if let Some(i) = index(current) {
            self.session.page = i;
        }
        self.page_props = index(props);
        let renamed = match moved {
            Some((false, id, old)) => prj.pages.iter().find(|p| p.id == id).map(|p| p.name.clone()).filter(|n| *n != old).map(|new| tr_fmt!("Page {} is now page {}", old, new)),
            Some((true, id, old)) => Some(sections::full_number(prj, id)).filter(|n| *n != old).map(|new| tr_fmt!("Section {} is now section {}", old, new)),
            None => None,
        };
        match (result, renamed) {
            (Err(e), _) => self.notify_error(ctx, e),
            (Ok(_), Some(msg)) => self.notify_ok(ctx, msg),
            (Ok(_), None) => {}
        }
    }

    /// Adds a section beside the one of the current page with a first page in it, and
    /// opens its properties.
    pub(super) fn new_section(&mut self, ctx: &egui::Context) {
        let page = self.session.page;
        match new_section_step(&mut self.session, page) {
            Ok(Made { page: Some(at), section }) => {
                self.goto_page(at, 0);
                self.section_props = section;
            }
            Ok(_) => {}
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Number, description and parent of a section.
    pub(super) fn section_properties_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.section_props else { return };
        let Some(s) = sections::get(&self.session.prj, id).cloned() else {
            self.section_props = None;
            return;
        };
        let choices: Vec<(u64, String)> = {
            let below = sections::subtree(&self.session.prj, id);
            self.section_choices().into_iter().filter(|(c, _)| !below.contains(c)).collect()
        };
        let (window, esc) = self.dialogs.window(ctx, tr("Section properties"), "section_properties", None);
        let mut open = !esc;
        let mut action = None;
        let mut description = s.description.clone();
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            let prj = &self.session.prj;
            let key = ui.make_persistent_id(("section_number", id));
            let mut number: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| s.number.clone());
            let sep_key = ui.make_persistent_id("section_separator");
            let separator = sections::page_separator(prj).to_string();
            let mut sep: String = ui.data_mut(|d| d.get_temp(sep_key)).unwrap_or_else(|| separator.clone());
            egui::Grid::new("secprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Number"));
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut number).desired_width(80.0));
                    let changed = number.trim() != s.number;
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.add_enabled(changed, egui::Button::new(tr("Apply"))).on_hover_text(tr("The names of its pages follow")).clicked() || (changed && enter) {
                        action = Some(SectionAction::Number(id, number.clone()));
                    }
                });
                ui.end_row();
                ui.label(tr("Description"));
                ui.text_edit_singleline(&mut description);
                ui.end_row();
                ui.label(tr("Parent section"));
                let parent = sections::get(prj, s.parent).map_or(0, |p| p.id);
                let shown = choices.iter().find(|(c, _)| *c == parent).map(|(_, t)| t.trim().to_string()).unwrap_or_default();
                egui::ComboBox::from_id_salt("secparent").selected_text(shown).show_ui(ui, |ui| {
                    for (c, title) in &choices {
                        if ui.selectable_label(*c == parent, title).clicked() && *c != parent {
                            action = Some(SectionAction::Parent(id, *c));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr("Between section and page number"));
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut sep).char_limit(1).desired_width(24.0)).on_hover_text(tr("For the pages of all sections: . gives C.1, nothing C1"));
                    let changed = sep.trim() != separator;
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.add_enabled(changed, egui::Button::new(tr("Apply"))).on_hover_text(tr("The names of the pages follow")).clicked() || (changed && enter) {
                        action = Some(SectionAction::Separator(sep.clone()));
                    }
                });
                ui.end_row();
            });
            let pages = prj.pages.iter().filter(|p| p.section == id).count();
            ui.weak(tr_fmt!("{} pages; their names start with {}", pages, sections::prefix(prj, id)));
            ui.separator();
            if ui.button(tr("Delete section")).on_hover_text(tr("Its pages and subsections go to the section above")).clicked() {
                action = Some(SectionAction::Delete(id));
            }
            if action.is_some() {
                ui.data_mut(|d| {
                    d.remove::<String>(key);
                    d.remove::<String>(sep_key);
                });
            } else {
                ui.data_mut(|d| {
                    d.insert_temp(key, number);
                    d.insert_temp(sep_key, sep);
                });
            }
        });
        if let Err(e) = open_section_description(&mut self.session, id, description) {
            self.notify_error(ctx, e);
        }
        if let Some(a) = action {
            self.section_action(ctx, a);
        }
        if !open {
            self.section_props = None;
        }
    }
}

#[cfg(test)]
mod tests;
