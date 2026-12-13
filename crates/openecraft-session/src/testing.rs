//! Helpers of the tests of several modules: a project with errors and the issues the
//! checks find in a project here.

use crate::session::analyse;
use openecraft_api::Plugins;
use openecraft_core::analysis::QueryDb;
use openecraft_core::issue::Issue;
use openecraft_core::model::Project;
use openecraft_core::sample::demo_project;

/// Places the first symbol of `prj` a second time, beside it: a device placed twice.
pub fn place_twice(prj: &mut Project) {
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let mut twice = prj.pages[page].symbols[0].clone();
    twice.id = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.id)).max().unwrap() + 1000;
    twice.pos.x += 40.0;
    prj.pages[page].symbols.push(twice);
}

/// The demo with a device placed twice: a project with errors.
pub fn with_errors() -> Project {
    let mut prj = demo_project();
    place_twice(&mut prj);
    prj
}

/// The issues the checks of `plugins` find in `prj` here in `lang`, and the queries they
/// were found on.
pub fn found_here(prj: &Project, plugins: &Plugins, lang: openecraft_i18n::Lang) -> (Vec<Issue>, QueryDb) {
    let mut cache = QueryDb::default();
    let an = openecraft_i18n::with_lang(lang, || analyse(prj, &mut cache, None, plugins.reports().cloned(), |p, a, q| plugins.check_in(q, p, a), &|_| {}));
    (an.issues, cache)
}

/// A plugin with a check the worker does not have.
pub struct Extra;

impl openecraft_api::Plugin for Extra {
    fn info(&self) -> openecraft_api::Info {
        openecraft_api::Info { id: "extra".into(), name: openecraft_api::Text::Borrowed("Extra"), version: "1".into(), description: openecraft_api::Text::Borrowed("") }
    }
    fn register(&self, reg: &mut openecraft_api::Registry) -> Result<(), String> {
        reg.check("extra_check", "Extra", |_, _| Ok(Vec::new()));
        Ok(())
    }
}
