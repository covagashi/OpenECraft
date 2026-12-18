use super::*;
use crate::dock::{default_tree_for, LeftTab, ToolPane};
use crate::workspaces::Workspace;

/// Every pane is in one place: the main tree or one window.
fn assert_once(main: &Tree<Pane>, w: &PaneWindows) {
    let all: Vec<Pane> = dock::panes(main).into_iter().chain(w.panes()).collect();
    for p in &all {
        assert_eq!(all.iter().filter(|q| *q == p).count(), 1, "{p:?} twice");
    }
}

#[test]
fn a_pane_opens_in_a_window_of_its_own_and_leaves_the_main_window() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let id = w.open(&mut main, Pane::LayoutView).unwrap();
    assert_eq!(id, 2, "the main window is window 1");
    assert_eq!(w.find(Pane::LayoutView), Some(id));
    assert!(dock::find(&main, Pane::LayoutView).is_none());
    assert_once(&main, &w);
    // Again: it has its window already.
    assert_eq!(w.open(&mut main, Pane::LayoutView), Some(id));
    assert_eq!(w.list.len(), 1);
    // A closed pane opens in a window too.
    let id3 = w.open(&mut main, Pane::Tool(ToolPane::Reports)).unwrap();
    assert_eq!(id3, 3);
    assert_once(&main, &w);
}

#[test]
fn the_page_opens_in_a_window_and_the_main_window_keeps_a_document() {
    let mut main = default_tree_for(Workspace::Schematic);
    let mut w = PaneWindows::default();
    let id = w.open(&mut main, Pane::Page).expect("the page can leave");
    assert_eq!(w.find(Pane::Page), Some(id));
    assert!(dock::find(&main, Pane::Page).is_none());
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_some(), "the main window is not left without a document");
    assert_once(&main, &w);
    // Back: the page is docked again, in one place only.
    w.back(&mut main, Pane::Page);
    assert!(w.is_empty());
    assert!(dock::find(&main, Pane::Page).is_some());
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_none(), "the start page was only there for the page");
    assert_once(&main, &w);
    // Closing its window does the same, however often the page goes and comes.
    for _ in 0..2 {
        let id = w.open(&mut main, Pane::Page).unwrap();
        w.close(&mut main, id);
    }
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_none());
    // Another window closing while the page is away keeps the start page for the page.
    w.open(&mut main, Pane::Page).unwrap();
    let other = w.open(&mut main, Pane::Properties).unwrap();
    w.close(&mut main, other);
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_some());
    w.back(&mut main, Pane::Page);
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_none(), "the page came back, the start page goes");
    // A start page the user opened stays.
    dock::show(&mut main, Pane::Tool(ToolPane::Start));
    let id = w.open(&mut main, Pane::Page).unwrap();
    w.close(&mut main, id);
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_some());

    let mut wiring = default_tree_for(Workspace::Wiring);
    assert_eq!(w.open(&mut wiring, Pane::WiringWorkbench), None, "the only document of the workspace");
    assert!(w.open(&mut wiring, Pane::WiringChecklist).is_some());
    assert_eq!(w.find(Pane::WiringWorkbench), None);
}

#[test]
fn the_page_moves_between_windows() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::LayoutView).unwrap();
    assert!(w.move_to(&mut main, Pane::Page, a));
    assert_eq!(w.find(Pane::Page), Some(a));
    assert_eq!(w.get(a).unwrap().panes().len(), 2);
    assert_once(&main, &w);
    // Closing the window puts the page back.
    w.close(&mut main, a);
    assert!(dock::find(&main, Pane::Page).is_some());
    assert_once(&main, &w);
}

#[test]
fn panes_move_between_windows_and_back() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::LayoutView).unwrap();
    let b = w.open(&mut main, Pane::LayoutProperties).unwrap();
    assert!(w.move_to(&mut main, Pane::LayoutProperties, a));
    assert_eq!(w.find(Pane::LayoutProperties), Some(a));
    assert!(w.get(b).is_none(), "the window left empty closed");
    assert!(w.move_to(&mut main, Pane::Navigator(LeftTab::Devices), a), "from the main window into a window");
    assert!(!w.move_to(&mut main, Pane::LayoutView, 99), "no such window");
    assert_once(&main, &w);

    w.back(&mut main, Pane::LayoutView);
    assert!(dock::find(&main, Pane::LayoutView).is_some());
    assert_eq!(w.find(Pane::LayoutView), None);
    assert_once(&main, &w);
}

#[test]
fn closing_a_window_puts_its_panes_back() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::LayoutView).unwrap();
    w.move_to(&mut main, Pane::LayoutProperties, a);
    w.close(&mut main, a);
    assert!(w.is_empty());
    for p in [Pane::LayoutView, Pane::LayoutProperties] {
        assert!(dock::find(&main, p).is_some(), "{p:?}");
    }
    assert!(dock::visible(&main).contains(&Pane::LayoutView), "shown as it was in the window");
    assert_once(&main, &w);

    w.open(&mut main, Pane::LayoutView);
    w.open(&mut main, Pane::LayoutProperties);
    w.close_all(&mut main);
    assert!(w.is_empty());
    assert_once(&main, &w);
}

#[test]
fn closing_the_last_pane_of_a_window_closes_it() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    w.open(&mut main, Pane::LayoutView);
    w.remove(Pane::LayoutView);
    assert!(w.is_empty());
    assert!(dock::find(&main, Pane::LayoutView).is_none(), "closed, not docked");
}

#[test]
fn the_close_button_of_a_window_closes_its_panes() {
    // #469: the symbol editor came back as a tab of the main window.
    let mut main = default_tree_for(Workspace::Schematic);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Tool(ToolPane::SymbolEditor)).unwrap();
    w.move_to(&mut main, Pane::Tool(ToolPane::Reports), a);
    let b = w.open(&mut main, Pane::Navigator(LeftTab::Devices)).unwrap();
    w.discard(&mut main, a);
    assert_eq!(w.ids(), vec![b], "the other window stays");
    for p in [Pane::Tool(ToolPane::SymbolEditor), Pane::Tool(ToolPane::Reports)] {
        assert!(dock::find(&main, p).is_none(), "{p:?} closed, not docked");
        assert_eq!(w.find(p), None);
    }
    assert_once(&main, &w);
}

#[test]
fn the_close_button_of_a_window_puts_the_page_back() {
    // The page is never closed: the other panes of its window are.
    let mut main = default_tree_for(Workspace::Schematic);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Page).unwrap();
    w.move_to(&mut main, Pane::Tool(ToolPane::Reports), a);
    w.discard(&mut main, a);
    assert!(w.is_empty());
    assert!(dock::find(&main, Pane::Page).is_some(), "the page is back");
    assert!(dock::find(&main, Pane::Tool(ToolPane::Reports)).is_none(), "closed, not docked");
    assert!(dock::find(&main, Pane::Tool(ToolPane::Start)).is_none(), "the start page was only there for the page");
    assert_eq!(dock::visible(&main).iter().filter(|p| **p == Pane::Page).count(), 1, "the page is seen");
    assert_once(&main, &w);
}

#[test]
fn the_close_button_of_a_project_window_keeps_its_other_panes() {
    // The caller may keep the project (unsaved changes): the panes moved into its
    // window go back into the main window, not away.
    let mut main = default_tree_for(Workspace::Schematic);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Project(1)).unwrap();
    w.move_to(&mut main, Pane::Tool(ToolPane::SymbolEditor), a);
    w.discard(&mut main, a);
    assert!(w.is_empty());
    assert_eq!(w.of_project(1), None, "the caller closes the project or opens its window again");
    assert!(dock::find(&main, Pane::Tool(ToolPane::SymbolEditor)).is_some(), "docked, not lost");
    assert!(dock::find(&main, Pane::Project(1)).is_none());
    assert_once(&main, &w);
}

#[test]
fn saved_windows_are_read_and_tidied() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::LayoutView).unwrap();
    w.get_mut(a).unwrap().geometry = Some(Geometry { pixels: [3840.0, 229.0], pixels_per_point: 1.0, size: [1200.0, 1880.0] });
    w.get_mut(a).unwrap().maximized = true;
    let read = PaneWindows::from_json(&w.to_json(), &main);
    assert_eq!(read, w);

    // A pane docked in the main window is dropped from the windows.
    let mut broken = w.clone();
    dock::show(&mut broken.get_mut(a).unwrap().tree, Pane::Page);
    dock::show(&mut broken.get_mut(a).unwrap().tree, Pane::LayoutSpaces);
    broken.list.push(broken.list[0].clone());
    let tidy = PaneWindows::from_json(&broken.to_json(), &main);
    assert_eq!(tidy.list.len(), 1);
    assert_eq!(tidy.panes(), vec![Pane::LayoutView]);
    let other = default_tree_for(Workspace::Panel);
    assert!(PaneWindows::from_json(&w.to_json(), &other).is_empty(), "the view is docked in that tree");
    assert!(PaneWindows::from_json("not json", &main).is_empty());
}

#[test]
fn the_welcome_page_stays_in_its_window() {
    let mut main = default_tree_for(Workspace::Schematic);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Tool(ToolPane::Reports)).unwrap();
    dock::show(&mut w.get_mut(a).unwrap().tree, Pane::Tool(ToolPane::Start));
    let read = PaneWindows::from_json(&w.to_json(), &main);
    assert_eq!(read.panes(), vec![Pane::Tool(ToolPane::Reports), Pane::Tool(ToolPane::Start)]);
}

#[test]
fn a_window_keeps_its_pixels_on_monitors_of_another_scale() {
    // On the upright monitor at 100 % beside a 4K one at 150 %.
    let g = Geometry::of([3840.0, 229.0], [1200.0, 1880.0], 1.0);
    assert_eq!(g.pixels, [3840.0, 229.0]);
    // A window that opened on the 4K monitor goes to the same pixels.
    assert_eq!(g.position(1.5), [2560.0, 229.0 / 1.5]);
    assert!(g.holds([3840.0, 229.0], [1200.0, 1880.0], 1.0));
    assert!(!g.holds([3840.0, 229.0], [1200.0, 1880.0], 1.5), "on other pixels");
    assert!(!g.holds([3840.0, 229.0], [1880.0, 1200.0], 1.0), "turned sideways");
    assert!(g.holds([3841.0, 228.0], [1200.5, 1879.5], 1.0), "rounded by the system");
    // A window on the 4K monitor, with the zoom of the UI.
    let g = Geometry::of([100.0, 50.0], [800.0, 600.0], 1.5 * 1.25);
    assert_eq!(g.pixels, [187.5, 93.75]);
    assert!(g.holds(g.position(1.875), [800.0, 600.0], 1.875));
}

#[test]
fn the_page_of_a_project_stays_in_its_window() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Project(1)).unwrap();
    let b = w.open(&mut main, Pane::Project(2)).unwrap();
    w.back(&mut main, Pane::Project(1));
    assert_eq!(w.of_project(1), Some(a));
    assert!(dock::find(&main, Pane::Project(1)).is_none());
    assert!(!w.move_to(&mut main, Pane::Project(1), b));
    assert_eq!(w.of_project(1), Some(a));
}

#[test]
fn windows_on_a_monitor_that_is_gone_come_onto_the_first_monitor() {
    use crate::monitors::Monitor;
    let left = Monitor { x: 0, y: 0, w: 1920, h: 1080 };
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::LayoutView).unwrap();
    let b = w.open(&mut main, Pane::Tool(ToolPane::Reports)).unwrap();
    w.get_mut(a).unwrap().geometry = Some(Geometry::of([2500.0, 100.0], [3000.0, 2000.0], 1.0));
    w.get_mut(b).unwrap().geometry = Some(Geometry::of([300.0, 200.0], [800.0, 600.0], 1.0));
    w.get_mut(a).unwrap().maximized = true;
    w.clamp(&[left]);
    let g = w.get(a).unwrap().geometry.unwrap();
    assert!(left.holds(g.pixels) && g.size[0] <= 1440.0 && g.size[1] <= 810.0);
    assert!(!w.get(a).unwrap().maximized);
    // A window that is on a monitor stays.
    assert_eq!(w.get(b).unwrap().geometry, Some(Geometry::of([300.0, 200.0], [800.0, 600.0], 1.0)));
    // No monitors known: nothing moves.
    let before = w.clone();
    w.clamp(&[]);
    assert_eq!(w, before);
}

#[test]
fn the_places_of_project_windows_come_back_onto_the_windows_taken_out() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let a = w.open(&mut main, Pane::Project(1)).unwrap();
    w.open(&mut main, Pane::Project(2)).unwrap();
    w.open(&mut main, Pane::LayoutView).unwrap();
    w.get_mut(a).unwrap().geometry = Some(Geometry::of([2500.0, 100.0], [800.0, 600.0], 1.0));
    w.get_mut(a).unwrap().maximized = true;
    let places = w.project_places();
    assert_eq!(places.len(), 2, "windows of panes have no project");
    // The windows are moved by the system, then the saved places are given back.
    let mut projects = w.take_projects();
    for p in &mut projects {
        p.geometry = None;
        p.maximized = false;
    }
    PaneWindows::place_projects(&mut projects, &places);
    let one = projects.iter().find(|p| p.project() == Some(1)).unwrap();
    assert_eq!(one.geometry, Some(Geometry::of([2500.0, 100.0], [800.0, 600.0], 1.0)));
    assert!(one.maximized);
    assert_eq!(projects.iter().find(|p| p.project() == Some(2)).unwrap().geometry, None);
}

#[test]
fn an_opened_page_goes_to_the_window_marked_as_main() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    assert!(!w.page_to_main(&mut main, Pane::Page), "no mark: the page stays where it is");
    let view = w.open(&mut main, Pane::LayoutView).unwrap();
    assert!(w.toggle_main(view));
    assert_eq!(w.main_window(), Some(view));

    // The page opened lands in the marked window, beside the view.
    assert!(w.page_to_main(&mut main, Pane::Page));
    assert_eq!(w.find(Pane::Page), Some(view));
    assert!(!w.page_to_main(&mut main, Pane::Page), "already there");
    assert_once(&main, &w);

    // The main window marked: the page comes back to it.
    assert!(w.toggle_main(MAIN_WINDOW));
    assert_eq!(w.main_window(), None);
    assert!(w.page_to_main(&mut main, Pane::Page));
    assert!(dock::find(&main, Pane::Page).is_some());
    assert!(!w.toggle_main(MAIN_WINDOW), "the mark comes off again");
    assert_eq!(w.main, None);
    assert_once(&main, &w);
}

#[test]
fn the_mark_of_a_closed_window_goes_with_it() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let view = w.open(&mut main, Pane::LayoutView).unwrap();
    w.toggle_main(view);
    w.close(&mut main, view);
    assert_eq!(w.main, None);
    // The id is given again: the new window is not marked.
    assert_eq!(w.open(&mut main, Pane::LayoutView), Some(view));
    assert!(!w.is_main(view));

    w.toggle_main(view);
    w.discard(&mut main, view);
    assert_eq!(w.main, None);

    let props = w.open(&mut main, Pane::LayoutProperties).unwrap();
    w.toggle_main(props);
    w.back(&mut main, Pane::LayoutProperties);
    assert_eq!(w.main, None, "its last pane went back");

    // A window of a project is not marked.
    let project = w.open(&mut main, Pane::Project(2)).unwrap();
    assert!(!w.toggle_main(project));
    assert_eq!(w.main, None);
}

#[test]
fn the_mark_is_saved_and_older_windows_read_without_it() {
    let mut main = default_tree_for(Workspace::Panel);
    let mut w = PaneWindows::default();
    let view = w.open(&mut main, Pane::LayoutView).unwrap();
    w.toggle_main(view);
    let read = PaneWindows::from_json(&w.to_json(), &main);
    assert_eq!(read.main, Some(view));

    // Saved before the mark existed.
    let old = r#"{"list":[],"start_for_page":false}"#;
    assert_eq!(PaneWindows::from_json(old, &main).main, None);
    // A mark of a window that is not there any more is dropped.
    let stale = r#"{"list":[],"main":7}"#;
    assert_eq!(PaneWindows::from_json(stale, &main).main, None);
    let mark = r#"{"list":[],"main":1}"#;
    assert_eq!(PaneWindows::from_json(mark, &main).main, Some(MAIN_WINDOW));
}
