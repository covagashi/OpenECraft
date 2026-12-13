//! Panel wiring, duct fill, field plan, wire ends and revision changes as queries of the
//! engine (`openecraft-query`, roadmap 2.4 PR B3, `docs/architecture/queries.md`), over
//! the connections ([`NetQueries`](crate::netlist::NetQueries)) and the layout.
//!
//! Inputs: the connections, the project without pages, enclosures and what only one query
//! reads (`rest`), the symbols of each page without their geometry (`symbols`) and each
//! enclosure (`enclosure`). On them:
//!
//! - `stub(enclosure)`: what the other queries need of an enclosure they do not wire
//!   (size, bay, plinth, which devices stand in it); moving an item leaves it equal.
//! - `placed`: the enclosures of both ends of every connection; `lineups`: the enclosures
//!   standing side by side.
//! - `wiring_of(k)`: the wires of the connections whose first end stands in line-up `k`
//!   (the last one: those with an end that is not placed), the unit the code allows: wires
//!   cross enclosures through the passages of a line-up only. It reads the enclosures of
//!   the line-up and those the wires reach, so a move in another line-up does not run it.
//!   `rerouted(k)` is its second pass, only run while a duct is overfull anywhere.
//! - `wiring`: the line-ups joined in the order of the connections ([`virtual_wiring`]).
//! - `ends`, `field_plan`, `pending`: [`Ends::new`], [`field::plan`] and
//!   [`revision::pending`]; the last two read nothing else without a field network or
//!   a released revision.
//! - `duct_fill(enclosure)`: the fill of the ducts of one enclosure from the wires and
//!   cables running through them ([`PanelQueries::duct_fill`]).
//! - `enclosure_weight(enclosure)`: [`panel::enclosure_weight`] of one enclosure from it,
//!   the devices and parts of `rest`, the symbols (terminal strips) and the stubs of the
//!   other enclosures; a part swapped in a device runs it again.
//!
//! The legacy functions stay beside them as the oracle of the equality tests.

use crate::changes::ChangeSet;
use crate::field::{self, Field, Plan};
use crate::model::panel::{Enclosure, ItemKind, PanelItem};
use crate::model::{Page, Project, SymbolInst};
use crate::netlist::Connection;
use crate::panel::{self, DuctContent, DuctFill, DuctRuns, OpenWire, RoutedWire, Weight, Wired};
use crate::production::Ends;
use crate::revision::{PageChanges, Revision, State};
use openecraft_query::{Db, Durability, Error, Query};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The enclosures of both ends of a connection.
type Placed = Vec<(Option<usize>, Option<usize>)>;
/// The host project of a line-up with the indices and the connections of its wires.
type Host = Option<(Project, Vec<usize>, Vec<Connection>)>;

const STUB: Query<u64, Enclosure> = Query { name: "enclosure_stub", run: stub };
const PLACED: Query<(), Placed> = Query { name: "placed", run: placed };
const LINEUPS: Query<(), Vec<Vec<usize>>> = Query { name: "lineups", run: lineups };
const WIRING_OF: Query<u64, Raw> = Query { name: "wiring_of", run: wiring_of };
const REROUTED: Query<u64, Vec<RoutedWire>> = Query { name: "rerouted", run: rerouted };
const WIRING: Query<(), (Vec<RoutedWire>, Vec<OpenWire>)> = Query { name: "wiring", run: wiring };
const ENDS: Query<(), Ends> = Query { name: "ends", run: ends };
const FIELD: Query<(), Plan> = Query { name: "field_plan", run: field_plan };
const PENDING: Query<(), Vec<PageChanges>> = Query { name: "pending", run: pending };
const DUCT_FILL: Query<u64, Vec<DuctFill>> = Query { name: "duct_fill", run: duct_fill };
const WEIGHT: Query<u64, Weight> = Query { name: "enclosure_weight", run: weight };

/// The first pass of the wiring of one line-up and whether a duct is overfull in it.
#[derive(Clone, Debug, PartialEq)]
struct Raw {
    wired: Wired,
    overfull: bool,
}

/// The input of an enclosure.
type Held = Arc<Enclosure>;

/// The project without what the queries read through inputs of their own.
fn bare(prj: &Project) -> Project {
    let mut rest = prj.without_pages();
    rest.layout.enclosures.clear();
    rest.revisions.clear();
    rest.field = Default::default();
    rest.next_id = 0; // no query reads it, and every new object bumps it
    rest
}

fn count(db: &Db, name: &'static str) -> Result<usize, Error> {
    Ok(*db.input::<(), usize>(name, &())?)
}

/// The project as a query reads it: the pages of `pages` with their symbols (the others
/// empty), the enclosures of `real` as they are and the others as their stubs (`None`: no
/// enclosure at all).
fn project(db: &Db, pages: &BTreeSet<usize>, real: Option<&dyn Fn(usize) -> bool>) -> Result<Project, Error> {
    let mut prj = Project::clone(&*db.input::<(), Project>("rest", &())?);
    for i in 0..count(db, "pages")? {
        let mut page = Page::default();
        if pages.contains(&i) {
            page.symbols = (*db.input::<u64, Vec<SymbolInst>>("symbols", &(i as u64))?).clone();
        }
        prj.pages.push(page);
    }
    if let Some(real) = real {
        for ei in 0..count(db, "enclosures")? {
            prj.layout.enclosures.push(if real(ei) { Enclosure::clone(&**db.input::<u64, Held>("enclosure", &(ei as u64))?) } else { (*db.get(&STUB, ei as u64)?).clone() });
        }
    }
    Ok(prj)
}

fn stub(db: &Db, ei: u64) -> Result<Enclosure, Error> {
    let e = db.input::<u64, Held>("enclosure", &ei)?;
    let items = e.items.iter().filter(|i| i.kind == ItemKind::Device).map(|i| PanelItem { id: i.id, kind: i.kind, tag: i.tag.clone(), terminal: i.terminal.clone(), part: i.part.clone(), single_part: i.single_part, ..Default::default() }).collect();
    Ok(Enclosure { id: e.id, bayed_to: e.bayed_to, width: e.width, height: e.height, build: e.build.clone(), items, ..Default::default() })
}

fn pages_of(conns: &[Connection]) -> BTreeSet<usize> {
    conns.iter().flat_map(|c| [c.a.page, c.b.page]).collect()
}

fn placed(db: &Db, (): ()) -> Result<Placed, Error> {
    let conns = db.input::<(), Vec<Connection>>("conns", &())?;
    let prj = project(db, &pages_of(&conns), Some(&|_| false))?;
    let at = |p: crate::netlist::PinRef| panel::locate_symbol(&prj, &prj.pages[p.page].symbols[p.sym]).map(|(ei, _)| ei);
    Ok(conns.iter().map(|c| (at(c.a), at(c.b))).collect())
}

fn lineups(db: &Db, (): ()) -> Result<Vec<Vec<usize>>, Error> {
    let mut layout = crate::model::Layout::default();
    for ei in 0..count(db, "enclosures")? {
        layout.enclosures.push((*db.get(&STUB, ei as u64)?).clone());
    }
    Ok(panel::lineups(&layout))
}

/// The line-up a connection belongs to: where its first end stands; the one past the
/// last for a connection whose first end is not placed.
fn group(lineups: &[Vec<usize>], first: Option<usize>) -> usize {
    first.and_then(|e| lineups.iter().position(|l| l.contains(&e))).unwrap_or(lineups.len())
}

/// The project as the wiring of line-up `k` reads it and the connections of the line-up
/// (their indices); none without connections.
fn lineup_host(db: &Db, k: u64) -> Result<Host, Error> {
    let (lineups, placed) = (db.get(&LINEUPS, ())?, db.get(&PLACED, ())?);
    let conns = db.input::<(), Vec<Connection>>("conns", &())?;
    let k = k as usize;
    let at: Vec<usize> = (0..conns.len()).filter(|&n| group(&lineups, placed[n].0) == k).collect();
    if at.is_empty() {
        return Ok(None);
    }
    let sub: Vec<Connection> = at.iter().map(|&n| conns[n].clone()).collect();
    let mut real: BTreeSet<usize> = lineups.get(k).into_iter().flatten().copied().collect();
    // The unplaced group wires nothing: its result does not depend on the enclosures.
    if k < lineups.len() {
        real.extend(at.iter().flat_map(|&n| [placed[n].0, placed[n].1]).flatten());
    }
    let prj = project(db, &pages_of(&sub), Some(&|ei| real.contains(&ei)))?;
    Ok(Some((prj, at, sub)))
}

fn wiring_of(db: &Db, k: u64) -> Result<Raw, Error> {
    let Some((prj, at, sub)) = lineup_host(db, k)? else {
        return Ok(Raw { wired: Wired { routed: Vec::new(), ends: Vec::new(), routed_at: Vec::new(), open: Vec::new(), open_at: Vec::new() }, overfull: false });
    };
    let mut wired = panel::wire_connections(&prj, &sub);
    for n in wired.routed_at.iter_mut().chain(&mut wired.open_at) {
        *n = at[*n];
    }
    let overfull = panel::overfull(&prj, &wired.routed);
    Ok(Raw { wired, overfull })
}

fn rerouted(db: &Db, k: u64) -> Result<Vec<RoutedWire>, Error> {
    let raw = db.get(&WIRING_OF, k)?;
    let mut routed = raw.wired.routed.clone();
    if let Some((prj, ..)) = lineup_host(db, k)? {
        panel::reroute(&prj, &mut routed, &raw.wired.ends);
    }
    Ok(routed)
}

fn wiring(db: &Db, (): ()) -> Result<(Vec<RoutedWire>, Vec<OpenWire>), Error> {
    let groups = db.get(&LINEUPS, ())?.len() + 1;
    let raws = (0..groups as u64).map(|k| db.get(&WIRING_OF, k)).collect::<Result<Vec<_>, _>>()?;
    // A duct overfull anywhere sends every wire through the second pass, as in the legacy build.
    let forced = raws.iter().any(|r| r.overfull);
    let (mut routed, mut open) = (Vec::new(), Vec::new());
    for (k, raw) in raws.iter().enumerate() {
        let lists = if forced && !raw.wired.routed.is_empty() { (*db.get(&REROUTED, k as u64)?).clone() } else { raw.wired.routed.clone() };
        routed.extend(raw.wired.routed_at.iter().copied().zip(lists));
        open.extend(raw.wired.open_at.iter().copied().zip(raw.wired.open.iter().cloned()));
    }
    routed.sort_by_key(|(n, _)| *n);
    open.sort_by_key(|(n, _)| *n);
    Ok((routed.into_iter().map(|(_, w)| w).collect(), open.into_iter().map(|(_, w)| w).collect()))
}

fn ends(db: &Db, (): ()) -> Result<Ends, Error> {
    let conns = db.input::<(), Vec<Connection>>("conns", &())?;
    let prj = project(db, &pages_of(&conns), None)?;
    Ok(Ends::new(&prj, &conns))
}

fn field_plan(db: &Db, (): ()) -> Result<Plan, Error> {
    let f = db.input::<(), Field>("field", &())?;
    let conns = db.input::<(), Vec<Connection>>("conns", &())?;
    // Without a network the plan reads nothing else.
    let mut prj = if f.is_empty() { Project::default() } else { project(db, &pages_of(&conns), Some(&|_| true))? };
    prj.field = (*f).clone();
    Ok(field::plan(&prj, if f.is_empty() { &[] } else { &conns }))
}

fn pending(db: &Db, (): ()) -> Result<Vec<PageChanges>, Error> {
    let revisions = db.input::<(), Vec<Revision>>("revisions", &())?;
    if !revisions.iter().any(|r| r.state == State::Released) {
        return Ok(Vec::new());
    }
    let mut prj = Project::clone(&*db.input::<(), Project>("rest", &())?);
    prj.revisions = (*revisions).clone();
    for i in 0..count(db, "pages")? {
        prj.pages.push(Page::clone(&**db.input::<u64, Arc<Page>>("page", &(i as u64))?));
    }
    Ok(crate::revision::pending(&prj))
}

fn duct_fill(db: &Db, ei: u64) -> Result<Vec<DuctFill>, Error> {
    let ducts = db.input::<u64, Vec<PanelItem>>("ducts", &ei)?;
    let runs = db.input::<u64, Vec<DuctRuns>>("duct_runs", &ei)?;
    Ok(panel::duct_fill_of(ei as usize, &ducts, &runs))
}

fn weight(db: &Db, ei: u64) -> Result<Weight, Error> {
    // The symbols tell terminal strips and their terminals; the other enclosures their placed terminals.
    let pages = (0..count(db, "pages")?).collect();
    let prj = project(db, &pages, Some(&|e| e == ei as usize))?;
    Ok(panel::enclosure_weight(&prj, &prj.layout.enclosures[ei as usize]))
}

/// The wiring, ends, field plan, revision changes, duct fill and enclosure weights of a
/// project, brought up to date by what changed since the last call of [`PanelQueries::sync`].
#[derive(Default, Clone)]
pub struct PanelQueries {
    db: Db,
    enclosures: Vec<Held>,
    pages: Vec<Arc<Page>>,
    /// The numbers of pages and enclosures of the last sync; none before it.
    shape: Option<(usize, usize)>,
    /// Pages and enclosures the last sync read again or compared.
    compared: usize,
}

impl PanelQueries {
    /// Takes the project and its connections as the inputs of the queries; only what
    /// differs from the last call changes an input.
    pub fn sync(&mut self, prj: &Project, conns: &[Connection]) {
        self.sync_changed(prj, conns, None);
    }

    /// Like [`PanelQueries::sync`] for a project that differs from the last one synced by
    /// `changes` only: a page or enclosure they do not name is not read again, the project
    /// beyond them only when they name more than pages. `None`: compare everything.
    pub fn sync_changed(&mut self, prj: &Project, conns: &[Connection], changes: Option<&ChangeSet>) {
        let low = Durability::Low;
        self.compared = 0;
        let beyond = changes.is_none_or(ChangeSet::beyond_pages);
        // A database that holds nothing yet takes everything.
        let shape = (prj.pages.len(), prj.layout.enclosures.len());
        let known = changes.filter(|_| self.shape == Some(shape));
        self.shape = Some(shape);
        self.db.set_input("conns", &(), conns.to_vec(), low);
        if beyond {
            self.db.set_input("rest", &(), bare(prj), low);
            self.db.set_input("field", &(), prj.field.clone(), low);
            self.db.set_input("revisions", &(), prj.revisions.clone(), low);
        }
        self.db.set_input("pages", &(), prj.pages.len(), low);
        for (i, p) in prj.pages.iter().enumerate() {
            if known.is_some_and(|c| !c.page_may_differ(p.id)) {
                continue;
            }
            self.compared += 1;
            let symbols: Vec<SymbolInst> = p
                .symbols
                .iter()
                .map(|s| {
                    let mut s = s.clone();
                    (s.pos, s.rot, s.mirror, s.size, s.label_place, s.xref_place) = (Default::default(), 0, false, None, None, None);
                    s
                })
                .collect();
            self.db.set_input("symbols", &(i as u64), symbols, low);
        }
        // The pages the revision changes are compared on matter with a released revision only.
        if crate::revision::last_released(prj).is_some() {
            for (i, p) in prj.pages.iter().enumerate() {
                if self.pages.get(i).is_some() && known.is_some_and(|c| !c.page_may_differ(p.id)) {
                    continue;
                }
                if self.pages.get(i).is_none_or(|have| **have != *p) {
                    let new = Arc::new(p.clone());
                    match self.pages.get_mut(i) {
                        Some(have) => *have = new.clone(),
                        None => self.pages.push(new.clone()),
                    }
                    self.db.set_input("page", &(i as u64), new, low);
                }
            }
        } else {
            // Held copies would go stale unseen: the next release reads every page.
            self.pages.clear();
        }
        self.pages.truncate(prj.pages.len());
        let enclosures = &prj.layout.enclosures;
        self.enclosures.truncate(enclosures.len());
        self.db.set_input("enclosures", &(), enclosures.len(), low);
        for (ei, e) in enclosures.iter().enumerate() {
            if known.is_some_and(|c| !c.enclosure_may_differ(e.id)) {
                continue;
            }
            self.compared += 1;
            if self.enclosures.get(ei).is_none_or(|have| **have != *e) {
                let new = Arc::new(e.clone());
                match self.enclosures.get_mut(ei) {
                    Some(have) => *have = new.clone(),
                    None => self.enclosures.push(new.clone()),
                }
                self.db.set_input("enclosure", &(ei as u64), new, low);
            }
        }
    }

    /// Pages and enclosures the last [`PanelQueries::sync`] read again or compared.
    pub fn compared(&self) -> usize {
        self.compared
    }

    /// How often the query of this name ran since the first sync.
    pub fn recomputed(&self, name: &str) -> usize {
        self.db.recomputed(name)
    }

    /// [`panel::virtual_wiring`] of the project last synced (`prj` and `conns`: the
    /// legacy function takes over if a query fails).
    pub fn wiring(&self, prj: &Project, conns: &[Connection]) -> (Vec<RoutedWire>, Vec<OpenWire>) {
        match self.db.get(&WIRING, ()) {
            Ok(w) => (*w).clone(),
            Err(_) => panel::virtual_wiring(prj, conns),
        }
    }

    /// [`Ends::new`] of the project last synced.
    pub fn ends(&self, prj: &Project, conns: &[Connection]) -> Ends {
        match self.db.get(&ENDS, ()) {
            Ok(e) => (*e).clone(),
            Err(_) => Ends::new(prj, conns),
        }
    }

    /// [`field::plan`] of the project last synced.
    pub fn field(&self, prj: &Project, conns: &[Connection]) -> Plan {
        match self.db.get(&FIELD, ()) {
            Ok(p) => (*p).clone(),
            Err(_) => field::plan(prj, conns),
        }
    }

    /// [`crate::revision::pending`] of the project last synced.
    pub fn changes(&self, prj: &Project) -> Vec<PageChanges> {
        match self.db.get(&PENDING, ()) {
            Ok(c) => (*c).clone(),
            Err(_) => crate::revision::pending(prj),
        }
    }

    /// [`panel::enclosure_weight`] of every enclosure of the project last synced, by index.
    pub fn weights(&self, prj: &Project) -> Vec<Weight> {
        let all = &prj.layout.enclosures;
        (0..all.len()).map(|ei| self.db.get(&WEIGHT, ei as u64).map(|w| (*w).clone()).unwrap_or_else(|_| panel::enclosure_weight(prj, &all[ei]))).collect()
    }

    /// [`panel::duct_fill`] of the project last synced for these wires and these cables
    /// and tubes (what the 3D routing made of them): the ducts of an enclosure are
    /// worked out again only when what runs through them or they themselves changed.
    pub fn duct_fill(&mut self, prj: &Project, wiring: &[RoutedWire], contents: &[DuctContent]) -> Vec<DuctFill> {
        let runs = panel::duct_runs(wiring, contents);
        for (ei, e) in prj.layout.enclosures.iter().enumerate() {
            let ducts: Vec<PanelItem> = e.items.iter().filter(|i| i.kind == ItemKind::Duct).cloned().collect();
            self.db.set_input("ducts", &(ei as u64), ducts, Durability::Low);
            self.db.set_input("duct_runs", &(ei as u64), runs.get(&ei).cloned().unwrap_or_default(), Durability::Low);
        }
        let mut out = Vec::new();
        for ei in 0..prj.layout.enclosures.len() {
            match self.db.get(&DUCT_FILL, ei as u64) {
                Ok(f) => out.extend(f.iter().cloned()),
                Err(_) => return panel::duct_fill(prj, wiring, contents),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
