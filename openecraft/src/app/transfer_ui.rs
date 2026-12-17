use super::*;
use std::collections::BTreeSet;
use super::pane_windows_ui::viewport_id;
use openecraft_core::transfer::{self, Copied};
use crate::projects::{PageDrop, Projects};

impl App {
    /// The other open projects a page or the selection can be copied into, with their names:
    /// not the main window's while its project is closed (File › Start covers an empty one).
    pub(super) fn copy_targets(&self) -> Vec<(u32, String)> {
        let open = |n: u32| n != crate::projects::MAIN || !self.closed;
        self.projects.ids().iter().copied().filter(|n| *n != self.current && open(*n) && self.parked.iter().any(|p| p.project == *n)).map(|n| (n, self.project_label(n))).collect()
    }

    /// Whether Copy to project has something to copy: the selection, or else the current
    /// page when pages of its kind can be copied.
    pub(super) fn copy_source_ok(&self) -> bool {
        let page = self.session.page;
        let Some(pg) = self.session.prj.pages.get(page) else { return false };
        transfer::copies(pg.kind) || !self.editor.items(&self.session.prj, page).is_empty()
    }

    /// What a page dragged out of the list and held over the window of the open project
    /// `to` does there: it is copied, unless pages of its kind stay in their project or
    /// nothing may be copied into `to`.
    pub(super) fn describe_copy(&self, dragged: page_dnd::Dragged, to: u32) -> page_dnd::Outcome {
        let page_dnd::Dragged::Page(p) = dragged else { return Ok(None) };
        let pg = self.session.prj.pages.get(p).ok_or_else(|| tr("No such page").to_string())?;
        if !transfer::copies(pg.kind) {
            return Err(tr("Pages of the panel layout and of buildings stay in their project").to_string());
        }
        if let Some(e) = self.copy_refused(to, None) {
            return Err(e);
        }
        Ok(Some(tr_fmt!("Copies to {}", self.plain_name(to))))
    }

    /// The menu of Copy to project: the selection, or the current page without one, into
    /// another open project.
    pub(super) fn copy_to_project_menu(&mut self, ui: &mut egui::Ui) {
        let page = self.session.page;
        let items = if self.session.prj.pages.is_empty() { BTreeSet::new() } else { self.editor.items(&self.session.prj, page) };
        for (n, label) in self.copy_targets() {
            if ui.button(label).clicked() {
                let ctx = ui.ctx().clone();
                match (items.is_empty(), self.session.prj.pages.get(page).map(|p| p.id)) {
                    (true, Some(id)) => self.copy_pages_to(&ctx, &[id], n),
                    (false, Some(id)) => self.copy_objects_to(&ctx, id, &items, n),
                    (_, None) => {}
                }
                ui.close();
            }
        }
    }

    /// Why nothing may be copied into the open project `to`, or onto its page `page`, when
    /// `to` is the main project: it is closed, the rights of the main project on the
    /// project server, its project data or the page locked by another user.
    pub(super) fn copy_refused(&self, to: u32, page: Option<usize>) -> Option<String> {
        if to != crate::projects::MAIN {
            return None;
        }
        if self.closed {
            return Some(tr("The main project is closed: nothing can be copied into it.").to_string());
        }
        let name = self.plain_name(to);
        if self.main_view_only() {
            return Some(tr_fmt!("You may only view {}: nothing can be copied into it.", name));
        }
        let sh = self.remote.shared.as_ref()?;
        // New pages and the data of devices, parts and symbols are project data.
        if let Some(holder) = sh.holder(openecraft_core::collab::Target::Project) {
            return Some(tr_fmt!("The project data of {} is locked by {}: nothing can be copied into it.", name, holder.user));
        }
        let pg = self.session_of(to)?.prj.pages.get(page?)?;
        let holder = sh.holder(openecraft_core::collab::Target::Page(pg.id))?;
        Some(tr_fmt!("Page {} is locked by {}: nothing can be copied onto it.", pg.name, holder.user))
    }

    /// The pages chosen in the page list that can be copied: those marked, else the
    /// current one; not those of the panel layout and of buildings.
    pub(super) fn chosen_pages(&self) -> Vec<usize> {
        let prj = &self.session.prj;
        self.page_marks.chosen(self.session.page, prj.pages.len(), self.page_stamp()).into_iter().filter(|&i| transfer::copies(prj.pages[i].kind)).collect()
    }

    /// The state of the page list the marks hold for: the project of the window in front,
    /// its file and the order of its pages.
    pub(super) fn page_stamp(&self) -> u64 {
        navigator::PageMarks::stamp((self.current, self.session.file_name.as_deref()), &self.session.prj)
    }

    /// Copies the chosen pages as they are now (Ctrl+C in the page list); their names go
    /// to the clipboard of the system, so that Ctrl+V reaches the app.
    pub(super) fn copy_pages(&mut self, ctx: &egui::Context) {
        let pages = self.chosen_pages();
        if pages.is_empty() {
            return self.notify_error(ctx, tr("Pages of the panel layout and of buildings stay in their project"));
        }
        let names: Vec<String> = pages.iter().map(|&i| structure::page_full_name(&self.session.prj.pages[i])).collect();
        let text = names.join("\n");
        ctx.copy_text(text.clone());
        let n = pages.len();
        self.page_clip = Some(PageClip { text, source: self.session.prj.clone(), pages, folder: project_folder(&self.session) });
        self.notify(ctx, super::counted(n, tr("1 page copied"), tr_fmt!("{} pages copied", n)));
    }

    /// Whether a Ctrl+V with the text `text` of the clipboard pastes the copied pages: the
    /// text Copy pages put there, not one copied since (objects, text).
    pub(super) fn pastes_pages(&self, text: &str) -> bool {
        self.page_clip.as_ref().is_some_and(|c| c.text.trim() == text.replace("\r\n", "\n").trim())
    }

    /// Inserts the copied pages after the current page as one step; the copies get free
    /// page names and their devices new tags. Into a project of another folder (another
    /// open project, another file opened since) the pages are copied as by Copy to
    /// project: the paths of their reference drawings follow, and the note tells what
    /// was renamed.
    pub(super) fn paste_pages(&mut self, ctx: &egui::Context) {
        let Some(clip) = self.page_clip.take() else { return };
        if let Some(e) = self.copy_refused(self.current, None) {
            self.page_clip = Some(clip);
            return self.notify_error(ctx, e);
        }
        let at = (self.session.page + 1).min(self.session.prj.pages.len());
        let here = project_folder(&self.session);
        let folders = (clip.folder != here).then_some(transfer::Folders { from: clip.folder.as_deref(), to: here.as_deref() });
        let foreign = folders.is_some();
        let mut copied = Copied::default();
        let result = edit_copy(&mut self.session, "paste_pages", |prj| {
            copied = transfer::copy_pages_at(&clip.source, &clip.pages, prj, at, folders)?;
            Ok(())
        });
        self.page_clip = Some(clip);
        self.pages_added(ctx, result.map(|()| copied), false, foreign);
    }

    /// Duplicates the chosen pages after the last of them as one step.
    pub(super) fn duplicate_pages(&mut self, ctx: &egui::Context) {
        if let Some(e) = self.copy_refused(self.current, None) {
            return self.notify_error(ctx, e);
        }
        let pages = self.chosen_pages();
        let mut copied = Copied::default();
        let result = edit_copy(&mut self.session, "duplicate_pages", |prj| {
            copied = transfer::duplicate_pages(prj, &pages, None)?;
            Ok(())
        });
        self.pages_added(ctx, result.map(|()| copied), true, false);
    }

    /// Shows the first of the pages pasted or duplicated (`duplicated`) and says how many;
    /// from another project (`foreign`) also the tags taken and the options without their
    /// condition, as Copy to project does.
    fn pages_added(&mut self, ctx: &egui::Context, result: Result<Copied, String>, duplicated: bool, foreign: bool) {
        let r = match result {
            Ok(r) => r,
            Err(e) => return self.notify_error(ctx, e),
        };
        self.page_marks = Default::default();
        if let Some(i) = r.pages.first().and_then(|id| self.session.prj.pages.iter().position(|p| p.id == *id)) {
            self.goto_page(i, 0);
        }
        let n = r.pages.len();
        let text = match duplicated {
            true => super::counted(n, tr("1 page duplicated"), tr_fmt!("{} pages duplicated", n)),
            false => super::counted(n, tr("1 page pasted"), tr_fmt!("{} pages pasted", n)),
        };
        let unlinked = match r.unlinked.len() {
            0 => None,
            1 => Some(tr("1 reference drawing lost the link to its file: link it again.").to_string()),
            n => Some(tr_fmt!("{} reference drawings lost the link to their files: link them again.", n)),
        };
        let renamed = match r.renamed.len() {
            _ if !foreign => None,
            0 => None,
            1 => Some(tr_fmt!("{} was taken there and is now {}.", r.renamed[0].0, r.renamed[0].1)),
            n => Some(tr_fmt!("{} names were taken there and were given new ones.", n)),
        };
        let unconditioned = (!r.unconditioned.is_empty()).then(|| tr_fmt!("These options came along without their configurator condition, which the target does not have or does not meet: {}", r.unconditioned.join(", ")));
        let text = std::iter::once(text).chain(renamed).chain(unconditioned).chain(unlinked).collect::<Vec<_>>().join("\n");
        self.notify(ctx, text);
    }

    /// The name of the open project `to`, without the mark of unsaved changes.
    fn plain_name(&self, to: u32) -> String {
        self.session_of(to).map(|s| s.prj.info.name.clone()).unwrap_or_default()
    }

    /// Copies pages of the project in front into the open project `to`, after its pages,
    /// and shows the first of them there.
    pub(super) fn copy_pages_to(&mut self, ctx: &egui::Context, pages: &[u64], to: u32) {
        if let Some(e) = self.copy_refused(to, None) {
            return self.notify_error(ctx, e);
        }
        let folder = project_folder;
        let source = folder(&self.session);
        let from = &self.session.prj;
        let Some(target) = self.parked.iter_mut().find(|p| p.project == to) else { return };
        let at = target.session.prj.pages.len();
        let dest = folder(&target.session);
        let folders = transfer::Folders { from: source.as_deref(), to: dest.as_deref() };
        let result = super::edit_step(&mut target.session, "copy_pages_from_project", |prj| transfer::copy_pages_between(from, pages, prj, at, folders));
        if let Ok(r) = &result {
            if let Some(i) = r.pages.first().and_then(|id| target.session.prj.pages.iter().position(|p| p.id == *id)) {
                // As a change of the page: the tool and the selection belong to the page shown.
                target.editor.leave_page();
                target.session.page = i;
                target.editor.fit_pending = true;
            }
        }
        self.copied_note(ctx, to, result);
    }

    /// Copies objects of page `page` of the project in front onto the current page of the
    /// open project `to`, where they were, and selects them there.
    pub(super) fn copy_objects_to(&mut self, ctx: &egui::Context, page: u64, items: &BTreeSet<u64>, to: u32) {
        let Some(onto) = self.session_of(to).filter(|s| s.page < s.prj.pages.len()).map(|s| s.page) else {
            return self.notify_error(ctx, tr_fmt!("{} has no page to copy the objects onto.", self.plain_name(to)));
        };
        if let Some(e) = self.copy_refused(to, Some(onto)) {
            return self.notify_error(ctx, e);
        }
        let from = &self.session.prj;
        let Some(target) = self.parked.iter_mut().find(|p| p.project == to) else { return };
        let onto = target.session.prj.pages[onto].id;
        let result = super::edit_step(&mut target.session, "copy_objects_to_project", |prj| transfer::copy_objects(from, page, items, prj, onto, None));
        if let Ok(r) = &result {
            target.editor.cancel();
            target.editor.selection = r.objects.clone();
        }
        self.copied_note(ctx, to, result);
    }

    /// The note of a copy into the project `to`.
    fn copied_note(&mut self, ctx: &egui::Context, to: u32, result: Result<Copied, String>) {
        let name = self.plain_name(to);
        let r = match result {
            Ok(r) => r,
            Err(e) => return self.notify_error(ctx, e),
        };
        let d = r.definitions();
        let text = match (r.pages.len(), r.objects.len(), d) {
            (0, 1, 0) => tr_fmt!("1 object copied to {}", name),
            (0, n, 0) => tr_fmt!("{} objects copied to {}", n, name),
            (0, 1, 1) => tr_fmt!("1 object copied to {}, with 1 definition it lacked", name),
            (0, 1, d) => tr_fmt!("1 object copied to {}, with {} definitions it lacked", name, d),
            (0, n, 1) => tr_fmt!("{} objects copied to {}, with 1 definition it lacked", n, name),
            (0, n, d) => tr_fmt!("{} objects copied to {}, with {} definitions it lacked", n, name, d),
            (1, _, 0) => tr_fmt!("1 page copied to {}", name),
            (n, _, 0) => tr_fmt!("{} pages copied to {}", n, name),
            (1, _, 1) => tr_fmt!("1 page copied to {}, with 1 definition it lacked", name),
            (1, _, d) => tr_fmt!("1 page copied to {}, with {} definitions it lacked", name, d),
            (n, _, 1) => tr_fmt!("{} pages copied to {}, with 1 definition it lacked", n, name),
            (n, _, d) => tr_fmt!("{} pages copied to {}, with {} definitions it lacked", n, name, d),
        };
        let renamed = match r.renamed.len() {
            0 => None,
            1 => Some(tr_fmt!("{} was taken there and is now {}.", r.renamed[0].0, r.renamed[0].1)),
            n => Some(tr_fmt!("{} names were taken there and were given new ones.", n)),
        };
        let unconditioned = (!r.unconditioned.is_empty()).then(|| tr_fmt!("These options came along without their configurator condition, which the target does not have or does not meet: {}", r.unconditioned.join(", ")));
        let unlinked = match r.unlinked.len() {
            0 => None,
            1 => Some(tr("1 reference drawing lost the link to its file: link it again.").to_string()),
            n => Some(tr_fmt!("{} reference drawings lost the link to their files: link them again.", n)),
        };
        let text = std::iter::once(text).chain(renamed).chain(unconditioned).chain(unlinked).collect::<Vec<_>>().join("\n");
        self.notify(ctx, text);
    }

    /// Where a page dragged in this window and released at `at` (screen points of this
    /// window) is dropped: into the project of the window on top there, when it is
    /// another project's.
    pub(super) fn page_drop_project(&self, ctx: &egui::Context, at: egui::Pos2) -> PageDrop {
        let zoom = ctx.zoom_factor();
        let (here, at, rects) = ctx.input(|i| {
            let here = i.raw.viewport_id;
            let at = i.raw.viewports.get(&here).map(|v| on_screen(egui::Rect::from_min_size(at, egui::Vec2::ZERO), v, zoom).min);
            (here, at, drop_rects(&i.raw.viewports, zoom))
        });
        let window = |id: egui::ViewportId| if id == egui::ViewportId::ROOT { Some(None) } else { self.shell.windows.ids().into_iter().find(|w| viewport_id(*w) == id).map(Some) };
        let rects: Vec<(Option<u32>, egui::Rect)> = rects.into_iter().filter_map(|(id, r)| window(id).map(|w| (w, r))).collect();
        let (Some(from), Some(at)) = (window(here), at) else { return PageDrop::Here };
        match self.projects.drop_target(&self.shell.windows, &rects, from, at) {
            PageDrop::Into(p) if p == self.current => PageDrop::Here,
            drop => drop,
        }
    }
}

/// Pages copied in the page list: the project as it was then, the places of the pages
/// in it, the folder its reference drawings are relative to and the text put on the
/// clipboard of the system.
pub(super) struct PageClip {
    pub(super) text: String,
    source: Project,
    pages: Vec<usize>,
    folder: Option<std::path::PathBuf>,
}

/// The folder the reference drawings of the project of `s` are relative to.
fn project_folder(s: &Session) -> Option<std::path::PathBuf> {
    s.file_name.as_deref().and_then(|f| openecraft_core::ref_drawing::base_folder(std::path::Path::new(f)))
}

/// A rectangle of a window in the space the screens share.
fn on_screen(r: egui::Rect, v: &egui::ViewportInfo, zoom: f32) -> egui::Rect {
    Projects::on_screen(r, Projects::screen_scale(v.native_pixels_per_point.unwrap_or(1.0), openecraft_ui::io::screens_in_points()), zoom)
}

/// The content rectangles of the windows a page can be dropped onto, in the space the
/// screens share: not those minimized or hidden by other windows, which keep their place.
/// Only macOS tells that a window is hidden; windows of other applications and other
/// virtual desktops are not known elsewhere, so a window under them still takes the page.
fn drop_rects(viewports: &egui::ViewportIdMap<egui::ViewportInfo>, zoom: f32) -> Vec<(egui::ViewportId, egui::Rect)> {
    viewports.iter().filter(|(_, v)| v.minimized != Some(true) && v.occluded != Some(true)).filter_map(|(id, v)| Some((*id, on_screen(v.inner_rect?, v, zoom)))).collect()
}

#[cfg(test)]
mod tests;
