use super::*;
// uses of the module
use crate::panel_ui::View;
use openecraft_core::cross_select::LayoutPick;
use std::collections::BTreeSet;
use openecraft_core::panel;

/// The editor with the demo project open and analysed.
fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    analyse(&mut app);
    (app, ctx)
}

/// The analysis of the project as it is (the session builds the first one in the
/// background).
fn analyse(app: &mut App) {
    app.session.analysis = openecraft_analysis::checked_analysis(&app.session.prj);
    app.session.index = openecraft_core::index::Index::build(&app.session.prj);
}

/// A placed device of the demo: the page and the symbol of its main function, the item.
fn placed_main(app: &App) -> (usize, u64, (usize, u64)) {
    let prj = &app.session.prj;
    app.session
        .analysis
        .index
        .devices
        .values()
        .flat_map(|d| d.mains.iter())
        .find_map(|l| {
            let s = prj.pages[l.page].symbols.iter().find(|s| s.id == l.sym_id)?;
            let (ei, it) = panel::locate_symbol(prj, s)?;
            Some((l.page, s.id, (ei, it.id)))
        })
        .unwrap()
}

/// An edit made: committed and analysed, as the next frame does.
fn commit(app: &mut App) {
    app.session.commit(true);
    analyse(app);
}

#[test]
fn a_change_is_taken_from_the_view_that_changed() {
    let none = LayoutPick::default();
    let item = LayoutPick { items: vec![(0, 5)], ..Default::default() };
    assert_eq!(changed(None, &(1, vec![]), &item), Changed::Nothing, "nothing selected on the page yet");
    assert_eq!(changed(None, &(1, vec![7]), &none), Changed::Page);
    let last = ((1, vec![7]), item.clone());
    assert_eq!(changed(Some(&last), &(1, vec![7]), &item), Changed::Nothing);
    assert_eq!(changed(Some(&last), &(1, vec![8]), &item), Changed::Page);
    assert_eq!(changed(Some(&last), &(1, vec![]), &item), Changed::Page, "deselected on the page");
    assert_eq!(changed(Some(&last), &(2, vec![]), &item), Changed::Nothing, "another page shown: the layout keeps its selection");
    assert_eq!(changed(Some(&last), &(1, vec![7]), &none), Changed::Layout);
}

#[test]
fn cross_select_mode_keeps_both_selections_in_step() {
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    app.run(&ctx, Cmd::CrossSelect);
    assert!(app.shell.cross_select);
    // Selected on the page: selected in the panel layout.
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    app.cross_select_frame();
    assert_eq!(app.panel_ui.pick().items, vec![item]);
    assert!(app.cmd_enabled(Cmd::ShowInSchematic));
    // A wire picked in the 3D view: its wires selected on their page.
    let an = &app.session.analysis;
    let (c, key) = an.connections.iter().find_map(|c| {
        let key = an.wiring.iter().find(|w| w.from == openecraft_core::netlist::pin_designation(&app.session.prj, c.a) && w.to == openecraft_core::netlist::pin_designation(&app.session.prj, c.b))?.key();
        (!c.wires.is_empty()).then_some((c.clone(), key))
    }).unwrap();
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { wires: vec![key], ..Default::default() });
    app.cross_select_frame();
    assert_eq!(app.session.page, c.wires[0].0);
    assert!(app.editor.selection.contains(&c.wires[0].1));
    // Back to the device, then deleted in the 3D view: the page has nothing selected.
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    app.cross_select_frame();
    panel::remove_items(&mut app.session.prj.test_edit().layout.enclosures[item.0], &[item.1]);
    commit(&mut app);
    app.cross_select_frame();
    assert!(app.panel_ui.pick().is_empty());
    assert!(app.editor.selection.is_empty(), "the deletion reaches the schematic at once");
    // Off: the views select on their own.
    app.run(&ctx, Cmd::CrossSelect);
    app.editor.selection = [sym].into_iter().collect();
    app.cross_select_frame();
    assert!(app.panel_ui.pick().is_empty());
}

#[test]
fn a_device_deleted_in_one_view_leaves_the_selection_of_the_other() {
    let (mut app, _ctx) = app();
    let (_, _, item) = placed_main(&app);
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    app.cross_select_frame();
    // Deleted with all of its functions in the schematic and from the layout (undo of
    // a placement in another window): the 3D view no longer has it selected.
    let tag = app.session.prj.layout.enclosures[item.0].item(item.1).unwrap().tag.clone();
    for p in &mut app.session.prj.test_edit().pages {
        p.symbols.retain(|s| s.tag != tag);
    }
    panel::remove_items(&mut app.session.prj.test_edit().layout.enclosures[item.0], &[item.1]);
    commit(&mut app);
    app.cross_select_frame();
    assert!(app.panel_ui.pick().is_empty());
}

#[test]
fn show_in_schematic_goes_to_the_main_function() {
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    app.session.page = (page + 1) % app.session.prj.pages.len();
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    app.run(&ctx, Cmd::ShowInSchematic);
    assert_eq!(app.session.page, page);
    assert!(app.editor.selection.contains(&sym));
    assert!(crate::dock::find(&app.dock, Pane::Page).is_some(), "the page is shown");
}

#[test]
fn show_in_3d_view_and_the_double_click_show_the_selection_in_the_layout() {
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    app.page_pick();
    assert!(app.cmd_enabled(Cmd::ShowIn3d));
    app.run(&ctx, Cmd::ShowIn3d);
    assert_eq!(app.panel_ui.view, View::ThreeD);
    assert_eq!(app.panel_ui.pick().items, vec![item]);
    assert!(app.pane_shown(Pane::LayoutView));
    // The double-click opens the properties unless the user chose the other view.
    app.set_workspace(Workspace::Schematic);
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick::default());
    assert!(!app.double_click_shows_layout(&ctx));
    app.shell.double_click_other = true;
    assert!(app.double_click_shows_layout(&ctx));
    assert_eq!(app.panel_ui.pick().items, vec![item]);
}

#[test]
fn show_in_3d_view_keeps_the_selection_of_the_page_in_cross_select_mode() {
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    let tag = app.session.prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    app.shell.cross_select = true;
    app.session.page = page;
    app.cross_select_frame();
    // Another function of the device on the page, selected alone and shown in 3D.
    let other = app.session.prj.pages[page].symbols.iter().find(|s| s.tag == tag && s.id != sym).map(|s| s.id);
    app.editor.selection = [other.unwrap_or(sym)].into_iter().collect();
    app.cross_select_frame();
    let before = app.editor.selection.clone();
    app.page_pick();
    app.run(&ctx, Cmd::ShowIn3d);
    assert_eq!(app.panel_ui.pick().items, vec![item]);
    app.cross_select_frame();
    assert_eq!(app.editor.selection, before, "the page keeps what was selected there");
}

#[test]
fn delete_completely_deletes_the_device_in_every_view() {
    // From the page: the device leaves all pages and the layout.
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    let tag = app.session.prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone();
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    assert!(app.cmd_enabled(Cmd::DeleteCompletely));
    app.run(&ctx, Cmd::DeleteCompletely);
    assert!(app.editor.selection.is_empty());
    assert!(!app.session.prj.pages.iter().flat_map(|p| &p.symbols).any(|s| s.tag == tag));
    assert!(app.session.prj.layout.enclosures[item.0].item(item.1).is_none());
    assert!(!app.cmd_enabled(Cmd::DeleteCompletely), "nothing selected any more");
    // From the 3D view, the document worked in.
    let (mut app, ctx) = self::app();
    let (_, _, item) = placed_main(&app);
    let tag = app.session.prj.layout.enclosures[item.0].item(item.1).unwrap().tag.clone();
    app.active_doc = Pane::LayoutView;
    app.panel_ui.view = View::ThreeD;
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    assert!(app.cmd_enabled(Cmd::DeleteCompletely));
    app.run(&ctx, Cmd::DeleteCompletely);
    assert!(app.panel_ui.selection.is_empty());
    assert!(!app.session.prj.pages.iter().flat_map(|p| &p.symbols).any(|s| s.tag == tag));
    assert!(!app.session.prj.devices.contains_key(&tag));
}

/// The tag of the symbol `sym` of `page`.
fn tag_of(app: &App, page: usize, sym: u64) -> String {
    app.session.prj.pages[page].symbols.iter().find(|s| s.id == sym).unwrap().tag.clone()
}

#[test]
fn a_page_selection_marks_the_probe_with_cross_select_mode_off() {
    let (mut app, _ctx) = app();
    let (page, sym, item) = placed_main(&app);
    assert!(!app.shell.cross_select);
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    app.cross_select_frame();
    assert_eq!(app.session.probe.tag, Some(tag_of(&app, page, sym)));
    assert!(app.panel_ui.pick().is_empty(), "the views do not follow each other in this mode");
    // Selected in the layout: the probe follows, and clears with the selection.
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    app.cross_select_frame();
    assert_eq!(app.session.probe.tag, app.session.prj.layout.enclosures[item.0].item(item.1).map(|i| i.tag.clone()));
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick::default());
    app.cross_select_frame();
    assert_eq!(app.session.probe.tag, None);
}

#[test]
fn a_bom_line_selects_its_device_in_the_page_and_the_layout() {
    let (mut app, _ctx) = app();
    let (page, sym, item) = placed_main(&app);
    let tag = tag_of(&app, page, sym);
    let bom = openecraft_integration::integration::bom(&app.session.prj, &app.session.analysis);
    let line = bom.iter().position(|l| l.devices.first() == Some(&tag)).expect("a line of the device");
    app.session.page = page;
    app.probe_bom_line(line);
    assert_eq!(app.session.probe.tag, Some(tag));
    assert!(app.editor.selection.contains(&sym));
    assert_eq!(app.panel_ui.pick().items, vec![item]);
    // The click is not taken for a change of the user's selection.
    app.cross_select_frame();
    assert_eq!(app.session.probe.tag, Some(tag_of(&app, page, sym)));
}

#[test]
fn a_plc_point_selects_its_card_in_the_page_and_the_layout() {
    let (mut app, _ctx) = app();
    let points = openecraft_core::plc::points(&app.session.prj, &app.session.analysis.netlist);
    let (point, page, sym, item) = points
        .iter()
        .find_map(|p| {
            let s = app.session.prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().find(|s| s.tag == p.card && !p.card.is_empty()).map(|s| (pi, s)))?;
            let (ei, it) = panel::locate_symbol(&app.session.prj, s.1)?;
            Some((p.clone(), s.0, s.1.id, (ei, it.id)))
        })
        .expect("a PLC card placed in the layout");
    app.session.page = page;
    app.probe_plc_point(&point);
    assert_eq!(app.session.probe.tag.as_deref(), Some(point.card.as_str()));
    assert!(app.editor.selection.contains(&sym));
    assert_eq!(app.panel_ui.pick().items, vec![item]);
}

/// The symbols of device `tag` on page `page`.
fn symbols_of(app: &App, page: usize, tag: &str) -> BTreeSet<u64> {
    app.session.prj.pages[page].symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect()
}

/// A device of the demo with symbols on two pages: its tag, a page and one of its
/// symbols there, the other page.
fn on_two_pages(app: &App) -> (String, usize, u64, usize) {
    let prj = &app.session.prj;
    prj.pages
        .iter()
        .enumerate()
        .flat_map(|(pi, p)| p.symbols.iter().filter(|s| !s.tag.is_empty()).map(move |s| (pi, s)))
        .find_map(|(pi, s)| {
            let other = (0..prj.pages.len()).find(|&o| o != pi && !symbols_of(app, o, &s.tag).is_empty())?;
            Some((s.tag.clone(), pi, s.id, other))
        })
        .expect("a device on two pages")
}

#[test]
fn the_selected_device_is_highlighted_on_every_page() {
    let (mut app, ctx) = app();
    let (tag, page, sym, other) = on_two_pages(&app);
    assert_eq!(app.cmd_checked(Cmd::HighlightDevice), Some(true), "on by default");
    app.goto_page(page, 0);
    app.editor.selection = [sym].into_iter().collect();
    app.cross_select_frame();
    app.enter_page_view(Pane::Page, false);
    assert_eq!(app.editor.linked, symbols_of(&app, page, &tag));
    // Another page, nothing selected there: the device stays the one highlighted.
    app.goto_page(other, 0);
    app.cross_select_frame();
    app.enter_page_view(Pane::Page, false);
    assert_eq!(app.editor.linked, symbols_of(&app, other, &tag));
    // Another device selected: the highlight follows it.
    let next = app.session.prj.pages[other].symbols.iter().find(|s| !s.tag.is_empty() && s.tag != tag).map(|s| (s.id, s.tag.clone()));
    if let Some((id, next_tag)) = next {
        app.editor.selection = [id].into_iter().collect();
        app.cross_select_frame();
        app.enter_page_view(Pane::Page, false);
        assert_eq!(app.editor.linked, symbols_of(&app, other, &next_tag));
    }
    // Nothing selected on the page: nothing highlighted.
    app.editor.selection.clear();
    app.cross_select_frame();
    app.enter_page_view(Pane::Page, false);
    assert!(app.editor.linked.is_empty());
    // Switched off: the selected function alone.
    app.goto_items(page, vec![sym]);
    app.cross_select_frame();
    app.run(&ctx, Cmd::HighlightDevice);
    assert_eq!(app.cmd_checked(Cmd::HighlightDevice), Some(false));
    app.enter_page_view(Pane::Page, false);
    assert_eq!(app.editor.linked, BTreeSet::from([sym]));
}

/// The main function of -K1 drawn once more in single-line on a new page: its page and
/// symbol, the page and the symbol of the placement, its item.
fn drawn_twice(app: &mut App) -> (usize, u64, usize, u64, (usize, u64)) {
    let l = app.session.analysis.index.devices["-K1"].mains[0];
    let (other, placed) = {
        let prj = &mut *app.session.prj.test_edit();
        let id = prj.new_id();
        prj.pages.push(openecraft_core::model::Page::new(id, "SL", "", openecraft_core::model::PageKind::Schematic));
        let other = prj.pages.len() - 1;
        (other, openecraft_core::placement_ops::place(prj, l.sym_id, other, "sl_contactor", openecraft_core::geom::p(60.0, 60.0), 0, false).unwrap().id)
    };
    commit(app);
    let (ei, it) = panel::locate(&app.session.prj, "-K1").unwrap();
    let item = (ei, it.id);
    (l.page, l.sym_id, other, placed, item)
}

#[test]
fn a_function_drawn_twice_is_marked_in_every_view() {
    let (mut app, ctx) = app();
    let (page, sym, other, placed, item) = drawn_twice(&mut app);
    assert!(!app.shell.cross_select);
    app.goto_page(page, 0);
    app.editor.selection = [sym].into_iter().collect();
    for highlight in [true, false] {
        app.shell.highlight_device = highlight;
        app.cross_select_frame();
        app.probe_repaint(&ctx);
        app.enter_page_view(Pane::Page, false);
        assert_eq!(app.editor.linked, if highlight { symbols_of(&app, page, "-K1") } else { BTreeSet::from([sym]) });
        assert_eq!(app.panel_ui.linked, BTreeSet::from([item.1]));
        assert!(app.panel_ui.pick().is_empty(), "marked, not selected");
        // A second page pane with the single-line page.
        app.session.page = other;
        assert_eq!(app.probed_on_page(), BTreeSet::from([placed]));
        app.session.page = page;
    }
}

#[test]
fn show_in_schematic_selects_the_function_drawn_twice_without_the_contacts() {
    let (mut app, ctx) = app();
    let (page, sym, other, placed, item) = drawn_twice(&mut app);
    let contacts = (0..app.session.prj.pages.len()).find(|i| ![page, other].contains(i) && !symbols_of(&app, *i, "-K1").is_empty()).expect("a page with contacts alone");
    for (shown, want) in [(page, BTreeSet::from([sym])), (other, BTreeSet::from([placed])), (contacts, symbols_of(&app, contacts, "-K1"))] {
        app.session.page = shown;
        app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
        app.run(&ctx, Cmd::ShowInSchematic);
        assert_eq!((app.session.page, app.editor.selection.iter().copied().collect()), (shown, want));
    }
}

#[test]
fn the_selection_the_cross_select_mode_takes_over_keeps_the_probed_function() {
    let (mut app, ctx) = app();
    let sym = app.session.analysis.index.devices["-K1"].mains[0].sym_id;
    let item = panel::locate(&app.session.prj, "-K1").map(|(ei, it)| (ei, it.id)).unwrap();
    let contact = app.session.prj.pages.iter().enumerate().find_map(|(pi, p)| p.symbols.iter().find(|s| s.tag == "-K1" && s.id != sym).map(|s| (pi, s.id))).expect("a contact");
    app.run(&ctx, Cmd::CrossSelect);
    // A contact selected on the page: the layout selects the device, the probe stays the contact.
    app.session.page = contact.0;
    app.editor.selection = [contact.1].into_iter().collect();
    app.cross_select_frame();
    app.cross_select_frame();
    assert_eq!(app.panel_ui.pick().items, vec![item]);
    assert_eq!(app.session.probe.function, Some(contact.1));
    // The device picked in the layout: the page selects its symbols, the probe stays the main function.
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick::default());
    app.cross_select_frame();
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    app.cross_select_frame();
    app.cross_select_frame();
    assert!(!app.editor.selection.is_empty());
    assert_eq!(app.session.probe.function, Some(sym));
}

#[test]
fn the_device_tree_follows_the_layout() {
    let (mut app, _ctx) = app();
    let (_, _, item) = placed_main(&app);
    assert_eq!(app.tree_tag(), None);
    // A frame before: the first one takes no layout selection.
    app.cross_select_frame();
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    app.cross_select_frame();
    assert_eq!(app.tree_tag(), app.session.prj.layout.enclosures[item.0].item(item.1).map(|i| i.tag.clone()));
}

#[test]
fn a_terminal_deleted_completely_at_its_placement_has_no_heir() {
    let (mut app, _ctx) = app();
    let terminal = app.session.prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.tag == "-X1" && s.sym == "term").unwrap().id;
    let (page, id, placed) = {
        let prj = &mut *app.session.prj.test_edit();
        let id = prj.new_id();
        prj.pages.push(openecraft_core::model::Page::new(id, "OV", "", openecraft_core::model::PageKind::Overview));
        let page = prj.pages.len() - 1;
        (page, id, openecraft_core::placement_ops::place(prj, terminal, page, "term", openecraft_core::geom::p(60.0, 60.0), 0, false).unwrap().id)
    };
    commit(&mut app);
    let strip = |app: &App| app.session.prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == "-X1").count();
    let (before, rev, n) = (project(&app), app.session.history.rev, strip(&app));
    delete_step(&mut app.session, Step::Page { page, id, selected: vec![placed], items: [placed].into_iter().collect(), editable: true }).unwrap();
    assert_eq!(strip(&app), n - 2);
    exact_step(&mut app, &before, rev, "delete_page_items_completely");
}

fn project(app: &App) -> openecraft_core::model::Project {
    openecraft_core::model::Project::clone(&app.session.prj)
}

fn command(app: &App) -> String {
    app.session.history.log().entries().last().unwrap().txn.command.clone()
}

/// Checks that the step since `before` is the one named `name` and undoes and redoes exactly.
fn exact_step(app: &mut App, before: &openecraft_core::model::Project, rev: u64, name: &str) {
    assert_ne!(&project(app), before, "the deletion changed the project");
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(command(app), name);
    let after = project(app);
    app.session.undo();
    assert_eq!(&project(app), before);
    app.session.redo();
    assert_eq!(project(app), after);
}

#[test]
fn the_frame_that_keeps_the_selections_in_step_writes_nothing() {
    let (mut app, _ctx) = app();
    let (page, sym, _) = placed_main(&app);
    app.session.page = page;
    app.editor.selection = [sym].into_iter().collect();
    app.shell.cross_select = true;
    let (before, writes) = (project(&app), app.session.prj.writes());
    for _ in 0..2 {
        app.cross_select_frame();
    }
    assert_eq!(app.session.prj.writes(), writes);
    assert!(!app.session.has_open_ops());
    assert_eq!(project(&app), before);
}

#[test]
fn delete_completely_from_the_page_is_one_named_step_and_skips_an_id_that_is_gone() {
    let (mut app, ctx) = app();
    let (page, sym, item) = placed_main(&app);
    app.session.page = page;
    // The selection holds a symbol that no longer exists too: the device is deleted all the same.
    app.editor.selection = [sym, u64::MAX].into_iter().collect();
    let (before, rev) = (project(&app), app.session.history.rev);
    app.run(&ctx, Cmd::DeleteCompletely);
    assert!(app.editor.selection.is_empty());
    assert!(app.session.prj.layout.enclosures[item.0].item(item.1).is_none());
    exact_step(&mut app, &before, rev, "delete_page_items_completely");
}

#[test]
fn delete_completely_from_the_layout_is_one_named_step() {
    let (mut app, ctx) = app();
    let (_, _, item) = placed_main(&app);
    app.active_doc = Pane::LayoutView;
    app.panel_ui.view = View::ThreeD;
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    let (before, rev) = (project(&app), app.session.history.rev);
    app.run(&ctx, Cmd::DeleteCompletely);
    assert!(app.panel_ui.selection.is_empty());
    exact_step(&mut app, &before, rev, "delete_layout_completely");
}

#[test]
fn the_symbols_and_the_items_of_the_page_go_in_the_same_step() {
    let (mut app, _ctx) = app();
    let (page, sym, _) = placed_main(&app);
    let id = app.session.prj.pages[page].id;
    let wire = app.session.prj.pages[page].wires.first().expect("a wire").id;
    let (before, rev) = (project(&app), app.session.history.rev);
    let step = Step::Page { page, id, selected: vec![sym], items: [sym, wire].into_iter().collect(), editable: true };
    let done = delete_step(&mut app.session, step).unwrap();
    assert!(done.symbols > 0);
    assert!(app.session.prj.pages[page].wires.iter().all(|w| w.id != wire));
    exact_step(&mut app, &before, rev, "delete_page_items_completely");
    // A page that cannot be edited keeps what Delete takes off the page.
    let kept = project(&app);
    let step = Step::Page { page, id, selected: vec![], items: [wire].into_iter().collect(), editable: false };
    delete_step(&mut app.session, step).unwrap();
    assert_eq!(project(&app), kept);
}

#[test]
fn a_deletion_of_a_page_or_layout_that_is_not_the_one_shown_is_refused() {
    let (mut app, _ctx) = app();
    let (page, sym, item) = placed_main(&app);
    let (before, rev) = (project(&app), app.session.history.rev);
    let id = app.session.prj.pages[page].id;
    let step = Step::Page { page, id: id + 1, selected: vec![sym], items: [sym].into_iter().collect(), editable: true };
    assert!(delete_step(&mut app.session, step).is_err());
    let step = Step::Page { page: usize::MAX, id, selected: vec![sym], items: Default::default(), editable: true };
    assert!(delete_step(&mut app.session, step).is_err());
    let enclosure = app.session.prj.layout.enclosures[item.0].id;
    assert!(delete_step(&mut app.session, Step::Layout(vec![(item.0, enclosure + 1, item.1)])).is_err());
    assert_eq!(project(&app), before);
    assert_eq!(app.session.history.rev, rev);
    assert!(!app.session.has_open_ops());
}

#[test]
fn the_context_menus_of_the_layout_run_the_same_step_as_the_command() {
    let (mut app, ctx) = app();
    let (_, _, item) = placed_main(&app);
    // The page is the document worked in: the menu of the layout still deletes in the layout.
    app.panel_ui.cross_select(&app.session.prj, &app.session.analysis, &LayoutPick { items: vec![item], ..Default::default() });
    let (before, rev) = (project(&app), app.session.history.rev);
    app.panel_ui.request_delete();
    app.run_delete_request(&ctx);
    assert!(app.panel_ui.selection.is_empty());
    exact_step(&mut app, &before, rev, "delete_layout_completely");
    // A request is run once.
    let rev = app.session.history.rev;
    app.run_delete_request(&ctx);
    assert_eq!(app.session.history.rev, rev);
}
