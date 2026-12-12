use super::*;
// uses of the module
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::functions::{self, FunctionDef};
use openecraft_core::model::{PlacedProp, Project};
use openecraft_core::properties::{self, Group, Object, ObjectClass, PropDef};
use openecraft_core::props::{self, Scheme};

fn def(class: ObjectClass, kinds: Vec<ObjectClass>) -> PropDef {
    PropDef { key: "user.x".into(), class, kinds, ..Default::default() }
}

#[test]
fn a_new_class_takes_the_place_of_the_old_one_in_the_kinds() {
    let mut d = def(ObjectClass::Cable, vec![ObjectClass::Device]);
    d.class = ObjectClass::Cable;
    change_class(&mut d, ObjectClass::Device);
    assert_eq!(d.kinds, [ObjectClass::Cable]);
    let mut d = def(ObjectClass::Page, vec![ObjectClass::Device, ObjectClass::Cable]);
    change_class(&mut d, ObjectClass::Device);
    assert_eq!(d.kinds, [ObjectClass::Page, ObjectClass::Cable]);
    let draft = Draft { def: d, ..Default::default() };
    assert!(draft_definition(draft).unwrap().kinds.len() == 2);
}

#[test]
fn a_new_draft_applies_to_its_class_alone_and_an_unchanged_class_adds_nothing() {
    let mut d = def(ObjectClass::Device, vec![ObjectClass::Device]);
    change_class(&mut d, ObjectClass::Device);
    assert_eq!(d.kinds, [ObjectClass::Device]);
    let saved = draft_definition(Draft { def: d, ..Default::default() }).unwrap();
    assert!(saved.kinds.is_empty());
    let mut e = def(ObjectClass::Device, vec![]);
    open_kinds(&mut e);
    assert_eq!(e.kinds, [ObjectClass::Device]);
    // A definition whose kinds leave its class out keeps them.
    let mut f = def(ObjectClass::Device, vec![ObjectClass::Cable]);
    open_kinds(&mut f);
    assert_eq!(f.kinds, [ObjectClass::Cable]);
}

/// The demo with a user defined property, a project function definition and a project placement scheme.
fn with_library() -> Project {
    let mut prj = openecraft_core::sample::demo_project();
    let note = PropDef { key: "user.note".into(), name: "Note".into(), class: ObjectClass::Device, group: Group::User, ..Default::default() };
    properties::define(&mut prj, note).unwrap();
    let relay = FunctionDef { key: "user.relay".into(), name: "Relay".into(), ..Default::default() };
    functions::define(&mut prj, relay).unwrap();
    let plate = Scheme { name: "Plate".into(), entries: vec![PlacedProp { key: "device.tag".into(), size: 2.5, ..Default::default() }], ..Default::default() };
    props::define_scheme(&mut prj, plate).unwrap();
    prj
}

fn session() -> Session {
    Session::new(with_library(), None)
}

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

/// Runs `step`, checks that it wrote one undo step named `name` that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, st: &mut PropertiesUi, name: &str, step: Step) -> Option<String> {
    let before = project(session);
    let rev = session.history.rev;
    let notice = properties_step(session, &plugins(), st, step).unwrap();
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(command(session), name);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    notice
}

/// Runs `step` with `plugins`, which must refuse it: nothing changes and no step is recorded.
fn refused(session: &mut Session, plugins: &Plugins, st: &mut PropertiesUi, step: Step) -> String {
    let (before, rev) = (project(session), session.history.rev);
    let error = properties_step(session, plugins, st, step).unwrap_err();
    assert_eq!(project(session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
    error
}

fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(with_library(), None);
    (app, ctx)
}

fn draw(app: &mut App, ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 900.))), ..Default::default() }, |ui| app.property_db_pane(ui)).drop_without_applying_deltas();
}

#[test]
fn drawing_every_tab_writes_nothing() {
    let (mut app, ctx) = app();
    app.properties_ui.set_draft(Some(Draft { def: def(ObjectClass::Device, vec![ObjectClass::Device]), ..Default::default() }));
    app.properties_ui.function = "user.relay".into();
    app.properties_ui.scheme = "Plate".into();
    let (before, rev, writes) = (project(&app.session), app.session.history.rev, app.session.prj.writes());
    for tab in [Tab::Definitions, Tab::Functions, Tab::Schemes, Tab::Values] {
        app.properties_ui.tab = tab;
        for _ in 0..2 {
            draw(&mut app, &ctx);
        }
        assert_eq!(app.session.prj.writes(), writes, "{tab:?}");
        assert!(!app.session.has_open_ops(), "{tab:?}");
    }
    assert_eq!(app.session.history.rev, rev);
    assert_eq!(project(&app.session), before);
    // Also the built-in function definition and scheme, and a device in the values.
    app.properties_ui.tab = Tab::Functions;
    app.properties_ui.function = functions::all(&app.session.prj).find(|d| d.builtin).unwrap().key.clone();
    draw(&mut app, &ctx);
    app.properties_ui.tab = Tab::Schemes;
    app.properties_ui.scheme = props::all_schemes(&app.session.prj).find(|s| s.builtin).unwrap().name.clone();
    draw(&mut app, &ctx);
    app.properties_ui.tab = Tab::Values;
    app.properties_ui.target = Target::Device;
    draw(&mut app, &ctx);
    assert_eq!(app.session.prj.writes(), writes);
    assert_eq!(project(&app.session), before);
}

#[test]
fn saving_a_draft_is_one_step_and_a_refused_one_keeps_the_draft() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    let draft = Draft { def: PropDef { key: "user.fresh".into(), name: "Fresh".into(), class: ObjectClass::Device, group: Group::User, ..Default::default() }, ..Default::default() };
    st.set_draft(Some(draft.clone()));
    one_step(&mut session, &mut st, "save_user_property", Step::Define(Box::new(draft)));
    assert!(st.draft.is_none(), "saved: the draft is closed");
    assert!(properties::all_defs(&session.prj).any(|d| d.key == "user.fresh"));
    // A definition without a name is refused; the draft stays as it is.
    let nameless = Draft { def: PropDef { key: "user.other".into(), class: ObjectClass::Device, ..Default::default() }, ..Default::default() };
    st.set_draft(Some(nameless.clone()));
    refused(&mut session, &plugins(), &mut st, Step::Define(Box::new(nameless)));
    assert_eq!(st.draft.as_ref().map(|d| d.def.key.as_str()), Some("user.other"));
}

#[test]
fn removing_a_property_runs_its_command_and_refuses_a_row_that_changed() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    let id = session.prj.property_db.properties.iter().find(|d| d.key == "user.note").unwrap().id;
    let wrong = properties::PropId(id.0 + 1);
    refused(&mut session, &plugins(), &mut st, Step::Undefine("user.note".into(), wrong));
    let notice = one_step(&mut session, &mut st, "remove_property_definition", Step::Undefine("user.note".into(), id));
    assert!(notice.is_some_and(|n| n.contains("removed")));
    assert!(properties::all_defs(&session.prj).all(|d| d.key != "user.note"));
}

#[test]
fn the_commands_of_the_properties_plugin_are_refused_when_it_is_switched_off() {
    let mut off = plugins();
    off.set_enabled("properties", false);
    let (mut session, mut st) = (session(), PropertiesUi::default());
    let id = session.prj.property_db.properties.iter().find(|d| d.key == "user.note").unwrap().id;
    for step in [Step::Undefine("user.note".into(), id), Step::DeleteFunction("user.relay".into()), Step::Reapply("Plate".into())] {
        refused(&mut session, &off, &mut st, step);
    }
    // With it on the same steps work.
    st.function = "user.relay".into();
    one_step(&mut session, &mut st, "remove_function_definition", Step::DeleteFunction("user.relay".into()));
    assert!(st.function.is_empty(), "the definition is no longer selected");
    assert!(properties_step(&mut session, &plugins(), &mut st, Step::Reapply("Plate".into())).is_ok());
}

#[test]
fn function_definitions_are_derived_and_given_defaults_in_one_step_each() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction("user.relay".into()));
    assert_ne!(st.function, "user.relay");
    assert!(functions::get(&session.prj, &st.function).is_some_and(|d| !d.builtin), "the new one is selected");
    let builtin = functions::all(&session.prj).find(|d| d.builtin).unwrap().key.clone();
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction(builtin));
    one_step(&mut session, &mut st, "add_function_default", Step::AddDefault("user.relay".into(), "device.rated_power".into()));
    assert!(functions::get(&session.prj, "user.relay").unwrap().defaults.contains_key("device.rated_power"));
    one_step(&mut session, &mut st, "remove_function_default", Step::RemoveDefault("user.relay".into(), "device.rated_power".into()));
    // Another definition than the one shown is refused, and a failing derive does not select anything.
    st.function = "user.relay".into();
    refused(&mut session, &plugins(), &mut st, Step::DeriveFunction("user.gone".into()));
    assert_eq!(st.function, "user.relay");
    refused(&mut session, &plugins(), &mut st, Step::AddDefault("user.gone".into(), "device.rated_power".into()));
    refused(&mut session, &plugins(), &mut st, Step::RemoveDefault("user.relay".into(), "device.rated_power".into()));
}

#[test]
fn schemes_are_made_changed_and_removed_in_one_step_each() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    st.new_scheme = "Fresh".into();
    one_step(&mut session, &mut st, "new_property_scheme", Step::NewScheme("Fresh".into()));
    assert_eq!((st.scheme.as_str(), st.new_scheme.as_str()), ("Fresh", ""));
    let builtin = props::all_schemes(&session.prj).find(|s| s.builtin).unwrap().name.clone();
    one_step(&mut session, &mut st, "duplicate_property_scheme", Step::DuplicateScheme(builtin));
    assert!(props::scheme(&session.prj, &st.scheme).is_some_and(|s| !s.builtin));
    let first = st.scheme.clone();
    one_step(&mut session, &mut st, "add_scheme_property", Step::AddEntry("Plate".into(), "device.rated_power".into()));
    let entries = &props::scheme(&session.prj, "Plate").unwrap().entries;
    assert_eq!(entries.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["device.tag", "device.rated_power"]);
    // The row has to hold the key shown.
    refused(&mut session, &plugins(), &mut st, Step::RemoveEntry("Plate".into(), 0, "device.rated_power".into()));
    refused(&mut session, &plugins(), &mut st, Step::RemoveEntry("Plate".into(), 5, "device.tag".into()));
    one_step(&mut session, &mut st, "remove_scheme_property", Step::RemoveEntry("Plate".into(), 1, "device.rated_power".into()));
    st.scheme = "Plate".into();
    one_step(&mut session, &mut st, "delete_property_scheme", Step::DeleteScheme("Plate".into()));
    assert!(st.scheme.is_empty());
    // A name in use is refused (the scheme is not replaced), a copy of a built-in scheme takes a free name.
    st.new_scheme = "Fresh".into();
    refused(&mut session, &plugins(), &mut st, Step::NewScheme("Fresh".into()));
    assert_eq!(st.new_scheme, "Fresh", "the typed name stays");
    let builtin = props::all_schemes(&session.prj).find(|s| s.builtin).unwrap().name.clone();
    one_step(&mut session, &mut st, "duplicate_property_scheme", Step::DuplicateScheme(builtin.clone()));
    assert_ne!(st.scheme, first, "the second copy has a name of its own");
    assert!(props::scheme(&session.prj, &first).is_some(), "the first copy is kept");
    assert!(st.scheme.contains("(copy 2)"), "{}", st.scheme);
    // A scheme that is not there, an empty name and a built-in one are refused.
    refused(&mut session, &plugins(), &mut st, Step::DeleteScheme("Plate".into()));
    refused(&mut session, &plugins(), &mut st, Step::NewScheme(String::new()));
    refused(&mut session, &plugins(), &mut st, Step::AddEntry("Plate".into(), "device.tag".into()));
}

#[test]
fn placing_a_scheme_again_is_one_step_that_gives_the_count() {
    // A symbol using the scheme with its placed properties taken off.
    let mut prj = with_library();
    let sym = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).next().unwrap();
    sym.scheme = "Plate".into();
    sym.props.clear();
    let (mut session, mut st) = (Session::new(prj, None), PropertiesUi::default());
    let notice = one_step(&mut session, &mut st, "apply_property_scheme", Step::Reapply("Plate".into()));
    assert!(notice.is_some_and(|n| n.contains('1')), "placed again at one symbol");
    refused(&mut session, &plugins(), &mut st, Step::Reapply("Gone".into()));
}

#[test]
fn values_are_set_in_one_step_and_each_refusal_shows_its_error() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    one_step(&mut session, &mut st, "set_property_value", Step::Set(Object::Project, "project.name".into(), "Plant".into()));
    let power = session.prj.pages.iter().flat_map(|p| &p.symbols).find(|s| !s.tag.is_empty()).map(|s| Object::Device(s.tag.clone())).unwrap();
    // Each refusal alone: nothing changes, no step is recorded, the grid shows why; a step that works clears it.
    let cases = [
        ("a value its definition refuses", Step::Set(power.clone(), "device.rated_power".into(), "not a number".into())),
        ("an unknown key", Step::Set(Object::Project, "user.nothing".into(), "x".into())),
        ("an object that is gone", Step::Set(Object::Page(u64::MAX), "page.name".into(), "x".into())),
        ("a key without a format", Step::Freeze(Object::Project, "project.name".into())),
    ];
    for (what, step) in cases {
        let (before, rev) = (project(&session), session.history.rev);
        st.values_grid.error = None;
        let notices = run_steps(&mut session, &plugins(), &mut st, Out { steps: vec![step], ..Default::default() });
        assert!(notices.is_empty(), "{what}: shown in its grid, not told");
        assert!(st.values_grid.error.is_some(), "{what}");
        assert_eq!(project(&session), before, "{what}");
        assert_eq!(session.history.rev, rev, "{what}");
        assert!(!session.has_open_ops(), "{what}");
    }
    let out = Out { steps: vec![Step::Set(Object::Project, "project.name".into(), "Plant 2".into())], ..Default::default() };
    run_steps(&mut session, &plugins(), &mut st, out);
    assert!(st.values_grid.error.is_none(), "a step that works clears the error");
    assert_eq!(session.prj.info.name, "Plant 2");
}

#[test]
fn importing_a_library_is_one_step_that_gives_the_count() {
    let (mut session, mut st) = (Session::new(openecraft_core::sample::demo_project(), None), PropertiesUi::default());
    let library = with_library().property_db.for_export();
    let notice = one_step(&mut session, &mut st, "import_property_library", Step::Import(Box::new(library.clone())));
    assert!(notice.is_some_and(|n| n.starts_with("Imported")));
    assert!(session.prj.property_db.schemes.iter().any(|s| s.name == "Plate"));
    // The same again adds nothing: no step.
    let rev = session.history.rev;
    properties_step(&mut session, &plugins(), &mut st, Step::Import(Box::new(library))).unwrap();
    assert_eq!(session.history.rev, rev);
}

#[test]
fn typing_in_a_definition_or_a_scheme_is_one_step_when_the_typing_ends() {
    let mut session = session();
    let before = project(&session);
    let rev = session.history.rev;
    for text in ["Re", "Relay 2"] {
        let mut def = functions::get(&session.prj, "user.relay").unwrap().clone();
        def.name = text.into();
        open_edit(&mut session, Edit::Function(def)).unwrap();
        let mut scheme = props::scheme(&session.prj, "Plate").unwrap().clone();
        scheme.description = text.into();
        scheme.entries[0].offset.x += 1.0;
        open_edit(&mut session, Edit::Scheme(scheme)).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(functions::get(&session.prj, "user.relay").unwrap().name, "Relay 2");
    assert_eq!(props::scheme(&session.prj, "Plate").unwrap().description, "Relay 2");
    session.undo();
    assert_eq!(project(&session), before);
    // An edit of what is no longer there is refused.
    let mut gone = functions::get(&session.prj, "user.relay").unwrap().clone();
    gone.key = "user.gone".into();
    assert!(open_edit(&mut session, Edit::Function(gone)).is_err());
    assert!(!session.has_open_ops());
}

#[test]
fn a_placement_that_is_not_a_number_does_not_stop_the_edits() {
    let mut prj = with_library();
    prj.property_db.schemes[0].entries[0].offset.x = f32::NAN;
    let mut session = Session::new(prj, None);
    let rev = session.history.rev;
    // The same scheme again is no edit.
    let scheme = props::scheme(&session.prj, "Plate").unwrap().clone();
    assert!(!differ(&scheme, &props::scheme(&session.prj, "Plate").unwrap().clone()));
    open_edit(&mut session, Edit::Scheme(scheme)).unwrap();
    assert!(!session.has_open_ops());
    // A real one is, and so is a step after it.
    let mut scheme = props::scheme(&session.prj, "Plate").unwrap().clone();
    scheme.description = "Own".into();
    open_edit(&mut session, Edit::Scheme(scheme)).unwrap();
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    properties_step(&mut session, &plugins(), &mut PropertiesUi::default(), Step::AddEntry("Plate".into(), "device.rated_power".into())).unwrap();
    assert_eq!(session.history.rev, rev + 2);
}

#[test]
fn a_row_of_the_grid_asks_for_the_step_of_its_object() {
    let obj = Object::Device("-K1".into());
    assert!(matches!(GridEdit::Set("device.note".into(), "x".into()).step(&obj), Step::Set(o, k, v) if o == obj && k == "device.note" && v == "x"));
    assert!(matches!(GridEdit::Freeze("device.note".into()).step(&obj), Step::Freeze(o, k) if o == obj && k == "device.note"));
}

#[test]
fn a_placement_changing_between_infinity_and_not_a_number_is_an_edit() {
    let mut prj = with_library();
    prj.property_db.schemes[0].entries[0].offset.x = f32::INFINITY;
    let mut session = Session::new(prj, None);
    let rev = session.history.rev;
    let scheme = props::scheme(&session.prj, "Plate").unwrap().clone();
    let mut typed = scheme.clone();
    typed.entries[0].offset.x = f32::NAN;
    assert!(differ(&scheme, &typed));
    assert!(!differ(&typed, &typed.clone()), "not a number equals itself");
    open_edit(&mut session, Edit::Scheme(typed)).unwrap();
    assert!(session.has_open_ops());
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert!(props::scheme(&session.prj, "Plate").unwrap().entries[0].offset.x.is_nan());
    session.undo();
    assert!(props::scheme(&session.prj, "Plate").unwrap().entries[0].offset.x.is_infinite());
}

#[test]
fn a_duplicated_definition_given_another_symbol_takes_its_pairs_as_the_command_does() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction("fn.energy_meter_ct".into()));
    let mut def = functions::get(&session.prj, &st.function).unwrap().clone();
    def.symbol = "kwh3".into();
    open_edit(&mut session, Edit::Function(def)).unwrap();
    session.commit(true);
    let args = serde_json::json!({ "key": "user.by_command", "from": "fn.energy_meter_ct", "symbol": "kwh3" });
    openecraft_panes::app::plugins_ui::run_named(&mut session, &plugins(), "define_function", args).unwrap();
    let pane = functions::get(&session.prj, &st.function).unwrap();
    let command = functions::get(&session.prj, "user.by_command").unwrap();
    assert_eq!((pane.through.as_deref(), pane.through_effective()), (command.through.as_deref(), command.through_effective()));
    assert_eq!(pane.through_effective(), ("1:2 3:4 5:6 N:N'", false));
    // Pairs of the built-in definition follow the new symbol in the pane too; pairs that no longer fit are refused.
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction("fn.energy_meter".into()));
    let mut def = functions::get(&session.prj, &st.function).unwrap().clone();
    def.symbol = "kwh3_ct".into();
    open_edit(&mut session, Edit::Function(def.clone())).unwrap();
    session.commit(true);
    assert_eq!(functions::get(&session.prj, &st.function).unwrap().through_effective(), ("", false));
    let mut own = functions::get(&session.prj, &st.function).unwrap().clone();
    own.symbol = "kwh3".into();
    own.through = Some("1:2".into());
    open_edit(&mut session, Edit::Function(own.clone())).unwrap();
    session.commit(true);
    // Pairs that no longer fit stay with the new symbol, marked by the field; the command drops them.
    own.symbol = "kwh3_ct".into();
    open_edit(&mut session, Edit::Function(own)).unwrap();
    session.commit(true);
    let moved = functions::get(&session.prj, &st.function).unwrap();
    assert_eq!((moved.symbol.as_str(), moved.through.as_deref()), ("kwh3_ct", Some("1:2")));
    assert!(functions::refit_through(moved, &functions::through_points(&session.prj, moved)).is_err());
}

#[test]
fn a_kind_that_does_not_pass_the_current_keeps_the_pairs_unused_until_it_passes_again() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction("fn.energy_meter".into()));
    let mut def = functions::get(&session.prj, &st.function).unwrap().clone();
    assert_eq!(def.through.as_deref(), Some("1:2 3:4 5:6 N:N'"));
    def.kind = openecraft_parts::FnKind::Heater;
    open_edit(&mut session, Edit::Function(def)).unwrap();
    session.commit(true);
    let heater = st.function.clone();
    let stored = functions::get(&session.prj, &heater).unwrap().clone();
    assert_eq!((stored.through.as_deref(), stored.through_pairs("kwh3").count()), (Some("1:2 3:4 5:6 N:N'"), 0));
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction(heater.clone()));
    let args = serde_json::json!({ "key": heater, "name": "Heater with a meter's symbol" });
    openecraft_panes::app::plugins_ui::run_named(&mut session, &plugins(), "define_function", args).unwrap();
    // Back to a meter: the pairs apply again.
    let mut def = functions::get(&session.prj, &heater).unwrap().clone();
    def.kind = openecraft_parts::FnKind::Meter;
    open_edit(&mut session, Edit::Function(def)).unwrap();
    session.commit(true);
    assert_eq!(functions::get(&session.prj, &heater).unwrap().through_pairs("kwh3").count(), 4);
}

#[test]
fn connection_points_typed_over_explicit_pairs_are_kept_letter_by_letter() {
    let (mut session, mut st) = (session(), PropertiesUi::default());
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction("fn.energy_meter".into()));
    let mut def = functions::get(&session.prj, &st.function).unwrap().clone();
    def.through = Some("1:2 N:N'".into());
    open_edit(&mut session, Edit::Function(def)).unwrap();
    session.commit(true);
    let typed = "L L' N N'";
    for end in 1..=typed.len() {
        let mut def = functions::get(&session.prj, &st.function).unwrap().clone();
        def.pins = typed[..end].into();
        open_edit(&mut session, Edit::Function(def)).unwrap();
    }
    session.commit(true);
    let def = functions::get(&session.prj, &st.function).unwrap().clone();
    assert_eq!((def.pins.as_str(), def.through.as_deref()), (typed, Some("1:2 N:N'")));
    assert!(functions::refit_through(&def, &functions::through_points(&session.prj, &def)).is_err(), "marked by the field");
    // Pairs that no longer fit do not stop a copy.
    let stale = st.function.clone();
    one_step(&mut session, &mut st, "derive_function_definition", Step::DeriveFunction(stale.clone()));
    assert_eq!(functions::get(&session.prj, &st.function).unwrap().through.as_deref(), Some("1:2 N:N'"));
    st.function = stale;
    // Rewritten for the new points: valid again.
    let mut def = def;
    def.through = Some("L:L' N:N'".into());
    open_edit(&mut session, Edit::Function(def)).unwrap();
    session.commit(true);
    assert_eq!(functions::get(&session.prj, &st.function).unwrap().through.as_deref(), Some("L:L' N:N'"));
}
