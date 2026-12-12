use super::*;
// uses of the module
use super::super::App;
use crate::session::Session;
use openecraft_core::engine::Origin;
use openecraft_core::report_blocks::{self, ReportBlock};

#[test]
fn the_pane_lists_blocks_without_writing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    session.edit(Origin::Editor, "edit_report_blocks", |prj| prj.report_blocks.push(ReportBlock { name: "Strips".into(), ..Default::default() }));
    let rev = session.history.rev;
    let mut st = ReportBlocksUi { selected: Some(0), ..Default::default() };
    let mut out = ReportBlocksOut::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = report_blocks_pane(&mut session, &mut st, &[], ui);
    })
    .drop_without_applying_deltas();
    assert!(out.notice.is_none() && !out.generate_all && !out.output_target);
    assert_eq!(session.history.rev, rev);
    assert_eq!(st.name, "Strips");
}

#[test]
fn generating_a_block_right_after_an_edit_uses_the_analysis_of_the_edited_project() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    app.session.analysis = openecraft_analysis::checked_analysis(&app.session.prj);
    app.session.index = openecraft_core::index::Index::build(&app.session.prj);
    app.session.set_runner(Some(crate::jobs::runner(&ctx)));
    app.session.edit(Origin::Editor, "edit_report_blocks", |prj| {
        prj.report_blocks.push(ReportBlock { name: "Devices".into(), kind: openecraft_core::model::ReportKind::DeviceList.into(), per_group: true, ..Default::default() });
    });
    // A deleted device: the analysis shown is the empty one until the build beside the window lands.
    let page = app.session.prj.pages.iter().position(|p| p.symbols.len() > 1).unwrap();
    app.session.edit(Origin::Editor, "delete", |prj| drop(prj.pages[page].symbols.remove(0)));
    app.session.refresh(&app.plugins, false);
    assert!(!app.session.analysis_current());
    let n = app.generate_report_block(0).expect("generated");
    assert!(n.contains("Devices"));
    let reference = openecraft_analysis::checked_analysis(&app.session.prj);
    let blocks = app.session.prj.report_blocks.clone();
    assert_eq!(report_blocks::report_pages(&app.session.prj, Some("Devices")).len(), report_blocks::block_pages(&app.session.prj, &reference, &blocks[0]).len());
    assert!(!report_blocks::report_pages(&app.session.prj, Some("Devices")).is_empty(), "not the pages of an empty analysis");
}

fn snapshot(session: &Session) -> openecraft_core::model::Project {
    openecraft_core::model::Project::clone(&session.prj)
}

/// The demo with a device list block and a strip block.
fn with_two_blocks() -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    prj.report_blocks = vec![
        ReportBlock { name: "Devices".into(), kind: openecraft_core::model::ReportKind::DeviceList.into(), ..Default::default() },
        ReportBlock { name: "Strips".into(), kind: openecraft_core::model::ReportKind::TerminalDiagram.into(), per_group: true, ..Default::default() },
    ];
    Session::new(prj, None)
}

/// Checks that `f` made one undo step named `command` whose undo and redo are exact.
fn blocks_named_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let (before, rev) = (snapshot(session), session.history.rev);
    let r = f(session);
    let after = snapshot(session);
    assert_ne!(after, before);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, command);
    session.undo();
    assert_eq!(snapshot(session), before);
    session.redo();
    assert_eq!(snapshot(session), after);
    r
}

#[test]
fn generating_a_block_is_one_named_step_with_exact_undo_and_redo() {
    let mut session = with_two_blocks();
    let analysis = openecraft_analysis::checked_analysis(&session.prj);
    let n = blocks_named_step(&mut session, "generate_report_block", |s| generate_block(s, &analysis, 0, "Devices").unwrap());
    assert!(n > 0);
    assert_eq!(report_blocks::report_pages(&session.prj, Some("Devices")).len(), n);
}

#[test]
fn generating_all_blocks_is_one_named_step_with_exact_undo_and_redo() {
    let mut session = with_two_blocks();
    let n = blocks_named_step(&mut session, "generate_report_blocks", |s| generate_all(s).unwrap());
    let (devices, strips) = (report_blocks::report_pages(&session.prj, Some("Devices")).len(), report_blocks::report_pages(&session.prj, Some("Strips")).len());
    assert!(devices > 0 && strips > 0);
    assert_eq!(n, devices + strips);
}

#[test]
fn a_block_gone_from_its_row_or_a_locked_page_changes_nothing_and_makes_no_step() {
    let mut session = with_two_blocks();
    let analysis = openecraft_analysis::checked_analysis(&session.prj);
    generate_all(&mut session).unwrap();
    let (before, rev, writes) = (snapshot(&session), session.history.rev, session.prj.writes());
    // The row holds another block, or none.
    assert!(generate_block(&mut session, &analysis, 0, "Strips").is_err());
    assert!(generate_block(&mut session, &analysis, 2, "Devices").is_err());
    assert_eq!((snapshot(&session), session.history.rev, session.prj.writes()), (before, rev, writes));
    // A page of the second block locked: generating all fails there, and the first block is not generated either.
    let page = session.prj.pages.iter().position(|p| p.report.as_ref().is_some_and(|r| r.block == "Strips")).unwrap();
    session.edit(Origin::Editor, "lock", |prj| prj.pages[page].locked = true);
    session.edit(Origin::Editor, "delete", |prj| prj.pages.retain(|p| !p.report.as_ref().is_some_and(|r| r.block == "Devices")));
    let (before, rev, writes) = (snapshot(&session), session.history.rev, session.prj.writes());
    assert!(generate_all(&mut session).is_err());
    assert_eq!((snapshot(&session), session.history.rev, session.prj.writes()), (before, rev, writes));
}

fn project(session: &Session) -> openecraft_core::model::Project {
    openecraft_core::model::Project::clone(&session.prj)
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

/// Runs `f`, checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_command(session), command);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

fn with_blocks(names: &[&str]) -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    prj.report_blocks = names.iter().map(|n| ReportBlock { name: (*n).into(), ..Default::default() }).collect();
    Session::new(prj, None)
}

fn names(session: &Session) -> Vec<&str> {
    session.prj.report_blocks.iter().map(|b| b.name.as_str()).collect()
}

#[test]
fn drawing_the_pane_twice_writes_nothing() {
    let mut session = with_blocks(&["Strips", "Plugs"]);
    let rev = session.history.rev;
    let mut st = ReportBlocksUi { selected: Some(1), ..Default::default() };
    let ctx = egui::Context::default();
    for _ in 0..2 {
        let mut out = ReportBlocksOut::default();
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
            out = report_blocks_pane(&mut session, &mut st, &[], ui);
        })
        .drop_without_applying_deltas();
        assert!(out.notice.is_none());
    }
    session.commit(true);
    assert_eq!(session.history.rev, rev);
}

#[test]
fn a_rename_takes_the_pages_along_in_one_named_step_and_a_refused_one_changes_nothing() {
    let mut session = with_blocks(&["Strips", "Plugs"]);
    session.edit(Origin::Editor, "test", |prj| prj.pages[0].report = Some(report_blocks::ReportPart { block: "Strips".into(), ..Default::default() }));
    one_step(&mut session, "rename_report_block", |s| report_blocks_step(s, Step::Rename(0, "Strips".into(), "Terminals".into()))).unwrap();
    assert_eq!(names(&session), ["Terminals", "Plugs"]);
    assert_eq!(session.prj.pages[0].report.as_ref().unwrap().block, "Terminals");
    let (before, rev) = (project(&session), session.history.rev);
    // Taken, empty, and a block that is not at its row with its name any more.
    for step in [Step::Rename(0, "Terminals".into(), "Plugs".into()), Step::Rename(0, "Terminals".into(), " ".into()), Step::Rename(1, "Terminals".into(), "X".into()), Step::Rename(5, "Plugs".into(), "X".into())] {
        assert!(report_blocks_step(&mut session, step).is_err());
    }
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
}

#[test]
fn deleting_a_block_is_one_named_step_and_a_stale_row_is_refused() {
    let mut session = with_blocks(&["Strips", "Plugs", "Cables"]);
    let (before, rev) = (project(&session), session.history.rev);
    assert!(report_blocks_step(&mut session, Step::Delete(0, "Plugs".into())).is_err());
    assert!(report_blocks_step(&mut session, Step::Delete(7, "Plugs".into())).is_err());
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
    one_step(&mut session, "delete_report_block", |s| report_blocks_step(s, Step::Delete(1, "Plugs".into()))).unwrap();
    assert_eq!(names(&session), ["Strips", "Cables"]);
}

#[test]
fn typing_and_picking_in_the_blocks_is_one_step_when_it_ends() {
    let mut session = with_blocks(&["Strips"]);
    let before = project(&session);
    let rev = session.history.rev;
    for groups in ["-X", "-X*"] {
        let mut blocks = session.prj.report_blocks.clone();
        blocks[0].groups = groups.into();
        open_report_blocks(&mut session, blocks).unwrap();
    }
    let mut blocks = session.prj.report_blocks.clone();
    blocks.push(ReportBlock { name: "Block 2".into(), ..Default::default() });
    open_report_blocks(&mut session, blocks).unwrap();
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!((session.prj.report_blocks[0].groups.as_str(), session.prj.report_blocks.len()), ("-X*", 2));
    let after = project(&session);
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(project(&session), after);
}

#[test]
fn a_new_block_is_one_named_step_and_a_taken_name_is_refused() {
    let mut session = with_blocks(&["Strips"]);
    one_step(&mut session, "edit_report_blocks", |s| report_blocks_step(s, Step::Add("Block 1".into()))).unwrap();
    assert_eq!(names(&session), ["Strips", "Block 1"]);
    let (before, rev) = (project(&session), session.history.rev);
    assert!(report_blocks_step(&mut session, Step::Add("Strips".into())).is_err());
    assert!(report_blocks_step(&mut session, Step::Add(" ".into())).is_err());
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
}

#[test]
fn a_rename_after_typing_commits_the_typing_first() {
    let mut session = with_blocks(&["Strips"]);
    let mut blocks = session.prj.report_blocks.clone();
    blocks[0].groups = "-X*".into();
    open_report_blocks(&mut session, blocks).unwrap();
    let rev = session.history.rev;
    report_blocks_step(&mut session, Step::Rename(0, "Strips".into(), "Terminals".into())).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    assert_eq!((names(&session), session.prj.report_blocks[0].groups.as_str()), (vec!["Terminals"], "-X*"));
}

fn frame(session: &mut Session, st: &mut ReportBlocksUi) {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        report_blocks_pane(session, st, &[], ui);
    })
    .drop_without_applying_deltas();
}

#[test]
fn a_rename_acts_on_the_row_chosen_also_where_blocks_share_a_name() {
    let mut session = with_blocks(&["Terminals", "Terminals"]);
    one_step(&mut session, "rename_report_block", |s| report_blocks_step(s, Step::Rename(1, "Terminals".into(), "Plugs".into()))).unwrap();
    assert_eq!(names(&session), ["Terminals", "Plugs"]);
}

#[test]
fn a_rename_that_differs_only_by_spaces_is_no_step_and_no_error() {
    let mut session = with_blocks(&["Strips"]);
    let (before, rev) = (project(&session), session.history.rev);
    report_blocks_step(&mut session, Step::Rename(0, "Strips".into(), "Strips ".into())).unwrap();
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
    // A name with spaces round it is stored trimmed.
    one_step(&mut session, "rename_report_block", |s| report_blocks_step(s, Step::Rename(0, "Strips".into(), " Plugs ".into()))).unwrap();
    assert_eq!(names(&session), ["Plugs"]);
}

#[test]
fn the_name_field_shows_the_stored_name_after_an_undo() {
    let mut session = with_blocks(&["Strips"]);
    let mut st = ReportBlocksUi { selected: Some(0), ..Default::default() };
    frame(&mut session, &mut st);
    assert_eq!(st.name, "Strips");
    report_blocks_step(&mut session, Step::Rename(0, "Strips".into(), "Plugs".into())).unwrap();
    frame(&mut session, &mut st);
    assert_eq!(st.name, "Plugs");
    session.undo();
    frame(&mut session, &mut st);
    assert_eq!(st.name, "Strips");
}

#[test]
fn generating_after_typing_keeps_the_typing_as_a_step_of_its_own() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = Session::new(openecraft_core::sample::demo_project(), None);
    app.closed = false;
    app.session.analysis = openecraft_analysis::checked_analysis(&app.session.prj);
    app.session.index = openecraft_core::index::Index::build(&app.session.prj);
    app.session.set_runner(Some(crate::jobs::runner(&ctx)));
    app.session.edit(Origin::Editor, "edit_report_blocks", |prj| {
        prj.report_blocks.push(ReportBlock { name: "Devices".into(), kind: openecraft_core::model::ReportKind::DeviceList.into(), per_group: true, ..Default::default() });
    });
    let mut blocks = app.session.prj.report_blocks.clone();
    blocks[0].groups = "-K*".into();
    open_report_blocks(&mut app.session, blocks).unwrap();
    let rev = app.session.history.rev;
    app.generate_report_block(0).expect("generated");
    assert_eq!(app.session.history.rev, rev + 2, "the typing and the generation");
    app.session.undo();
    assert_eq!(app.session.prj.report_blocks[0].groups, "-K*");
    assert!(report_blocks::report_pages(&app.session.prj, Some("Devices")).is_empty());
}

/// The demo with a device list block at =A1 and a strip block at =B1.
fn with_blocks_at_levels() -> Session {
    let mut session = with_two_blocks();
    session.edit(Origin::Editor, "levels", |prj| {
        prj.report_blocks[0].function = "A1".into();
        prj.report_blocks[1].function = "B1".into();
    });
    generate_all(&mut session).unwrap();
    session
}

#[test]
fn generating_a_level_is_one_named_step_and_leaves_the_other_levels_alone() {
    let mut session = with_blocks_at_levels();
    session.edit(Origin::Editor, "delete", |prj| prj.pages.retain(|p| p.report.as_ref().is_none_or(|r| r.block.is_empty())));
    let analysis = openecraft_analysis::checked_analysis(&session.prj);
    let level = LevelBlocks { designation: "=A1".into(), names: vec!["Devices".into()] };
    let done = blocks_named_step(&mut session, "update_report_level", |s| generate_level(s, &analysis, &level).unwrap());
    assert_eq!(done.blocks.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Devices"]);
    assert!(!report_blocks::report_pages(&session.prj, Some("Devices")).is_empty());
    assert!(report_blocks::report_pages(&session.prj, Some("Strips")).is_empty());
}

#[test]
fn deleting_a_level_takes_its_pages_in_one_named_step() {
    let mut session = with_blocks_at_levels();
    let strips = report_blocks::report_pages(&session.prj, Some("Strips")).len();
    let before = session.prj.pages.len();
    one_step(&mut session, "delete_report_level", |s| report_blocks_step(s, Step::DeleteLevel(LevelBlocks { designation: "=B1".into(), names: vec!["Strips".into()] }))).unwrap();
    assert_eq!(names(&session), ["Devices"]);
    assert_eq!(session.prj.pages.len(), before - strips);
}

#[test]
fn the_pane_draws_the_tree_of_levels_without_writing() {
    let mut session = with_blocks_at_levels();
    let rev = session.history.rev;
    let mut st = ReportBlocksUi::default();
    let ctx = egui::Context::default();
    for _ in 0..2 {
        let mut out = ReportBlocksOut::default();
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
            out = report_blocks_pane(&mut session, &mut st, &[], ui);
        })
        .drop_without_applying_deltas();
        assert!(out.notice.is_none() && out.generate_level.is_none());
    }
    session.commit(true);
    assert_eq!(session.history.rev, rev);
}

/// The level of the tree with the designation `d` and the blocks it shows.
fn tree_level(session: &Session, d: &str) -> LevelBlocks {
    fn find<'a>(node: &'a report_blocks::BlockNode, d: &str) -> Option<&'a report_blocks::BlockNode> {
        if node.level.designation() == d {
            return Some(node);
        }
        node.children.iter().find_map(|c| find(c, d))
    }
    let prj = &session.prj;
    let tree = report_blocks::block_tree(prj, &report_blocks::BlockLevel::default());
    let node = find(&tree, d).unwrap_or_else(|| panic!("no level {d}"));
    LevelBlocks { designation: d.into(), names: node.subtree().into_iter().map(|i| prj.report_blocks[i].name.clone()).collect() }
}

#[test]
fn the_buttons_of_a_level_act_on_the_blocks_shown_below_it_only() {
    use openecraft_core::model::ReportKind;
    let mut prj = openecraft_core::sample::demo_project();
    prj.report_blocks = [("Cabinet", "", "CAB1"), ("A1 cabinet", "A1", "CAB1"), ("P2 cabinet", "A1.P2", "CAB1")]
        .into_iter()
        .map(|(name, function, location)| ReportBlock { name: name.into(), kind: ReportKind::TerminalDiagram.into(), function: function.into(), location: location.into(), ..Default::default() })
        .collect();
    let mut session = Session::new(prj, None);
    generate_all(&mut session).unwrap();
    let pages = |s: &Session, name: &str| report_blocks::report_pages(&s.prj, Some(name)).len();
    let before: Vec<usize> = ["Cabinet", "A1 cabinet", "P2 cabinet"].iter().map(|n| pages(&session, n)).collect();
    assert!(before.iter().all(|&n| n > 0));
    // +CAB1 shows the block without function only, =A1+CAB1 not the one of =A1.P2+CAB1.
    let cab = tree_level(&session, "+CAB1");
    assert_eq!(cab.names, ["Cabinet"]);
    let a1_cab = tree_level(&session, "=A1+CAB1");
    assert_eq!(a1_cab.names, ["A1 cabinet"]);
    one_step(&mut session, "delete_report_level", |s| report_blocks_step(s, Step::DeleteLevel(cab))).unwrap();
    assert_eq!(names(&session), ["A1 cabinet", "P2 cabinet"]);
    assert_eq!((pages(&session, "A1 cabinet"), pages(&session, "P2 cabinet")), (before[1], before[2]));
    one_step(&mut session, "delete_report_level", |s| report_blocks_step(s, Step::DeleteLevel(a1_cab))).unwrap();
    assert_eq!(names(&session), ["P2 cabinet"]);
    assert_eq!(pages(&session, "P2 cabinet"), before[2]);
}

#[test]
fn the_notice_of_a_level_names_the_blocks_it_skipped() {
    let done = report_blocks::Generated { blocks: vec![("Strips".into(), 3)], skipped: vec!["Lamps".into()] };
    let notice = level_notice("=A1", &done);
    assert!(notice.contains("=A1") && notice.contains('3') && notice.contains("Lamps"), "{notice}");
    let all = level_notice("=A1", &report_blocks::Generated { blocks: vec![("Strips".into(), 3)], skipped: Vec::new() });
    assert!(!all.contains("Lamps") && all.contains('3'));
}
