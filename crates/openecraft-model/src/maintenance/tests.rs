use super::*;
use crate::issue::Severity;
use crate::model::revision::{Revision, Snapshot};
use crate::model::{Page, TextItem};
use std::sync::Arc;

/// A project with an unused part, structure identifier, dictionary entry, property
/// arrangement and unknown property row.
fn cluttered() -> Project {
    let mut prj = Project::default();
    prj.parts.push(crate::model::Part { number: "OLD-1".into(), ..Default::default() });
    prj.structures.define(Aspect::Location, "SPARE", "");
    prj.languages.dictionary.insert("Old text".into(), Default::default());
    prj.property_db.schemes.push(crate::model::props::Scheme { name: "Unused".into(), ..Default::default() });
    prj.property_rows.set(0, crate::model::properties::PropId(0xFFFF_0001), 0, Some(crate::model::prop_value::PropValue::Text("x".into())));
    prj
}

#[test]
fn compress_dry_run_changes_nothing_and_counts() {
    let prj = cluttered();
    let p = plan(&prj, &Opts::default());
    assert_eq!(p.remove.parts, ["OLD-1"]);
    assert_eq!(p.remove.structure, ["+SPARE"]);
    assert_eq!(p.remove.translations, ["Old text"]);
    assert_eq!(p.remove.schemes, ["Unused"]);
    assert_eq!(p.unknown, 1);
    assert_eq!(p.kept, Items::default());
    let only_parts = plan(&prj, &Opts { parts: true, structure: false, translations: false, schemes: false, unknown: false });
    assert_eq!((only_parts.remove.parts.len(), only_parts.remove.structure.len(), only_parts.unknown), (1, 0, 0));
}

#[test]
fn compress_removes_unused_parts_structures_translations_schemes() {
    let mut prj = cluttered();
    let done = compress(&mut prj, &Opts::default());
    assert_eq!(done.remove.parts, ["OLD-1"]);
    assert!(prj.parts.is_empty() && prj.languages.dictionary.is_empty() && prj.property_db.schemes.is_empty());
    assert!(!structure::overview(&prj).iter().any(|u| u.id == "SPARE"));
    assert_eq!(properties::unknown_rows(&prj), 0);
    let again = plan(&prj, &Opts::default());
    assert_eq!((again.remove, again.unknown), (Items::default(), 0));
}

#[test]
fn compress_refuses_what_a_released_revision_needs() {
    let mut prj = cluttered();
    let mut page = Page::default();
    page.location = "SPARE".into();
    page.texts.push(TextItem { text: "Old text".into(), ..Default::default() });
    // A part only the revision names stays and is listed.
    page.texts.push(TextItem { text: "OLD-1".into(), ..Default::default() });
    prj.revisions.push(Revision { name: "A".into(), pages: Snapshot(Arc::new(vec![page])), ..Default::default() });
    let done = compress(&mut prj, &Opts::default());
    assert_eq!(done.kept.structure, ["+SPARE"]);
    assert_eq!(done.kept.translations, ["Old text"]);
    assert_eq!(done.kept.parts, ["OLD-1"]);
    assert!(done.remove.structure.is_empty() && done.remove.translations.is_empty() && done.remove.parts.is_empty());
    assert!(prj.parts.iter().any(|p| p.number == "OLD-1"));
    assert!(prj.languages.dictionary.contains_key("Old text"));
    assert!(structure::overview(&prj).iter().any(|u| u.id == "SPARE" && u.defined));
}

#[test]
fn resolved_state_drops_only_orphaned_accepted_messages() {
    let mut prj = Project::default();
    let issue = |check: &str, text: &str| {
        let mut i = Issue::plain(Severity::Warning, text.to_string(), None);
        i.check = check.into();
        i
    };
    let (live, gone, plugin, off) = (issue("wires", "open end"), issue("wires", "solved"), issue("plugin_check", "theirs"), issue("devices", "hidden"));
    for i in [&live, &gone, &plugin, &off] {
        crate::checks::accept(&mut prj, i, true, "", "", "");
    }
    prj.check_settings.levels.insert(off.code(), crate::model::checks::Level::Off);
    let ran = vec!["wires".to_string(), "devices".to_string()];
    let ids = resolved_state(&prj, std::slice::from_ref(&live), &ran);
    assert_eq!(ids, [gone.fingerprint()]);
    assert_eq!(remove_resolved_state(&mut prj, &ids), 1);
    assert_eq!(prj.check_settings.accepted.len(), 3);
}

#[test]
fn compress_keeps_parts_an_used_assembly_names() {
    let mut prj = Project::default();
    let comp = |n: &str| crate::model::Part { number: n.into(), ..Default::default() };
    let asm = crate::model::Part { number: "ASM".into(), components: vec![openecraft_parts::Component { number: "C1".into(), quantity: 1.0 }], ..Default::default() };
    let c1 = crate::model::Part { number: "C1".into(), accessories: vec!["ACC".into()], successor: "C2".into(), ..Default::default() };
    prj.parts.extend([asm, c1, comp("ACC"), comp("C2"), comp("OLD")]);
    prj.report_blocks.push(Default::default());
    prj.report_blocks[0].name = "ASM".into();
    assert_eq!(plan(&prj, &Opts::default()).remove.parts, ["OLD"]);
}

#[test]
fn compress_keeps_the_levels_above_a_used_identifier_and_those_of_page_templates() {
    let mut prj = Project::default();
    prj.structures.define(Aspect::Function, "A1", "Plant A");
    prj.structures.define(Aspect::Function, "A1.B", "");
    prj.structures.define(Aspect::Location, "T1", "");
    prj.structures.define(Aspect::Location, "SPARE", "");
    let mut pg = Page::default();
    pg.function = "A1.B".into();
    prj.pages.push(pg);
    prj.page_templates.push(Default::default());
    prj.page_templates[0].structure.location = "T1".into();
    assert_eq!(plan(&prj, &Opts::default()).remove.structure, ["+SPARE"]);
}
