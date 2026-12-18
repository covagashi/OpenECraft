//! The Insert center pane (see `crate::insert_center`): search, favorites, recently
//! used, and the tree of symbols, macros, devices and unplaced functions. A click starts
//! placing; a symbol, device or unplaced function dragged into the page is placed once
//! at the drop point and the tool stays.

use super::*;
use super::edit_copy;
use crate::insert_center::Entry;
use openecraft_core::macros::{self, Macro, MacroKind};
use openecraft_core::properties::PropDef;
use openecraft_core::symlib::ema;
use std::collections::BTreeMap;

impl Entry {
    /// The key of a symbol entry, as the editor places it.
    pub fn symbol_key(&self, prj: &Project) -> Option<&'static str> {
        match self {
            Entry::Symbol(k) => prj.next_picker_symbol(k),
            _ => None,
        }
    }
}

/// What a row of the Insert center asks for.
pub enum Pick {
    Insert(Entry),
    Favorite(Entry),
    /// A favorite and the one to put it before (`None`: the end).
    MoveFavorite(String, Option<String>),
    /// A symbol of the project library and the one of its library to put it before (`None`: the end).
    MoveSymbol(String, Option<String>),
    Variant(String, String),
    Unplaced(openecraft_core::unplaced::Unplaced),
}

/// A click of the Insert center that changes the project: one undo step each ([`insert_center_step`]).
pub enum Step {
    /// A macro entry: the property definitions it brings along are taken over as the project setting says; a page macro
    /// is inserted after page `after` (the values fill its placeholders).
    Macro(usize, Macro, BTreeMap<String, String>),
    /// A page macro as a new page after page `after`, when the question about its definitions is answered: with `true` they
    /// are taken over in the same step.
    InsertPage(usize, Macro, BTreeMap<String, String>, bool),
    /// The property definitions of a window macro, after the question about them was answered with yes.
    TakeProperties(Macro),
    /// The symbols of the representations of a part, put in the project for the previews or the window macro.
    Install(Vec<ema::Variant>),
    /// The symbol and pin labels the part places (the representation `key`; none: its main function); the definition
    /// of the symbol comes into the project.
    PartSymbol(Box<parts::Part>, Option<String>),
}

/// What a [`Step`] gives back.
pub enum Done {
    /// The page macro is the page with the index.
    Page(usize),
    /// A window macro is ready to be placed.
    Window,
    /// The macro brings these property definitions and the project asks first; nothing changed.
    Missing(Vec<PropDef>),
    /// The symbol and the pin labels of a part (`None`: it has no function with a symbol).
    Symbol(Option<(&'static str, Vec<String>)>),
    /// Done, nothing to hand over.
    Nothing,
}

/// Runs the click `step` as one undo step (an edit still open is committed first). The macros and the symbols of a part have
/// no command that does exactly this (the command of the drawing plugin takes a macro library file and always takes the
/// definitions over), so they are steps of the pane; nothing changes when there is nothing to put in, or when it fails.
pub fn insert_center_step(session: &mut Session, step: Step) -> Result<Done, String> {
    match step {
        Step::Macro(after, m, values) => {
            let mut done = Done::Window;
            edit_copy(session, "insert_macro", |prj| {
                let missing = macros::import_properties(prj, &m, true);
                done = if !missing.is_empty() {
                    Done::Missing(missing)
                } else if m.kind == MacroKind::Page {
                    Done::Page(macros::insert_page(prj, after, &m, &values))
                } else {
                    Done::Window
                };
                Ok(())
            })?;
            Ok(done)
        }
        Step::TakeProperties(m) => edit_copy(session, "insert_macro", |prj| {
            macros::accept_properties(prj, &m);
            Ok(())
        })
        .map(|()| Done::Window),
        Step::InsertPage(after, m, values, accept) => {
            let mut at = 0;
            edit_copy(session, "insert_macro", |prj| {
                if m.kind != MacroKind::Page {
                    return Err(tr_fmt!("The macro {} is not a page macro", m.name));
                }
                if accept {
                    macros::accept_properties(prj, &m);
                }
                at = macros::insert_page(prj, after, &m, &values);
                Ok(())
            })?;
            Ok(Done::Page(at))
        }
        Step::Install(variants) => edit_copy(session, "install_part_symbols", |prj| {
            ema::install(&mut prj.symbols, &variants);
            Ok(())
        })
        .map(|()| Done::Nothing),
        Step::PartSymbol(part, key) => {
            let mut choice = None;
            edit_copy(session, "install_part_symbols", |prj| {
                choice = ema::part_symbol(prj, &part, key.as_deref());
                Ok(())
            })?;
            Ok(Done::Symbol(choice))
        }
    }
}

/// The device list stops after this many parts (the search narrows it).
pub const DEVICES_SHOWN: usize = 200;

/// Reserve the entire list, but create widgets only where the parent scroll area clips it.
pub fn visible_rows(ui: &mut egui::Ui, height: f32, count: usize, mut row: impl FnMut(&mut egui::Ui, usize)) {
    let stride = height + ui.spacing().item_spacing.y;
    let size = egui::vec2(ui.available_width(), (stride * count as f32 - ui.spacing().item_spacing.y).max(0.0));
    let rect = egui::Rect::from_min_size(ui.cursor().min, size);
    let clip = ui.clip_rect();
    if rect.intersects(clip) {
        let start = ((clip.top() - rect.top()) / stride).floor().max(0.0) as usize;
        let end = (((clip.bottom() - rect.top()) / stride).ceil().max(0.0) as usize).min(count);
        ui.skip_ahead_auto_ids(start);
        for index in start..end {
            let top = rect.top() + index as f32 * stride;
            let row_rect = egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(size.x, height));
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(index).max_rect(row_rect));
            child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            row(&mut child, index);
        }
        ui.skip_ahead_auto_ids(count - end);
    } else {
        ui.skip_ahead_auto_ids(count);
    }
    ui.allocate_space(size);
}
