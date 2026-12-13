use super::*;
// uses of the module
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::macros::{MacroKind, MacroLibrary};
use openecraft_core::model::Project;
use openecraft_core::preplanning::{self as pp};
use openecraft_i18n::tr;
use openecraft_core::macros::from_page;
use openecraft_core::preplanning::{PlannedDevice, Segment};

fn frame(session: &mut Session, plugins: &Plugins, st: &mut PreplanningUi, macros: &MacroLibrary) -> PreplanningOut {
    let mut out = PreplanningOut::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = preplanning_pane(session, plugins, st, macros, ui);
    })
    .drop_without_applying_deltas();
    out
}

/// The demo project with the segment Plant holding the device -M1 with a page macro, and a page macro library.
fn setup() -> (Session, u64, MacroLibrary) {
    let mut prj = openecraft_core::sample::demo_project();
    let mut m = from_page(&prj.pages[1], "Motor DOL");
    m.kind = MacroKind::Page;
    let plant = pp::add_segment(&mut prj, 0, "Plant");
    pp::segment_mut(&mut prj, plant).unwrap().devices.push(PlannedDevice { tag: "-M50".into(), macro_name: "Motor DOL".into(), ..Default::default() });
    (Session::new(prj, None), plant, MacroLibrary { macros: vec![m] })
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// Runs `action`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, plugins: &Plugins, st: &mut PreplanningUi, macros: &MacroLibrary, action: Action) {
    let before = project(session);
    let rev = session.history.rev;
    preplanning_action(session, plugins, st, macros, action.clone());
    let after = project(session);
    assert_ne!(after, before, "{action:?} changed the project: {}", st.message);
    assert_eq!(session.history.rev, rev + 1, "{action:?} is one undo step");
    session.undo();
    assert_eq!(project(session), before, "{action:?}");
    session.redo();
    assert_eq!(project(session), after, "{action:?}");
}

#[test]
fn the_pane_shows_a_segment_without_asking_the_app_or_writing() {
    let (mut session, plant, macros) = setup();
    let plugins = Plugins::new(Vec::<String>::new());
    let rev = session.history.rev;
    let mut st = PreplanningUi { selected: Some(plant), ..Default::default() };
    let out = frame(&mut session, &plugins, &mut st, &macros);
    assert!(!out.import && out.export.is_none());
    assert_eq!(st.selected, Some(plant));
    assert_eq!((session.history.rev, session.has_open_ops()), (rev, false));
    // A power that is no number (never equal to itself) is no edit of a frame.
    session.prj.test_edit().preplanning.segments[0].devices[0].power = f32::NAN;
    session.commit(true);
    let rev = session.history.rev;
    frame(&mut session, &plugins, &mut st, &macros);
    frame(&mut session, &plugins, &mut st, &macros);
    assert_eq!((session.history.rev, session.has_open_ops(), st.message.as_str()), (rev, false, ""));
}

#[test]
fn every_action_is_one_undo_step() {
    let (mut session, plant, macros) = setup();
    let plugins = Plugins::new(Vec::<String>::new());
    let mut st = PreplanningUi::default();
    let run = |session: &mut Session, st: &mut PreplanningUi, a: Action| one_step(session, &plugins, st, &macros, a);
    run(&mut session, &mut st, Action::AddSegment(None));
    let top = st.selected.unwrap();
    assert_eq!(pp::path(&session.prj, top), tr_fmt!("Segment {}", 1));
    run(&mut session, &mut st, Action::AddSegment(Some(plant)));
    let sub = st.selected.unwrap();
    assert_eq!(pp::path(&session.prj, sub), format!("Plant/{}", tr_fmt!("Segment {}", 1)));
    run(&mut session, &mut st, Action::AddDevice(plant));
    let tags = |s: &Session, id| pp::segment(&s.prj, id).unwrap().devices.iter().map(|d| d.tag.clone()).collect::<Vec<_>>();
    assert_eq!(tags(&session, plant), ["-M50", "-M1"]);
    // A tag cleared in its field: the row is still removed.
    let mut pre = session.prj.preplanning.clone();
    pre.segments[0].devices[1].tag.clear();
    open_edit(&mut session, &mut st, pre);
    session.commit(true);
    run(&mut session, &mut st, Action::RemoveDevice(plant, 1));
    assert_eq!(tags(&session, plant), ["-M50"]);
    run(&mut session, &mut st, Action::SaveTemplate(plant, " Pump ".into()));
    assert_eq!(session.prj.preplanning.templates[0].name, "Pump");
    run(&mut session, &mut st, Action::ApplyTemplate(sub, "Pump".into()));
    assert_eq!((tags(&session, sub), st.message.clone()), (vec!["-M50".to_string()], tr_fmt!("{} devices added", 1)));
    let pages = session.prj.pages.len();
    run(&mut session, &mut st, Action::Generate(Some(plant)));
    assert!(session.prj.pages.len() > pages);
    assert_eq!(st.message, tr_fmt!("{} pages generated", session.prj.pages.len() - pages));
    run(&mut session, &mut st, Action::RemoveSegment(plant));
    assert_eq!(session.prj.preplanning.segments.iter().map(|s| s.id).collect::<Vec<_>>(), [top]);
    assert_eq!(st.selected, None);
    let rows = pp::sheet(&{
        let mut other = openecraft_core::sample::demo_project();
        pp::add_segment(&mut other, 0, "Hall");
        let hall = other.preplanning.segments[0].id;
        pp::segment_mut(&mut other, hall).unwrap().devices.push(PlannedDevice { tag: "-M7".into(), ..Default::default() });
        other
    });
    let before = (project(&session), session.history.rev);
    assert_eq!(import(&mut session, &rows), Ok((1, 1, 0)));
    assert_eq!(session.history.rev, before.1 + 1);
    session.undo();
    assert_eq!(project(&session), before.0);
}

#[test]
fn typing_in_a_field_is_one_open_edit_and_one_undo_step_when_the_field_is_left() {
    let (mut session, plant, _) = setup();
    let before = project(&session);
    let rev = session.history.rev;
    let mut st = PreplanningUi::default();
    // Typing the name over several frames, then the next field takes the focus.
    for (name, done) in [("P", false), ("Pu", false), ("Pump house", true)] {
        let mut pre = session.prj.preplanning.clone();
        pre.segments[0].name = name.into();
        Edited { changed: true, done: false }.apply(&mut session, &mut st, pre);
        assert_eq!(session.history.rev, rev, "open while typing");
        let same = session.prj.preplanning.clone();
        Edited { changed: false, done }.apply(&mut session, &mut st, same);
    }
    assert_eq!((session.history.rev, session.has_open_ops()), (rev + 1, false));
    let named = project(&session);
    // Dragging the power: one more step.
    for _ in 0..3 {
        let mut pre = session.prj.preplanning.clone();
        pre.segments[0].devices[0].power += 1.0;
        Edited { changed: true, done: false }.apply(&mut session, &mut st, pre);
    }
    assert!(session.commit(true) && st.message.is_empty());
    assert_eq!(session.history.rev, rev + 2);
    let s = pp::segment(&session.prj, plant).unwrap();
    assert_eq!((s.name.as_str(), s.devices[0].power), ("Pump house", 3.0));
    session.undo();
    assert_eq!(project(&session), named);
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn refused_actions_change_nothing_and_say_why() {
    let (mut session, plant, macros) = setup();
    let mut plugins = Plugins::new(Vec::<String>::new());
    let mut st = PreplanningUi::default();
    // Repeated paths, repeated ids and id 0, as old files may have them; and a device tag twice.
    {
        let pre = &mut session.prj.test_edit().preplanning;
        pre.segments.push(Segment { id: 900, name: "Plant".into(), ..Default::default() });
        pre.segments.push(Segment { id: 901, name: "Twin".into(), ..Default::default() });
        pre.segments.push(Segment { id: 901, name: "Twin".into(), ..Default::default() });
        pre.segments.push(Segment { id: 0, name: "Zero".into(), ..Default::default() });
        pre.segments.push(Segment { id: 902, name: "Tags".into(), devices: vec![PlannedDevice { tag: "-M1".into(), ..Default::default() }; 2], ..Default::default() });
        // The plugin trims the path it is given: "Unit " would name "Unit".
        pre.segments.push(Segment { id: 903, name: "Unit ".into(), ..Default::default() });
        pre.segments.push(Segment { id: 904, name: "Unit".into(), ..Default::default() });
    }
    session.commit(true);
    let (before, rev) = (project(&session), session.history.rev);
    let cases = [
        (Action::RemoveSegment(plant), tr_fmt!("There are several segments {}: rename one of them", "Plant")),
        (Action::AddSegment(Some(901)), tr_fmt!("Segment {} shares its id with another segment and cannot be changed here", "Twin")),
        (Action::AddSegment(Some(0)), tr_fmt!("Segment {} shares its id with another segment and cannot be changed here", "Zero")),
        (Action::RemoveSegment(903), tr_fmt!("There are several segments {}: rename one of them", "Unit ")),
        (Action::Generate(Some(901)), tr_fmt!("Segment {} shares its id with another segment and cannot be changed here", "Twin")),
        (Action::RemoveSegment(0), tr_fmt!("Segment {} shares its id with another segment and cannot be changed here", "Zero")),
        (Action::RemoveDevice(902, 0), tr_fmt!("There are several planned devices {} in the segment: change the tag of one of them", "-M1")),
        (Action::ApplyTemplate(902, "None".into()), tr_fmt!("No segment template named {}", "None")),
        (Action::RemoveSegment(4242), tr("Unknown segment").to_string()),
    ];
    // The whole pane draws the project, tree included.
    frame(&mut session, &plugins, &mut st, &macros);
    assert_eq!((project(&session), session.history.rev), (before.clone(), rev));
    for (action, why) in cases {
        preplanning_action(&mut session, &plugins, &mut st, &macros, action.clone());
        assert_eq!(st.message, why, "{action:?}");
        assert_eq!((project(&session), session.history.rev), (before.clone(), rev), "{action:?}");
    }
    // The fields of a segment that shares its id are not edited.
    st.selected = Some(901);
    let mut pre = session.prj.preplanning.clone();
    let mut actions = Vec::new();
    egui::Context::default().run_ui(egui::RawInput::default(), |ui| preplanning_segment(&session, &mut st, &macros, &mut pre, &mut Edited::default(), &mut actions, ui)).drop_without_applying_deltas();
    assert_eq!(pre, session.prj.preplanning);
    plugins.set_enabled("preplanning", false);
    preplanning_action(&mut session, &plugins, &mut st, &macros, Action::AddSegment(None));
    assert_eq!(st.message, tr("The pre-planning plugin is switched off"));
    assert_eq!((project(&session), session.history.rev), (before, rev));
}
