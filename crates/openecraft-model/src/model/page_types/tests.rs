use super::*;

#[test]
fn every_page_kind_has_a_built_in_type_and_only_schematics_are_analysed() {
    let kinds = [PageKind::Schematic, PageKind::Cover, PageKind::Report(crate::model::ReportId::new("x")), PageKind::Mounting(1), PageKind::Drilling(1), PageKind::Overview, PageKind::Graphic, PageKind::Document, PageKind::InstallationPlan(1), PageKind::Model(1)];
    let prj = Project::default();
    for kind in kinds {
        let page = Page { kind, ..Default::default() };
        let t = prj.page_type(&page);
        assert_eq!(t.key, key_of(kind));
        assert_eq!(t.analysed, kind == PageKind::Schematic, "{kind:?}");
        assert_eq!(prj.analysed(&page), t.analysed);
    }
    assert_eq!(BUILTIN.len(), kinds.len());
}

#[test]
fn a_page_takes_its_behaviour_from_its_type() {
    let draft = PageType { key: "draft".into(), name: "Draft".into(), base: "schematic".into(), ..Default::default() };
    let mut prj = Project { page_types: vec![draft], ..Default::default() };
    let mut page = Page { kind: PageKind::Schematic, type_key: "draft".into(), ..Default::default() };
    assert!(!prj.analysed(&page), "a draft schematic is not analysed");
    assert_eq!(prj.page_type(&page).title(), "Draft");
    // A type of another base does not apply: the page keeps the built-in type of its kind.
    page.kind = PageKind::Overview;
    assert_eq!(prj.page_type(&page).key, "overview");
    // A project type with the key of a built-in type takes its place.
    page.kind = PageKind::Overview;
    page.type_key.clear();
    prj.page_types.push(PageType { key: "overview".into(), name: "Overview".into(), analysed: true, ..Default::default() });
    assert!(prj.analysed(&page));
    assert_eq!(prj.page_types_for(PageKind::Schematic).iter().map(|t| t.key.as_str()).collect::<Vec<_>>(), ["schematic", "draft"]);
    let text = serde_json::to_string(&prj.page_types[0]).unwrap();
    assert_eq!(text, r#"{"key":"draft","name":"Draft","base":"schematic"}"#);
}
