// uses of the module
use super::super::App;
use super::super::test_steps::{one_step, refused};
use super::{start_revision, Prompt};
use openecraft_core::model::Project;
use openecraft_core::{ops, revision, subproject};

fn released_app() -> (App, String) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx));
    let mut prj = openecraft_core::sample::demo_project();
    revision::create(&mut prj, "A", "2026-10-01", "T. Tester", "First release", true);
    let tag = prj.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.clone()).find(|t| !t.is_empty()).unwrap();
    app.replace_project(prj, None);
    (app, tag)
}

#[test]
fn the_prompt_is_offered_for_released_pages() {
    let (mut app, tag) = released_app();
    let refusal = ops::rename_released(&app.session.prj, &tag);
    assert!(app.ask_next_revision("rename_device", refusal, |_| Ok(())));
    assert!(app.released.is_some());
}

#[test]
fn pages_a_subproject_holds_get_no_prompt() {
    let (mut app, tag) = released_app();
    let ids = ops::rename_released(&app.session.prj, &tag).pages;
    let mut prj = app.session.prj.clone();
    subproject::extract(&mut prj, "sub", "", &ids, "2026-10-02").unwrap();
    app.replace_project(prj, None);
    let refusal = ops::rename_released(&app.session.prj, &tag);
    assert!(!app.ask_next_revision("rename_device", refusal, |_| Ok(())));
    assert!(app.released.is_none());
}

/// A level of the structure that a page holds: its aspect and identifier.
fn used_level(prj: &Project) -> (openecraft_core::structure::Aspect, String) {
    use openecraft_core::structure::{Aspect, Dt};
    prj.pages
        .iter()
        .find_map(|pg| Aspect::ALL.iter().find_map(|a| Some((*a, Dt::of_page(pg).get(*a).to_string())).filter(|(_, id)| !id.is_empty())))
        .expect("a page with a structure identifier")
}

#[test]
fn renaming_a_level_of_released_pages_offers_the_next_revision_and_one_undo_takes_it_back() {
    let (mut app, _) = released_app();
    let ctx = egui::Context::default();
    let mut prj = openecraft_core::sample::demo_project();
    prj.pages[0].function = "A1".into();
    revision::create(&mut prj, "A", "2026-10-01", "T. Tester", "First release", true);
    app.replace_project(prj, None);
    let (aspect, old) = used_level(&app.session.prj);
    let before = app.session.prj.clone();
    app.rename_level(&ctx, aspect, old.clone(), "ZZ9".into());
    assert!(app.released.is_some(), "no prompt");
    assert_eq!(app.session.prj, before);
    // Yes: the next revision takes the rename, as one undo step.
    let prompt = app.released.take().unwrap();
    one_step(&mut app.session, "rename_structure", |s| start_revision(s, &prompt, "2026-12-03", "T. Tester")).unwrap();
    assert_eq!(app.session.prj.revisions.len(), 2);
    assert!(app.session.prj.pages.iter().any(|pg| openecraft_core::structure::Dt::of_page(pg).get(aspect) == "ZZ9" && !pg.locked));
    app.session.undo();
    assert_eq!(app.session.prj, before);
}

#[test]
fn the_revision_a_prompt_starts_is_signed_by_the_user_of_the_editor() {
    use openecraft_core::settings::{account_name, with_levels, Levels, IDENTITY};
    let identity = || Levels { user: [(IDENTITY.to_string(), "J. Doe".to_string())].into_iter().collect(), ..Default::default() };
    let start = |app: &mut App| {
        let mut prj = openecraft_core::sample::demo_project();
        prj.info.creator = "M. Creator".into();
        revision::create(&mut prj, "A", "2026-10-01", "T. Tester", "First release", true);
        let tag = prj.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.clone()).find(|t| !t.is_empty()).unwrap();
        app.replace_project(prj, None);
        let refusal = ops::rename_released(&app.session.prj, &tag);
        assert!(app.ask_next_revision("rename_device", refusal, move |prj| {
            ops::rename_device(prj, &tag, "-Z99");
            Ok(())
        }));
        let prompt = app.released.take().unwrap();
        app.start_revision(&prompt).unwrap();
        app.session.prj.revisions[1].author.clone()
    };
    let (mut app, _) = released_app();
    // A signed-in project server user signs before the identity.
    app.remote.user = "alice".into();
    app.remote.sign_in.signed_in = true;
    assert_eq!(with_levels(identity(), || start(&mut app)), "alice");
    // Then the identity, then the account name (the creator without one).
    app.remote.user = account_name();
    app.remote.sign_in.signed_in = false;
    assert_eq!(with_levels(identity(), || start(&mut app)), "J. Doe");
    let account = account_name().trim().to_string();
    let expected = if account.is_empty() { "M. Creator".to_string() } else { account };
    assert_eq!(with_levels(Levels::default(), || start(&mut app)), expected);
}

#[test]
fn a_change_that_fails_in_the_next_revision_starts_no_revision() {
    let (mut app, tag) = released_app();
    let refusal = ops::rename_released(&app.session.prj, &tag);
    assert!(!refusal.pages.is_empty() && refusal.can_start_revision());
    // The revision is started on the copy, then the edit fails there: the step is dropped whole.
    let prompt = Prompt { command: "rename_device", refusal, retry: Box::new(|_| Err("no".into())), error: None };
    let error = refused(&mut app.session, |s| start_revision(s, &prompt, "2026-12-03", "T. Tester"));
    assert_eq!(error, "no");
    assert_eq!(app.session.prj.revisions.len(), 1);
}

/// A rename of a device never fails by itself: Start revision starts the revision before it renames, in the same step.
#[test]
fn start_revision_for_a_device_rename_starts_the_revision_first() {
    let (mut app, tag) = released_app();
    let refusal = ops::rename_released(&app.session.prj, &tag);
    let pages = refusal.pages.clone();
    let before = app.session.prj.clone();
    let old = tag.clone();
    let prompt = Prompt {
        command: "rename_device",
        refusal,
        retry: Box::new(move |prj| {
            ops::rename_device(prj, &old, "-KNEW");
            Ok(())
        }),
        error: None,
    };
    one_step(&mut app.session, "rename_device", |s| start_revision(s, &prompt, "2026-12-03", "T. Tester")).unwrap();
    assert_eq!(app.session.prj.revisions.len(), 2, "revision B started");
    assert!(app.session.prj.pages.iter().filter(|pg| pages.contains(&pg.id)).all(|pg| !pg.locked), "its pages unlocked");
    let tags: Vec<&str> = app.session.prj.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.as_str()).collect();
    assert!(tags.contains(&"-KNEW") && !tags.contains(&tag.as_str()), "renamed");
    app.session.undo();
    assert_eq!(app.session.prj, before);
}

#[test]
fn the_prompt_names_the_revision_that_takes_the_change() {
    let (mut app, _) = released_app();
    // Locked by hand, nothing released: revision A is released first, the change goes into B.
    let mut prj = openecraft_core::sample::demo_project();
    prj.pages.iter_mut().for_each(|p| p.locked = true);
    app.replace_project(prj, None);
    assert_eq!(revision::next_name(&app.session.prj), "A");
    assert_eq!(revision::next_for_change(&app.session.prj), "B");
}
