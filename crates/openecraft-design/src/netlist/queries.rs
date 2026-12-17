//! The netlists and the point-to-point connections as queries of the engine
//! (`openecraft-query`, roadmap 2.4, `docs/architecture/queries.md`).
//!
//! Inputs are the pages (by key), the list of them, the symbol library, the jumpers of the
//! terminal strips and the rest of the project (everything but the pages). On them:
//!
//! - `page_scan(page, bridge)`: what [`PageScan::new`] finds on one schematic page; reads the
//!   page and the symbol library only.
//! - `netlist(bridge)`: the scans joined ([`Netlist::assemble`]). A page edit that leaves its
//!   scan equal (a symbol moved without touching anything) recomputes the scan and the
//!   netlist, and stops there when the netlist is equal too.
//! - `page_connections(page)`: the page as the connections read it, the placement of the
//!   symbols none of which connects to anything set aside, so that moving one does not
//!   change it.
//! - `connections`: [`connections`] over both netlists, those pages and the rest of the project.
//!
//! [`Netlist::build`] (every page scanned, nothing kept) stays beside it as the oracle of
//! the equality tests and the answer when a query is cancelled.

use super::*;
use crate::changes::ChangeSet;
use openecraft_query::{Db, Durability, Error, Query};
use std::collections::HashMap;

/// The project of a page scan: the symbol library is all it reads besides the page.
struct Host(Project);

impl PartialEq for Host {
    fn eq(&self, other: &Self) -> bool {
        self.0.symbols == other.0.symbols
    }
}

const HOST: Query<(), Host> = Query { name: "scan_host", run: host };
const SCAN: Query<(u64, u64), PageScan> = Query { name: "page_scan", run: page_scan };
const NETLIST: Query<u64, Netlist> = Query { name: "netlist", run: netlist };
const PAGE_CONNECTIONS: Query<(u64, u64), Page> = Query { name: "page_connections", run: page_connections };
const CONNECTIONS: Query<(), Vec<Connection>> = Query { name: "connections", run: connections_query };

/// The pages in project order: (key, schematic).
type Pages = Vec<(u64, bool)>;
type Jumpers = Vec<(String, Vec<String>)>;
type Rails = Vec<Vec<(String, String)>>;

fn host(db: &Db, (): ()) -> Result<Host, Error> {
    let symbols = db.input::<(), crate::model::symlib::SymbolList>("symbols", &())?;
    Ok(Host(Project { symbols: (*symbols).clone(), ..Project::default() }))
}

#[allow(clippy::redundant_allocation)] // the input is an Arc kept beside the database too
fn page(db: &Db, key: u64) -> Result<Arc<Arc<Page>>, Error> {
    db.input("page", &key)
}

fn page_scan(db: &Db, (key, bridge): (u64, u64)) -> Result<PageScan, Error> {
    let page = page(db, key)?;
    let host = db.get(&HOST, ())?;
    Ok(PageScan::new(&host.0, &page, bridge == 1))
}

fn netlist(db: &Db, bridge: u64) -> Result<Netlist, Error> {
    let pages = db.input::<(), Pages>("pages", &())?;
    let mut scans = Vec::new();
    let mut held: Vec<Option<Arc<Arc<Page>>>> = vec![None; pages.len()];
    for (pi, &(key, schematic)) in pages.iter().enumerate() {
        if schematic {
            scans.push((pi, db.get(&SCAN, (key, bridge))?));
            held[pi] = Some(page(db, key)?);
        }
    }
    let jumpers = if bridge == 1 { (*db.input::<(), Jumpers>("jumpers", &())?).clone() } else { Vec::new() };
    let rails = if bridge == 1 { (*db.input::<(), Rails>("rails", &())?).clone() } else { Vec::new() };
    Ok(Netlist::assemble(bridge == 1, &scans, &|pi| &***held[pi].as_ref().expect("page of a scan"), &jumpers, &rails))
}

/// Symbols whose pins touch nothing and are alone on their nets in both netlists.
fn inert(scan: &PageScan, nl: &Netlist, pi: usize) -> std::collections::HashSet<u64> {
    let mut pins: HashMap<u64, (usize, bool)> = HashMap::new();
    for &(si, id, pin, ..) in &scan.pins {
        // The net's one pin must be this very instance: ids may repeat across pages.
        let alone = nl.pin_net.get(&(id, pin)).is_some_and(|&n| nl.nets[n].pins == [PinRef { page: pi, sym: si, pin }] && nl.nets[n].wires.is_empty() && nl.nets[n].view_pins.is_empty());
        let e = pins.entry(id).or_insert((0, true));
        e.0 += 1;
        e.1 &= alone;
    }
    // A symbol with other connection points (internal, junction, on a view) is not set aside.
    for &(id, ..) in &scan.connection_points {
        if let Some(e) = pins.get_mut(&id) {
            e.0 = e.0.wrapping_sub(1);
        }
    }
    pins.into_iter().filter(|(_, (left, alone))| *left == 0 && *alone).map(|(id, _)| id).collect()
}

fn page_connections(db: &Db, (key, schematic): (u64, u64)) -> Result<Page, Error> {
    let held = page(db, key)?;
    let mut page = Page::clone(&held);
    if schematic == 1 {
        let pages = db.input::<(), Pages>("pages", &())?;
        let pi = pages.iter().position(|&(k, _)| k == key).expect("page of the list");
        let (nl, open) = (db.get(&NETLIST, 1)?, db.get(&NETLIST, 0)?);
        let (scan, scan_open) = (db.get(&SCAN, (key, 1))?, db.get(&SCAN, (key, 0))?);
        let (bridged, apart) = (inert(&scan, &nl, pi), inert(&scan_open, &open, pi));
        for s in page.symbols.iter_mut().filter(|s| bridged.contains(&s.id) && apart.contains(&s.id)) {
            (s.pos, s.rot, s.mirror, s.size) = (crate::geom::p(0.0, 0.0), 0, false, None);
        }
    }
    Ok(page)
}

fn connections_query(db: &Db, (): ()) -> Result<Vec<Connection>, Error> {
    let (nl, open) = (db.get(&NETLIST, 1)?, db.get(&NETLIST, 0)?);
    let pages = db.input::<(), Pages>("pages", &())?;
    let mut prj = Project::clone(&*db.input::<(), Project>("rest", &())?);
    for &(key, schematic) in pages.iter() {
        prj.pages.push(if schematic {
            let held = db.get(&PAGE_CONNECTIONS, (key, 1))?;
            Page::clone(&held)
        } else {
            let held = page(db, key)?;
            Page::clone(&held)
        });
    }
    Ok(connections(&prj, &nl, &open))
}

/// The netlists and connections of a project, brought up to date by what changed since
/// the last call of [`NetQueries::sync`].
#[derive(Default, Clone)]
pub struct NetQueries {
    db: Db,
    pages: HashMap<u64, Arc<Page>>,
    symbols: Option<crate::model::symlib::SymbolList>,
    /// Scans run when the last sync began.
    mark: usize,
    /// Pages the last sync compared with the ones held.
    compared: usize,
}

impl NetQueries {
    /// Takes the project as the inputs of the queries; only what differs from the last
    /// call changes an input.
    pub fn sync(&mut self, prj: &Project) {
        self.sync_changed(prj, None);
    }

    /// Like [`NetQueries::sync`] for a project that differs from the last one synced by
    /// `changes` only: a page they do not name is not compared, the project beyond its
    /// pages only when they name more than pages. `None`: compare everything.
    pub fn sync_changed(&mut self, prj: &Project, changes: Option<&ChangeSet>) {
        self.mark = self.db.recomputed(SCAN.name);
        self.compared = 0;
        let beyond = changes.is_none_or(ChangeSet::beyond_pages);
        if self.symbols.as_ref().is_none_or(|s| !s.same_snapshot(&prj.symbols)) {
            self.symbols = Some(prj.symbols.clone());
            self.db.set_input("symbols", &(), prj.symbols.clone(), Durability::High);
        }
        if beyond {
            self.db.set_input("rest", &(), prj.without_pages(), Durability::High);
            self.db.set_input("jumpers", &(), crate::strips::jumper_groups(prj), Durability::High);
        }
        // The terminals of a PE rail are on the pages: looked at after every change (equal: no new revision).
        self.db.set_input("rails", &(), crate::strips::rail_groups(prj), Durability::High);
        let mut list: Pages = Vec::with_capacity(prj.pages.len());
        let mut seen = HashSet::new();
        for p in &prj.pages {
            // Ids of old files may repeat or be 0: the next free key stands in.
            let mut key = p.id;
            while !seen.insert(key) {
                key = key.wrapping_add(0x9e37_79b9_7f4a_7c15);
            }
            let kept = changes.is_some_and(|c| !c.page_may_differ(p.id)) && self.pages.contains_key(&key);
            if !kept {
                self.compared += 1;
                if self.pages.get(&key).is_none_or(|have| **have != *p) {
                    let new = Arc::new(p.clone());
                    self.pages.insert(key, new.clone());
                    self.db.set_input("page", &key, new, Durability::Low);
                }
            }
            list.push((key, prj.analysed(p)));
        }
        // A removed page takes its input and the results read from it along.
        let gone: Vec<u64> = self.pages.keys().filter(|key| !seen.contains(*key)).copied().collect();
        self.db.remove_inputs("page", &gone);
        self.pages.retain(|key, _| seen.contains(key));
        self.db.set_input("pages", &(), list, Durability::Low);
    }

    /// Pages scanned again since the last [`NetQueries::sync`] (both netlists).
    pub fn scanned(&self) -> usize {
        self.recomputed(SCAN.name) - self.mark
    }

    /// Pages the last [`NetQueries::sync`] compared with the ones held.
    pub fn compared(&self) -> usize {
        self.compared
    }

    /// How often the query of this name ran since the first sync.
    pub fn recomputed(&self, name: &str) -> usize {
        self.db.recomputed(name)
    }

    /// The inputs and the results the database holds.
    pub fn entries(&self) -> (usize, usize) {
        (self.db.inputs(), self.db.memos())
    }

    /// The netlist with the terminal sides bridged and the one with them apart, of the
    /// project last synced (`prj`; the build of the legacy path takes over if a query fails).
    pub fn netlists(&self, prj: &Project) -> (Netlist, Netlist) {
        let get = |bridge: u64| match self.db.get(&NETLIST, bridge) {
            Ok(nl) => (*nl).clone(),
            Err(_) => Netlist::build(prj, bridge == 1),
        };
        (get(1), get(0))
    }

    /// The connections of the project last synced, from `nl` and `open` of [`NetQueries::netlists`]: the same
    /// `Arc` as the call before while they stay equal (the query keeps its value), so that a reader tells them
    /// unchanged by the pointer.
    pub fn connections(&self, prj: &Project, nl: &Netlist, open: &Netlist) -> Arc<Vec<Connection>> {
        match self.db.get(&CONNECTIONS, ()) {
            Ok(c) => c,
            Err(_) => Arc::new(connections(prj, nl, open)),
        }
    }
}
