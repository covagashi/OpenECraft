use super::*;
// uses of the module
use openecraft_i18n::tr;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::electrofluid::{self};
use openecraft_core::fluid::{self, Medium};
use openecraft_core::model::Wire;

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

#[test]
fn the_pane_draws_every_tab_without_asking_the_app() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let plugins = plugins();
    let rev = session.history.rev;
    let ctx = egui::Context::default();
    for tab in [Tab::Hoses, Tab::Groups, Tab::ElectroFluid, Tab::Loops] {
        let mut st = ProcessUi { tab, ..Default::default() };
        let mut out = ProcessOut::default();
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
            out = process_pane(&mut session, &plugins, &mut st, ui);
        })
        .drop_without_applying_deltas();
        assert!(out.report.is_none() && out.jump.is_none());
        assert!(!session.has_open_ops(), "drawing writes nothing");
    }
    assert_eq!(session.history.rev, rev);
}

#[test]
fn each_action_is_one_undo_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let plugins = plugins();
    let mut st = ProcessUi::default();
    let start = (session.prj.fluid.clone(), session.prj.pct_loops.clone());
    let mut rev = session.history.rev;
    for action in [Action::AddGroup, Action::AddLoop, Action::DefineLoop("900".into()), Action::RemoveLoop("900".into()), Action::RemoveGroup(0)] {
        let before = (session.prj.fluid.clone(), session.prj.pct_loops.clone());
        process_action(&mut session, &plugins, &mut st, action.clone());
        assert_eq!(session.history.rev, rev + 1, "{action:?}");
        assert_ne!((session.prj.fluid.clone(), session.prj.pct_loops.clone()), before, "{action:?}");
        rev = session.history.rev;
    }
    assert!(session.prj.fluid.groups.is_empty());
    assert_eq!(session.prj.pct_loops.len(), start.1.len() + 1);
    for _ in 0..5 {
        session.undo();
    }
    assert_eq!((session.prj.fluid.clone(), session.prj.pct_loops.clone()), start);
}

#[test]
fn typing_stays_open_and_becomes_one_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let plugins = plugins();
    let mut st = ProcessUi::default();
    let start = session.prj.fluid.clone();
    let rev = session.history.rev;
    for c in ["A", "B"] {
        let mut f = session.prj.fluid.clone();
        f.color.push_str(c);
        open_fluid(&mut session, f);
    }
    assert!(session.has_open_ops());
    assert_eq!(session.history.rev, rev);
    // An action commits the typing first: two steps.
    process_action(&mut session, &plugins, &mut st, Action::AddGroup);
    assert_eq!(session.history.rev, rev + 2);
    session.undo();
    assert_eq!(session.prj.fluid.color, format!("{}AB", start.color));
    session.undo();
    assert_eq!(session.prj.fluid, start);
}

fn press() -> openecraft_core::model::Project {
    let press = openecraft_core::sample::EXAMPLES.iter().find(|e| e.key == "pneumatic_press").expect("the press example");
    (press.build)()
}

#[test]
fn synchronize_runs_the_command_as_one_step() {
    let mut prj = press();
    prj.fluid.links.clear();
    let mut session = Session::new(prj, None);
    let mut st = ProcessUi::default();
    let rev = session.history.rev;
    process_action(&mut session, &plugins(), &mut st, Action::Synchronize);
    assert_eq!(session.history.rev, rev + 1);
    assert!(electrofluid::linked(&session.prj, "-QM1").iter().any(|t| t == "-MB1"), "{}", st.message);
    session.undo();
    assert!(session.prj.fluid.links.is_empty());
    // With the plugin switched off the pane says so and changes nothing.
    let mut off = plugins();
    off.set_enabled("process", false);
    let rev = session.history.rev;
    process_action(&mut session, &off, &mut st, Action::Synchronize);
    assert_eq!(st.message, tr("The plugin of process engineering is switched off"));
    assert_eq!(session.history.rev, rev);
}

#[test]
fn hose_properties_change_the_wires_in_one_step() {
    let mut session = Session::new(press(), None);
    let open = openecraft_core::netlist::Netlist::build(&session.prj, false);
    let name = fluid::fluid_nets(&session.prj, &open).into_iter().next().expect("the press has hoses").net;
    let net = open.nets.iter().find(|n| n.name == name).unwrap().clone();
    let steps = session.history.undo_steps();
    let start = session.prj.clone();
    let wire = |s: &Session| net.wires.iter().map(|(pi, id)| s.prj.pages[*pi].wires.iter().find(|w| w.id == *id).unwrap().clone()).collect::<Vec<_>>();
    let first = wire(&session)[0].clone();
    let props = |color: &str| HoseProps { medium: first.medium, size: first.cross_section.clone(), color: color.into(), length: first.length, hose: first.hose.clone() };
    // Frames of typing: the edit stays open, one step at the commit.
    for (color, number) in [("B", "H"), ("BU", "H 9"), ("light blue ", " H 9")] {
        let p = props(color);
        openecraft_panes::app::open_copy(&mut session, |prj| {
            edit_hose(prj, &net, Some(&p), Some(number));
            Ok(())
        })
        .unwrap();
    }
    assert!(session.commit(true));
    assert_eq!(session.history.undo_steps(), steps + 1);
    let points = openecraft_core::conndef::Index::all(&session.prj);
    assert!(wire(&session).iter().all(|w| w.color == "light blue"));
    assert_eq!(openecraft_core::wirenum::number_in(&session.prj, &points, &net), "H 9", "on a definition point");
    assert!(openecraft_core::wirenum::fixed_in(&session.prj, &points, &net));
    // The point placed for the number came through the ops of a copy: a new ID is another one.
    let new = openecraft_core::model::Project::clone(&session.prj).new_id();
    assert!(!session.prj.object_ids().contains(&new));
    session.undo();
    assert_eq!(session.prj.pages, start.pages);
}

#[test]
fn the_hose_form_sets_what_changed() {
    let mut prj = press();
    let open = openecraft_core::netlist::Netlist::build(&prj, false);
    let name = fluid::fluid_nets(&prj, &open).into_iter().next().unwrap().net;
    let net = open.nets.iter().find(|n| n.name == name).unwrap().clone();
    let number = |prj: &openecraft_core::model::Project| openecraft_core::wirenum::number_of(prj, &net);
    edit_hose(&mut prj, &net, None, Some(" H 9 "));
    assert_eq!(number(&prj), "H 9");
    let p = HoseProps { medium: Some(Medium::ALL[0]), size: " 8 mm ".into(), color: "light blue".into(), length: 2.5, hose: None };
    // The colour alone keeps the number.
    edit_hose(&mut prj, &net, Some(&p), None);
    let w = prj.pages[net.wires[0].0].wires.iter().find(|w| w.id == net.wires[0].1).unwrap();
    assert_eq!((w.color.as_str(), w.cross_section.as_str(), w.length, number(&prj).as_str()), ("light blue", "8 mm", 2.5, "H 9"));
    // An empty number is none; the properties stay.
    edit_hose(&mut prj, &net, None, Some("  "));
    assert_eq!(number(&prj), "");
    let mut w = Wire::default();
    set_hose(&mut w, &p);
    assert_eq!((w.color.as_str(), w.cross_section.as_str()), ("light blue", "8 mm"));
}

/// Regression: the form shows the number of the hose's definition point, so a number typed
/// goes to the point too.
#[test]
fn a_hose_number_typed_goes_to_its_definition_point() {
    use openecraft_core::model::ConnDef;
    let mut prj = press();
    let open = openecraft_core::netlist::Netlist::build(&prj, false);
    let name = fluid::fluid_nets(&prj, &open).into_iter().next().expect("the press has hoses").net;
    let net = open.nets.iter().find(|n| n.name == name).unwrap().clone();
    let (pi, line) = net.wires[0];
    let pos = prj.pages[pi].wires.iter().find(|w| w.id == line).unwrap().at_share(0.5);
    let id = prj.new_id();
    let mut cd = ConnDef { id, pos, line, number: "H7".into(), ..Default::default() };
    cd.bind(&prj.pages[pi].wires);
    prj.pages[pi].conn_defs.push(cd);
    let mut session = Session::new(prj, None);
    let number = |s: &Session| openecraft_core::wirenum::number_of(&s.prj, &net);
    assert_eq!(number(&session), "H7");
    openecraft_panes::app::open_copy(&mut session, |prj| {
        edit_hose(prj, &net, None, Some(" H9 "));
        Ok(())
    })
    .unwrap();
    assert_eq!(number(&session), "H9");
    assert!(session.prj.pages[pi].conn_defs.iter().any(|c| c.id == id && c.number == "H9"), "on the point placed by hand");
    assert!(session.commit(true));
    session.undo();
    assert_eq!(number(&session), "H7");
}
