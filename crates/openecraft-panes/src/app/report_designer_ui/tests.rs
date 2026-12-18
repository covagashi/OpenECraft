use super::*;
use openecraft_core::sample::demo_project;

fn parts_by_number() -> ReportDef {
    ReportDef {
        name: "parts_by_number".into(),
        title: "Parts by number".into(),
        root: ReportRoot::Device,
        filter: "device.parts != \"\"".into(),
        groups: vec!["device.parts".into()],
        sorts: vec![ReportSort { format: "device.parts".into(), descending: false }],
        columns: vec![
            ReportColumn { header: "Part".into(), format: "device.parts".into(), ..ReportColumn::default() },
            ReportColumn { header: "Qty".into(), format: "device.parts".into(), aggregate: Some(Aggregate::Count), ..ReportColumn::default() },
        ],
        total: true,
        ..ReportDef::default()
    }
}

#[test]
fn a_report_made_in_the_designer_is_the_item_define_report_writes() {
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let prj = demo_project();
    let mut by_command = prj.clone();
    let command = plugins.command("define_report").unwrap();
    let args = serde_json::json!({ "definition": serde_json::to_string(&parts_by_number()).unwrap() });
    plugins.run(command, &mut by_command, args.as_object().unwrap()).unwrap();
    let mut st = Edit::default();
    st.load(&prj, "");
    assert!(st.from.is_empty() && !st.draft.name.is_empty(), "a new definition with a free name");
    st.draft = parts_by_number();
    let mut by_designer = prj.clone();
    save(&mut by_designer, &st).unwrap();
    assert_eq!(by_designer.forms.report_defs, by_command.forms.report_defs);
}

#[test]
fn saving_replaces_the_definition_loaded_also_under_a_new_name_and_refuses_what_cannot_be_stored() {
    let mut prj = demo_project();
    prj.forms.report_defs.push(parts_by_number());
    let mut st = Edit::default();
    st.load(&prj, "parts_by_number");
    assert_eq!(st.from, "parts_by_number");
    st.draft.name = "parts".into();
    save(&mut prj, &st).unwrap();
    assert_eq!(prj.forms.report_defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["parts"], "renamed in its place");
    // Another definition of the new name, a built-in name, a name that is not snake_case and a format that does not parse are refused.
    let mut other = parts_by_number();
    other.name = "other".into();
    prj.forms.report_defs.push(other);
    st.load(&prj, "parts");
    for name in ["other", "device_list", "Parts list"] {
        st.draft.name = name.into();
        assert!(save(&mut prj.clone(), &st).is_err(), "{name}");
    }
    st.draft.name = "parts".into();
    st.draft.filter = "device.parts &".into();
    assert!(save(&mut prj.clone(), &st).is_err());
    reports::delete_definition(&mut prj, "parts").unwrap();
    assert_eq!(prj.forms.report_defs.len(), 1);
    assert!(reports::delete_definition(&mut prj, "parts").is_err());
}

/// The preview of the draft, asked for at the time `now` until its job is done.
fn settled<'a>(st: &'a mut Edit, prj: &Project, generation: u64, plugins: &Plugins, now: f64) -> Result<&'a Preview, &'a String> {
    let ctx = egui::Context::default();
    st.refresh(prj, generation, plugins, &ctx, now);
    for _ in 0..2000 {
        if st.refresh(prj, generation, plugins, &ctx, now + PAUSE + 0.1) {
            return st.table.as_ref().expect("a preview").1.as_ref();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the preview was not made");
}

#[test]
fn the_preview_shows_the_first_rows_of_the_draft_and_follows_it() {
    let (prj, plugins) = (demo_project(), Plugins::default());
    let mut st = Edit::default();
    st.load(&prj, "");
    let pages = settled(&mut st, &prj, 1, &plugins, 0.0).unwrap().rows;
    assert_eq!(pages, prj.pages.len());
    st.draft.filter = "page.symbols > 0".into();
    let some = settled(&mut st, &prj, 1, &plugins, 10.0).unwrap().rows;
    assert!(some < pages && some > 0);
    // The project changed, the draft did not.
    let mut fewer = prj.clone();
    fewer.pages.truncate(1);
    st.draft.filter = String::new();
    settled(&mut st, &prj, 1, &plugins, 20.0).unwrap();
    assert_eq!(settled(&mut st, &fewer, 2, &plugins, 30.0).unwrap().rows, 1);
    st.draft = parts_by_number();
    let t = &settled(&mut st, &prj, 1, &plugins, 40.0).unwrap().table;
    assert_eq!(t.targets.len(), t.rows.len(), "every row of the preview is drawn");
    st.draft.filter = "page.symbols &".into();
    assert!(settled(&mut st, &prj, 1, &plugins, 50.0).is_err());
    // A step no plugin has is said, as in the report.
    st.draft = ReportDef { code: "count_rows".into(), ..parts_by_number() };
    assert!(settled(&mut st, &prj, 1, &plugins, 60.0).is_err_and(|e| e.contains("count_rows")));
}

#[test]
fn the_rows_of_the_analysis_are_made_once_for_a_state_of_the_project() {
    let (prj, plugins) = (demo_project(), Plugins::default());
    let mut st = Edit::default();
    st.load(&prj, "");
    st.draft = ReportDef { root: ReportRoot::Net, columns: vec![ReportColumn { format: "name".into(), ..ReportColumn::default() }], ..ReportDef::default() };
    let nets = settled(&mut st, &prj, 1, &plugins, 0.0).unwrap().rows;
    assert!(nets > 0);
    let first = st.derived.as_ref().expect("the rows are kept").1.clone();
    st.draft.filter = "named".into();
    assert!(settled(&mut st, &prj, 1, &plugins, 10.0).unwrap().rows < nets);
    assert!(Arc::ptr_eq(&first, &st.derived.as_ref().unwrap().1), "another format reads the same rows");
    settled(&mut st, &prj, 2, &plugins, 20.0).unwrap();
    assert!(!Arc::ptr_eq(&first, &st.derived.as_ref().unwrap().1), "a change of the project makes them again");
}

#[test]
fn typing_waits_for_a_pause_and_keeps_the_preview_shown() {
    let (prj, plugins, ctx) = (demo_project(), Plugins::default(), egui::Context::default());
    let mut st = Edit::default();
    st.load(&prj, "");
    settled(&mut st, &prj, 1, &plugins, 0.0).unwrap();
    for (i, text) in ["p", "pa", "pag"].into_iter().enumerate() {
        st.draft.filter = text.into();
        assert!(!st.refresh(&prj, 1, &plugins, &ctx, 10.0 + i as f64 * 0.1));
        assert!(st.job.is_none(), "no report for a key");
    }
    assert!(st.table.as_ref().is_some_and(|(_, t)| t.is_ok()), "the one before stays");
    st.refresh(&prj, 1, &plugins, &ctx, 10.2 + PAUSE + 0.1);
    assert!(st.job.is_some());
}

#[test]
fn a_long_preview_is_cut_and_keeps_its_total_row() {
    let mut prj = demo_project();
    while prj.pages.len() <= PREVIEW_ROWS + 5 {
        let id = prj.new_id();
        prj.pages.push(openecraft_core::model::Page::new(id, &format!("X{id}"), "More", openecraft_core::model::PageKind::Schematic));
    }
    let mut def = new_definition(&prj);
    def.columns.push(ReportColumn { aggregate: Some(Aggregate::Count), ..ReportColumn::default() });
    def.total = true;
    let p = preview(&prj, &def, &ReportSteps::new(), None, &|_| {}, &|| false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((p.rows, p.table.rows.len(), p.table.targets.len()), (prj.pages.len(), PREVIEW_ROWS + 1, PREVIEW_ROWS + 1));
    assert_eq!(p.table.rows[PREVIEW_ROWS][1], prj.pages.len().to_string());
}

#[test]
fn the_draft_follows_undo_and_changes_of_others_and_keeps_what_is_typed() {
    let mut session = Session::new(demo_project(), None);
    let mut st = Edit::default();
    st.load(&session.prj, "");
    st.draft = parts_by_number();
    edit_copy(&mut session, "define_report", |prj| save(prj, &st)).unwrap();
    st.follow(&session.prj);
    assert!(st.from == "parts_by_number" && !st.changed());
    // Changed elsewhere: shown while nothing is typed, else kept apart with a word.
    let retitle = |session: &mut Session, title: &str| {
        edit_copy(session, "define_report", |prj| {
            prj.forms.report_defs[0].title = title.into();
            Ok(())
        })
        .unwrap();
    };
    retitle(&mut session, "Of another user");
    st.follow(&session.prj);
    assert!(st.draft.title == "Of another user" && !st.changed() && !st.outside);
    session.undo();
    st.follow(&session.prj);
    assert!(st.draft.title == "Parts by number" && !st.changed());
    session.redo();
    st.follow(&session.prj);
    st.draft.filter.clear();
    st.follow(&session.prj);
    assert!(st.changed() && !st.outside);
    retitle(&mut session, "Once more");
    st.follow(&session.prj);
    assert!(st.outside && st.draft.title == "Of another user" && st.draft.filter.is_empty());
    // Gone: the draft stays as a new definition.
    edit_copy(&mut session, "delete_report", |prj| reports::delete_definition(prj, "parts_by_number")).unwrap();
    st.follow(&session.prj);
    assert!(st.from.is_empty() && st.changed() && !st.outside);
    edit_copy(&mut session, "define_report", |prj| save(prj, &st)).unwrap();
    assert_eq!(session.prj.forms.report_defs, [st.draft.clone()]);
}

#[test]
fn another_definition_is_opened_over_unsaved_input_only_when_asked_for() {
    let mut prj = demo_project();
    prj.forms.report_defs.push(parts_by_number());
    let mut st = Edit::default();
    st.load(&prj, "parts_by_number");
    st.draft.title = "Typed".into();
    st.open(&prj, "");
    assert!(st.ask.as_deref() == Some("") && st.draft.title == "Typed");
    st.load(&prj, "");
    assert!(st.ask.is_none() && st.from.is_empty());
    st.open(&prj, "parts_by_number");
    assert_eq!(st.from, "parts_by_number", "nothing to ask about");
}

#[test]
fn what_a_newer_version_wrote_is_shown_by_its_name_and_kept() {
    for (i, r) in ReportRoot::ALL.iter().enumerate() {
        assert!(!matches!(r, ReportRoot::Unknown(_)) && ReportRoot::ALL[..i].iter().all(|o| o.title() != r.title()));
    }
    let newer = Aggregate::Unknown("median".into());
    assert_eq!((ReportRoot::Unknown("harness".into()).title(), aggregate_title(Some(&newer)), aggregate_title(None)), ("harness", "median", "First value"));
    let mut prj = demo_project();
    prj.forms.report_defs.push(ReportDef { root: ReportRoot::Unknown("harness".into()), ..parts_by_number() });
    let (stored, mut session) = (prj.forms.report_defs[0].clone(), Session::new(prj, None));
    let (mut st, plugins, ctx) = (ReportDesignerUi::default(), Plugins::default(), egui::Context::default());
    ctx.run_ui(egui::RawInput::default(), |ui| {
        report_designer_pane(&mut session, &mut st, &plugins, 0, false, ui);
    })
    .drop_without_applying_deltas();
    let edit = st.edit_of(0, &session.prj);
    assert!(!edit.changed() && edit.draft == stored, "drawing changes nothing");
}
