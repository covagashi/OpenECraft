use super::*;
// uses of the module
use super::super::App;
use crate::server_save::State;
use crate::remote::{Link, Remote};
use openecraft_core::collab::{CopySource, ProjectMeta, ProjectRight, Shared, Snapshot, Target};
use openecraft_i18n::{tr, tr_fmt};
use crate::startup::ReconnectState;
use openecraft_core::model::{Page, PageKind, Project};
use openecraft_core::collab::Opened;
use openecraft_core::collab::ProjectAccess;
use openecraft_core::collab::ProjectRole;
use openecraft_core::collab::ProjectSummary;
use crate::startup::Reconnect;
use crate::startup::ServerProject;
use std::collections::HashMap;

fn frame(app: &mut App, ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput { time: Some(0.), ..Default::default() }, |ui| {
        app.poll_remote(ui.ctx());
        app.check_locks(ui.ctx());
    })
    .drop_without_applying_deltas();
}

fn idle(app: &mut App, ctx: &egui::Context) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        frame(app, ctx);
        if !app.remote.busy() {
            break;
        }
        assert!(std::time::Instant::now() < until, "HTTP request did not finish: {}", app.remote.status);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn edit(app: &mut App, text: &str) {
    app.session.prj.test_edit().pages[0].description = text.into();
    assert!(app.session.commit(true));
}

fn project() -> Project {
    let mut prj = Project { pages: vec![Page::new(1, "1", "Supply", PageKind::Schematic), Page::new(2, "2", "Motors", PageKind::Schematic)], ..Default::default() };
    prj.normalize();
    prj
}

/// Run explicitly against a disposable loopback server with authenticated accounts;
/// never points at a user's project server or uses customer data.
#[test]
#[ignore = "requires a disposable loopback project server and OPENECRAFT_LIVE_TEST_* credentials; see scripts/test-project-server-live.ps1"]
fn live_http_shared_saves_are_serialized_and_confirm_only_what_they_sent() {
    let url = std::env::var("OPENECRAFT_LIVE_TEST_URL").expect("test server URL");
    assert!(url.starts_with("http://127.0.0.1:"), "only disposable loopback servers are permitted");
    let name = format!("save-test-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let connect = |user: &str| {
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        app.replace_project(project(), None);
        app.remote = Remote::default();
        app.remote.url = url.clone();
        app.remote.user = user.into();
        app.remote.token = std::env::var(format!("OPENECRAFT_LIVE_TEST_{}", user.to_uppercase())).expect("test account token");
        (app, ctx)
    };
    let (mut alice, a) = connect("alice");
    let (mut bob, b) = connect("bob");
    alice.remote.create(&name, &project());
    idle(&mut alice, &a);
    assert!(alice.remote.shared.is_some(), "{}", alice.remote.status);
    // What the server holds, as another user opening the project sees it.
    let stored = |bob: &mut App| {
        bob.remote.open(&name);
        idle(bob, &b);
        assert!(bob.remote.shared.is_some(), "{}", bob.remote.status);
        let text = bob.session.prj.pages[0].description.clone();
        bob.remote.close();
        idle(bob, &b);
        text
    };

    // Ctrl+S again while the first save is under way: the second waits and sends B.
    edit(&mut alice, "A");
    alice.save_remote(Vec::new());
    edit(&mut alice, "B");
    alice.save_remote(Vec::new());
    idle(&mut alice, &a);
    assert!(!alice.session.dirty(), "{}", alice.remote.status);
    assert_eq!(stored(&mut bob), "B");
    println!("PASS: a repeated save waits for the first and stores the later edit");

    // An edit made while saving stays unsaved.
    edit(&mut alice, "A2");
    alice.save_remote(Vec::new());
    edit(&mut alice, "B2");
    idle(&mut alice, &a);
    assert!(alice.session.dirty());
    assert_eq!(stored(&mut bob), "A2");
    alice.save_remote(Vec::new());
    idle(&mut alice, &a);
    assert!(!alice.session.dirty());
    assert_eq!(stored(&mut bob), "B2");
    println!("PASS: the answer of a save does not mark later edits saved");

    // Undo while saving.
    edit(&mut alice, "U");
    alice.save_remote(Vec::new());
    alice.session.undo();
    idle(&mut alice, &a);
    assert!(alice.session.dirty());
    assert_eq!(alice.session.prj.pages[0].description, "B2");
    assert_eq!(stored(&mut bob), "U");
    alice.save_remote(Vec::new());
    idle(&mut alice, &a);
    assert!(!alice.session.dirty());
    assert_eq!(stored(&mut bob), "B2");
    println!("PASS: undo while saving stays unsaved");

    // Save and release, then edit the page again before the answer.
    assert!(alice.remote.shared.as_ref().unwrap().owns(Target::Page(1)));
    edit(&mut alice, "R1");
    alice.save_remote(vec![Target::Page(1)]);
    edit(&mut alice, "R2");
    idle(&mut alice, &a);
    assert_eq!(alice.session.prj.pages[0].description, "R2");
    assert!(alice.session.dirty() && alice.remote.kept_here().is_empty());
    assert!(alice.remote.shared.as_ref().unwrap().owns(Target::Page(1)), "the lock is taken again for the later edit");
    assert_eq!(stored(&mut bob), "R1");
    alice.save_remote(vec![Target::Page(1)]);
    idle(&mut alice, &a);
    assert!(!alice.session.dirty() && !alice.remote.shared.as_ref().unwrap().owns(Target::Page(1)));
    assert_eq!(stored(&mut bob), "R2");
    println!("PASS: save and release keeps an edit made while saving");

    // A failed save neither marks saved nor releases; the next one goes through.
    alice.remote.lock(vec![Target::Page(1)]);
    idle(&mut alice, &a);
    edit(&mut alice, "F");
    alice.remote.url = "http://127.0.0.1:1".into();
    alice.save_remote(vec![Target::Page(1)]);
    idle(&mut alice, &a);
    assert!(alice.session.dirty() && alice.remote.shared.as_ref().unwrap().owns(Target::Page(1)));
    alice.remote.url = url.clone();
    assert_eq!(stored(&mut bob), "R2");
    alice.save_remote(vec![Target::Page(1)]);
    idle(&mut alice, &a);
    assert!(!alice.session.dirty(), "{}", alice.remote.status);
    assert_eq!(stored(&mut bob), "F");
    println!("PASS: a failed save leaves the changes unsaved");

    // The unsaved-changes question: Save waits for the queued save before replacing.
    edit(&mut alice, "G1");
    alice.save_remote(Vec::new());
    edit(&mut alice, "G2");
    alice.request_replace(&a, crate::app::Replace::Project(Box::new(project()), None));
    assert!(alice.discard.pending().is_some());
    alice.discard.save();
    alice.save(&a, false);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        frame(&mut alice, &a);
        if let Some(r) = alice.discard.after_save(alice.session.dirty(), alice.remote.busy()) {
            alice.perform(&a, r);
            break;
        }
        assert!(alice.discard.saving(), "the save ended unsaved: {}", alice.remote.status);
        assert!(std::time::Instant::now() < until, "HTTP request did not finish: {}", alice.remote.status);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(alice.remote.shared.is_none());
    idle(&mut alice, &a);
    assert_eq!(stored(&mut bob), "G2");
    println!("PASS: the project is replaced only after the last edit is saved");

    // Closing while a save is under way: the session ends after the save.
    alice.remote.open(&name);
    idle(&mut alice, &a);
    edit(&mut alice, "S");
    alice.save_remote(Vec::new());
    alice.remote.close();
    idle(&mut alice, &a);
    assert_eq!(stored(&mut bob), "S");
    bob.remote.open(&name);
    idle(&mut bob, &b);
    bob.remote.lock(vec![Target::Page(1)]);
    idle(&mut bob, &b);
    assert!(bob.remote.shared.as_ref().unwrap().owns(Target::Page(1)), "the closed session released its lock: {}", bob.remote.status);
    bob.remote.close();
    idle(&mut bob, &b);
    println!("PASS: closing during a save keeps the save");
}

#[derive(Default)]
struct MemoryStorage(HashMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn remove_string(&mut self, key: &str) { self.0.remove(key); }
    fn get_string(&self, key: &str) -> Option<String> { self.0.get(key).cloned() }
    fn set_string(&mut self, key: &str, value: String) { self.0.insert(key.into(), value); }
    fn flush(&mut self) {}
}

fn shared_app() -> (App, Project, ServerProject) {
    let ctx = egui::Context::default();
    let mut storage = MemoryStorage::default();
    let shell = crate::app::ShellState { update_check: false, ..Default::default() };
    crate::stored::set(&mut storage, crate::app::UI_KEY, &shell);
    let mut creation = eframe::CreationContext::_new_kittest(ctx);
    creation.storage = Some(&storage);
    let mut app = App::new(&creation);
    let mut baseline = Project::default();
    baseline.info.name = "Synthetic baseline".into();
    app.replace_project(baseline, None);
    let baseline = app.session.prj.clone();
    // A fresh Remote has no real Store attached; the query prevents OS lookup.
    app.remote = Remote::default();
    app.remote.url = "http://127.0.0.1:9/?synthetic-app-sign-out-test".into();
    app.remote.user = "synthetic-Alice".into();
    app.remote.token = "synthetic-token".into();
    app.remote.password = "synthetic-unsent-password".into();
    app.remote.role = Some(ProjectRole::Editor);
    app.remote.rights = vec![ProjectRight::View, ProjectRight::EditPages];
    app.remote.access = Some(ProjectAccess::default());
    app.remote.projects = vec![ProjectSummary { name: "synthetic-project".into(), ..Default::default() }];
    app.remote.sign_in.signed_in = true;
    let opened = Opened {
        session: openecraft_core::collab::Session { user: app.remote.user.clone(), session: "synthetic-page-session".into() },
        snapshot: Snapshot { project: baseline.clone(), ..Default::default() },
        ..Default::default()
    };
    app.remote.shared = Some(Shared::open("synthetic-project", opened).0);
    let project = app.remote.project().unwrap();
    app.reconnect = Some(Reconnect { project: project.clone(), state: ReconnectState::Failed("synthetic disconnect".into()), ask_name: false });
    app.session.prj.test_edit().info.name = "Synthetic local work".into();
    assert!(app.session.commit(true));
    assert!(app.session.dirty());
    (app, baseline, project)
}

fn assert_signed_out_preserves_work(app: &App, before: &Project, state: u64, revision: u64, recovery: &ServerProject) {
    assert_eq!(app.session.prj, *before);
    assert_eq!(app.session.history.state(), state);
    assert_eq!(app.session.history.rev, revision);
    assert!(app.session.dirty());
    assert!(app.session.file_name.is_none());
    assert_eq!(app.recovery.as_ref(), Some(recovery));
    assert!(app.reconnect.is_none());
    assert_eq!(app.remote.url, recovery.url);
    assert!(app.remote.shared.is_none());
    assert!(app.remote.token.is_empty() && app.remote.password.is_empty());
    assert!(app.remote.role.is_none() && app.remote.rights.is_empty() && app.remote.access.is_none());
    assert!(app.remote.projects.is_empty());
    assert!(!app.remote.sign_in.signed_in && !app.remote.sign_in.remember);
    assert!(!app.remote.sign_in.credential_changes_pending());
}

#[test]
fn signing_out_keeps_unsaved_project_undo_and_local_recovery() {
    let (mut app, baseline, project) = shared_app();
    let before = app.session.prj.clone();
    let state = app.session.history.state();
    let revision = app.session.history.rev;
    app.sign_out_remote(false);
    assert_signed_out_preserves_work(&app, &before, state, revision, &project);
    assert_eq!(app.remote.user, "synthetic-Alice");
    app.session.undo();
    assert_eq!(app.session.prj, baseline);
    app.session.redo();
    assert_eq!(app.session.prj, before);
}

#[test]
fn changing_user_clears_only_the_account_and_keeps_local_work_and_undo() {
    let (mut app, baseline, project) = shared_app();
    let before = app.session.prj.clone();
    let state = app.session.history.state();
    let revision = app.session.history.rev;
    app.sign_out_remote(true);
    assert_signed_out_preserves_work(&app, &before, state, revision, &project);
    assert!(app.remote.user.is_empty());
    app.session.undo();
    assert_eq!(app.session.prj, baseline);
    app.session.redo();
    assert_eq!(app.session.prj, before);
}

#[test]
fn same_account_sign_in_keeps_the_shared_session_unsaved_work_and_undo() {
    let (mut app, baseline, _) = shared_app();
    app.remote.link = crate::remote::Link::SignedOut;
    app.remote.sign_in.signed_in = false;
    let before = app.session.prj.clone();
    let history = (app.session.history.state(), app.session.history.rev);
    let shared = app.remote.shared.as_ref().unwrap().clone();
    app.remote.sign_in();
    let retained = app.remote.shared.as_ref().expect("reauthentication must keep the open shared project");
    assert_eq!(retained.session, shared.session);
    assert_eq!(retained.base, shared.base);
    assert_eq!(retained.revision, shared.revision);
    assert_eq!(app.session.prj, before);
    assert_eq!((app.session.history.state(), app.session.history.rev), history);
    assert!(app.session.dirty());
    app.session.undo();
    assert_eq!(app.session.prj, baseline);
    app.session.redo();
    assert_eq!(app.session.prj, before);
}


#[cfg(windows)]
#[test]
fn review193_change_user_keeps_the_old_accounts_remembered_token() {
    use openecraft_client::project_credentials::{Account, CredentialStore, SystemCredentialStore};
    let (mut app, _, _) = shared_app();
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    app.remote.url = format!("http://127.0.0.1:9/change-user-{unique}");
    let account = Account::new(&app.remote.url, &app.remote.user).unwrap();
    struct Cleanup(Account);
    impl Drop for Cleanup { fn drop(&mut self) { let _ = SystemCredentialStore.forget(&self.0); } }
    let _cleanup = Cleanup(account.clone());
    app.remote.sign_in.remember = true;
    app.remote.remember_changed();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.remote.sign_in.credential_changes_pending() {
        app.remote.poll_credentials();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(SystemCredentialStore.load(&account).unwrap().is_some());
    app.sign_out_remote(true);
    while app.remote.sign_in.credential_changes_pending() {
        app.remote.poll_credentials();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(app.remote.user.is_empty());
    assert_eq!(SystemCredentialStore.load(&account).unwrap().as_deref(), Some("synthetic-token"));
    app.remote.user = account.user().into();
    assert!(app.remote.has_saved_sign_in());
}

/// A frame at `time` with the automatic save (`committed`: no input under way).
fn tick(app: &mut App, time: f64, committed: bool) {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| app.autosave_remote(ui.ctx(), committed)).drop_without_applying_deltas();
}

#[test]
fn changes_of_a_shared_project_are_saved_after_thirty_seconds() {
    let (mut app, _, _) = shared_app();
    assert_eq!(app.shell.server_autosave, crate::server_save::Settings::default());
    assert_eq!(app.save_state(), State::Pending);
    tick(&mut app, 100.0, true);
    tick(&mut app, 129.0, true);
    assert!(!app.remote.saving());
    // Typing or dragging: the unfinished input is not sent.
    tick(&mut app, 131.0, false);
    assert!(!app.remote.saving());
    tick(&mut app, 131.5, true);
    assert!(app.remote.saving());
    assert_eq!(app.save_state(), State::Saving);
}

#[test]
fn an_unchanged_shared_project_is_not_saved() {
    let (mut app, _, _) = shared_app();
    app.session.mark_saved();
    assert_eq!(app.save_state(), State::Saved);
    tick(&mut app, 0.0, true);
    tick(&mut app, 500.0, true);
    assert!(!app.remote.saving() && !app.remote.busy());
}

#[test]
fn changes_a_save_left_out_are_not_saved_again_by_themselves() {
    let (mut app, _, _) = shared_app();
    app.remote.unconfirmed = Some(app.session.history.state());
    assert_eq!(app.save_state(), State::Partial);
    tick(&mut app, 0.0, true);
    tick(&mut app, 500.0, true);
    assert!(!app.remote.saving());
    assert!(app.session.dirty(), "not shown as saved either");
    // A further edit is a change to save.
    app.session.prj.test_edit().info.name = "Synthetic later work".into();
    assert!(app.session.commit(true));
    tick(&mut app, 501.0, true);
    tick(&mut app, 531.0, true);
    assert!(app.remote.saving());
}

#[test]
fn the_automatic_save_can_be_switched_off_and_slowed_down() {
    let (mut app, _, _) = shared_app();
    app.shell.server_autosave.enabled = false;
    tick(&mut app, 0.0, true);
    tick(&mut app, 500.0, true);
    assert!(!app.remote.saving());
    app.shell.server_autosave = crate::server_save::Settings { enabled: true, secs: 120 };
    tick(&mut app, 501.0, true);
    tick(&mut app, 560.0, true);
    assert!(!app.remote.saving());
    tick(&mut app, 621.0, true);
    assert!(app.remote.saving());
}

#[test]
fn during_an_outage_changes_wait_and_are_saved_when_the_session_goes_on() {
    for link in [Link::Offline, Link::Ended, Link::SignedOut] {
        let (mut app, _, _) = shared_app();
        app.remote.link = link;
        tick(&mut app, 0.0, true);
        tick(&mut app, 300.0, true);
        assert!(!app.remote.saving(), "{link:?}");
        assert_eq!(app.save_state(), State::Offline, "{link:?}");
        assert!(app.session.dirty(), "{link:?}: never shown as saved");
        app.remote.link = Link::Online;
        tick(&mut app, 301.0, true);
        assert!(app.remote.saving(), "{link:?}");
    }
}

#[test]
fn a_local_project_is_never_sent_to_a_server() {
    let (mut app, _, _) = shared_app();
    app.remote.shared = None;
    tick(&mut app, 0.0, true);
    tick(&mut app, 500.0, true);
    assert!(!app.remote.saving() && !app.remote.busy());
}

#[test]
fn a_viewer_sends_no_automatic_save() {
    let (mut app, _, _) = shared_app();
    app.remote.rights = vec![ProjectRight::View];
    tick(&mut app, 0.0, true);
    tick(&mut app, 500.0, true);
    assert!(!app.remote.saving() && !app.remote.busy());
    // A reviewer's comments and approvals are saved.
    app.remote.rights.push(ProjectRight::Review);
    tick(&mut app, 501.0, true);
    tick(&mut app, 531.0, true);
    assert!(app.remote.saving());
}

#[test]
fn copying_asks_about_unsaved_changes_before_anything_is_created() {
    let (mut app, _, _) = shared_app();
    let ctx = egui::Context::default();
    let before = app.session.prj.clone();
    let mut draft = crate::remote::Draft::new("synthetic-project", true, &app.remote.projects);
    assert_eq!(draft.name, "synthetic-project copy");
    draft.take(openecraft_core::collab::ProjectProperties { revision: 3, rights: vec![ProjectRight::View], ..Default::default() });
    app.remote.draft = Some(draft);
    app.request_replace(&ctx, crate::app::Replace::Copy);
    // The question waits: no request is sent, the draft and the open project stay.
    assert!(matches!(app.discard.pending(), Some(crate::app::Replace::Copy)));
    let d = app.remote.draft.as_ref().unwrap();
    assert!(!d.busy && !d.creating);
    assert!(!app.remote.busy());
    app.discard.cancel();
    assert!(app.remote.draft.is_some() && app.remote.shared.is_some());
    assert_eq!(app.session.prj, before);
    assert!(app.session.dirty());
}

#[test]
fn the_dialog_shows_every_state_of_a_draft_and_keeps_it_until_asked() {
    use openecraft_core::collab::ProjectProperties;
    let (mut app, _, _) = shared_app();
    let ctx = egui::Context::default();
    let show = |app: &mut App| {
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput { time: Some(0.), ..Default::default() }, |ui| app.server_project_window(ui.ctx())).drop_without_applying_deltas();
        }
    };
    let loaded = |rights: &[ProjectRight], locked_by: Option<&str>| {
        let mut p = ProjectProperties { name: "synthetic-project".into(), revision: 3, rights: rights.to_vec(), locked_by: locked_by.map(String::from), ..Default::default() };
        p.info.properties.insert("Customer".into(), "Bolt Ltd".into());
        p
    };
    // Still loading, then a failed load.
    let mut draft = crate::remote::Draft::new("synthetic-project", true, &app.remote.projects);
    draft.busy = true;
    app.remote.draft = Some(draft);
    show(&mut app);
    app.remote.draft.as_mut().unwrap().refused(crate::remote::Refusal { changed: false, error: "connection failed".into() });
    show(&mut app);
    // The copy of the open project with unsaved changes; its source changed meanwhile.
    app.remote.draft.as_mut().unwrap().take(loaded(&[ProjectRight::View], None));
    show(&mut app);
    app.remote.draft.as_mut().unwrap().refused(crate::remote::Refusal { changed: true, error: "changed".into() });
    app.remote.draft.as_mut().unwrap().name = "synthetic-project".into();
    show(&mut app);
    assert!(app.remote.draft.as_ref().is_some_and(|d| d.copy && d.loaded));
    // Properties of an existing project: read only, locked, free.
    for (rights, locked_by) in [(&[ProjectRight::View][..], None), (&[ProjectRight::View, ProjectRight::EditProject][..], Some("anna")), (&[ProjectRight::View, ProjectRight::EditProject][..], None)] {
        let mut draft = crate::remote::Draft::new("synthetic-project", false, &app.remote.projects);
        draft.take(loaded(rights, locked_by));
        app.remote.draft = Some(draft);
        show(&mut app);
        assert!(app.remote.draft.is_some());
    }
    // Who created the project and what it is a copy of, or nothing without a record.
    assert_eq!(created_text(&ProjectMeta::default(), None), None);
    let meta = ProjectMeta::created("anna", 1_792_713_600 + 3723);
    assert_eq!(created_text(&meta, None).as_deref(), Some("anna, 2026-10-23 01:02 UTC"));
    let from = CopySource { name: "Plant 1".into(), revision: 4 };
    assert_eq!(created_text(&meta, Some(&from)), Some(tr_fmt!("{}, {} (copy of {}, revision {})", "anna", "2026-10-23 01:02 UTC", "Plant 1", 4)));
    // Nothing was sent and the open project is as it was.
    assert!(!app.remote.busy() && app.remote.shared.is_some() && app.discard.pending().is_none());
}

#[test]
fn project_list_names_unknown_metadata() {
    let unknown = meta_texts(&ProjectMeta::default());
    assert!(unknown.iter().all(|t| *t == tr("Unknown")));
    let mut meta = ProjectMeta::created("anna", 1_792_713_600);
    meta.changed("ben", 1_792_713_600 + 3723);
    assert_eq!(meta_texts(&meta), ["anna", "ben", "2026-10-23 01:02 UTC"]);
}

#[test]
fn a_link_opens_its_server_project_instead_of_the_one_of_the_last_session() {
    let last = ServerProject { url: "http://127.0.0.1:9/?synthetic-last".into(), name: "synthetic-last".into() };
    let linked = ServerProject { url: "http://127.0.0.1:9/?synthetic-link".into(), name: "1E62".into() };
    let app = |link: Option<ServerProject>| {
        let mut storage = MemoryStorage::default();
        let shell = crate::app::ShellState { update_check: false, startup: crate::startup::Startup::ReopenLast, startup_migrated: true, ..Default::default() };
        crate::stored::set(&mut storage, crate::app::UI_KEY, &shell);
        crate::stored::set(&mut storage, crate::app::SERVER_PROJECT_KEY, &Some(last.clone()));
        let mut creation = eframe::CreationContext::_new_kittest(egui::Context::default());
        creation.storage = Some(&storage);
        let mut app = App::new(&creation);
        app.remote = Remote::default();
        app.link = link;
        app.start(true, false, None)
    };
    // Settings › On startup reopens the project of the last session ...
    let reopened = app(None);
    assert_eq!(reopened.reconnect.as_ref().map(|r| &r.project.name), Some(&last.name));
    // ... a link opens its own project on its own server, and nothing else.
    let mut opened = app(Some(linked.clone()));
    assert_eq!(opened.reconnect, Some(Reconnect { project: linked.clone(), state: ReconnectState::Connecting, ask_name: false }));
    assert_eq!(opened.remote.url, linked.url);
    assert!(opened.link.is_none() && opened.shell.tablet_once);
    // The server does not answer (nothing listens on port 9): the dialog offers to retry.
    idle(&mut opened, &egui::Context::default());
    assert!(matches!(opened.reconnect.as_ref().map(|r| (&r.project, &r.state)), Some((p, ReconnectState::Failed(_))) if *p == linked));
    assert!(opened.remote.shared.is_none());
}

#[test]
fn the_reconnect_dialog_waits_for_a_user_name() {
    let (mut app, _, project) = shared_app();
    let ctx = egui::Context::default();
    let show = |app: &mut App| ctx.run_ui(egui::RawInput { time: Some(0.), ..Default::default() }, |ui| app.reconnect_window(ui.ctx())).drop_without_applying_deltas();
    // With a name the dialog does not ask for one.
    show(&mut app);
    assert!(app.reconnect.as_ref().is_some_and(|r| !r.ask_name));
    // Without one it asks, and keeps asking while it is typed.
    app.remote.user = " ".into();
    show(&mut app);
    assert!(app.reconnect.as_ref().is_some_and(|r| r.ask_name));
    // Without a name, Retry sends nothing.
    app.reconnect_answer(0);
    assert!(matches!(app.reconnect.as_ref().map(|r| &r.state), Some(ReconnectState::Failed(_))));
    assert!(!app.remote.busy());
    app.remote.user = "B".into();
    show(&mut app);
    assert!(app.reconnect.as_ref().is_some_and(|r| r.ask_name), "the field stays after the first letter");
    // With a name, the project is opened again under it.
    app.remote.user = "Bench 1".into();
    app.reconnect_answer(0);
    assert_eq!(app.reconnect, Some(Reconnect { project, state: ReconnectState::Connecting, ask_name: true }));
    assert!(app.remote.busy());
}

#[test]
fn a_project_of_a_newer_format_from_the_server_is_not_opened() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(project(), None);
    let before = app.session.prj.clone();
    let mut newer = project();
    newer.format = openecraft_core::model::NEWEST_FORMAT + 1;
    let opened = Opened { snapshot: Snapshot { project: newer, ..Default::default() }, ..Default::default() };
    app.remote.deliver_for_test(Reply::Opened("Plant".into(), Ok(Box::new(opened.clone()))));
    app.poll_remote(&ctx);
    assert!(app.session.prj == before && app.remote.shared.is_none());
    let message = app.messages.last().unwrap();
    assert!(message.level == crate::style::Level::Error && message.text.contains("newer version"), "{}", message.text);
    // The project of the start: the reconnect dialog says why.
    app.reconnect = Some(Reconnect { project: ServerProject { url: String::new(), name: "Plant".into() }, state: ReconnectState::Connecting, ask_name: false });
    app.remote.deliver_for_test(Reply::Opened("Plant".into(), Ok(Box::new(opened))));
    app.poll_remote(&ctx);
    assert!(matches!(&app.reconnect.as_ref().unwrap().state, ReconnectState::Failed(e) if e.contains("newer version")));
    assert!(app.session.prj == before && app.remote.shared.is_none());
}

/// A copy kept of `app`'s open shared project whose name of the project is `name`.
fn kept_name(app: &App, name: &str) -> openecraft_core::collab::Kept {
    let mut project = Project::clone(&app.session.prj);
    project.info.name = name.into();
    openecraft_core::collab::Kept { targets: vec![Target::Project], project, reason: KeptReason::Changed, ..Default::default() }
}

/// A lock of `target` held by `session` in `app`'s shared project.
fn hold(app: &mut App, target: Target, user: &str, session: Option<&str>) {
    let sh = app.remote.shared.as_mut().unwrap();
    let session = session.map_or_else(|| sh.session.session.clone(), String::from);
    sh.locks.push(openecraft_core::collab::Lock { target, user: user.into(), session });
}

/// Runs `f` and checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step<R>(app: &mut App, command: &str, f: impl FnOnce(&mut App) -> R) -> R {
    let (before, rev) = (Project::clone(&app.session.prj), app.session.history.rev);
    let r = f(app);
    let after = Project::clone(&app.session.prj);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, command);
    app.session.undo();
    assert_eq!(*app.session.prj, before);
    app.session.redo();
    assert_eq!(*app.session.prj, after);
    r
}

#[test]
fn taking_a_kept_version_over_again_is_one_step() {
    let (mut app, _, _) = shared_app();
    let kept = kept_name(&app, "Kept version");
    app.remote.kept.push(kept);
    let what = one_step(&mut app, "restore_kept_edits", |app| app.remote_step(RemoteStep::RestoreKept(0)).unwrap());
    assert_eq!(what.len(), 1);
    assert_eq!(app.session.prj.info.name, "Kept version");
    // The copy stays until it is discarded.
    assert_eq!(app.remote.kept.len(), 1);
}

#[test]
fn a_kept_version_that_cannot_be_taken_over_changes_nothing_and_stays() {
    let (mut app, _, _) = shared_app();
    let kept = kept_name(&app, "Kept version");
    app.remote.kept.push(kept);
    hold(&mut app, Target::Project, "synthetic-Bob", Some("synthetic-other-session"));
    let (before, rev) = (Project::clone(&app.session.prj), app.session.history.rev);
    let e = app.remote_step(RemoteStep::RestoreKept(0)).unwrap_err();
    assert_eq!(e, tr_fmt!("Locked by {}", "synthetic-Bob"));
    assert_eq!(*app.session.prj, before);
    assert_eq!(app.session.history.rev, rev);
    assert_eq!(app.remote.kept.len(), 1, "kept for another try");
    // Taken over already: nothing to do, said so.
    app.remote.shared.as_mut().unwrap().locks.clear();
    let same = kept_name(&app, &app.session.prj.info.name.clone());
    app.remote.kept = vec![same];
    assert_eq!(app.remote_step(RemoteStep::RestoreKept(0)).unwrap_err(), tr("The open project already has your version"));
    assert_eq!(app.session.history.rev, rev);
    assert_eq!(app.remote.kept.len(), 1);
}

#[test]
fn releasing_without_saving_takes_the_changes_back_in_one_step() {
    let (mut app, baseline, _) = shared_app();
    hold(&mut app, Target::Project, "synthetic-Alice", None);
    let pending = app.remote.busy();
    one_step(&mut app, "revert_shared_edit", |app| app.remote_step(RemoteStep::RevertShared(Target::Project)).unwrap());
    assert_eq!(app.session.prj.info.name, baseline.info.name);
    assert!(!pending && app.remote.busy(), "the lock is released after the revert");
}

#[test]
fn an_edit_of_what_another_user_locked_is_taken_out_of_the_undo_steps() {
    let (mut app, baseline, _) = shared_app();
    hold(&mut app, Target::Project, "synthetic-Bob", Some("synthetic-other-session"));
    let writes = app.session.prj.writes();
    let ctx = egui::Context::default();
    frame(&mut app, &ctx);
    // The server's version, as the server's changes are taken: no step of the user, no write.
    assert_eq!(app.session.prj.info.name, baseline.info.name);
    assert_eq!(app.session.prj.writes(), writes);
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, "rebase");
    assert_eq!(app.remote.kept.len(), 1);
    assert_eq!(app.remote.kept[0].reason, KeptReason::Refused);
    assert_eq!(app.remote.kept[0].project.info.name, "Synthetic local work");
    // Undo does not make the refused edit again (it would only be refused once more).
    assert!(!app.session.can_undo(), "the refused step is gone, not left empty");
    app.session.undo();
    assert_eq!(app.session.prj.info.name, baseline.info.name);
    let rev = app.session.history.rev;
    frame(&mut app, &ctx);
    assert_eq!(app.remote.kept.len(), 1);
    assert_eq!(app.session.history.rev, rev);
}

#[test]
fn opening_a_shared_project_takes_the_servers_id_counter_as_no_step() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.remote = Remote::default();
    // Below the ids in use, so that opening moves the counter on: the server's counter is kept as given.
    let opened = Opened { first_id: 1, snapshot: Snapshot { project: project(), ..Default::default() }, ..Default::default() };
    let writes = app.session.prj.writes();
    app.take_opened(&ctx, "synthetic-project", opened);
    assert_eq!(app.session.prj.next_id, 1);
    assert!(!app.session.can_undo());
    assert!(!app.session.dirty());
    // Opening itself writes (`replace_project`); the counter adds no write of its own.
    let opening = {
        let mut other = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        let before = other.session.prj.writes();
        other.replace_project(Shared::open("x", Opened { first_id: 1, snapshot: Snapshot { project: project(), ..Default::default() }, ..Default::default() }).1, None);
        other.session.prj.writes() - before
    };
    assert_eq!(app.session.prj.writes() - writes, opening);
}

#[test]
fn drawing_the_pane_writes_nothing() {
    let (mut app, _, _) = shared_app();
    hold(&mut app, Target::Project, "synthetic-Alice", None);
    hold(&mut app, Target::Page(7), "synthetic-Bob", Some("synthetic-other-session"));
    let kept = kept_name(&app, "Kept version");
    app.remote.kept.push(kept);
    let (before, rev, writes) = (Project::clone(&app.session.prj), app.session.history.rev, app.session.prj.writes());
    let ctx = egui::Context::default();
    for n in 0..3 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))), time: Some(f64::from(n) * 0.1), ..Default::default() };
        ctx.run_ui(input, |ui| app.remote_pane(ui)).drop_without_applying_deltas();
    }
    assert_eq!(*app.session.prj, before);
    assert_eq!(app.session.history.rev, rev);
    assert_eq!(app.session.prj.writes(), writes);
    assert!(!app.session.has_open_ops());
}

#[test]
fn a_page_another_user_removed_is_taken_over_again_as_one_step() {
    let (mut app, _, _) = shared_app();
    let mut kept = Project::clone(&app.session.prj);
    let id = kept.new_id();
    kept.pages.push(Page::new(id, "7", "Mine", PageKind::Schematic));
    app.remote.kept.push(openecraft_core::collab::Kept { targets: vec![Target::Page(id)], project: kept, reason: KeptReason::Changed, ..Default::default() });
    // A new page in the page list: the commit's fixups compare the project (no `one_step`, which counts that as a
    // write that names nothing).
    let (before, rev) = (Project::clone(&app.session.prj), app.session.history.rev);
    let what = app.remote_step(RemoteStep::RestoreKept(0)).unwrap();
    assert_eq!(what.len(), 1);
    assert!(app.session.prj.pages.iter().any(|p| p.id == id && p.description == "Mine"));
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, "restore_kept_edits");
    let after = Project::clone(&app.session.prj);
    app.session.undo();
    assert_eq!(*app.session.prj, before);
    app.session.redo();
    assert_eq!(*app.session.prj, after);
    // The page list is project data: with its lock held by another user nothing changes.
    app.session.undo();
    hold(&mut app, Target::Project, "synthetic-Bob", Some("synthetic-other-session"));
    let rev = app.session.history.rev;
    assert_eq!(app.remote_step(RemoteStep::RestoreKept(0)).unwrap_err(), tr_fmt!("Locked by {}", "synthetic-Bob"));
    assert_eq!(app.session.history.rev, rev);
    assert!(app.session.prj.pages.iter().all(|p| p.id != id));
}
