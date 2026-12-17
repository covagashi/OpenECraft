//! Operations on the placements of functions (roadmap 2.19 PR 3, `docs/roadmap/plans/2-19-placements.md`):
//! drawing a function once more, moving a placement also to another page, removing it, choosing
//! the main function of a device and exchanging a symbol for one with as many connection points.
//! Each refuses what the representation types do not allow ([`representation::check_place`]).

use crate::device_boxes::with_points;
use crate::geom::P;
use crate::model::released::Refusal;
use crate::model::{PageKind, Project, SymbolInst};
use crate::placements::{self, can_be_placement, draws_main, main_candidates, may_be_main};
use crate::properties::{self, find_symbol};
use crate::representation;
use crate::symbols::{Func, SymbolRef};
use crate::panel::{self, Face};
use crate::{ops, routing};
use openecraft_i18n::tr_fmt;
use std::collections::BTreeSet;

/// What [`place`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The new symbol.
    pub id: u64,
    /// The symbol that held the function before, when the new one holds it now.
    pub moved_from: Option<u64>,
    pub wires_cut: usize,
}

fn missing(id: u64) -> String {
    tr_fmt!("No symbol with id {}", id)
}

/// The page of the placement `id` of a function, its symbol and the definition of it. Refuses a symbol that belongs to
/// no device: a potential, an interruption point, a junction, a graphic or a cable.
pub fn drawn(prj: &Project, id: u64) -> Result<(usize, &SymbolInst, SymbolRef), String> {
    let (page, s) = find_symbol(prj, id).ok_or_else(|| missing(id))?;
    let def = prj.symbol(&s.sym).ok_or_else(|| tr_fmt!("Unknown symbol: {}", s.sym))?;
    if s.tag.is_empty() || s.is_cable_symbol() || !def.func.has_tag() {
        return Err(tr_fmt!("Symbol {} belongs to no device: it is no placement of a function", id));
    }
    Ok((page, s, def))
}

/// Refuses an edit of released pages among `pages`.
fn released(prj: &Project, pages: impl IntoIterator<Item = usize>) -> Result<(), String> {
    let refusal = Refusal::of(prj, pages.into_iter().map(|i| prj.pages[i].id));
    if refusal.is_empty() {
        Ok(())
    } else {
        Err(refusal.refuse())
    }
}

/// The pages of the function `function` and of its placements.
fn pages_of(prj: &Project, function: u64) -> Vec<usize> {
    prj.pages.iter().enumerate().filter(|(_, p)| p.symbols.iter().any(|s| s.id == function || s.function == function)).map(|(i, _)| i).collect()
}

/// Draws the function of the symbol `id` once more, as `sym` at `pos` of page `page`. A function drawn only in
/// single-line gets the multi-line symbol it lacks this way: the new symbol is the function then, the old one its placement.
pub fn place(prj: &mut Project, id: u64, page: usize, sym: &str, pos: P, rot: u8, mirror: bool) -> Result<Placed, String> {
    let (_, s, _) = drawn(prj, id)?;
    let tag = s.tag.clone();
    let function = prj.function_id(id)?;
    let def = prj.symbol(sym).ok_or_else(|| tr_fmt!("Unknown symbol: {}", sym))?;
    let ty = representation::check_place(prj, function, page, sym, 0)?;
    released(prj, [page])?;
    let (at, f, old) = drawn(prj, function)?;
    // The evaluation knows the function by its multi-line symbol.
    let placement = can_be_placement(prj, page, sym);
    let takes_over = f.func(&old) == Func::Overview && can_be_placement(prj, at, &f.sym) && !placement && def.func.has_tag() && ty.main_allowed && prj.pages[page].kind == PageKind::Schematic;
    let mains = if takes_over { main_candidates(prj, &tag) } else { Vec::new() };
    // A function known as auxiliary stays one beside the main function.
    let auxiliary = f.auxiliary && !mains.is_empty() && !mains.contains(&function);
    if takes_over {
        match def.func {
            // The single-line symbol of a device drawn elsewhere already, not linked to it.
            Func::Main { .. } if !auxiliary && !mains.contains(&function) => {
                if let Some(main) = mains.first() {
                    return Err(tr_fmt!("{}: the device has its main function at symbol {}; place that function instead", tag, main));
                }
            }
            Func::Aux(_) | Func::Auxiliary if mains == [function] => return Err(tr_fmt!("{}: symbol {} draws no main function; exchange the symbol first", tag, sym)),
            _ => {}
        }
        released(prj, pages_of(prj, function))?;
    } else if !placement {
        return Err(placements::no_placement(&tag));
    }
    // Drawn with a symbol of the same kind it shows the connection point designations of the function.
    let pins = match old.func == def.func && f.pins.len() == def.pins.len() {
        true => f.pins.clone(),
        false => def.pins.iter().map(|pin| pin.label.to_string()).collect(),
    };
    let mut new = SymbolInst { id: prj.new_id(), sym: sym.to_string(), pos, rot, mirror, pins, ..SymbolInst::default() };
    new.set_tag(tag);
    properties::apply_default_scheme(prj, &mut new);
    let new_id = new.id;
    if takes_over {
        new.function = function;
        prj.pages[page].symbols.push(new);
        placements::exchange(prj, function, new_id);
        if let Some(s) = prj.pages[page].symbols.iter_mut().find(|s| s.id == new_id) {
            s.auxiliary = auxiliary;
        }
        ops::drop_misfits(prj, page, new_id);
    } else {
        prj.pages[page].symbols.push(new);
        placements::link(prj, new_id, function)?;
    }
    let wires_cut = routing::insert_into_wires(prj, page, &BTreeSet::from([new_id]));
    Ok(Placed { id: new_id, moved_from: takes_over.then_some(function), wires_cut })
}

/// Places the function of the symbol `id`, the main one of its device, in the enclosure `enclosure` of the panel layout, the
/// article and the size from the parts of the device. Gives the new item.
pub fn place_in_panel(prj: &mut Project, id: u64, enclosure: usize, face: Face, at: P) -> Result<u64, String> {
    let (_, s, _) = drawn(prj, id)?;
    let tag = s.tag.clone();
    let function = prj.function_id(id)?;
    let ty = representation::representation_type("panel_2d").expect("built-in type");
    if !representation::is_active(prj, ty) {
        return Err(tr_fmt!("The representation type {} is not active in this project", ty.key));
    }
    match main_candidates(prj, &tag).first() {
        Some(main) if *main == function => {}
        Some(main) => return Err(tr_fmt!("{}: the device has its main function at symbol {}; place that function instead", tag, main)),
        None => return Err(tr_fmt!("{}: the device has no main function to place in the panel layout; use place_panel_device", tag)),
    }
    let items = || prj.layout.enclosures.iter().flat_map(|e| e.items.iter().map(move |it| (e, it)));
    if let Some((e, _)) = items().find(|(_, it)| it.tag == tag && placements::item_function(prj, it).is_some()) {
        return Err(tr_fmt!("{}: the function is already placed as {} in enclosure {}", tag, ty.key, e.name));
    }
    // Mounted with another item: a member of a placed fluid group, the coil of a placed valve.
    if let Some((e, _)) = panel::locate(prj, &tag).filter(|(_, it)| it.tag != tag) {
        return Err(tr_fmt!("{}: the function is already placed as {} in enclosure {}", tag, ty.key, prj.layout.enclosures[e].name));
    }
    panel::place_device_on(prj, enclosure, &tag, at, face).ok_or_else(|| tr_fmt!("No enclosure {}", enclosure + 1))
}

/// Removes the device item `id` from the panel layout; what is mounted on it stays. Gives its tag and the function it showed.
pub fn remove_item(prj: &mut Project, id: u64) -> Result<(String, Option<u64>), String> {
    let found = prj.layout.enclosures.iter().enumerate().find_map(|(e, enc)| enc.item(id).map(|it| (e, it)));
    let (enclosure, item) = found.ok_or_else(|| missing(id))?;
    let out = (item.tag.clone(), placements::item_function(prj, item));
    panel::remove_items(&mut prj.layout.enclosures[enclosure], &[id]);
    Ok(out)
}

/// Moves the placement `id` to `pos`, with `page` another page too: the symbol keeps its id, its tag and its links, the
/// wires of the page it leaves stay there. Gives the number of wires it was put into.
pub fn move_to(prj: &mut Project, id: u64, page: usize, pos: P) -> Result<usize, String> {
    let (from, s, _) = drawn(prj, id)?;
    let d = pos - s.pos;
    let function = prj.function_id(id).unwrap_or(id);
    // Within its page a symbol stays what it is.
    let ty = if page == from { representation::symbol_type(prj, page, &s.sym) } else { representation::check_place(prj, function, page, &s.sym, id)? };
    if page != from && !s.is_placement() && !ty.main_allowed && main_candidates(prj, &s.tag) == [id] {
        return Err(tr_fmt!("{}: the function itself cannot be drawn on overview page {}; place it there with place_function", s.tag, prj.pages[page].name));
    }
    // A multi-line symbol is a placement on an overview page only.
    if page != from && s.is_placement() && !can_be_placement(prj, page, &s.sym) {
        return Err(placements::no_placement(&s.tag));
    }
    released(prj, [from, page])?;
    let sel = with_points(prj, from, &BTreeSet::from([id]));
    if from == page {
        routing::move_selection(prj, page, &sel, d);
        return Ok(0);
    }
    let mut symbols: Vec<SymbolInst> = prj.pages[from].symbols.iter().filter(|s| sel.contains(&s.id)).cloned().collect();
    ops::delete(&mut prj.pages[from], &sel);
    for s in &mut symbols {
        s.pos = s.pos + d;
    }
    prj.pages[page].symbols.extend(symbols);
    Ok(routing::insert_into_wires(prj, page, &sel))
}

fn only_main(tag: &str) -> String {
    tr_fmt!("{}: this is the only placement of the main function; move the role with set_main_function or delete the device with delete_device", tag)
}

/// Removes the placement `id`. The symbol that holds the function hands it to a further placement
/// ([`placements::changes`], run after the edit); the only placement that can be the main function of the device stays.
/// Gives the symbol that holds the function then, none where the function is gone.
pub fn remove(prj: &mut Project, id: u64) -> Result<Option<u64>, String> {
    let (page, s, _) = drawn(prj, id)?;
    let tag = s.tag.clone();
    // The connection points of a device box go with it, each a function that may have placements.
    let sel = with_points(prj, page, &BTreeSet::from([id]));
    let functions = sel.iter().copied().filter(|x| find_symbol(prj, *x).is_some_and(|(_, s)| !s.is_placement()));
    released(prj, functions.flat_map(|x| pages_of(prj, x)).chain([page]))?;
    let holder = if s.is_placement() {
        prj.function_id(id).ok()
    } else {
        let heir = placements::heir(prj, id, &tag);
        let main = heir.and_then(|h| find_symbol(prj, h)).is_some_and(|(page, h)| may_be_main(prj, page, h));
        if !main && main_candidates(prj, &tag) == [id] {
            return Err(only_main(&tag));
        }
        heir
    };
    ops::delete(&mut prj.pages[page], &sel);
    Ok(holder)
}

/// Makes the function of the symbol `id` the main function of its device: the other symbols of a main function of the
/// device become auxiliary. Gives the main function and those.
pub fn set_main(prj: &mut Project, id: u64) -> Result<(u64, Vec<u64>), String> {
    let (_, s, _) = drawn(prj, id)?;
    let tag = s.tag.clone();
    let main = prj.function_id(id)?;
    let (page, ..) = drawn(prj, main)?;
    if !prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().map(move |s| (i, s))).any(|(i, s)| (s.id == main || s.function == main) && may_be_main(prj, i, s)) {
        return Err(tr_fmt!("{}: the function is in no representation that can hold the main function", tag));
    }
    let rivals: Vec<(usize, u64, bool)> =
        prj.pages.iter().enumerate().filter(|(_, p)| p.kind == PageKind::Schematic).flat_map(|(i, p)| p.symbols.iter().map(move |s| (i, s))).filter(|(_, s)| s.tag == tag && draws_main(prj, s)).map(|(i, s)| (i, s.id, s.auxiliary)).collect();
    let others: Vec<u64> = rivals.iter().map(|r| r.1).filter(|id| *id != main).collect();
    if main_candidates(prj, &tag) == [main] && !rivals.contains(&(page, main, true)) {
        return Ok((main, others));
    }
    if !rivals.iter().any(|r| r.1 == main) {
        return Err(tr_fmt!("{}: symbol {} draws no main function; exchange the symbol first", tag, main));
    }
    let changed: Vec<(usize, u64)> = rivals.into_iter().filter(|(_, id, auxiliary)| *auxiliary == (*id == main)).map(|(page, id, _)| (page, id)).collect();
    released(prj, changed.iter().map(|c| c.0))?;
    for (page, id) in changed {
        if let Some(s) = prj.pages[page].symbols.iter_mut().find(|s| s.id == id) {
            s.auxiliary = id != main;
        }
    }
    Ok((main, others))
}

/// Exchanges the symbol of the placement `id` for `key` ([`ops::replace_symbol`]), which has as many connection points.
pub fn replace_symbol(prj: &mut Project, id: u64, key: &str) -> Result<(), String> {
    let (page, s, old) = drawn(prj, id)?;
    let new = prj.symbol(key).ok_or_else(|| tr_fmt!("Unknown symbol: {}", key))?;
    if old.pins.len() != new.pins.len() {
        return Err(tr_fmt!("{}: symbol {} has {} connection points, the symbol drawn has {}", s.tag, key, new.pins.len(), old.pins.len()));
    }
    if representation::symbol_type(prj, page, key) != representation::symbol_type(prj, page, &s.sym) {
        let ty = representation::check_place(prj, prj.function_id(id).unwrap_or(id), page, key, id)?;
        if !s.is_placement() && !ty.main_allowed && main_candidates(prj, &s.tag) == [id] {
            return Err(only_main(&s.tag));
        }
    }
    released(prj, [page])?;
    ops::replace_symbol(prj, page, id, key)
}
