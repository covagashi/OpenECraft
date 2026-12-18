//! Panes in windows of their own, which the user moves to another monitor, maximizes
//! or shows full screen (the 3D view beside the schematic on a second monitor). Each
//! window has its own tile tree, so it holds several panes as tabs or side by side. A
//! pane is in one place only: the main window's tree or one of the windows. The page
//! can be in a window too, every window has the ribbon. The windows belong to their workspace
//! like its tree (`crate::dock::Side`). No UI code: `app/pane_windows_ui.rs` draws them.

use crate::dock::{self, Pane, ToolPane};
use egui_tiles::{Tile, Tree};
use serde::{Deserialize, Serialize};

/// Where a window is on the monitors when it is neither maximized nor full screen. The
/// position is kept in pixels of the system, which mean the same on every monitor, and
/// the size in points: a point is 1.5 pixels on a 4K monitor at 150 % and one on a
/// monitor at 100 % beside it (turned upright, say), so a position in points would
/// come back on another monitor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    /// Outer position (title bar) in pixels of the system.
    pub pixels: [f32; 2],
    /// Pixels per point of the window then, with the zoom of the UI.
    pub pixels_per_point: f32,
    /// Inner size in points.
    pub size: [f32; 2],
}

impl Geometry {
    /// Pixels a window may be off and still be in its place (rounding of the system).
    const TOLERANCE: f32 = 2.0;

    /// The geometry of a window from what egui reports: outer position and inner size
    /// in points and its pixels per point.
    pub fn of(outer: [f32; 2], size: [f32; 2], pixels_per_point: f32) -> Geometry {
        Geometry { pixels: [outer[0] * pixels_per_point, outer[1] * pixels_per_point], pixels_per_point, size }
    }

    /// The outer position in points of a window with `pixels_per_point` (the monitor it
    /// is on now) that puts it on the same pixels.
    pub fn position(&self, pixels_per_point: f32) -> [f32; 2] {
        [self.pixels[0] / pixels_per_point, self.pixels[1] / pixels_per_point]
    }

    /// Brings a place on no monitor (a restored workspace of a setup with other
    /// monitors) onto the first monitor, offset by `n` windows, its size kept within
    /// it. Whether it moved.
    pub fn clamp(&mut self, monitors: &[crate::monitors::Monitor], n: usize) -> bool {
        let Some(first) = monitors.first() else { return false };
        // The title bar is what the user grabs: a point in it must be on a monitor.
        let grab = [self.pixels[0] + 16.0, self.pixels[1] + 8.0];
        if monitors.iter().any(|m| m.holds(grab)) {
            return false;
        }
        let ppp = self.pixels_per_point.max(0.1);
        let offset = 48.0 * (n + 1) as f32;
        self.pixels = [first.x as f32 + offset, first.y as f32 + offset];
        self.size = [self.size[0].min(first.w as f32 * 0.75 / ppp), self.size[1].min(first.h as f32 * 0.75 / ppp)];
        true
    }

    /// Whether a window with this outer position and inner size in points is in this
    /// place.
    pub fn holds(&self, outer: [f32; 2], size: [f32; 2], pixels_per_point: f32) -> bool {
        let at = Geometry::of(outer, size, pixels_per_point);
        let near = |a: [f32; 2], b: [f32; 2], tolerance: f32| (a[0] - b[0]).abs() <= tolerance && (a[1] - b[1]).abs() <= tolerance;
        let points = (Self::TOLERANCE / pixels_per_point.max(0.1)).max(1.0);
        near(at.pixels, self.pixels, Self::TOLERANCE) && near(size, self.size, points)
    }
}

/// Where a window is kept in a workspace file: the place it goes back to and whether
/// it is maximized or full screen (the main window, the windows of projects).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub geometry: Option<Geometry>,
    pub maximized: bool,
    pub fullscreen: bool,
}

/// A window with panes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaneWindow {
    /// Number of the window, for its viewport and its title ("window 2").
    pub id: u32,
    pub tree: Tree<Pane>,
    /// Where the window was last when it was neither maximized nor full screen (where it
    /// goes back to from there), `None` until it was shown.
    #[serde(default)]
    pub geometry: Option<Geometry>,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub fullscreen: bool,
}

impl PaneWindow {
    fn new(id: u32, pane: Pane) -> PaneWindow {
        PaneWindow { id, tree: Tree::new_tabs(egui::Id::unique(("pane_window", id)), vec![pane]), geometry: None, maximized: false, fullscreen: false }
    }

    pub fn panes(&self) -> Vec<Pane> {
        dock::panes(&self.tree)
    }

    /// The project the window is the window of, `None` for a window of panes that show
    /// the project in front (`crate::projects`).
    pub fn project(&self) -> Option<u32> {
        self.panes().into_iter().find_map(|p| match p {
            Pane::Project(n) => Some(n),
            _ => None,
        })
    }
}

/// The number of the main window for `PaneWindows::main` (the windows of panes count
/// from 2).
pub const MAIN_WINDOW: u32 = 1;

/// The windows of a workspace.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneWindows {
    pub list: Vec<PaneWindow>,
    /// The start page was docked in the main window for the page that left it alone
    /// (`keep_document`); it goes again when a document comes back.
    pub start_for_page: bool,
    /// The window marked as main working window, where opened pages go (`page_to_main`):
    /// `MAIN_WINDOW` or a window of panes; `None`: the page stays where it is.
    pub main: Option<u32>,
}

impl PaneWindows {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The window a pane is in.
    pub fn find(&self, pane: Pane) -> Option<u32> {
        self.list.iter().find(|w| dock::find(&w.tree, pane).is_some()).map(|w| w.id)
    }

    pub fn get(&self, id: u32) -> Option<&PaneWindow> {
        self.list.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut PaneWindow> {
        self.list.iter_mut().find(|w| w.id == id)
    }

    /// The panes of all windows.
    pub fn panes(&self) -> Vec<Pane> {
        self.list.iter().flat_map(PaneWindow::panes).collect()
    }

    /// The ids of the windows.
    pub fn ids(&self) -> Vec<u32> {
        self.list.iter().map(|w| w.id).collect()
    }

    /// Marks the window `id` as the main working window, or takes the mark off it; a
    /// window of a project is not marked. Whether it is marked now.
    pub fn toggle_main(&mut self, id: u32) -> bool {
        if self.main == Some(id) {
            self.main = None;
        } else if id == MAIN_WINDOW || self.get(id).is_some_and(|w| w.project().is_none()) {
            self.main = Some(id);
        }
        self.main == Some(id)
    }

    pub fn is_main(&self, id: u32) -> bool {
        self.main == Some(id)
    }

    /// The window of panes marked as main working window (not the main window).
    pub fn main_window(&self) -> Option<u32> {
        self.main.filter(|id| *id != MAIN_WINDOW && self.get(*id).is_some())
    }

    /// Takes the page pane `page` (the page or a second page) into the window marked as
    /// main working window when a page is opened in it; whether it moved.
    pub fn page_to_main(&mut self, main: &mut Tree<Pane>, page: Pane) -> bool {
        match self.main {
            Some(MAIN_WINDOW) if self.find(page).is_some() => {
                self.back(main, page);
                true
            }
            Some(id) if id != MAIN_WINDOW && self.find(page) != Some(id) => self.move_to(main, page, id),
            _ => false,
        }
    }

    /// The mark of a window that closed goes with it (ids of closed windows are given
    /// again).
    fn keep_mark(&mut self) {
        if self.main.is_some_and(|id| id != MAIN_WINDOW && self.get(id).is_none()) {
            self.main = None;
        }
    }

    /// A pane can go to a window of its own unless it is the last document of the main
    /// window. The page can always go: the main window then gets the start page as its
    /// document (`keep_document`). Every window has the ribbon.
    pub fn can_move(main: &Tree<Pane>, pane: Pane) -> bool {
        pane == Pane::Page || dock::find(main, pane).is_none() || dock::can_close(main, pane)
    }

    /// The main window keeps a document: when the page left it alone, the start page
    /// takes its place.
    fn keep_document(&mut self, main: &mut Tree<Pane>) {
        if !dock::panes(main).iter().any(|p| p.is_document()) {
            dock::show(main, Pane::Tool(ToolPane::Start));
            self.start_for_page = true;
        }
    }

    /// A document is back in the main window: the start page that took its place goes.
    fn drop_start(&mut self, main: &mut Tree<Pane>) {
        let start = Pane::Tool(ToolPane::Start);
        if let (true, Some(id)) = (self.start_for_page, dock::find(main, start)) {
            if dock::panes(main).iter().any(|p| p.is_document() && *p != start) {
                main.remove_recursively(id);
                self.start_for_page = false;
            }
        }
    }

    /// Takes a pane out of the main tree or out of its window (a window left empty
    /// closes).
    fn detach(&mut self, main: &mut Tree<Pane>, pane: Pane) {
        if let Some(id) = dock::find(main, pane) {
            main.remove_recursively(id);
        }
        for w in &mut self.list {
            if let Some(id) = dock::find(&w.tree, pane) {
                w.tree.remove_recursively(id);
            }
        }
        self.list.retain(|w| !w.panes().is_empty());
        self.keep_mark();
    }

    /// Opens a pane in a new window; the window's id, `None` if the pane cannot move.
    pub fn open(&mut self, main: &mut Tree<Pane>, pane: Pane) -> Option<u32> {
        if !Self::can_move(main, pane) {
            return None;
        }
        // A pane alone in its window has that window already.
        if let Some(w) = self.find(pane).and_then(|id| self.get(id)) {
            if w.panes() == [pane] {
                return Some(w.id);
            }
        }
        self.detach(main, pane);
        self.keep_document(main);
        let id = self.list.iter().map(|w| w.id).max().unwrap_or(1) + 1;
        self.list.push(PaneWindow::new(id, pane));
        Some(id)
    }

    /// Moves a pane into the window `id`, as a tab where panes of its kind are.
    pub fn move_to(&mut self, main: &mut Tree<Pane>, pane: Pane, id: u32) -> bool {
        if self.get(id).is_none() || self.find(pane) == Some(id) || matches!(pane, Pane::Project(_)) || !Self::can_move(main, pane) {
            return false;
        }
        self.detach(main, pane);
        self.keep_document(main);
        // The window may have closed because the pane was its last one.
        match self.get_mut(id) {
            Some(w) => dock::show(&mut w.tree, pane),
            None => self.list.push(PaneWindow::new(id, pane)),
        }
        true
    }

    /// Puts a pane of a window back into the main window.
    pub fn back(&mut self, main: &mut Tree<Pane>, pane: Pane) {
        if self.find(pane).is_some() && !matches!(pane, Pane::Project(_)) {
            self.detach(main, pane);
            dock::show(main, pane);
            self.drop_start(main);
        }
    }

    /// The window of the project `n`.
    pub fn of_project(&self, n: u32) -> Option<u32> {
        self.find(Pane::Project(n))
    }

    /// Takes the windows of projects out (they stay when the workspace changes).
    pub fn take_projects(&mut self) -> Vec<PaneWindow> {
        let (projects, rest) = std::mem::take(&mut self.list).into_iter().partition(|w| w.project().is_some());
        self.list = rest;
        projects
    }

    /// Adds windows taken out of another workspace, with ids of their own here.
    pub fn adopt(&mut self, windows: Vec<PaneWindow>) {
        for mut w in windows {
            w.id = self.list.iter().map(|w| w.id).max().unwrap_or(1) + 1;
            self.list.push(w);
        }
    }

    /// Closes the window `id`: its panes go back into the main window, so that none is
    /// lost; the project of a window of a project is closed instead (the caller closes it).
    pub fn close(&mut self, main: &mut Tree<Pane>, id: u32) {
        let Some(i) = self.list.iter().position(|w| w.id == id) else { return };
        let w = self.list.remove(i);
        self.keep_mark();
        let shown = dock::visible(&w.tree);
        for p in w.panes().into_iter().filter(|p| !matches!(p, Pane::Project(_))) {
            dock::show(main, p);
        }
        self.drop_start(main);
        // The panes seen in the window are the ones seen after it closed.
        for p in shown {
            main.make_active(|_, tile| matches!(tile, Tile::Pane(q) if *q == p));
        }
    }

    /// Closes the window `id` with its panes (the close button of the window), like the
    /// close buttons of its tabs: none of them goes back into the main window but the
    /// page, which is never closed. A window of a project is closed with `close`: the
    /// caller may keep its project (unsaved changes) and its window comes back.
    pub fn discard(&mut self, main: &mut Tree<Pane>, id: u32) {
        let Some(w) = self.get(id) else { return };
        if w.project().is_some() {
            return self.close(main, id);
        }
        let page = w.panes().contains(&Pane::Page);
        self.list.retain(|w| w.id != id);
        self.keep_mark();
        if page {
            dock::show(main, Pane::Page);
            self.drop_start(main);
            main.make_active(|_, tile| matches!(tile, Tile::Pane(Pane::Page)));
        }
    }

    /// Closes every window (Reset pane layout, Gather windows of a missing monitor).
    pub fn close_all(&mut self, main: &mut Tree<Pane>) {
        for id in self.ids() {
            if self.get(id).is_some_and(|w| w.project().is_none()) {
                self.close(main, id);
            }
        }
    }

    /// Closes a pane in its window (the close button of its tab); a window left empty
    /// closes.
    pub fn remove(&mut self, pane: Pane) {
        let mut scratch = Tree::empty(egui::Id::unique("pane_windows_scratch"));
        self.detach(&mut scratch, pane);
    }

    /// Makes the read windows consistent with the main tree: panes docked in the main
    /// window or in an earlier window are dropped from them; empty windows and windows with the same id are dropped.
    pub fn tidy(&mut self, main: &Tree<Pane>) {
        let mut seen: Vec<Pane> = dock::panes(main);
        let mut ids = Vec::new();
        self.list.retain(|w| {
            let fresh = !ids.contains(&w.id);
            ids.push(w.id);
            fresh
        });
        for w in &mut self.list {
            for p in w.panes() {
                if seen.contains(&p) {
                    if let Some(id) = dock::find(&w.tree, p) {
                        w.tree.remove_recursively(id);
                    }
                } else {
                    seen.push(p);
                }
            }
        }
        self.list.retain(|w| w.tree.root().is_some() && !w.panes().is_empty());
        self.keep_mark();
    }

    /// Brings windows whose place is on no monitor (a restored workspace of a setup
    /// with other monitors) onto the first monitor, their size kept within it.
    pub fn clamp(&mut self, monitors: &[crate::monitors::Monitor]) {
        for (n, w) in self.list.iter_mut().enumerate() {
            if w.geometry.as_mut().is_some_and(|g| g.clamp(monitors, n)) {
                w.maximized = false;
                w.fullscreen = false;
            }
        }
    }

    /// The places of the windows of projects, by project.
    pub fn project_places(&self) -> Vec<(u32, WindowPlace)> {
        self.list.iter().filter_map(|w| Some((w.project()?, WindowPlace { geometry: w.geometry, maximized: w.maximized, fullscreen: w.fullscreen }))).collect()
    }

    /// Gives windows of projects (taken out with `take_projects`) the places saved for
    /// their project.
    pub fn place_projects(windows: &mut [PaneWindow], places: &[(u32, WindowPlace)]) {
        for w in windows {
            if let Some((_, p)) = places.iter().find(|(n, _)| Some(*n) == w.project()) {
                (w.geometry, w.maximized, w.fullscreen) = (p.geometry, p.maximized, p.fullscreen);
            }
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Saved windows, tidied against the main tree; none if they cannot be read.
    pub fn from_json(text: &str, main: &Tree<Pane>) -> PaneWindows {
        let mut w: PaneWindows = serde_json::from_str(text).unwrap_or_default();
        // The projects of a window are not open when the app starts again.
        w.take_projects();
        w.tidy(main);
        w
    }
}

#[cfg(test)]
mod tests;
