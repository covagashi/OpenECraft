//! The representation types of domain-model.md (roadmap 2.19): how a function can be drawn, what
//! each way counts for, which of them a project uses and where a symbol may stand.

use crate::model::{PageKind, Project};
use crate::symbols::{Category, Func};
use openecraft_i18n::tr_fmt;

/// The representation types enabled in the project: keys separated by commas, empty for all.
pub const ACTIVE_TYPES: &str = "project.active_representation_types";

/// The kind of container a representation type draws on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Page,
    LayoutSpace,
    PlanningPage,
}

/// A representation type and its rules (domain-model.md, "Functions, placements and representations").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepresentationType {
    pub key: &'static str,
    pub surface: Surface,
    /// Its placements take part in the net and connection queries (the rule of the type; what a
    /// placed symbol does: `analysed` of `list_placements`).
    pub analysed: bool,
    /// A function placed in it may be the main function of its device.
    pub main_allowed: bool,
    pub counts_for_cross_reference: bool,
    /// A function may have several placements of the type.
    pub repeatable: bool,
    /// False for drawing items without a function.
    pub has_function: bool,
}

const fn ty(key: &'static str, surface: Surface, flags: [bool; 5]) -> RepresentationType {
    let [analysed, main_allowed, counts_for_cross_reference, repeatable, has_function] = flags;
    RepresentationType { key, surface, analysed, main_allowed, counts_for_cross_reference, repeatable, has_function }
}

/// The built-in types; flags: analysed, main allowed, counts for cross references, repeatable, has a function.
pub static TYPES: [RepresentationType; 12] = [
    ty("multi_line", Surface::Page, [true, true, true, false, true]),
    ty("single_line", Surface::Page, [false, true, true, false, true]),
    ty("pair_cross_reference", Surface::Page, [false, false, true, true, true]),
    ty("overview", Surface::Page, [false, false, true, true, true]),
    ty("graphics", Surface::Page, [false, false, false, true, false]),
    ty("panel_2d", Surface::LayoutSpace, [false, false, false, false, true]),
    ty("layout_3d", Surface::LayoutSpace, [false, false, false, false, true]),
    ty("pid", Surface::Page, [false, true, true, false, true]),
    ty("fluid", Surface::Page, [true, true, true, false, true]),
    ty("topology", Surface::Page, [false, false, false, true, true]),
    ty("functional", Surface::Page, [false, true, true, false, true]),
    ty("preplanning", Surface::PlanningPage, [false, true, false, false, true]),
];

pub fn representation_type(key: &str) -> Option<&'static RepresentationType> {
    TYPES.iter().find(|t| t.key == key)
}

/// The type of a symbol placed on a page, derived from the page and the symbol's set.
pub fn symbol_type(prj: &Project, page: usize, sym: &str) -> &'static RepresentationType {
    let def = prj.symbol(sym);
    let (category, func) = (def.as_ref().map(|d| d.category), def.as_ref().map(|d| d.func));
    let key = match (&prj.pages[page].kind, category) {
        (PageKind::Overview, _) if !prj.analysed(&prj.pages[page]) => "overview",
        (PageKind::Graphic, _) => "graphics",
        (_, Some(Category::SingleLine)) => "single_line",
        (_, Some(Category::Process)) => "pid",
        _ if func == Some(Func::Overview) => "overview",
        (_, Some(Category::Fluid)) => "fluid",
        _ => "multi_line",
    };
    representation_type(key).expect("built-in type")
}

/// Whether the project uses the representation type.
pub fn is_active(prj: &Project, ty: &RepresentationType) -> bool {
    let (list, _) = crate::settings::resolve(prj, ACTIVE_TYPES);
    let mut keys = list.split(',').map(str::trim).filter(|k| !k.is_empty()).peekable();
    keys.peek().is_none() || keys.any(|k| k == ty.key)
}

/// Why the setting [`ACTIVE_TYPES`] cannot have the value `list`: a key that names no type.
pub fn check_active(list: &str) -> Result<(), String> {
    match list.split(',').map(str::trim).find(|k| !k.is_empty() && representation_type(k).is_none()) {
        Some(key) => Err(tr_fmt!("Unknown representation type: {}", key)),
        None => Ok(()),
    }
}

/// The type a symbol `sym` of the function `function` has on page `page`, or why it cannot stand
/// there. `except`: the symbol that moves or is exchanged, 0 for a new one.
pub fn check_place(prj: &Project, function: u64, page: usize, sym: &str, except: u64) -> Result<&'static RepresentationType, String> {
    let ty = symbol_type(prj, page, sym);
    let name = &prj.pages[page].name;
    if !ty.has_function {
        return Err(tr_fmt!("Page {} takes no placements of functions: its symbols are graphics", name));
    }
    if !is_active(prj, ty) {
        return Err(tr_fmt!("The representation type {} is not active in this project", ty.key));
    }
    let shown = || prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().map(move |s| (i, s))).filter(|(_, s)| s.id == function || s.function == function);
    let tag = || shown().next().map(|(_, s)| s.tag.clone()).unwrap_or_default();
    // Nothing evaluates such a symbol on an overview page (unless its type is analysed): the function would be lost.
    let func = prj.symbol(sym).map(|d| d.func);
    if except == function && except != 0 && prj.pages[page].kind == PageKind::Overview && !prj.analysed(&prj.pages[page]) && func != Some(Func::Overview) {
        return Err(tr_fmt!("{}: the function itself cannot be drawn on overview page {}; place it there with place_function", tag(), name));
    }
    if !ty.repeatable {
        if let Some((at, _)) = shown().find(|(i, s)| s.id != except && symbol_type(prj, *i, &s.sym).key == ty.key) {
            return Err(tr_fmt!("{}: the function is already placed as {} on page {}", tag(), ty.key, prj.pages[at].name));
        }
    }
    Ok(ty)
}

#[cfg(test)]
mod tests;
