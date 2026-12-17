//! Further placements of a function (roadmap 2.19 PR 2, `docs/roadmap/plans/2-19-placements.md`):
//! a placed symbol with [`SymbolInst::function`] set shows a function drawn elsewhere.
//!
//! It keeps what belongs to its place (position, turn, placed texts, its connection point
//! designations), its tag and the values of [`PLACEMENT_KEYS`]; the rest of the function data
//! (text, definition, values) is read at the function, through [`Project::function_of`].
//! On its page it counts as [`Func::Overview`] whatever its symbol says, so it is neither
//! analysed nor a main function ([`SymbolInst::func`]).

use crate::engine::{Object, Op, PropRef, TypedOp};
use crate::model::released::Refusal;
use crate::model::{Page, PageKind, Project, SymbolInst};
use crate::model::options::Item;
use crate::model::panel::{ItemKind, PanelItem};
use crate::representation;
use crate::symbols::{Category, Func, SymbolDef};
use openecraft_i18n::tr_fmt;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The property values a further placement has of its own.
pub const PLACEMENT_KEYS: [&str; 1] = ["function.xref_display"];

impl SymbolInst {
    /// Whether the symbol is a further placement of a function drawn elsewhere.
    pub fn is_placement(&self) -> bool {
        self.function != 0
    }

    /// Whether the builds of the file formats before [`crate::model::NEWEST_FORMAT`] would read it
    /// wrongly: a further placement, or an auxiliary function.
    pub fn newest_format(&self) -> bool {
        self.is_placement() || self.auxiliary
    }

    /// What the symbol is in the evaluation: the function of its definition, an overview
    /// for a further placement, or an auxiliary function where the symbol of a main function is
    /// not the main function of its device ([`SymbolInst::auxiliary`]).
    pub fn func(&self, def: &SymbolDef) -> Func {
        match def.func {
            _ if self.is_placement() => Func::Overview,
            Func::Main { .. } if self.auxiliary => Func::Auxiliary,
            f => f,
        }
    }
}

/// Where the functions were last found: page and symbol index by hidden id. Every hit is checked
/// against the project, so an edit needs no invalidation; clones of a project share it.
#[derive(Clone, Default)]
pub struct FunctionPlaces(Arc<Mutex<HashMap<u64, (usize, usize)>>>);

impl PartialEq for FunctionPlaces {
    /// Caches never make projects differ.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for FunctionPlaces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FunctionPlaces")
    }
}

impl Project {
    /// The symbol that is the function of `s`: `s` itself, or the function a further placement
    /// shows. A link that leads nowhere (see [`Self::function_place`]) gives `s`.
    pub fn function_of<'a>(&'a self, s: &'a SymbolInst) -> &'a SymbolInst {
        self.function_place(s).map_or(s, |(_, f)| f)
    }

    /// The function of a further placement and its page. None for a function itself and for a
    /// link that does not hold: no such symbol on the pages, a symbol that is a further placement
    /// itself, or one of another device (a page copied by a version without placements can
    /// bring a number that names something else here).
    pub fn function_place<'a>(&'a self, s: &'a SymbolInst) -> Option<(usize, &'a SymbolInst)> {
        if !s.is_placement() {
            return None;
        }
        let (page, f) = self.linked_symbol(s.function)?;
        (!f.is_placement() && f.tag == s.tag).then_some((page, f))
    }

    /// The hidden id an edit of the function data of symbol `id` goes to: its function.
    pub fn function_id(&self, id: u64) -> Result<u64, String> {
        let Some((_, s)) = self.placed_symbol(id) else { return Ok(id) };
        if !s.is_placement() {
            return Ok(id);
        }
        self.function_place(s).map(|(_, f)| f.id).ok_or_else(|| tr_fmt!("The function shown by {} is not in the project", s.tag))
    }

    /// [`Self::function_id`] for an edit made at the symbol `id`: refused where the function is
    /// drawn on a released page (the page of `id` itself is the caller's to check).
    pub fn editable_function(&self, id: u64) -> Result<u64, String> {
        let function = self.function_id(id)?;
        if let Some((page, _)) = self.placed_symbol(function).filter(|_| function != id) {
            let refusal = Refusal::of(self, [self.pages[page].id]);
            if !refusal.is_empty() {
                return Err(refusal.refuse());
            }
        }
        Ok(function)
    }

    /// The symbol with hidden id `id` on the pages, and its page.
    fn placed_symbol(&self, id: u64) -> Option<(usize, &SymbolInst)> {
        self.known_place(id).or_else(|| {
            let (page, i) = self.pages.iter().enumerate().find_map(|(page, p)| p.symbols.iter().position(|s| s.id == id).map(|i| (page, i)))?;
            self.places().insert(id, (page, i));
            Some((page, &self.pages[page].symbols[i]))
        })
    }

    /// [`Self::placed_symbol`] for the function `id` a placement names. A place that moved moves others
    /// with it (a page inserted, the first lookup of all), so one pass finds those of all placements.
    fn linked_symbol(&self, id: u64) -> Option<(usize, &SymbolInst)> {
        if let Some(found) = self.known_place(id) {
            return Some(found);
        }
        // A parked function is on no page: asked again for each drawing of its placements.
        if parked(self).any(|s| s.id == id) {
            return None;
        }
        let found = self.placed_symbol(id)?;
        let named: HashSet<u64> = self.pages.iter().flat_map(|p| &p.symbols).map(|s| s.function).filter(|f| *f != 0).collect();
        let mut places = HashMap::new();
        for (page, p) in self.pages.iter().enumerate() {
            for (i, s) in p.symbols.iter().enumerate().filter(|(_, s)| named.contains(&s.id)) {
                places.entry(s.id).or_insert((page, i));
            }
        }
        self.places().extend(places);
        Some(found)
    }

    /// The symbol `id` where it was last found, if it is still there.
    fn known_place(&self, id: u64) -> Option<(usize, &SymbolInst)> {
        let (page, i) = *self.places().get(&id)?;
        self.pages.get(page)?.symbols.get(i).filter(|s| s.id == id).map(|s| (page, s))
    }

    fn places(&self) -> std::sync::MutexGuard<'_, HashMap<u64, (usize, usize)>> {
        self.function_places.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The symbols parked in inactive options, alone or with their page.
fn parked(prj: &Project) -> impl Iterator<Item = &SymbolInst> {
    prj.model_options.options.iter().flat_map(|o| &o.parked).flat_map(|p| match &p.item {
        Item::Symbol(s) => std::slice::from_ref(&**s),
        Item::Page(pg) => &pg.symbols[..],
        _ => &[],
    })
}

/// The symbols on the pages, then the parked ones.
fn every(prj: &Project) -> impl Iterator<Item = &SymbolInst> {
    prj.pages.iter().flat_map(|p| &p.symbols).chain(parked(prj))
}

/// [`every`] to change them.
fn every_mut(prj: &mut Project) -> impl Iterator<Item = &mut SymbolInst> {
    let parked = prj.model_options.options.iter_mut().flat_map(|o| &mut o.parked).flat_map(|p| match &mut p.item {
        Item::Symbol(s) => std::slice::from_mut(&mut **s),
        Item::Page(pg) => &mut pg.symbols[..],
        _ => &mut [],
    });
    prj.pages.iter_mut().flat_map(|p| &mut p.symbols).chain(parked)
}

/// The symbols with the hidden ids `ids`, on the pages or parked, in one pass.
fn by_id<'a>(prj: &'a Project, ids: &HashSet<u64>) -> HashMap<u64, &'a SymbolInst> {
    let mut out = HashMap::new();
    if !ids.is_empty() {
        for s in every(prj).filter(|s| ids.contains(&s.id)) {
            out.entry(s.id).or_insert(s);
        }
    }
    out
}

/// The functions the further placements of `prj` name, on the pages or parked.
fn functions(prj: &Project) -> HashMap<u64, &SymbolInst> {
    by_id(prj, &every(prj).map(|s| s.function).filter(|f| *f != 0).collect())
}

// ------------------------------------------------------- the function data

/// The value keys a placement keeps apart from its function's.
fn is_own(key: &str) -> bool {
    PLACEMENT_KEYS.contains(&key)
}

/// Whether the symbol holds function data itself, which a further placement never does.
fn holds_data(s: &SymbolInst) -> bool {
    s.auxiliary || !s.label.is_empty() || !s.function_text.is_empty() || !s.function_def.is_empty() || !s.plc_bindings.is_empty() || s.level.is_some() || s.values.keys().any(|k| !is_own(k))
}

/// Gives `to` the function data of `from`; the values of the placement `to` stay.
fn take_data(to: &mut SymbolInst, from: &SymbolInst) {
    to.label = from.label.clone();
    to.function_text = from.function_text.clone();
    to.function_def = from.function_def.clone();
    to.plc_bindings = from.plc_bindings.clone();
    to.level = from.level;
    to.auxiliary = from.auxiliary;
    to.values.retain(|k, _| is_own(k));
    to.values.extend(from.values.iter().filter(|(k, _)| !is_own(k)).map(|(k, v)| (k.clone(), v.clone())));
}

/// Copies the property rows of `from` in `source` to the object `to`, which has none.
fn take_rows(prj: &mut Project, to: u64, source: &Project, from: u64) {
    for (prop, index, value) in source.property_rows.of_object(from) {
        prj.property_rows.set(to, prop, index, Some(value.clone()));
    }
}

fn symbol_mut(prj: &mut Project, id: u64) -> Option<&mut SymbolInst> {
    prj.pages.iter_mut().flat_map(|p| &mut p.symbols).find(|s| s.id == id)
}

/// Whether the symbol `sym` can be a further placement on page `page`: drawn in single-line or as an overview, on an
/// overview page whatever its symbol is. The label of a P&ID symbol names its PCT loop, which is not a text of the function.
pub fn can_be_placement(prj: &Project, page: usize, sym: &str) -> bool {
    prj.symbol(sym).is_some_and(|d| d.category != Category::Process) && matches!(representation::symbol_type(prj, page, sym).key, "single_line" | "overview")
}

/// The refusal of a symbol that cannot be a further placement ([`can_be_placement`]).
pub fn no_placement(tag: &str) -> String {
    tr_fmt!("{}: only a single-line or overview symbol can be a further placement", tag)
}

/// Whether the type `s` is drawn in on page `page` may hold the main function of a device.
pub fn may_be_main(prj: &Project, page: usize, s: &SymbolInst) -> bool {
    representation::symbol_type(prj, page, &s.sym).main_allowed
}

/// Whether `s` is drawn with the symbol of a main function, be it the main one of its device or not.
pub fn draws_main(prj: &Project, s: &SymbolInst) -> bool {
    !s.is_placement() && s.box_role.is_device() && prj.symbol(&s.sym).is_some_and(|d| matches!(d.func, Func::Main { .. }))
}

/// The functions of the device `tag` that carry or could carry its main role, in page order: the symbols of
/// a main function on schematic pages, without one the auxiliary ones among them, then the functions drawn in
/// single-line and the like.
pub fn main_candidates(prj: &Project, tag: &str) -> Vec<u64> {
    let mine = || prj.pages.iter().enumerate().filter(|(_, p)| p.kind == PageKind::Schematic).flat_map(|(i, p)| p.symbols.iter().map(move |s| (i, s))).filter(|(_, s)| s.tag == tag && !s.is_placement() && s.box_role.is_device());
    let func = |s: &SymbolInst| prj.symbol(&s.sym).map(|d| s.func(&d));
    let mains: Vec<u64> = mine().filter(|(_, s)| matches!(func(s), Some(Func::Main { .. }))).map(|(_, s)| s.id).collect();
    if !mains.is_empty() {
        return mains;
    }
    let auxiliary: Vec<u64> = mine().filter(|(_, s)| s.auxiliary && draws_main(prj, s)).map(|(_, s)| s.id).collect();
    if !auxiliary.is_empty() {
        return auxiliary;
    }
    mine().filter(|(page, s)| func(s) == Some(Func::Overview) && may_be_main(prj, *page, s)).map(|(_, s)| s.id).collect()
}

/// The function a panel item shows: an item of a whole device is the panel placement of its main function. None for a
/// rail or a duct, for one terminal or one article placed by itself and for a device without a main function.
pub fn item_function(prj: &Project, item: &PanelItem) -> Option<u64> {
    let whole = item.kind == ItemKind::Device && !item.tag.is_empty() && item.terminal.is_empty() && !item.single_part;
    whole.then(|| main_candidates(prj, &item.tag).first().copied()).flatten()
}

/// The placement that takes the function `function` of the device `tag` over when its symbol goes: one of a type
/// that may be the main function before the others, then page order, then the parked ones.
pub fn heir(prj: &Project, function: u64, tag: &str) -> Option<u64> {
    let main = |s: &SymbolInst| prj.placed_symbol(s.id).is_some_and(|(page, s)| may_be_main(prj, page, s));
    every(prj).filter(|s| s.function == function && s.tag == tag).min_by_key(|s| !main(s)).map(|s| s.id)
}

/// Makes the placement `to` the function and the function `from` one of its placements. The data, the property
/// rows and the keys of other systems go with the function.
pub fn exchange(prj: &mut Project, from: u64, to: u64) {
    let before = prj.clone();
    Follow { heirs: BTreeMap::from([(from, to)]), ..Follow::default() }.apply(prj, &before);
    prj.property_rows.remove_where(|o| o == from);
    if let Some(s) = symbol_mut(prj, from) {
        take_data(s, &SymbolInst::default());
        s.function = to;
    }
}

/// Makes the symbol `placement` a further placement of `function`, or with 0 a function of its
/// own that keeps what it showed. A text the symbol has goes to a function without one.
pub fn link(prj: &mut Project, placement: u64, function: u64) -> Result<(), String> {
    let missing = |id: u64| tr_fmt!("No symbol with id {}", id);
    let (page, s) = prj.placed_symbol(placement).ok_or_else(|| missing(placement))?;
    let released = |pages: &[usize]| Some(Refusal::of(prj, pages.iter().map(|i| prj.pages[*i].id))).filter(|r| !r.is_empty()).map(|r| r.refuse());
    if function == 0 {
        if let Some(refusal) = released(&[page]) {
            return Err(refusal);
        }
        let Some(from) = prj.function_place(s).map(|(_, f)| f.clone()) else {
            if let Some(s) = symbol_mut(prj, placement) {
                s.function = 0;
            }
            return Ok(());
        };
        let source = prj.clone();
        prj.property_rows.remove_where(|o| o == placement);
        take_rows(prj, placement, &source, from.id);
        if let Some(s) = symbol_mut(prj, placement) {
            take_data(s, &from);
            s.function = 0;
        }
        return Ok(());
    }
    let (target_page, f) = prj.placed_symbol(function).ok_or_else(|| missing(function))?;
    if !can_be_placement(prj, page, &s.sym) {
        return Err(no_placement(&s.tag));
    }
    // A function can be left in single-line alone, where its multi-line symbol was removed.
    let is_function = !f.is_placement() && !f.tag.is_empty() && !f.is_cable_symbol() && prj.symbol(&f.sym).is_some_and(|d| d.func.has_tag() && (f.func(&d) != Func::Overview || main_candidates(prj, &f.tag).contains(&f.id)));
    if !is_function || f.tag != s.tag {
        return Err(tr_fmt!("{}: symbol {} is no function of this device", s.tag, function));
    }
    if prj.pages.iter().flat_map(|p| &p.symbols).any(|o| o.function == placement) {
        return Err(tr_fmt!("{}: the symbol is the function of further placements", s.tag));
    }
    representation::check_place(prj, function, page, &s.sym, placement)?;
    if !s.function_text.is_empty() && !f.function_text.is_empty() && s.function_text != f.function_text {
        return Err(tr_fmt!("{}: the function texts of the two symbols differ", s.tag));
    }
    if !s.label.is_empty() && s.label != f.label {
        return Err(tr_fmt!("{}: the labels of the two symbols differ", s.tag));
    }
    // The function's page changes only when it takes the text.
    let takes_text = f.function_text.is_empty() && !s.function_text.is_empty();
    if let Some(refusal) = released(&[page, if takes_text { target_page } else { page }]) {
        return Err(refusal);
    }
    let text = s.function_text.clone();
    if let Some(f) = symbol_mut(prj, function).filter(|f| f.function_text.is_empty()) {
        f.function_text = text;
    }
    // Its own values would be hidden, and come back when it becomes a function again.
    prj.property_rows.remove_where(|o| o == placement);
    if let Some(s) = symbol_mut(prj, placement) {
        take_data(s, &SymbolInst::default());
        s.function = function;
    }
    Ok(())
}

// --------------------------------------------- placements follow their function

/// Whether the ops can change what placements depend on: anything of a symbol or a page but
/// moving, turning and mirroring symbols.
pub fn touched(ops: &[Op]) -> bool {
    ops.iter().any(|op| match op {
        Op::Typed(TypedOp::SetProp { prop, .. }) => !matches!(prop, PropRef::SymbolPos | PropRef::SymbolRot | PropRef::SymbolMirror),
        Op::Typed(TypedOp::Create { object, .. } | TypedOp::Delete { object, .. } | TypedOp::Update { after: object, .. }) => matches!(object, Object::Symbol(_) | Object::Page(_)),
        Op::Typed(TypedOp::SetField { after, .. }) => matches!(after.name(), "pages" | "model_options"),
        _ => false,
    })
}

/// What the placements have to change after an edit of their functions ([`changes`]).
#[derive(Debug, Default, PartialEq)]
pub struct Follow {
    /// Placements and the new device tag of their function.
    tags: Vec<(u64, String)>,
    /// Functions that are gone, each with the placement that takes its data over.
    heirs: BTreeMap<u64, u64>,
    /// Auxiliary functions that are the main function again: their device has no other one.
    mains: BTreeSet<u64>,
}

/// The auxiliary functions that become the main one of their device in the step from `before`: the first of each device
/// that lost its main function or is new (a copy, another tag). Released and protected ones stay as they are.
fn promoted(prj: &Project, before: &Project) -> BTreeSet<u64> {
    fn open(prj: &Project) -> impl Iterator<Item = (u64, &SymbolInst)> {
        prj.pages.iter().filter(|p| p.kind == PageKind::Schematic && !p.locked).flat_map(|p| p.symbols.iter().map(move |s| (p.id, s)))
    }
    let held = &before.protection.objects;
    let auxiliary = || open(prj).filter(|(page, s)| s.auxiliary && !held.contains_key(page) && !held.contains_key(&s.id) && draws_main(prj, s)).map(|(_, s)| s);
    let mut tags: BTreeSet<&str> = auxiliary().map(|s| s.tag.as_str()).collect();
    if tags.is_empty() {
        return BTreeSet::new();
    }
    // A main function parked in an inactive option comes back.
    let is_main = |prj: &Project, s: &SymbolInst| !s.auxiliary && draws_main(prj, s);
    for s in every(prj).filter(|s| is_main(prj, s)) {
        tags.remove(s.tag.as_str());
    }
    let mut out = BTreeSet::new();
    for s in auxiliary() {
        if !tags.remove(s.tag.as_str()) {
            continue;
        }
        // What had none before is left as it is.
        let was = open(before).any(|(_, o)| o.id == s.id && o.tag == s.tag && o.auxiliary && draws_main(before, o));
        if !was || every(before).any(|o| o.tag == s.tag && is_main(before, o)) {
            out.insert(s.id);
        }
    }
    out
}

/// What the further placements have to follow between `before` and `prj`: the new device tag of
/// their function, and a function that was deleted, which lives on in one of its placements
/// ([`heir`]). Functions and placements parked in an inactive option take part: a parked function
/// is not gone, and a parked placement takes over where none is on a page. A device left with auxiliary
/// functions alone gets the first of them as its main function.
pub fn changes(prj: &Project, before: &Project) -> Follow {
    let mut out = Follow { mains: promoted(prj, before), ..Follow::default() };
    let now = functions(prj);
    // The placements whose function is gone or has another tag, usually none.
    let off: Vec<&SymbolInst> = every(prj).filter(|s| s.is_placement() && now.get(&s.function).is_none_or(|f| f.tag != s.tag && !f.is_placement())).collect();
    let old = by_id(before, &off.iter().map(|s| s.function).collect());
    for s in off {
        // What did not hold before is left as it is.
        if !old.get(&s.function).is_some_and(|f| !f.is_placement() && f.tag == s.tag) {
            continue;
        }
        match now.get(&s.function) {
            Some(f) => out.tags.push((s.id, f.tag.clone())),
            None => {
                out.heirs.entry(s.function).or_insert_with(|| heir(prj, s.function, &s.tag).unwrap_or(s.id));
            }
        }
    }
    out
}

impl Follow {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.heirs.is_empty() && self.mains.is_empty()
    }

    /// Makes the changes; the data of the functions that are gone comes from `before`.
    pub fn apply(&self, prj: &mut Project, before: &Project) {
        if self.is_empty() {
            return;
        }
        for s in prj.pages.iter_mut().flat_map(|p| &mut p.symbols).filter(|s| self.mains.contains(&s.id)) {
            s.auxiliary = false;
        }
        if self.tags.is_empty() && self.heirs.is_empty() {
            return;
        }
        let tags: HashMap<u64, &String> = self.tags.iter().map(|(id, tag)| (*id, tag)).collect();
        let gone = by_id(before, &self.heirs.keys().copied().collect());
        // The devices whose main role went to another function than the heir.
        let led: HashSet<String> = prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| self.mains.contains(&s.id)).map(|s| s.tag.clone()).collect();
        for s in every_mut(prj).filter(|s| s.is_placement()) {
            if let Some(tag) = tags.get(&s.id) {
                s.set_tag((*tag).clone());
            }
            let (Some(&heir), Some(from)) = (self.heirs.get(&s.function), gone.get(&s.function)) else { continue };
            if s.id == heir {
                take_data(s, from);
                s.auxiliary |= led.contains(&s.tag);
                s.function = 0;
            } else {
                s.function = heir;
            }
        }
        let heirs: HashSet<u64> = self.heirs.values().copied().collect();
        prj.property_rows.remove_where(|o| heirs.contains(&o));
        for (&gone, &heir) in &self.heirs {
            take_rows(prj, heir, before, gone);
        }
        // The keys other systems gave the function; an object has one of each system.
        let keys: Vec<(String, String, u64)> = before.foreign_keys.iter().filter_map(|k| self.heirs.get(&k.object).map(|heir| (k.system.to_string(), k.foreign.to_string(), *heir))).collect();
        for (system, foreign, heir) in keys {
            if let Some(own) = prj.foreign_keys.foreign(&system, heir).map(str::to_string) {
                prj.foreign_keys.put(&system, &own, None);
            }
            prj.foreign_keys.put(&system, &foreign, Some(heir));
        }
    }
}

/// Whether the placement has another device tag than the symbol its link names, one of `functions`.
fn astray(functions: &HashMap<u64, &SymbolInst>, s: &SymbolInst) -> bool {
    functions.get(&s.function).is_some_and(|f| f.tag != s.tag)
}

/// Why the step from `before` to `after` is refused: it gives a further placement data of its
/// own, which nothing would show, or another device tag than its function's. What an older
/// version left that way does not stop other edits.
pub fn refused(before: &Project, after: &Project) -> Option<String> {
    let now = functions(after);
    let wrong: Vec<(&SymbolInst, bool, bool)> = every(after).filter(|s| s.is_placement()).map(|s| (s, holds_data(s), astray(&now, s))).filter(|(_, data, tag)| *data || *tag).collect();
    let old = by_id(before, &wrong.iter().flat_map(|(s, ..)| [s.id, s.function]).collect());
    wrong.into_iter().find_map(|(s, data, tag)| {
        let own = old.get(&s.id).copied().filter(|o| o.function == s.function);
        if data && !own.is_some_and(holds_data) {
            return Some(tr_fmt!("{} is a further placement: its data is changed at its function", s.tag));
        }
        (tag && own.is_some_and(|o| !astray(&old, o))).then(|| tr_fmt!("{} is a further placement: its device tag is changed at its function", s.tag))
    })
}

// ------------------------------------------------------------- copies

/// Points the placements of `page` to the new ids of their functions, and the pre-planned definition
/// points to those of the symbols they connect; a link without one stays.
pub fn remap(page: &mut Page, new: impl Fn(u64) -> Option<u64>) {
    for s in page.symbols.iter_mut().filter(|s| s.is_placement()) {
        s.function = new(s.function).unwrap_or(s.function);
    }
    for c in page.conn_defs.iter_mut().filter(|c| c.planned().is_some()) {
        for end in [&mut c.from, &mut c.to].into_iter().flatten() {
            end.0 = new(end.0).unwrap_or(end.0);
        }
    }
}

/// After symbols got new hidden ids (`new`: the new id of each old one): their placements name the new
/// ids, unless another symbol has the old one now, and take the device tags of their functions.
pub fn renumbered(prj: &mut Project, new: &BTreeMap<u64, u64>) {
    let taken: HashSet<u64> = every(prj).map(|s| s.id).filter(|id| new.contains_key(id)).collect();
    for s in every_mut(prj).filter(|s| s.is_placement() && !taken.contains(&s.function)) {
        s.function = new.get(&s.function).copied().unwrap_or(s.function);
    }
    let tags: HashMap<u64, String> = by_id(prj, &new.values().copied().collect()).into_iter().map(|(id, s)| (id, s.tag.clone())).collect();
    for s in every_mut(prj).filter(|s| s.is_placement()) {
        if let Some(tag) = tags.get(&s.function).filter(|tag| **tag != s.tag) {
            s.set_tag(tag.clone());
        }
    }
}

/// Makes the placements among the copied `symbols` whose function is not copied with them functions of
/// their own, with the data of the function in `from`; its property rows come as text in the values (`properties::row_texts`).
pub fn detach_lone(symbols: &mut [&mut SymbolInst], from: &Project, row_texts: fn(&Project, u64) -> Vec<(String, String)>) {
    let copied: BTreeSet<u64> = symbols.iter().map(|s| s.id).collect();
    for s in symbols.iter_mut().filter(|s| s.is_placement() && !copied.contains(&s.function)) {
        // A copy out of a structure box can have another tag already: the link holds where it was copied.
        let source = from.placed_symbol(s.id).map(|(_, o)| o).filter(|o| o.function == s.function);
        if let Some(f) = from.function_place(source.unwrap_or(s)).map(|(_, f)| f.clone()) {
            take_data(s, &f);
            for (key, text) in row_texts(from, f.id) {
                s.values.entry(key).or_insert(text);
            }
        }
        s.function = 0;
    }
}

// ---------------------------------------------------------- verification

/// What is wrong with a further placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No symbol has the id of its function.
    Missing,
    /// Its function is hidden in an inactive option, or on a page a subproject was extracted without.
    Away,
    /// The symbol it names is a placement itself.
    Chain,
    /// Its device tag is not its function's.
    Tag,
    /// It holds data of its own, which nothing shows.
    Data,
}

impl Fault {
    /// The fault of the placement with the device tag `tag`, as text.
    pub fn message(self, tag: &str) -> String {
        match self {
            Fault::Missing => tr_fmt!("The function shown by {} is not in the project", tag),
            Fault::Away => tr_fmt!("The function shown by {} is in an inactive option or outside this subproject", tag),
            Fault::Chain => tr_fmt!("{} is a further placement of a placement, not of a function", tag),
            Fault::Tag => tr_fmt!("{} is a further placement of a function with another device tag", tag),
            Fault::Data => tr_fmt!("{} is a further placement with data of its own that is not shown", tag),
        }
    }
}

/// Why [`Project::function_place`] gives no function for the placement `s`; None where it gives one.
pub fn link_fault(prj: &Project, s: &SymbolInst) -> Option<Fault> {
    if !s.is_placement() || prj.function_place(s).is_some() {
        return None;
    }
    let functions = by_id(prj, &HashSet::from([s.function]));
    Some(match functions.get(&s.function) {
        None if prj.subprojects.parent.is_some() => Fault::Away,
        None => Fault::Missing,
        Some(f) if f.is_placement() => Fault::Chain,
        Some(_) if astray(&functions, s) => Fault::Tag,
        Some(_) => Fault::Away,
    })
}

/// The placements something is wrong with, each with the place of its page and its id.
pub fn faults(prj: &Project) -> Vec<(usize, u64, Fault)> {
    let functions = functions(prj);
    let parked: HashSet<u64> = parked(prj).map(|s| s.id).collect();
    let mut out = Vec::new();
    for (page, s) in prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().map(move |s| (i, s))).filter(|(_, s)| s.is_placement()) {
        match functions.get(&s.function) {
            None if prj.subprojects.parent.is_some() => out.push((page, s.id, Fault::Away)),
            None => out.push((page, s.id, Fault::Missing)),
            Some(f) if f.is_placement() => out.push((page, s.id, Fault::Chain)),
            Some(_) if astray(&functions, s) => out.push((page, s.id, Fault::Tag)),
            Some(_) if parked.contains(&s.function) => out.push((page, s.id, Fault::Away)),
            Some(_) if holds_data(s) => out.push((page, s.id, Fault::Data)),
            Some(_) => {}
        }
    }
    out
}

/// Repairs the faults that need no decision: a missing function and a circle of links make the
/// placement a function of its own, a chain ends at the function it leads to, and data a placement
/// holds goes to its function where that has none. Gives the number of placements repaired and the
/// texts dropped because the function has others.
pub fn repair(prj: &mut Project) -> (usize, Vec<String>) {
    let links: BTreeMap<u64, u64> = prj.pages.iter().flat_map(|p| &p.symbols).map(|s| (s.id, s.function)).collect();
    let root = |mut id: u64| {
        for _ in 0..=links.len() {
            match links.get(&id) {
                Some(0) => return id,
                Some(next) => id = *next,
                None => return 0,
            }
        }
        0
    };
    let (mut repaired, mut dropped) = (0, Vec::new());
    for (_, id, fault) in faults(prj) {
        if !matches!(fault, Fault::Missing | Fault::Chain) {
            continue;
        }
        if let Some(s) = symbol_mut(prj, id) {
            s.function = if fault == Fault::Chain { root(s.function) } else { 0 };
            repaired += 1;
        }
    }
    // After the links, which can end a chain at a function: the data of its placements goes there.
    for (_, id, fault) in faults(prj) {
        if fault != Fault::Data {
            continue;
        }
        let Some(own) = symbol_mut(prj, id).map(|s| {
            let own = s.clone();
            take_data(s, &SymbolInst::default());
            own
        }) else { continue };
        let Some(f) = symbol_mut(prj, own.function) else { continue };
        for (to, text) in [(&mut f.label, own.label), (&mut f.function_text, own.function_text), (&mut f.function_def, own.function_def)] {
            if to.is_empty() {
                *to = text;
            } else if !text.is_empty() && *to != text {
                dropped.push(text);
            }
        }
        if f.plc_bindings.is_empty() {
            f.plc_bindings = own.plc_bindings;
        }
        f.level = f.level.or(own.level);
        for (key, text) in own.values.into_iter().filter(|(k, _)| !is_own(k)) {
            match f.values.get(&key) {
                None => {
                    f.values.insert(key, text);
                }
                Some(v) if *v != text => dropped.push(text),
                Some(_) => {}
            }
        }
        repaired += 1;
    }
    (repaired, dropped)
}

#[cfg(test)]
mod tests;
