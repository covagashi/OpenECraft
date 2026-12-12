use super::*;
// uses of the module
use super::super::dock_ui::PaneRequest;
use crate::dock::{self, Pane};
use crate::pane_windows::Geometry;
use eframe::Storage as _;

fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.own_windows = true;
    app.set_workspace(Workspace::Panel);
    (app, ctx)
}

/// A frame with the windows of panes (embedded: the test has no window system).
fn frame(app: &mut App, ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() }, |ui| {
        let idx = std::mem::take(&mut app.session.index);
        app.pane_windows(ui.ctx(), &idx);
        app.session.index = idx;
    })
    .drop_without_applying_deltas();
}

#[test]
fn the_3d_view_opens_in_a_window_of_its_own() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    assert_eq!(app.panel_ui.view, crate::panel_ui::View::ThreeD);
    let id = app.shell.windows.find(Pane::LayoutView).expect("in a window");
    assert!(dock::find(&app.dock, Pane::LayoutView).is_none(), "not docked as well");
    assert_eq!(app.active_doc, Pane::LayoutView);
    assert!(app.pane_shown(Pane::LayoutView));
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
    assert_eq!(app.shell.windows.find(Pane::LayoutView), Some(id), "drawn without losing its pane");
    assert!(app.window_placed.contains_key(&id));
    assert!(app.pane_window_title(id).contains("OpenECraft"));

    // Showing it again brings its window to the front, nothing else.
    app.show_pane(Pane::LayoutView);
    assert_eq!(app.raise_window, Some(id));
    assert!(dock::find(&app.dock, Pane::LayoutView).is_none());
}

#[test]
fn windows_belong_to_their_workspace() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    app.set_workspace(Workspace::Schematic);
    assert!(app.shell.windows.is_empty(), "the schematic has no window");
    app.set_workspace(Workspace::Panel);
    assert!(app.shell.windows.find(Pane::LayoutView).is_some(), "back with its workspace");
    app.reset_layout();
    assert!(app.shell.windows.is_empty());
    assert!(dock::find(&app.dock, Pane::LayoutView).is_some());
}

#[test]
fn the_page_and_the_3d_view_side_by_side() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    app.run(&ctx, Cmd::PageBeside3d);
    assert!(app.shell.windows.is_empty(), "the view came back from its window");
    let shown = dock::visible(&app.dock);
    assert!(shown.contains(&Pane::Page) && shown.contains(&Pane::LayoutView), "{shown:?}");
}

#[test]
fn pane_menu_requests_move_panes_between_windows() {
    let (mut app, ctx) = app();
    app.pane_request(PaneRequest::NewWindow(Pane::LayoutProperties), None);
    let a = app.shell.windows.find(Pane::LayoutProperties).unwrap();
    app.pane_request(PaneRequest::NewWindow(Pane::LayoutView), None);
    app.pane_request(PaneRequest::MoveTo(Pane::LayoutView, a), Some(a + 1));
    assert_eq!(app.shell.windows.find(Pane::LayoutView), Some(a));
    assert_eq!(app.shell.windows.list.len(), 1);
    app.pane_request(PaneRequest::Split(Pane::LayoutView, egui_tiles::LinearDir::Horizontal), Some(a));
    let shown = dock::visible(&app.shell.windows.get(a).unwrap().tree);
    assert_eq!(shown.len(), 2, "side by side in the window");
    app.pane_request(PaneRequest::Back(Pane::LayoutView), Some(a));
    assert!(dock::find(&app.dock, Pane::LayoutView).is_some());
    app.pane_request(PaneRequest::Close(Pane::LayoutProperties), Some(a));
    assert!(app.shell.windows.is_empty());
    frame(&mut app, &ctx);
    // The page can leave the main window too.
    app.pane_request(PaneRequest::NewWindow(Pane::Page), None);
    assert!(app.shell.windows.find(Pane::Page).is_some());
}

#[test]
fn gather_windows_forgets_maximized_and_full_screen() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    let id = app.shell.windows.find(Pane::LayoutView).unwrap();
    let w = app.shell.windows.get_mut(id).unwrap();
    w.geometry = Some(Geometry::of([5000.0, 0.0], [800.0, 600.0], 1.0));
    w.maximized = true;
    assert!(app.cmd_enabled(Cmd::GatherWindows));
    app.run(&ctx, Cmd::GatherWindows);
    let w = app.shell.windows.get(id).unwrap();
    assert!(!w.maximized && !w.fullscreen);
    assert!(w.geometry.unwrap().pixels[0] < 1000.0, "on the main window's monitor");
}

#[test]
fn a_window_opens_again_where_it_was_on_a_monitor_of_another_scale() {
    let mut main = dock::default_tree_for(Workspace::Panel);
    let mut windows = crate::pane_windows::PaneWindows::default();
    let id = windows.open(&mut main, Pane::LayoutView).unwrap();
    assert_eq!(id, 2);
    let mut w = windows.get(id).unwrap().clone();
    // Maximized on the upright monitor at 100 % right of a 4K monitor at 150 %.
    w.geometry = Some(Geometry::of([3840.0, 229.0], [1200.0, 1880.0], 1.0));
    w.maximized = true;
    let mut placed = Placed { at: [3840.0, 229.0, 1200.0, 1880.0], settle: SETTLE_FRAMES, hold: 0, frame: 0 };
    // The system opened it with the scale of the 4K monitor: it moves on to its pixels.
    let wrong = Shown { outer: Some(egui::Rect::from_min_size(egui::pos2(3840.0, 229.0), egui::vec2(1200.0, 1910.0))), inner: Some(egui::Rect::from_min_size(egui::pos2(3840.0, 259.0), egui::vec2(1200.0, 1880.0))), maximized: Some(false), fullscreen: Some(false), minimized: Some(false), pixels_per_point: 1.5 };
    let sent = follow_window(&mut w, &mut placed, wrong);
    assert!(sent.contains(&egui::ViewportCommand::OuterPosition(egui::pos2(2560.0, 229.0 / 1.5))), "{sent:?}");
    assert!(!sent.contains(&egui::ViewportCommand::Maximized(true)), "not before it is there");
    assert_eq!(w.geometry, Some(Geometry::of([3840.0, 229.0], [1200.0, 1880.0], 1.0)), "kept while it moves");
    assert!(w.maximized);
    // There: maximized as it was.
    let there = Shown { pixels_per_point: 1.0, ..wrong };
    let sent = follow_window(&mut w, &mut placed, there);
    assert!(sent.contains(&egui::ViewportCommand::Maximized(true)), "{sent:?}");
    assert!(!sent.iter().any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_))));
    // The system takes a moment to maximize it: its state is read after that.
    for _ in 0..HOLD_FRAMES {
        follow_window(&mut w, &mut placed, there);
        assert!(w.maximized);
    }
    // Then where the user puts it is noted.
    let moved = Shown { outer: Some(egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(900.0, 630.0))), inner: Some(egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(900.0, 600.0))), maximized: Some(false), fullscreen: Some(false), minimized: Some(false), pixels_per_point: 1.5 };
    assert!(follow_window(&mut w, &mut placed, moved).is_empty());
    assert!(!w.maximized);
    assert_eq!(w.geometry, Some(Geometry { pixels: [150.0, 120.0], pixels_per_point: 1.5, size: [900.0, 600.0] }));
    let full = Shown { fullscreen: Some(true), ..moved };
    follow_window(&mut w, &mut placed, Shown { outer: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(2560.0, 1440.0))), ..full });
    assert!(w.fullscreen);
    assert_eq!(w.geometry.unwrap().pixels, [150.0, 120.0], "the place to come back to");
}

#[test]
fn a_minimized_window_keeps_its_place() {
    let mut main = dock::default_tree_for(Workspace::Panel);
    let mut windows = crate::pane_windows::PaneWindows::default();
    let id = windows.open(&mut main, Pane::LayoutView).unwrap();
    let mut w = windows.get(id).unwrap().clone();
    w.geometry = Some(Geometry::of([3840.0, 229.0], [1200.0, 1880.0], 1.0));
    w.maximized = true;
    let mut placed = Placed { at: [0.0; 4], settle: 0, hold: 0, frame: 0 };
    let minimized = Shown { outer: None, inner: None, maximized: Some(false), fullscreen: Some(false), minimized: Some(true), pixels_per_point: 1.0 };
    assert!(follow_window(&mut w, &mut placed, minimized).is_empty());
    assert!(w.maximized, "maximized again when it is restored");
    assert!(w.geometry.is_some());
}

/// The storage of eframe in memory.
#[derive(Default)]
struct Memory(HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_string(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn the_main_window_opens_where_it_was_before_it_was_minimized() {
    let mut storage = Memory::default();
    storage.set_string("window", "on the second monitor".into());
    let mut main = MainWindow::new(Some(&storage));
    let ctx = egui::Context::default();
    let minimized = |on: bool| {
        let mut input = egui::RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().minimized = Some(on);
        input
    };
    // Minimized, eframe notes the place Windows gives it then.
    ctx.run_ui(minimized(true), |ui| main.watch(ui.ctx())).drop_without_applying_deltas();
    storage.set_string("window", "at -32000 without a size".into());
    main.keep(&mut storage);
    assert_eq!(storage.get_string("window").as_deref(), Some("on the second monitor"));
    // Restored and moved, the new place counts.
    ctx.run_ui(minimized(false), |ui| main.watch(ui.ctx())).drop_without_applying_deltas();
    storage.set_string("window", "on the first monitor".into());
    main.keep(&mut storage);
    assert_eq!(storage.get_string("window").as_deref(), Some("on the first monitor"));
    ctx.run_ui(minimized(true), |ui| main.watch(ui.ctx())).drop_without_applying_deltas();
    storage.set_string("window", "at -32000 without a size".into());
    main.keep(&mut storage);
    assert_eq!(storage.get_string("window").as_deref(), Some("on the first monitor"));
}

/// The ribbon of a window is drawn with its tree in place: `windows` and `pane_shown`
/// answer for the panes of that same window.
fn ribbon_frame(app: &mut App, ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() }, |ui| {
        app.ribbon_window = true;
        egui::Panel::top("ribbon_test").show(ui, |ui| app.ribbon_bar(ui));
        app.ribbon_window = false;
    })
    .drop_without_applying_deltas();
}

#[test]
fn the_ribbon_of_a_window_sees_the_panes_of_its_window() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    app.run(&ctx, Cmd::PageInWindow);
    let id = app.shell.windows.find(Pane::Page).unwrap();
    ribbon_frame(&mut app, &ctx);
    // While the window's tree is drawn only that tree is out, the ribbon is not.
    let swapped = std::mem::replace(&mut app.shell.windows.get_mut(id).unwrap().tree, egui_tiles::Tree::empty(egui::Id::unique("t")));
    assert!(!app.cmd_enabled(Cmd::PageToMainWindow), "the swap is what the ribbon must not see");
    app.shell.windows.get_mut(id).unwrap().tree = swapped;
    assert!(app.cmd_enabled(Cmd::PageToMainWindow));

    // The layout tab stays while the 3D view is in a window.
    app.run(&ctx, Cmd::View3dInWindow);
    app.ribbon.tab = crate::ribbon::TabId::LayoutSpace;
    ribbon_frame(&mut app, &ctx);
    assert_eq!(app.ribbon.tab, crate::ribbon::TabId::LayoutSpace);
}

#[test]
fn the_page_opens_in_a_window_with_the_ribbon_and_goes_back() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    assert!(app.cmd_enabled(Cmd::PageInWindow));
    assert!(!app.cmd_enabled(Cmd::PageToMainWindow));
    app.run(&ctx, Cmd::PageInWindow);
    let id = app.shell.windows.find(Pane::Page).expect("the page has a window");
    assert!(dock::find(&app.dock, Pane::Page).is_none());
    assert!(app.pane_shown(Pane::Page));
    assert!(!app.cmd_enabled(Cmd::PageInWindow));
    assert!(app.cmd_enabled(Cmd::PageToMainWindow));
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(id), "drawn with the ribbon without losing the page");
    assert!(!app.ribbon_window, "the ribbon flag is reset after the window");

    // Edits go to the shared session: a page added meanwhile keeps the page in its window.
    let pages = app.session.prj.pages.len();
    app.add_page(openecraft_core::model::PageKind::Schematic);
    assert_eq!(app.session.prj.pages.len(), pages + 1);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(id));
    frame(&mut app, &ctx);

    // The close button of its tab puts the page back instead of dropping it.
    app.pane_request(PaneRequest::Close(Pane::Page), Some(id));
    assert!(app.shell.windows.find(Pane::Page).is_none());
    assert!(dock::find(&app.dock, Pane::Page).is_some());

    app.run(&ctx, Cmd::PageInWindow);
    app.run(&ctx, Cmd::PageToMainWindow);
    assert!(app.shell.windows.is_empty());
    assert!(dock::find(&app.dock, Pane::Page).is_some());
}

#[test]
fn the_cycle_key_visits_every_pane() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    // A pane in a window of its own, one floating, one hidden to an edge, tabs behind others.
    app.run(&ctx, Cmd::View3dInWindow);
    app.open_in_window(Pane::Library);
    app.show_pane(Pane::Tool(ToolPane::Reports));
    assert!(app.floating.contains(&Pane::Tool(ToolPane::Reports)));
    app.active_pane = Some(Pane::Properties);
    app.run(&ctx, Cmd::HidePane);
    assert!(app.shell.hidden.contains(Pane::Properties));

    let mut open: Vec<Pane> = dock::panes(&app.dock);
    open.extend(app.floating.iter().copied());
    open.extend(app.shell.windows.panes());
    open.extend(app.shell.hidden.panes());
    // From a window of panes to a pane of the main window: the main window comes to the front.
    let library = app.shell.windows.find(Pane::Library).unwrap();
    app.active_pane = Some(Pane::Library);
    app.focused_window = Some(library);
    let after = crate::dock::step(&crate::dock::cycle_order(&app.dock, &app.floating, &app.shell.windows, &app.shell.hidden), Some(Pane::Library), true).unwrap();
    assert!(app.shell.windows.find(after).is_none(), "{after:?} is a pane of the main window");
    app.run(&ctx, Cmd::NextOpenPane);
    assert_eq!(app.active_pane, Some(after));
    assert!(app.raise_main);
    app.raise_main = false;
    app.focused_window = Some(crate::pane_windows::MAIN_WINDOW);
    app.run(&ctx, Cmd::NextOpenPane);
    assert!(!app.raise_main, "the main window has the focus already");
    app.focused_window = None;

    let mut seen = Vec::new();
    for _ in 0..open.len() {
        app.run(&ctx, Cmd::NextOpenPane);
        let pane = app.active_pane.unwrap();
        assert_eq!(app.focus_pane, Some(pane));
        if !seen.contains(&pane) {
            seen.push(pane);
        }
        // A hidden pane peeks while the key is on it and goes when it moves on.
        assert_eq!(app.peek.pane().is_some(), app.shell.hidden.contains(pane), "{pane:?}");
    }
    for p in &open {
        assert!(seen.contains(p), "{p:?} not visited");
    }
    assert_eq!(seen.len(), open.len());
    assert!(seen.contains(&Pane::Navigator(LeftTab::Review)), "a tab behind others");
    assert!(seen.contains(&Pane::Library) && seen.contains(&Pane::Properties) && seen.contains(&Pane::Tool(ToolPane::Reports)));

    // Back again: the pane before.
    let at = app.active_pane;
    app.run(&ctx, Cmd::NextOpenPane);
    app.run(&ctx, Cmd::PreviousOpenPane);
    assert_eq!(app.active_pane, at);
}

#[test]
fn the_tab_keys_switch_the_tabs_of_the_pane_in_use() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    app.show_pane(Pane::Navigator(LeftTab::Pages));
    assert!(app.cmd_enabled(Cmd::NextTab));
    app.run(&ctx, Cmd::NextTab);
    assert_eq!(app.active_pane, Some(Pane::Navigator(LeftTab::Devices)));
    assert_eq!(crate::dock::active_tab(&app.dock), Some(LeftTab::Devices));
    app.run(&ctx, Cmd::PreviousTab);
    app.run(&ctx, Cmd::PreviousTab);
    assert_eq!(app.active_pane, Some(Pane::Navigator(LeftTab::Review)), "round to the last tab");

    // The properties are alone in their tabs.
    app.active_pane = Some(Pane::Properties);
    assert!(!app.cmd_enabled(Cmd::NextTab));
    app.run(&ctx, Cmd::NextTab);
    assert_eq!(app.active_pane, Some(Pane::Properties));

    // In a window of its own the tabs of that window switch.
    app.run(&ctx, Cmd::PageInWindow);
    let id = app.shell.windows.find(Pane::Page).unwrap();
    let reports = Pane::Tool(ToolPane::Reports);
    assert!(app.shell.windows.move_to(&mut app.dock, reports, id));
    app.active_pane = Some(Pane::Page);
    app.run(&ctx, Cmd::NextTab);
    assert_eq!(app.active_pane, Some(reports));
    assert_eq!(app.shell.windows.find(reports), Some(id), "stays in its window");
    assert!(dock::find(&app.dock, reports).is_none());
    assert_eq!(dock::visible(&app.shell.windows.get(id).unwrap().tree), vec![reports]);
}

#[test]
fn a_page_opened_with_open_in_new_window_lands_in_the_window_marked_as_main() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    let view = app.shell.windows.find(Pane::LayoutView).unwrap();
    // The 3D view's window, in use, is marked as main working window.
    app.active_pane = Some(Pane::LayoutView);
    assert_eq!(app.window_in_use(), view);
    assert!(app.cmd_enabled(Cmd::MainWorkingWindow));
    assert_eq!(app.cmd_checked(Cmd::MainWorkingWindow), Some(false));
    app.run(&ctx, Cmd::MainWorkingWindow);
    assert_eq!(app.cmd_checked(Cmd::MainWorkingWindow), Some(true));

    app.set_workspace(Workspace::Schematic);
    app.set_workspace(Workspace::Panel);
    assert!(app.shell.windows.is_main(view), "kept with the workspace");
    assert!(app.cmd_enabled(Cmd::PageInWindow));
    app.run(&ctx, Cmd::PageInWindow);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(view), "no new window: the marked one");
    assert_eq!(app.shell.windows.list.len(), 1);
    assert!(!app.cmd_enabled(Cmd::PageInWindow), "the page is there already");
    frame(&mut app, &ctx);

    // A page opened from the navigator goes there too, also after the page went back.
    app.run(&ctx, Cmd::PageToMainWindow);
    assert!(dock::find(&app.dock, Pane::Page).is_some());
    app.goto(0, 0);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(view));
    // Turning pages keeps the page where the user put it.
    app.run(&ctx, Cmd::PageToMainWindow);
    app.session.page = 0;
    app.run(&ctx, Cmd::NextPage);
    assert!(dock::find(&app.dock, Pane::Page).is_some(), "the page keys do not move the page");
    app.goto(0, 0);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(view));

    // The main window marked: opened pages come back to it.
    app.focused_window = Some(crate::pane_windows::MAIN_WINDOW);
    app.run(&ctx, Cmd::MainWorkingWindow);
    assert!(app.shell.windows.is_main(crate::pane_windows::MAIN_WINDOW));
    app.goto(0, 0);
    assert!(app.shell.windows.find(Pane::Page).is_none());
    assert!(dock::find(&app.dock, Pane::Page).is_some());
}

#[test]
fn page_tabs_turn_pages_without_moving_the_page_to_the_marked_window() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    let view = app.shell.windows.find(Pane::LayoutView).unwrap();
    app.shell.windows.toggle_main(view);
    assert!(dock::find(&app.dock, Pane::Page).is_some());
    let ids: Vec<u64> = app.session.prj.pages.iter().take(2).map(|p| p.id).collect();
    assert_eq!(ids.len(), 2, "the demo has two pages");
    app.page_tabs = ids.clone();
    app.session.page = 0;

    // Closing the current page tab shows the next one where the page is.
    app.close_page_tab(ids[0]);
    assert_eq!(app.session.page, 1);
    assert!(dock::find(&app.dock, Pane::Page).is_some(), "Ctrl+W does not move the page");
    assert!(app.shell.windows.find(Pane::Page).is_none());

    // A click on a page tab, deferred while the panes are drawn, keeps that it turns.
    app.in_dock = true;
    app.show_page(0, 0, false);
    app.in_dock = false;
    assert!(matches!(app.deferred.last(), Some(crate::app::Deferred::GotoPage(0, 0, false))));
}

#[test]
fn each_ribbon_shows_and_sets_the_mark_of_its_own_window() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    let view = app.shell.windows.find(Pane::LayoutView).unwrap();
    let main = crate::pane_windows::MAIN_WINDOW;
    app.focused_window = Some(main);
    app.run(&ctx, Cmd::MainWorkingWindow);
    assert!(app.shell.windows.is_main(main));

    // The ribbon of the 3D view's window, drawn while the main window has the focus.
    app.drawing_window = Some(view);
    assert_eq!(app.cmd_checked(Cmd::MainWorkingWindow), Some(false), "its own window is not marked");
    app.in_dock = true;
    app.run(&ctx, Cmd::MainWorkingWindow);
    app.in_dock = false;
    assert!(app.shell.windows.is_main(view), "marked from its ribbon while the window is drawn");
    assert_eq!(app.cmd_checked(Cmd::MainWorkingWindow), Some(true));
    app.drawing_window = Some(main);
    assert_eq!(app.cmd_checked(Cmd::MainWorkingWindow), Some(false));
}

#[test]
fn a_mark_on_the_main_window_is_kept_in_a_saved_layout_without_windows() {
    let (mut app, ctx) = app();
    assert!(app.shell.windows.is_empty());
    app.focused_window = Some(crate::pane_windows::MAIN_WINDOW);
    app.run(&ctx, Cmd::MainWorkingWindow);
    let layout = app.current_layout("marked");
    app.shell.windows.main = None;
    app.apply_windows(&layout);
    assert!(app.shell.windows.is_main(crate::pane_windows::MAIN_WINDOW));
}

#[test]
fn a_frozen_page_stays_and_the_page_pane_receiving_a_reference_goes_to_the_marked_window() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    app.run(&ctx, Cmd::View3dInWindow);
    let view = app.shell.windows.find(Pane::LayoutView).unwrap();
    app.shell.windows.toggle_main(view);
    app.turn_page(0, 0);
    assert!(dock::find(&app.dock, Pane::Page).is_some(), "turning leaves the page in the main window");

    // A cross reference from the frozen page opens a second page in the marked window.
    app.run(&ctx, Cmd::FreezePage);
    app.goto(2, 0);
    assert_eq!(app.session.page, 0, "the frozen page keeps its page");
    assert!(dock::find(&app.dock, Pane::Page).is_some(), "and its place");
    assert_eq!(app.shell.windows.find(Pane::PageView(1)), Some(view));

    // Unfrozen, Next page turns in place and a page opened from the navigator moves it.
    app.run(&ctx, Cmd::FreezePage);
    app.run(&ctx, Cmd::NextPage);
    assert!(dock::find(&app.dock, Pane::Page).is_some());
    app.goto_page(2, 0);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(view));
    assert_eq!(app.session.page, 2);
}

#[test]
fn the_tab_keys_leave_the_page_alone_while_a_floating_pane_is_in_use() {
    let (mut app, ctx) = app();
    app.set_workspace(Workspace::Schematic);
    // The page has tabs: a tool docked beside it.
    dock::show(&mut app.dock, Pane::Tool(ToolPane::Revisions));
    app.active_doc = Pane::Page;
    app.active_pane = Some(Pane::Page);
    assert!(app.cmd_enabled(Cmd::NextTab));

    let reports = Pane::Tool(ToolPane::Reports);
    app.show_pane(reports);
    assert!(app.floating.contains(&reports));
    app.active_pane = Some(reports);
    assert!(!app.cmd_enabled(Cmd::NextTab), "a floating pane has no tabs");

    app.active_pane = Some(Pane::Properties);
    app.run(&ctx, Cmd::HidePane);
    assert!(app.shell.hidden.contains(Pane::Properties));
    app.active_pane = Some(Pane::Properties);
    assert!(!app.cmd_enabled(Cmd::NextTab), "nor a pane hidden to an edge");

    // No pane in use: the tabs of the document worked in.
    app.active_pane = None;
    assert!(app.cmd_enabled(Cmd::NextTab));
}

#[test]
fn a_page_of_another_project_leaves_the_page_of_the_main_project_where_it_is() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    let view = app.shell.windows.find(Pane::LayoutView).unwrap();
    app.shell.windows.toggle_main(view);

    let mut prj = openecraft_core::model::Project::new_default();
    openecraft_core::ops::add_page(&mut prj, openecraft_core::model::PageKind::Schematic, 0);
    app.open_project_window(prj, None);
    let n = *app.projects.ids().last().unwrap();
    let window = app.shell.windows.of_project(n).unwrap();
    app.projects.focus(&app.shell.windows, Some(window));
    app.activate(app.projects.front);
    assert_eq!(app.current, n);

    // A page opened in the second project's navigator.
    app.goto(0, 0);
    assert_eq!(app.session.page, 0);
    assert!(app.shell.windows.find(Pane::Page).is_none(), "not into the marked window");
    assert!(dock::find(&app.dock, Pane::Page).is_some());

    // Back in the main project, an opened page goes there.
    app.projects.focus(&app.shell.windows, None);
    app.activate(app.projects.front);
    app.goto(0, 0);
    assert_eq!(app.shell.windows.find(Pane::Page), Some(view));
}

/// A frame of the windows with the primary button pressed or released.
fn pointer_frame(app: &mut App, ctx: &egui::Context, pressed: bool) {
    let event = egui::Event::PointerButton { pos: egui::pos2(700., 450.), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), events: vec![event], ..Default::default() }, |ui| {
        let idx = std::mem::take(&mut app.session.index);
        app.pane_windows(ui.ctx(), &idx);
        app.session.index = idx;
    })
    .drop_without_applying_deltas();
}

#[test]
fn a_window_in_use_keeps_the_open_edit_uncommitted() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    // The mouse is down in the window (embedded here, so its input is the frame's).
    pointer_frame(&mut app, &ctx, true);
    assert!(app.windows_busy, "the window in use is recorded");

    // The main window is idle: the edit waits for the gesture in the window to end.
    let undo = app.session.history.undo_steps();
    app.session.prj.test_edit().info.name = "Typed".into();
    assert!(!app.session.commit(!app.input_busy(&egui::Context::default())));
    assert_eq!(app.session.history.undo_steps(), undo);

    // Once the window is idle again the edit is one undo step.
    pointer_frame(&mut app, &ctx, false);
    frame(&mut app, &ctx);
    assert!(!app.windows_busy);
    assert!(app.session.commit(!app.input_busy(&egui::Context::default())));
    assert!(app.session.can_undo());
}

#[test]
fn a_field_left_focused_in_a_window_without_the_system_focus_lets_edits_commit() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::View3dInWindow);
    // A field of the window has the focus; the window has (or has lost) the system's focus.
    let focused_frame = |app: &mut App, window_focused: bool| {
        let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), ..Default::default() };
        input.viewports.insert(egui::ViewportId::ROOT, egui::ViewportInfo { focused: Some(window_focused), ..Default::default() });
        ctx.run_ui(input, |ui| {
            ui.ctx().memory_mut(|m| m.request_focus(egui::Id::unique("field in the window")));
            let idx = std::mem::take(&mut app.session.index);
            app.pane_windows(ui.ctx(), &idx);
            app.session.index = idx;
        })
        .drop_without_applying_deltas();
    };
    focused_frame(&mut app, true);
    assert!(app.windows_busy, "typing in the window holds the commit");

    // The user went on in the main window: the field still has egui's focus.
    focused_frame(&mut app, false);
    assert!(!app.windows_busy);
    app.session.prj.test_edit().info.name = "Moved".into();
    assert!(app.session.commit(!app.input_busy(&egui::Context::default())));
}
