use super::*;
// uses of the module
use crate::ribbon::Page;

fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    (app, ctx)
}

/// The welcome page is in the dock, in front.
fn welcome_shown(app: &App) -> bool {
    crate::dock::shown_document(&app.dock, Pane::Tool(ToolPane::Start)) == Pane::Tool(ToolPane::Start)
}

#[test]
fn every_start_shows_the_welcome_page_without_a_project() {
    let (app, _) = app();
    assert_eq!(app.shell.startup, crate::startup::Startup::ProjectManager);
    let app = app.start(false, false, None);
    assert!(app.closed, "the project of the last session is not opened");
    assert_eq!(app.backstage_page(), None, "the workspace, not File");
    assert!(welcome_shown(&app));
    assert!(!app.cmd_enabled(Cmd::Save));
    assert!(app.cmd_enabled(Cmd::OpenDemo));
    assert_eq!(app.file_first_page(), Page::Open, "File opens on the projects to open");
}

#[test]
fn the_welcome_page_can_be_switched_off() {
    let (mut app, _) = app();
    app.shell.welcome = false;
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&app.shell).unwrap()).unwrap();
    assert!(!stored.welcome, "stored with the shell");
    let app = app.start(false, false, None);
    assert!(app.closed);
    assert!(crate::dock::find(&app.dock, Pane::Tool(ToolPane::Start)).is_none());
    // Stores of earlier versions show it.
    let older: ShellState = serde_json::from_str("{}").unwrap();
    assert!(older.welcome);
}

#[test]
fn unsaved_work_of_the_last_session_stays_behind_the_welcome_page() {
    let (mut app, _) = app();
    app.session.mark_unsaved();
    let app = app.start(false, false, None);
    assert!(!app.closed, "the unsaved project stays open");
    assert_eq!(app.backstage_page(), None);
    assert!(welcome_shown(&app));
    assert_eq!(app.file_first_page(), Page::Info, "File opens on the project");
}

#[test]
fn changes_discarded_at_close_do_not_come_back_behind_the_welcome_page() {
    // Closed with "Discard changes": the autosaved project is still unsaved.
    let (mut last, _) = app();
    last.session.mark_unsaved();
    last.shell.discarded = true;
    let stored: ShellState = serde_json::from_str(&serde_json::to_string(&last.shell).unwrap()).unwrap();
    assert!(stored.discarded, "stored with the shell");
    let started = last.start(false, false, None);
    assert!(started.closed, "the discarded project is not opened");
    assert!(!started.session.dirty());
    assert!(!started.shell.discarded, "only the next start passes over the discarded changes");
    // Settings › On startup › Project server: no project of the last session either.
    let (mut server, _) = app();
    server.shell.startup = crate::startup::Startup::ProjectServer;
    server.session.mark_unsaved();
    server.shell.discarded = true;
    let started = server.start(false, false, None);
    assert!(!started.session.dirty(), "an empty project instead of the discarded one");
}

#[test]
fn reopen_last_project_keeps_the_project() {
    let (mut app, _) = app();
    app.shell.startup = crate::startup::Startup::ReopenLast;
    let app = app.start(false, false, None);
    assert!(!app.closed);
    assert_eq!(app.backstage_page(), None);
    assert!(!welcome_shown(&app), "the welcome page does not cover the project");
}

#[test]
fn opening_a_project_brings_its_pages_to_the_front() {
    let (app, ctx) = app();
    let mut app = app.start(false, false, None);
    app.run(&ctx, Cmd::OpenDemo);
    assert!(!app.closed);
    assert_eq!(app.backstage_page(), None);
    assert_eq!(crate::dock::shown_document(&app.dock, Pane::Page), Pane::Page, "the pages of the demo are shown");
    assert!(crate::dock::find(&app.dock, Pane::Tool(ToolPane::Start)).is_some(), "the welcome page stays a tab");
    app.run(&ctx, Cmd::StartPage);
    assert!(welcome_shown(&app), "Help › Welcome page shows it again");
    app.run(&ctx, Cmd::CloseProject);
    assert!(app.closed);
    assert!(welcome_shown(&app), "closing the project shows it");
}

#[test]
fn without_a_project_its_free_panes_open_where_they_are_kept() {
    let (app, ctx) = app();
    let mut app = app.start(false, false, None);
    // Docked in the workspace: shown there, as with a project.
    crate::dock::show(&mut app.dock, Pane::Tool(ToolPane::Parts));
    for (cmd, pane) in [
        (Cmd::PartsManagement, ToolPane::Parts),
        (Cmd::DataPortal, ToolPane::DataPortal),
        (Cmd::ManagePlugins, ToolPane::Plugins),
        (Cmd::ProjectManagement, ToolPane::Projects),
        (Cmd::ProjectServer, ToolPane::ProjectServer),
        (Cmd::Vault, ToolPane::Vault),
        (Cmd::Help, ToolPane::Help),
    ] {
        assert!(app.cmd_enabled(cmd), "{cmd:?}");
        app.run(&ctx, cmd);
        let p = Pane::Tool(pane);
        assert!(app.floating.contains(&p) || crate::dock::find(&app.dock, p).is_some(), "{cmd:?} opens its pane");
    }
    ctx.run_ui(egui::RawInput::default(), |ui| app.floating_panes(ui.ctx())).drop_without_applying_deltas();
    assert!(!app.floating.contains(&Pane::Tool(ToolPane::Parts)), "the docked pane does not float too");
    assert!(app.floating.contains(&Pane::Tool(ToolPane::Help)));
    // The panes of the project wait for one.
    app.show_pane(Pane::Tool(ToolPane::Reports));
    assert!(!app.floating.contains(&Pane::Tool(ToolPane::Reports)));
    assert!(crate::dock::find(&app.dock, Pane::Tool(ToolPane::Reports)).is_none());
}
