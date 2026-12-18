use super::*;
use openecraft_core::sample::{demo_project, EXAMPLES};
use openecraft_i18n::Lang;

use crate::testing::{found_here as here, with_errors};

/// The issues of `prj` as the worker finds them.
fn in_worker(prj: &Project, plugins: &Plugins, queries: &QueryDb, lang: Lang) -> Vec<Issue> {
    let input = check_input(prj, plugins, queries, lang).unwrap();
    read_issues(&run(CHECK, &input).unwrap()).unwrap()
}

fn template_key() -> &'static str {
    openecraft_i18n::catalog_entries().into_iter().map(|[en, ..]| en).find(|en| en.matches("{}").count() == 2).unwrap()
}

#[test]
fn issues_come_back_as_they_were_sent() {
    let key = template_key();
    let mut accepted = Issue::new(Severity::Warning, key, vec!["-K1".into(), "3".into()], Some((2, 77)));
    accepted.check = "wires".into();
    accepted.accepted = true;
    let named = Issue::new(Severity::Error, key, vec!["-K2".into(), "4".into()], Some((1, 5))).about([9, 7]).discriminated("pin 3");
    let issues = vec![Issue::new(Severity::Error, key, vec!["a".into(), "b".into()], None), accepted, named, Issue::plain(Severity::Info, "A finished text {}", Some((0, u64::MAX)))];
    let back = read_issues(&write_issues(&issues).unwrap()).unwrap();
    assert_eq!(back, issues);
    assert!(matches!(back[0].text, IssueText::Template { .. }), "a template stays a template");
    assert_eq!(back.iter().map(Issue::finding_key).collect::<Vec<_>>(), issues.iter().map(Issue::finding_key).collect::<Vec<_>>(), "accepted issues keep matching");
}

#[test]
fn a_template_that_is_not_in_the_catalog_becomes_its_text() {
    let sent = r#"[{"severity":"warning","key":"Gone {} from {}","args":["-K1","page 2"],"target":null,"check":"old","accepted":false}]"#;
    let back = read_issues(sent).unwrap();
    assert_eq!(back[0].text, IssueText::Plain("Gone -K1 from page 2".into()));
    assert_eq!((back[0].severity, back[0].check.as_str()), (Severity::Warning, "old"));
    assert!(read_issues(r#"[{"severity":"fatal","key":null,"args":[],"target":null,"check":"","accepted":false}]"#).is_err());
    assert!(read_issues("not json").is_err());
}

#[test]
fn the_worker_finds_the_issues_the_editor_finds() {
    let plugins = plugins(None);
    let mut projects = vec![("demo", demo_project()), ("with errors", with_errors())];
    projects.extend(EXAMPLES.iter().take(3).map(|e| (e.key, (e.build)())));
    for (name, prj) in projects {
        for lang in [Lang::En, Lang::De] {
            let (expected, queries) = here(&prj, &plugins, lang);
            assert_eq!(in_worker(&prj, &plugins, &queries, lang), expected, "{name} in {lang:?}");
        }
    }
    let (errors, _) = here(&with_errors(), &plugins, Lang::En);
    assert!(errors.iter().any(|i| i.key().is_some()) && errors != here(&demo_project(), &plugins, Lang::En).0, "the test has templates to send");
}

#[test]
fn the_worker_leaves_out_the_checks_of_plugins_switched_off() {
    let mut plugins = plugins(None);
    let prj = with_errors();
    let id = plugins.list().iter().find(|l| !l.registry.checks.is_empty()).unwrap().info.id.clone();
    let all = here(&prj, &plugins, Lang::En).0;
    plugins.set_enabled(&id, false);
    let (expected, queries) = here(&prj, &plugins, Lang::En);
    assert_ne!(expected, all, "switching the plugin off changes what is found");
    assert_eq!(in_worker(&prj, &plugins, &queries, Lang::En), expected);
}

#[test]
fn the_worker_refuses_checks_it_does_not_have() {
    let mut plugins = plugins(None);
    let input = check_input(&demo_project(), &plugins, &QueryDb::default(), Lang::En).unwrap();
    assert!(run(CHECK, &input).is_ok());
    plugins.add(&crate::testing::Extra, openecraft_api::Origin::BuiltIn).unwrap();
    let input = check_input(&demo_project(), &plugins, &QueryDb::default(), Lang::En).unwrap();
    assert!(run(CHECK, &input).is_err_and(|e| refused(&e)), "a check of the editor the worker lacks: the editor runs them itself");
    assert!(run("export", &input).is_err_and(|e| refused(&e)), "an unknown kind");
    assert!(run(CHECK, "{}").is_err_and(|e| !refused(&e)), "an input that cannot be read is of the one job");
}

#[test]
fn a_project_with_a_number_json_does_not_have_cannot_be_read_there() {
    let plugins = plugins(None);
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    prj.pages[page].symbols[0].pos.x = f32::NAN;
    let input = check_input(&prj, &plugins, &QueryDb::default(), Lang::En).unwrap();
    assert!(run(CHECK, &input).is_err_and(|e| e.starts_with(UNREADABLE) && !refused(&e)), "the coordinate arrives as null: the editor checks this state itself");
}

#[test]
fn a_language_whose_texts_the_worker_has_is_checked_there_and_one_it_lacks_is_no_refusal() {
    let plugins = plugins(None);
    let input = check_input(&crate::testing::with_errors(), &plugins, &QueryDb::default(), Lang::Ja).unwrap();
    assert!(openecraft_i18n::loaded(Lang::Ja) && run(CHECK, &input).is_ok(), "the catalogs are in this build");
    // A page built without them that failed to fetch one answers so; the editor checks that state.
    assert!(!refused(&format!("{NO_TEXTS}ja")), "the next change goes to the worker again");
}

/// A plugin with one command named `name`.
struct Named(&'static str);

impl openecraft_api::Plugin for Named {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: format!("p_{}", self.0), name: openecraft_api::Text::Borrowed("P"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.command(self.0, "Does nothing", Vec::new(), |_, _| Ok(serde_json::Value::Null));
        Ok(())
    }
}

#[test]
fn the_tools_of_the_assistant_keep_their_names_from_plugins() {
    let mut p = plugins(None);
    for name in ["undo", "project_info", "assign_part", "table_get", "check"] {
        assert!(p.add(&Named(name), openecraft_api::Origin::BuiltIn).is_err(), "{name} is a tool of the editor's assistant");
    }
    assert!(p.add(&Named("my_command"), openecraft_api::Origin::BuiltIn).is_ok());
}
