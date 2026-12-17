//! Project options: model content (pages, symbols, wires, texts, graphics …) that
//! belongs to an option is only part of the project while the option is active. An
//! inactive option keeps its content parked, so drawing, evaluation, reports and
//! exports leave it out; activating the option puts the content back where it was.
//! An option may follow a condition on the configurator options.

use openecraft_i18n::{tr, tr_fmt};
use crate::model::*;
use std::collections::BTreeSet;
pub use crate::model::options::{Item, ModelOption, ModelOptions, Parked};

impl Default for ModelOption {
    fn default() -> Self {
        ModelOption { name: String::new(), description: String::new(), condition: String::new(), active: true, members: BTreeSet::new(), parked: Vec::new() }
    }
}

impl Item {
    pub fn id(&self) -> u64 {
        match self {
            Item::Page(x) => x.id,
            Item::Symbol(x) => x.id,
            Item::Wire(x) => x.id,
            Item::Text(x) => x.id,
            Item::Shape(x) => x.id,
            Item::Dimension(x) => x.id,
            Item::Image(x) => x.id,
            Item::ConnDef(x) => x.id,
            Item::CableDef(x) => x.id,
            Item::Junction(x) => x.id,
        }
    }
}

impl ModelOptions {
    pub fn is_empty(&self) -> bool {
        self.options.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&ModelOption> {
        self.options.iter().find(|o| o.name == name)
    }

    /// Option an object (page or page item) belongs to.
    pub fn option_of(&self, id: u64) -> Option<&ModelOption> {
        self.options.iter().find(|o| o.members.contains(&id))
    }

    /// All ids of the parked content.
    pub fn ids(&self) -> Vec<u64> {
        let mut ids = Vec::new();
        for p in self.options.iter().flat_map(|o| &o.parked) {
            ids.push(p.item.id());
            if let Item::Page(pg) = &p.item {
                ids.extend(item_ids(pg));
            }
        }
        ids
    }

    /// Parked content on or of the given pages (option names).
    pub fn parked_on(&self, pages: &BTreeSet<u64>) -> Vec<&str> {
        let on = |p: &Parked| pages.contains(&p.page) && !matches!(p.item, Item::Page(_)) || pages.contains(&p.item.id());
        self.options.iter().filter(|o| o.parked.iter().any(on)).map(|o| o.name.as_str()).collect()
    }
}

/// Ids of a page's items (not the page itself); the drawn ones of a page on disk without
/// loading it ([`Page::drawn_ids`]).
pub fn item_ids(pg: &Page) -> Vec<u64> {
    let mut ids: Vec<u64> = pg.symbols.iter().map(|x| x.id).collect();
    ids.extend(pg.wires.iter().map(|x| x.id));
    ids.extend(pg.texts.iter().map(|x| x.id));
    ids.extend(pg.drawn_ids());
    ids.extend(pg.conn_defs.iter().map(|x| x.id));
    ids.extend(pg.cable_defs.iter().map(|x| x.id));
    ids.extend(pg.junctions.iter().map(|x| x.id));
    ids.extend(pg.structure_boxes.iter().map(|x| x.id));
    ids.extend(pg.regions.iter().map(|x| x.id));
    ids
}

/// Ids of a page's items, the drawn ones read from `g`, the graphics of `pg` (of
/// [`Page::with_graphics`] for a reader of the whole project); in the order of [`item_ids_mut`].
pub fn item_ids_with(pg: &Page, g: page_graphics::PageGraphics<'_>) -> Vec<u64> {
    let mut ids: Vec<u64> = pg.symbols.iter().map(|x| x.id).collect();
    ids.extend(pg.wires.iter().map(|x| x.id));
    ids.extend(pg.texts.iter().map(|x| x.id));
    ids.extend(g.shapes().iter().map(|x| x.id));
    ids.extend(g.dimensions().iter().map(|x| x.id));
    ids.extend(g.images().iter().map(|x| x.id));
    ids.extend(g.ref_drawings().iter().map(|x| x.id));
    ids.extend(pg.conn_defs.iter().map(|x| x.id));
    ids.extend(pg.cable_defs.iter().map(|x| x.id));
    ids.extend(pg.junctions.iter().map(|x| x.id));
    ids.extend(pg.structure_boxes.iter().map(|x| x.id));
    ids.extend(pg.regions.iter().map(|x| x.id));
    ids
}

/// Hands the id of every item of a page to `f`, in the order of [`item_ids`]: the one walk of
/// those that give items new ids (the repair of duplicate ids, a page taken from another
/// project, an inserted subproject).
pub fn item_ids_mut(pg: &mut Page, mut f: impl FnMut(&mut u64)) {
    pg.symbols.iter_mut().for_each(|x| f(&mut x.id));
    let mut wires = std::collections::HashMap::new();
    pg.wires.iter_mut().for_each(|x| {
        let old = x.id;
        f(&mut x.id);
        wires.entry(old).or_insert(x.id);
    });
    // Definition points stay bound to their lines.
    pg.conn_defs.iter_mut().for_each(|c| c.line = wires.get(&c.line).copied().unwrap_or(c.line));
    pg.texts.iter_mut().for_each(|x| f(&mut x.id));
    // The drawn ids are read first (`Page::drawn_ids`, in this order): the drawing is taken for
    // the edit only when one of them changes, so that a page on disk is not loaded for nothing.
    let drawn = pg.drawn_ids();
    let mut changed = drawn.clone();
    changed.iter_mut().for_each(&mut f);
    if changed != drawn {
        pg.graphics_mut();
        // A file another program changed since the open holds other ids than its summary:
        // they are given to `f` as they are.
        let same = pg.drawn_ids() == drawn;
        let mut ids = changed.into_iter().filter(|_| same);
        let mut next = |id: &mut u64| match ids.next() {
            Some(new) => *id = new,
            None => f(id),
        };
        pg.graphics_mut().shapes_mut().iter_mut().for_each(|x| next(&mut x.id));
        pg.graphics_mut().dimensions_mut().iter_mut().for_each(|x| next(&mut x.id));
        pg.graphics_mut().images_mut().iter_mut().for_each(|x| next(&mut x.id));
        pg.graphics_mut().ref_drawings_mut().iter_mut().for_each(|x| next(&mut x.id));
    }
    pg.conn_defs.iter_mut().for_each(|x| f(&mut x.id));
    pg.cable_defs.iter_mut().for_each(|x| f(&mut x.id));
    pg.junctions.iter_mut().for_each(|x| f(&mut x.id));
    pg.structure_boxes.iter_mut().for_each(|x| f(&mut x.id));
    pg.regions.iter_mut().for_each(|x| f(&mut x.id));
}

fn option_mut<'a>(prj: &'a mut Project, name: &str) -> Result<&'a mut ModelOption, String> {
    prj.model_options.options.iter_mut().find(|o| o.name == name).ok_or_else(|| tr_fmt!("No option {}", name))
}

fn check_condition(prj: &Project, condition: &str) -> Result<(), String> {
    if !condition.trim().is_empty() {
        prj.configuration.holds(condition)?;
    }
    Ok(())
}

/// Adds an option or changes its description and condition.
pub fn define(prj: &mut Project, name: &str, description: &str, condition: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("The option needs a name").into());
    }
    check_condition(prj, condition)?;
    match prj.model_options.options.iter_mut().find(|o| o.name == name) {
        Some(o) => {
            o.description = description.into();
            o.condition = condition.trim().into();
        }
        None => prj.model_options.options.push(ModelOption { name: name.into(), description: description.into(), condition: condition.trim().into(), ..Default::default() }),
    }
    Ok(())
}

/// Removes an option; its content is put back and stays in the project.
pub fn remove(prj: &mut Project, name: &str) -> Result<(), String> {
    set_active(prj, name, true)?;
    prj.model_options.options.retain(|o| o.name != name);
    Ok(())
}

/// Makes pages or page items content of an option (each belongs to one option at
/// most). Content of an inactive option is taken out at once. Returns the number of
/// objects assigned.
pub fn assign(prj: &mut Project, name: &str, ids: &[u64]) -> Result<usize, String> {
    let target = prj.model_options.get(name).ok_or_else(|| tr_fmt!("No option {}", name))?;
    let active = target.active;
    for &id in ids {
        if !in_pages(prj, id) {
            return Err(tr_fmt!("No page or page item with id {}", id));
        }
    }
    // A region gives structure and values to what lies in it: it stays in effect, so it is left
    // out (it follows its page); a selection around devices often holds one.
    let regions = regions_among(prj, ids);
    let ids: Vec<u64> = ids.iter().copied().filter(|id| !regions.contains(id)).collect();
    if ids.is_empty() && !regions.is_empty() {
        return Err(tr("A region cannot belong to a model option").into());
    }
    let ids = &ids[..];
    for o in &mut prj.model_options.options {
        for id in ids {
            o.members.remove(id);
        }
    }
    let ids: BTreeSet<u64> = ids.iter().copied().collect();
    option_mut(prj, name)?.members.extend(ids.iter().copied());
    if !active {
        if prj.pages.iter().all(|p| ids.contains(&p.id)) {
            option_mut(prj, name)?.members.retain(|id| !ids.contains(id));
            return Err(tr("An option cannot hide all pages").into());
        }
        let parked = take(prj, &ids);
        option_mut(prj, name)?.parked.extend(parked);
    }
    Ok(ids.len())
}

/// The ids among `ids` that are regions: [`assign`] leaves them out.
pub fn regions_among(prj: &Project, ids: &[u64]) -> BTreeSet<u64> {
    let all: BTreeSet<u64> = prj.pages.iter().flat_map(|pg| pg.regions.iter().map(|r| r.id)).collect();
    ids.iter().copied().filter(|id| all.contains(id)).collect()
}

/// The note for regions [`assign`] left out (none for none).
pub fn regions_left_out(n: usize) -> Option<String> {
    (n > 0).then(|| tr_fmt!("{} regions were left out: a region cannot belong to a model option", n))
}

/// Content no longer belongs to an option; parked content is put back.
pub fn unassign(prj: &mut Project, ids: &[u64]) -> usize {
    let mut n = 0;
    let mut back = Vec::new();
    for o in &mut prj.model_options.options {
        for id in ids {
            if o.members.remove(id) {
                n += 1;
            }
        }
        let (out, keep): (Vec<Parked>, Vec<Parked>) = std::mem::take(&mut o.parked).into_iter().partition(|p| ids.contains(&p.item.id()) || numbered_line(p).is_some_and(|line| ids.contains(&line)));
        o.parked = keep;
        back.extend(out);
    }
    put_back(prj, back);
    n
}

/// Activates (puts back) or deactivates (takes out) the content of an option.
/// Returns the number of objects moved.
pub fn set_active(prj: &mut Project, name: &str, active: bool) -> Result<usize, String> {
    let o = prj.model_options.get(name).ok_or_else(|| tr_fmt!("No option {}", name))?;
    if o.active == active {
        return Ok(0);
    }
    if active {
        let o = option_mut(prj, name)?;
        o.active = true;
        let parked = std::mem::take(&mut o.parked);
        let n = moved(&parked);
        put_back(prj, parked);
        Ok(n)
    } else {
        let members = o.members.clone();
        if prj.pages.iter().all(|p| members.contains(&p.id)) {
            return Err(tr("An option cannot hide all pages").into());
        }
        let parked = take(prj, &members);
        let o = option_mut(prj, name)?;
        o.active = false;
        let n = moved(&parked);
        o.parked = parked;
        Ok(n)
    }
}

/// Sets the options with a condition by the configurator options. Returns the
/// options switched with their new state.
pub fn apply_conditions(prj: &mut Project) -> Result<Vec<(String, bool)>, String> {
    let wanted: Vec<(String, bool)> = prj
        .model_options
        .options
        .iter()
        .filter(|o| !o.condition.trim().is_empty())
        .map(|o| Ok((o.name.clone(), prj.configuration.holds(&o.condition)?)))
        .collect::<Result<_, String>>()?;
    let mut switched = Vec::new();
    for (name, active) in wanted {
        if prj.model_options.get(&name).is_some_and(|o| o.active != active) {
            set_active(prj, &name, active)?;
            switched.push((name, active));
        }
    }
    Ok(switched)
}

/// The id is a page or an item on a page.
pub fn in_pages(prj: &Project, id: u64) -> bool {
    prj.pages.iter().any(|p| p.id == id || item_ids(p).contains(&id))
}

/// The order of all pages: those of the project and the parked ones (also `extra`),
/// each where its order says when it was taken out.
fn page_order<'a>(prj: &'a Project, extra: impl IntoIterator<Item = &'a Parked>) -> Vec<u64> {
    let mut order: Vec<u64> = prj.pages.iter().map(|p| p.id).collect();
    let parked = prj.model_options.options.iter().flat_map(|o| &o.parked).chain(extra);
    for p in parked.filter(|p| matches!(p.item, Item::Page(_))) {
        let id = p.item.id();
        let Some(me) = p.order.iter().position(|x| *x == id) else { continue };
        if order.contains(&id) {
            continue;
        }
        // After the nearest page that came before it, past the others that did.
        let earlier = &p.order[..me];
        let mut at = earlier.iter().rev().find_map(|x| order.iter().position(|y| y == x)).map_or(0, |i| i + 1);
        while at < order.len() && earlier.contains(&order[at]) {
            at += 1;
        }
        order.insert(at, id);
    }
    order
}

/// Where a parked page goes back: after the nearest page of the project that comes
/// before it (`pending`: pages still to be put back).
fn page_at(prj: &Project, p: &Parked, pending: &[Parked]) -> usize {
    let id = p.item.id();
    let order = page_order(prj, std::iter::once(p).chain(pending));
    if let Some(me) = order.iter().position(|x| *x == id).filter(|_| !p.order.is_empty()) {
        return order[..me].iter().rev().find_map(|x| prj.pages.iter().position(|pg| pg.id == *x)).map_or(0, |i| i + 1);
    }
    // Files of older versions: after the page that was before it.
    if p.page == 0 {
        0
    } else {
        prj.pages.iter().position(|x| x.id == p.page).map(|i| i + 1).unwrap_or(p.index.min(prj.pages.len()))
    }
}

/// A page of the project or one parked by an option.
fn page_mut(prj: &mut Project, id: u64) -> Option<&mut Page> {
    let Project { pages, model_options, .. } = prj;
    pages.iter_mut().find(|x| x.id == id).or_else(|| {
        model_options.options.iter_mut().flat_map(|o| o.parked.iter_mut()).find_map(|q| match &mut q.item {
            Item::Page(pg) if pg.id == id => Some(&mut **pg),
            _ => None,
        })
    })
}

/// Takes the content of the inactive options out that is in the pages (it came back
/// with a page of another option).
fn park_inactive(prj: &mut Project) {
    for i in 0..prj.model_options.options.len() {
        let o = &prj.model_options.options[i];
        if o.active {
            continue;
        }
        let ids: BTreeSet<u64> = o.members.iter().copied().filter(|id| in_pages(prj, *id)).collect();
        if !ids.is_empty() {
            let parked = take(prj, &ids);
            prj.model_options.options[i].parked.extend(parked);
        }
    }
}

/// The wire of a parked point placed for its number, which is parked and put back with it.
fn numbered_line(p: &Parked) -> Option<u64> {
    match &p.item {
        Item::ConnDef(c) if c.hidden => Some(c.line),
        _ => None,
    }
}

/// How many objects `parked` holds, without the points placed for numbers.
fn moved(parked: &[Parked]) -> usize {
    parked.iter().filter(|p| numbered_line(p).is_none()).count()
}

/// Takes the objects out of the pages (whole pages with their content).
fn take(prj: &mut Project, ids: &BTreeSet<u64>) -> Vec<Parked> {
    let mut out = Vec::new();
    let order = page_order(prj, []);
    let mut before = 0;
    let mut kept = Vec::new();
    for (index, pg) in std::mem::take(&mut prj.pages).into_iter().enumerate() {
        let id = pg.id;
        if ids.contains(&id) {
            out.push(Parked { page: before, index, item: Item::Page(Box::new(pg)), order: order.clone() });
        } else {
            kept.push(pg);
        }
        before = id;
    }
    prj.pages = kept;
    for pg in &mut prj.pages {
        let page = pg.id;
        macro_rules! take_list {
            ($list:expr, $variant:ident, $wrap:expr) => {
                let mut i = 0;
                $list.retain(|x| {
                    let keep = !ids.contains(&x.id);
                    if !keep {
                        out.push(Parked { page, index: i, item: Item::$variant($wrap(x.clone())), order: Vec::new() });
                    }
                    i += 1;
                    keep
                });
            };
        }
        take_list!(pg.symbols, Symbol, Box::new);
        take_list!(pg.wires, Wire, Box::new);
        take_list!(pg.texts, Text, std::convert::identity);
        // The drawn lists only of a page whose drawing holds one of the ids: a page on disk
        // is not loaded for nothing.
        if pg.drawn_ids().iter().any(|id| ids.contains(id)) {
            take_list!(pg.graphics_mut().shapes_mut(), Shape, std::convert::identity);
            take_list!(pg.graphics_mut().dimensions_mut(), Dimension, std::convert::identity);
            take_list!(pg.graphics_mut().images_mut(), Image, std::convert::identity);
        }
        // The points placed for the numbers of the wires taken go with them.
        let mut i = 0;
        pg.conn_defs.retain(|c| {
            let keep = !ids.contains(&c.id) && !(c.hidden && ids.contains(&c.line));
            if !keep {
                out.push(Parked { page, index: i, item: Item::ConnDef(c.clone()), order: Vec::new() });
            }
            i += 1;
            keep
        });
        take_list!(pg.cable_defs, CableDef, std::convert::identity);
        take_list!(pg.junctions, Junction, std::convert::identity);
    }
    out
}

/// Puts parked content back (pages first, items in the order they were taken out);
/// items whose page is parked by another option go back into that page, items whose
/// page no longer exists are dropped. Content of inactive options stays out.
fn put_back(prj: &mut Project, parked: Vec<Parked>) {
    let (mut pages, items): (Vec<Parked>, Vec<Parked>) = parked.into_iter().partition(|p| matches!(p.item, Item::Page(_)));
    while !pages.is_empty() {
        let p = pages.remove(0);
        let at = page_at(prj, &p, &pages);
        let Item::Page(pg) = p.item else { continue };
        prj.pages.insert(at, *pg);
    }
    for p in items {
        let Some(pg) = page_mut(prj, p.page) else { continue };
        fn put<T>(list: &mut Vec<T>, index: usize, x: T) {
            list.insert(index.min(list.len()), x);
        }
        match p.item {
            Item::Page(_) => {}
            Item::Symbol(x) => put(&mut pg.symbols, p.index, *x),
            Item::Wire(x) => put(&mut pg.wires, p.index, *x),
            Item::Text(x) => put(&mut pg.texts, p.index, x),
            Item::Shape(x) => put(pg.graphics_mut().shapes_mut(), p.index, x),
            Item::Dimension(x) => put(pg.graphics_mut().dimensions_mut(), p.index, x),
            Item::Image(x) => put(pg.graphics_mut().images_mut(), p.index, x),
            Item::ConnDef(x) => put(&mut pg.conn_defs, p.index, x),
            Item::CableDef(x) => put(&mut pg.cable_defs, p.index, x),
            Item::Junction(x) => put(&mut pg.junctions, p.index, x),
        }
    }
    park_inactive(prj);
}

/// Number of members of an option that are pages.
pub fn page_count(prj: &Project, o: &ModelOption) -> usize {
    let parked = o.parked.iter().filter(|p| matches!(p.item, Item::Page(_))).count();
    parked + prj.pages.iter().filter(|p| o.members.contains(&p.id)).count()
}
