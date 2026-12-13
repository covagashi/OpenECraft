use super::*;
// uses of the module
use super::super::App;
use openecraft_core::block_format::SetSizes;
use openecraft_core::format_lang::{Elements, List};
use openecraft_core::model::Project;
use openecraft_core::properties::{self, FormatDef, ObjectClass, PropDef};
use openecraft_core::engine::Origin;

const LABEL: &str = "-- the label\n\"K:\" & user.code";

/// The demo project with a property `user.code` and the block property `user.label`.
fn app() -> App {
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    app.session.edit(Origin::Editor, "define_property", |prj| {
        properties::define(prj, PropDef { key: "user.code".into(), name: "Code".into(), class: ObjectClass::Device, ..Default::default() }).unwrap();
        let format = FormatDef { text: LABEL.into(), ..Default::default() };
        properties::define(prj, PropDef { key: "user.label".into(), name: "Label".into(), class: ObjectClass::Device, format, ..Default::default() }).unwrap();
    });
    app
}

fn label(app: &App) -> &PropDef {
    properties::def(&app.session.prj, "user.label").unwrap()
}

/// The text of the label with its first part set as in the Elements tab.
fn edited(text: &str) -> String {
    let mut els = Elements::of(text).unwrap();
    els.set(0, "\"Code: \"").unwrap();
    els.text()
}

#[test]
fn saving_a_definition_is_one_undo_step_and_keeps_its_comment() {
    let mut app = app();
    let steps = app.session.history.undo_steps();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    assert_eq!((draft.text.as_str(), draft.project), (LABEL, crate::projects::MAIN));
    draft.text = edited(&draft.text);
    app.save_format(&draft).unwrap();
    assert_eq!(label(&app).format.text, "-- the label\n\"Code: \" & user.code", "the comment and the layout stay");
    assert!(!label(&app).format.bindings.is_empty(), "the new text is bound");
    assert_eq!(app.session.history.undo_steps(), steps + 1);
    app.session.undo();
    assert_eq!(label(&app).format.text, LABEL);
}

#[test]
fn a_format_changed_meanwhile_is_not_saved() {
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    draft.text = edited(&draft.text);
    app.session.edit(Origin::Editor, "define_property", |prj| {
        let mut d = properties::def(prj, "user.label").unwrap().clone();
        d.format = FormatDef { text: "user.code".into(), ..Default::default() };
        properties::define(prj, d).unwrap();
    });
    let (before, steps) = (app.session.prj.clone(), app.session.history.undo_steps());
    assert!(app.save_format(&draft).is_err());
    assert_eq!(app.session.prj, before);
    assert_eq!(app.session.history.undo_steps(), steps);
}

#[test]
fn a_property_draft_gets_the_text_and_the_project_stays() {
    let mut app = app();
    app.properties_ui.edit(label(&app).clone());
    app.open_format_of_draft();
    let mut draft = app.format.take().unwrap();
    assert_eq!(draft.target, Target::PropertyDraft(app.properties_ui.draft_gen()));
    draft.text = edited(&draft.text);
    let (before, steps) = (app.session.prj.clone(), app.session.history.undo_steps());
    app.save_format(&draft).unwrap();
    assert_eq!(app.session.prj, before);
    assert_eq!(app.session.history.undo_steps(), steps);
    let d = app.properties_ui.draft_def(crate::projects::MAIN).unwrap();
    assert_eq!(d.format.text, draft.text);
    assert!(d.format.bindings.is_empty(), "the bindings of the old text are dropped");
    // The draft changed since: a second save of the old dialog is refused.
    assert!(app.save_format(&Draft { text: LABEL.into(), ..draft }).is_err());
}

#[test]
fn the_command_opens_a_definition_with_a_format() {
    let mut app = app();
    assert!(app.cmd_enabled(crate::commands::Cmd::EditFormat));
    app.open_format_any();
    assert_eq!(app.format.as_ref().map(|d| d.target.clone()), Some(Target::Definition("user.label".into())));
}

#[test]
fn a_definition_being_edited_in_the_property_database_opens_as_that_draft() {
    let mut app = app();
    app.properties_ui.edit(label(&app).clone());
    app.open_format("user.label");
    assert_eq!(app.format.as_ref().map(|d| d.target.clone()), Some(Target::PropertyDraft(app.properties_ui.draft_gen())));
}

#[test]
fn saving_a_definition_gives_its_draft_in_the_property_database_the_new_text() {
    let mut app = app();
    app.open_format("user.label");
    app.properties_ui.edit(label(&app).clone());
    let mut draft = app.format.take().unwrap();
    draft.text = edited(&draft.text);
    app.save_format(&draft).unwrap();
    assert_eq!(app.properties_ui.draft_def(crate::projects::MAIN).unwrap().format.text, draft.text, "saving the draft later keeps the new text");
}

#[test]
fn a_replaced_draft_of_the_property_database_does_not_take_the_text() {
    let mut app = app();
    app.properties_ui.edit(label(&app).clone());
    app.open_format_of_draft();
    let mut draft = app.format.take().unwrap();
    draft.text = edited(&draft.text);
    // The same definition opened again is another draft, with the same text.
    app.properties_ui.edit(label(&app).clone());
    assert!(app.save_format(&draft).is_err());
    assert_eq!(app.properties_ui.draft_def(crate::projects::MAIN).unwrap().format.text, LABEL);
}

#[test]
fn the_check_follows_the_project_and_the_class_of_the_definition() {
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    draft.text = "user.later".into();
    let def = app.format_def(&draft).unwrap();
    assert!(!draft.checked(&app.session.prj, app.session.history.state(), &def).errors.is_empty());
    app.session.edit(Origin::Editor, "define_property", |prj| properties::define(prj, PropDef { key: "user.later".into(), name: "Later".into(), class: ObjectClass::Device, ..Default::default() })).unwrap();
    assert!(draft.checked(&app.session.prj, app.session.history.state(), &def).errors.is_empty(), "checked again after the edit");
    let page = PropDef { class: ObjectClass::Page, kinds: vec![ObjectClass::Page], ..def };
    assert!(!draft.checked(&app.session.prj, app.session.history.state(), &page).errors.is_empty(), "a page has no property user.later");
}

#[test]
fn a_refused_row_stays_typed_and_blocks_saving_until_an_edit_succeeds() {
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    draft.editing = Some((List::Items, 0, String::new(), "(".into()));
    apply(&mut draft, RowEdit::Set(List::Items, 0, String::new(), "(".into()));
    assert!(draft.error.is_some() && draft.editing.is_some());
    assert_eq!(draft.text, LABEL);
    let before = app.session.prj.clone();
    assert!(app.save_format(&draft).is_err());
    assert_eq!(app.session.prj, before);
    // The rows move: what was typed for the first one is dropped.
    apply(&mut draft, RowEdit::Move(List::Items, 1, 0));
    assert!(draft.error.is_none() && draft.editing.is_none());
    assert_eq!(Elements::of(&draft.text).unwrap().items()[0].text, "user.code");
}

#[test]
fn a_key_the_format_cannot_write_is_refused() {
    assert!(representable("user.code"));
    assert!(!representable("user.my-key") && !representable("if"));
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    apply(&mut draft, RowEdit::Pick(1, "user.my-key".into()));
    assert!(draft.error.is_some());
    assert_eq!(draft.text, LABEL);
    draft.text.clear();
    apply(&mut draft, RowEdit::AddProperty("user.my-key".into()));
    assert!(draft.text.is_empty());
    apply(&mut draft, RowEdit::AddProperty("user.code".into()));
    assert_eq!(draft.text, "user.code");
}

#[test]
fn a_viewer_cannot_save_a_format() {
    use openecraft_core::collab::{Opened, Session, Shared, Snapshot};
    let mut app = app();
    let opened = Opened { session: Session { user: "anna".into(), session: "s1".into() }, first_id: 100, snapshot: Snapshot::default(), rights: Vec::new() };
    app.remote.shared = Some(Shared::open("plant", opened).0);
    app.remote.role = Some(openecraft_core::collab::ProjectRole::Viewer);
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    draft.text = edited(&draft.text);
    let before = app.session.prj.clone();
    assert!(app.save_format(&draft).is_err());
    assert_eq!(app.session.prj, before);
}

fn frame(app: &mut App, ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 700.))), ..Default::default() }, |ui| {
        app.dialogs.begin(false, &[]);
        app.format_window(ui.ctx());
    })
    .drop_without_applying_deltas();
}

#[test]
fn the_dialog_works_on_its_own_project_and_closes_with_it() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.open_format("user.label");
    let mut other = Project::new_default();
    other.info.name = "Other".into();
    app.open_project_window(other, None);
    let n = *app.projects.ids().last().unwrap();
    app.activate(n);
    frame(&mut app, &ctx);
    assert_eq!(app.current, n, "the project in front comes back");
    let draft = app.format.as_ref().unwrap();
    assert_eq!(draft.project, crate::projects::MAIN);
    assert!(draft.checked.is_some(), "the definition is found in its own project");
    app.format.as_mut().unwrap().project = n + 1;
    frame(&mut app, &ctx);
    assert!(app.format.is_none(), "a project that is gone closes the dialog");
}

#[test]
fn opening_again_keeps_what_is_typed() {
    let mut app = app();
    app.session.edit(Origin::Editor, "define_property", |prj| {
        let format = FormatDef { text: "user.code".into(), ..Default::default() };
        properties::define(prj, PropDef { key: "user.other".into(), name: "Other".into(), class: ObjectClass::Device, format, ..Default::default() }).unwrap();
    });
    app.open_format("user.label");
    let typed = edited(LABEL);
    app.format.as_mut().unwrap().text = typed.clone();
    for open in [App::open_format_any as fn(&mut App), |app: &mut App| app.open_format("user.label"), |app: &mut App| app.open_format("user.other")] {
        open(&mut app);
        let draft = app.format.as_ref().unwrap();
        assert_eq!((&draft.target, draft.text.as_str()), (&Target::Definition("user.label".into()), typed.as_str()));
    }
    assert!(app.format.as_ref().unwrap().error.is_some(), "asking for another property says why it stays");
    // A row being typed counts as unsaved too.
    let draft = app.format.as_mut().unwrap();
    (draft.text, draft.editing) = (LABEL.into(), Some((List::Items, 0, String::new(), "\"x\"".into())));
    app.open_format("user.other");
    assert!(app.format.as_ref().unwrap().editing.is_some());
    // With nothing typed another property opens.
    app.format.as_mut().unwrap().editing = None;
    app.open_format("user.other");
    assert_eq!(app.format.as_ref().unwrap().target, Target::Definition("user.other".into()));
}

#[test]
fn the_draft_of_another_project_in_the_property_database_is_left_alone() {
    let mut app = app();
    // The property database showed another project when its draft was opened.
    app.properties_ui.project = crate::projects::MAIN + 1;
    app.properties_ui.edit(label(&app).clone());
    app.properties_ui.project = crate::projects::MAIN;
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    assert_eq!(draft.target, Target::Definition("user.label".into()), "the project's own definition opens");
    draft.text = edited(&draft.text);
    app.save_format(&draft).unwrap();
    assert_eq!(label(&app).format.text, draft.text);
    assert!(app.properties_ui.draft_def(crate::projects::MAIN).is_none());
    assert_eq!(app.properties_ui.draft_def(crate::projects::MAIN + 1).unwrap().format.text, LABEL, "the other project's draft keeps its text");
}

#[test]
fn a_typed_row_is_applied_before_a_button_of_the_same_frame() {
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    // Typed into the first part, then Delete of the second clicked: both in one frame.
    draft.editing = Some((List::Items, 0, String::new(), "\"Code: \"".into()));
    apply_all(&mut draft, vec![RowEdit::Remove(List::Items, 1), RowEdit::Set(List::Items, 0, String::new(), "\"Code: \"".into())]);
    assert!(draft.editing.is_none() && draft.error.is_none());
    let items: Vec<String> = Elements::of(&draft.text).unwrap().items().iter().map(|e| e.text.clone()).collect();
    assert_eq!(items, ["\"Code: \""]);
    // A refused text keeps its field, and the click is not applied.
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    draft.editing = Some((List::Items, 0, String::new(), "(".into()));
    apply_all(&mut draft, vec![RowEdit::Move(List::Items, 1, 0), RowEdit::Set(List::Items, 0, String::new(), "(".into())]);
    assert!(draft.editing.is_some() && draft.error.is_some());
    assert_eq!(draft.text, LABEL);
}

#[test]
fn the_sizes_of_the_sets_are_taken_once_per_state() {
    let mut app = app();
    app.open_format("user.label");
    let mut draft = app.format.take().unwrap();
    let def = app.format_def(&draft).unwrap();
    let state = app.session.history.state();
    draft.checked(&app.session.prj, state, &def);
    // A stand-in for the sizes shows they are not taken again while the state stays.
    let fake = SetSizes { functions: 1000, connection_points: 1, target: 1, device_parts: 1 };
    draft.sizes = Some((state, fake));
    draft.text = "count(device_functions)".into();
    let kept = draft.checked(&app.session.prj, state, &def).cost;
    (draft.sizes, draft.checked) = (Some((state + 1, fake)), None);
    let fresh = draft.checked(&app.session.prj, state, &def).cost;
    assert!(kept > fresh, "{kept} with the sizes kept, {fresh} with the project's");
}

#[test]
fn a_format_changed_meanwhile_is_followed_or_said_at_once() {
    let mut draft = Draft::new(Target::Definition("user.label".into()), crate::projects::MAIN, LABEL);
    assert!(!draft.follow(LABEL));
    // Nothing typed: the dialog takes the stored text.
    assert!(!draft.follow("user.code"));
    assert_eq!((draft.opened.as_str(), draft.text.as_str()), ("user.code", "user.code"));
    // What is typed stays, and the dialog says that the format changed.
    draft.text = "\"x\"".into();
    assert!(draft.follow(LABEL));
    assert_eq!((draft.opened.as_str(), draft.text.as_str()), ("user.code", "\"x\""));
    draft.text = "user.code".into();
    draft.editing = Some((List::Items, 0, String::new(), "(".into()));
    assert!(draft.follow(LABEL), "a row being typed counts as typed");
}

#[test]
fn the_open_dialog_follows_an_undo_until_something_is_typed() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.session.edit(Origin::Editor, "define_property", |prj| {
        let mut d = properties::def(prj, "user.label").unwrap().clone();
        d.format = FormatDef { text: "user.code".into(), ..Default::default() };
        properties::define(prj, d).unwrap();
    });
    app.open_format("user.label");
    app.session.undo();
    frame(&mut app, &ctx);
    let draft = app.format.as_mut().unwrap();
    assert_eq!((draft.opened.as_str(), draft.text.as_str()), (LABEL, LABEL));
    draft.text = "\"x\"".into();
    app.session.redo();
    frame(&mut app, &ctx);
    let draft = app.format.take().unwrap();
    assert_eq!((draft.opened.as_str(), draft.text.as_str()), (LABEL, "\"x\""));
    assert!(app.save_format(&draft).is_err());
}

#[test]
fn the_dialog_closes_with_its_own_project_only() {
    let mut app = app();
    app.open_format("user.label");
    app.close_format(crate::projects::MAIN + 1);
    assert!(app.format.is_some(), "another project was replaced");
    app.close_format(crate::projects::MAIN);
    assert!(app.format.is_none());
}
