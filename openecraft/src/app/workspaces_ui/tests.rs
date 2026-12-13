use super::*;
use openecraft_client::workspaces::Definition as _;

fn app(w: Workspace) -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.set_workspace(w);
    (app, ctx)
}

/// The tiles are a map: compared as JSON values, not as text.
fn tree(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_workspace_exported_here_opens_on_another_computer_as_it_was() {
    let (mut here, _) = app(Workspace::Schematic);
    assert!(here.shell.hidden.hide(&mut here.dock, Pane::Library));
    here.ribbon.custom = crate::ribbon::Custom { hidden: vec!["home/clipboard".into()], ..Default::default() };
    let mut layout = here.current_layout("Reports");
    layout.description = "The panel with its reports".into();
    let text = file::to_file(std::slice::from_ref(&layout));

    let (mut there, _) = app(Workspace::Panel);
    assert!(there.layouts.is_empty());
    assert_eq!(there.open_layout_file(&text).unwrap(), "Reports");
    assert_eq!(there.layouts, [layout.clone()], "kept as a saved workspace");
    assert_eq!(there.workspace, Workspace::Schematic);
    assert!(there.shell.hidden.contains(Pane::Library));
    let applied = there.current_layout("Reports");
    assert_eq!(tree(&applied.dock), tree(&layout.dock));
    assert_eq!((applied.left_tab, applied.ribbon, applied.hidden), (layout.left_tab.clone(), layout.ribbon.clone(), layout.hidden.clone()));
    // Opened again it is the same saved workspace, not a second one.
    there.open_layout_file(&text).unwrap();
    assert_eq!(there.layouts.len(), 1);
}

#[test]
fn an_import_renames_a_workspace_whose_name_is_taken() {
    let (mut app, ctx) = app(Workspace::Schematic);
    let mine = app.current_layout("Mine");
    app.layouts.push(mine.clone());
    let other = Layout { name: "Mine".into(), workspace: "review".into(), ..Layout::default() };
    app.import_layouts(&ctx, &file::to_file(&[other]));
    assert_eq!(app.layouts.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Mine", "Mine (2)"]);
    assert_eq!(app.layouts[0], mine, "the saved one stays");
    app.import_layouts(&ctx, "not a file");
    assert_eq!(app.layouts.len(), 2);
}

#[test]
fn a_workspace_made_from_a_template_brings_the_default_panes() {
    let (mut app, _) = app(Workspace::Review);
    let panes = crate::dock::panes(&app.dock);
    app.dock = crate::dock::default_tree_for(Workspace::Panel);
    assert_ne!(crate::dock::panes(&app.dock), panes);
    app.set_workspace(Workspace::Schematic);
    app.apply_layout(&Layout::from_template("Review".into(), String::new(), "review"));
    assert_eq!(app.workspace, Workspace::Review);
    assert_eq!(crate::dock::panes(&app.dock), panes);
}

#[test]
fn a_workspace_handed_over_again_under_a_taken_name_is_not_added_twice() {
    let (mut app, _) = app(Workspace::Schematic);
    app.layouts.push(Layout { name: "PLC".into(), workspace: "panel".into(), ..Layout::default() });
    let text = file::to_file(&[Layout::from_template("PLC".into(), String::new(), "review")]);
    assert_eq!(app.open_layout_file(&text).unwrap(), "PLC (2)");
    assert_eq!(app.open_layout_file(&text).unwrap(), "PLC (2)", "the copy of the first time");
    assert_eq!(app.layouts.len(), 2);
    assert_eq!(app.layouts[0].workspace, "panel", "the saved one stays");
    // Another workspace of the same name is still a new one.
    let other = file::to_file(&[Layout::from_template("PLC".into(), String::new(), "wiring")]);
    assert_eq!(app.open_layout_file(&other).unwrap(), "PLC (3)");
}
