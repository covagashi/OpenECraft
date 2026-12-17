//! Where a function appears (roadmap 2.19 PR 1, `docs/roadmap/plans/2-19-placements.md`): the
//! placements of a device, each with the representation type it is derived from
//! ([`crate::representation`]). Nothing is stored: a placed symbol is its own placement,
//! a panel item of a device is the panel layout's.

use crate::model::panel::ItemKind;
use crate::model::{Project, SymbolInst};
use crate::symbols::Func;
pub use crate::representation::{representation_type, symbol_type, RepresentationType, Surface, TYPES};

/// What a placement sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    /// Page index.
    Page(usize),
    /// Enclosure index of the panel layout.
    Enclosure(usize),
}

/// One appearance of a device: a placed symbol or a panel item.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub ty: &'static RepresentationType,
    pub container: Container,
    /// The symbol's or the panel item's ID.
    pub id: u64,
    pub x: f32,
    pub y: f32,
    /// The netlist reads its connection points: a symbol other than an overview, a
    /// graphic one or a further placement of a function on a page of an analysed type.
    pub analysed: bool,
}

fn of_symbol(prj: &Project, page: usize, s: &SymbolInst) -> Placement {
    let analysed = prj.analysed(&prj.pages[page]) && prj.symbol(&s.sym).is_some_and(|d| !matches!(s.func(&d), Func::Overview | Func::Graphic));
    Placement { ty: symbol_type(prj, page, &s.sym), container: Container::Page(page), id: s.id, x: s.pos.x, y: s.pos.y, analysed }
}

/// The placements of the device `tag`: its symbols in page order, then its panel items. None
/// for an empty tag: what has no tag is no device.
pub fn placements(prj: &Project, tag: &str) -> Vec<Placement> {
    if tag.is_empty() {
        return Vec::new();
    }
    let symbols = prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().filter(|s| s.tag == tag).map(move |s| of_symbol(prj, i, s)));
    let panel = representation_type("panel_2d").expect("built-in type");
    let items = prj.layout.enclosures.iter().enumerate().flat_map(|(e, enc)| enc.items.iter().filter(|it| it.kind == ItemKind::Device && it.tag == tag).map(move |it| Placement { ty: panel, container: Container::Enclosure(e), id: it.id, x: it.x, y: it.y, analysed: false }));
    symbols.chain(items).collect()
}

#[cfg(test)]
mod tests;
