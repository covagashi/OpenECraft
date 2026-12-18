//! The device / cross-reference index as queries (roadmap 2.4, `docs/architecture/queries.md`):
//! `page_index` reads one page and the symbols, `project_index` merges the pages in order.
//! [`IndexDb`] feeds a project to the engine and keeps the results from build to build;
//! [`Index::build`] stays as the legacy path the tests compare with.

use crate::changes::ChangeSet;
use super::{DeviceEntry, Index, Loc};
use crate::model::page_types::DeviceScope;
use crate::model::{Page, Project};
use crate::properties::device_role;
use crate::symbols::Func;
use crate::symlib::Symbols;
use openecraft_query::{Db, Durability, Error, Query};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Key of a page input: its hidden id, or its position for a project whose ids are
/// missing or repeated (old files). `(0, id)` or `(1, position)`.
type PageKey = (u32, u64);

/// A page as an input, with what the devices have on it (the types of the project decide):
/// equal when that is the same and it is the same copy or has the same content.
struct PageIn(Arc<Page>, DeviceScope);

impl PartialEq for PageIn {
    fn eq(&self, other: &Self) -> bool {
        self.1 == other.1 && (Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0)
    }
}

/// The symbols of the project as an input: equal for the same snapshot.
struct SymbolsIn(Symbols);

impl PartialEq for SymbolsIn {
    fn eq(&self, other: &Self) -> bool {
        self.0.same_snapshot(&other.0)
    }
}

/// What one page adds to the index; `Loc::page` is 0 here, the merge sets the position,
/// so moving a page in the list does not recompute it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageIndex {
    devices: BTreeMap<String, DeviceEntry>,
    interruptions: BTreeMap<String, Vec<Loc>>,
    cable_cores: BTreeMap<String, Vec<(u64, String)>>,
}

static PAGE_INDEX: Query<PageKey, PageIndex> = Query { name: "page_index", run: page_index };
static PROJECT_INDEX: Query<(), Index> = Query { name: "project_index", run: project_index };

fn page_index(db: &Db, key: PageKey) -> Result<PageIndex, Error> {
    let page = db.input::<_, PageIn>("page", &key)?;
    let symbols = db.input::<_, SymbolsIn>("symbols", &())?;
    let (page, scope) = (&page.0, page.1);
    let mut idx = PageIndex::default();
    for w in &page.wires {
        if !w.cable.is_empty() {
            idx.cable_cores.entry(w.cable.clone()).or_default().push((w.id, w.core.clone()));
        }
    }
    if scope == DeviceScope::Nothing {
        return Ok(idx);
    }
    for s in &page.symbols {
        let Some(def) = symbols.0.get(&s.sym) else { continue };
        let loc = Loc { page: 0, sym_id: s.id, pos: s.pos };
        if s.func(&def) == Func::Interruption {
            if scope == DeviceScope::Functions {
                idx.interruptions.entry(s.interruption_key()).or_default().push(loc);
            }
        } else if let Some(role) = device_role(scope, &def, s) {
            idx.devices.entry(s.tag.clone()).or_default().add(role, loc);
        }
    }
    Ok(idx)
}

fn project_index(db: &Db, _: ()) -> Result<Index, Error> {
    let keys = db.input::<_, Vec<PageKey>>("page_keys", &())?;
    let mut idx = Index::default();
    for (pi, key) in keys.iter().enumerate() {
        let part = db.get(&PAGE_INDEX, *key)?;
        let at = |l: &Loc| Loc { page: pi, ..*l };
        for (cable, cores) in &part.cable_cores {
            idx.cable_cores.entry(cable.clone()).or_default().extend(cores.iter().map(|(id, core)| (pi, *id, core.clone())));
        }
        for (name, locs) in &part.interruptions {
            idx.interruptions.entry(name.clone()).or_default().extend(locs.iter().map(at));
        }
        for (tag, d) in &part.devices {
            let e = idx.devices.entry(tag.clone()).or_default();
            e.mains.extend(d.mains.iter().map(at));
            e.auxs.extend(d.auxs.iter().map(at));
            e.others.extend(d.others.iter().map(at));
            e.plc_points.extend(d.plc_points.iter().map(at));
            e.overviews.extend(d.overviews.iter().map(at));
            e.boxes.extend(d.boxes.iter().map(at));
        }
    }
    // Same order as `Index::build`.
    for dev in idx.devices.values_mut() {
        dev.sort_by_place();
    }
    Ok(idx)
}

/// The query database of the index and the copies of the pages it was fed. A clone is a
/// snapshot: it keeps the inputs and the results and goes on on its own.
#[derive(Default, Clone)]
pub struct IndexDb {
    db: Db,
    pages: BTreeMap<PageKey, (Arc<Page>, DeviceScope)>,
    /// Pages the last build compared with the ones held.
    compared: usize,
    /// How many times the index was built, for tests that count the work of idle frames.
    builds: usize,
}

impl IndexDb {
    /// The index of `prj`; only the pages that differ from the last call are read again.
    pub fn build(&mut self, prj: &Project) -> Index {
        self.build_changed(prj, None)
    }

    /// Like [`IndexDb::build`] for a project that differs from the last one by `changes`
    /// only: a page they do not name is not compared, the symbol table only when they
    /// name more than pages. `None`: compare everything.
    pub fn build_changed(&mut self, prj: &Project, changes: Option<&ChangeSet>) -> Index {
        self.compared = 0;
        self.builds += 1;
        let ids: std::collections::BTreeSet<u64> = prj.pages.iter().map(|p| p.id).collect();
        let keyed = ids.len() == prj.pages.len() && !ids.contains(&0);
        let keys: Vec<PageKey> = prj.pages.iter().enumerate().map(|(i, p)| if keyed { (0, p.id) } else { (1, i as u64) }).collect();
        // A removed page (or one whose key changed) takes its input and its results along.
        let live: std::collections::BTreeSet<PageKey> = keys.iter().copied().collect();
        let gone: Vec<PageKey> = self.pages.keys().filter(|k| !live.contains(*k)).copied().collect();
        self.db.remove_inputs("page", &gone);
        self.pages.retain(|k, _| live.contains(k));
        if changes.is_none_or(ChangeSet::beyond_pages) {
            self.db.set_input("symbols", &(), SymbolsIn(prj.symbol_table()), Durability::High);
        }
        for (key, page) in keys.iter().zip(&prj.pages) {
            // The type of a page that did not change may have: its scope is looked at every time.
            let scope = prj.device_scope(page);
            let held = self.pages.get(key);
            let kept = match held {
                Some(_) if changes.is_some_and(|c| !c.page_may_differ(page.id)) => true,
                held => {
                    self.compared += 1;
                    held.is_some_and(|(have, _)| **have == *page)
                }
            };
            let copy = match held {
                Some((_, had)) if kept && *had == scope => continue,
                Some((have, _)) if kept => have.clone(),
                _ => Arc::new(page.clone()),
            };
            self.pages.insert(*key, (copy.clone(), scope));
            self.db.set_input("page", key, PageIn(copy, scope), Durability::Low);
        }
        self.db.set_input("page_keys", &(), keys, Durability::Low);
        (*self.db.get(&PROJECT_INDEX, ()).expect("the index queries read inputs that are set and are not cancelled")).clone()
    }

    /// How many times the index was built ([`IndexDb::build`], [`IndexDb::build_changed`]).
    pub fn builds(&self) -> usize {
        self.builds
    }

    /// Pages the last [`IndexDb::build`] compared with the ones held.
    pub fn compared(&self) -> usize {
        self.compared
    }

    /// How often the query of this name ran (`page_index`, `project_index`), for tests.
    pub fn recomputed(&self, query: &str) -> usize {
        self.db.recomputed(query)
    }

    /// The inputs and the results the database holds.
    pub fn entries(&self) -> (usize, usize) {
        (self.db.inputs(), self.db.memos())
    }
}
