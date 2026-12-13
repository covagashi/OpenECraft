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
    let mut st = ReportDesignerUi::default();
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
    let mut st = ReportDesignerUi::default();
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
    delete(&mut prj, "parts").unwrap();
    assert_eq!(prj.forms.report_defs.len(), 1);
    assert!(delete(&mut prj, "parts").is_err());
}

#[test]
fn the_preview_shows_the_first_rows_of_the_draft_and_follows_it() {
    let prj = demo_project();
    let mut st = ReportDesignerUi::default();
    st.load(&prj, "");
    let pages = st.preview(&prj).as_ref().unwrap().rows.len();
    assert_eq!(pages, prj.pages.len().min(PREVIEW_ROWS));
    st.draft.filter = "page.symbols > 0".into();
    let some = st.preview(&prj).as_ref().unwrap().rows.len();
    assert!(some < pages && some > 0);
    st.draft = parts_by_number();
    let t = st.preview(&prj).as_ref().unwrap();
    assert_eq!(t.targets.len(), t.rows.len(), "every row of the preview is drawn");
    st.draft.filter = "page.symbols &".into();
    assert!(st.preview(&prj).is_err());
}
