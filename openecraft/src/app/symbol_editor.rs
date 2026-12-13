use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use crate::editor::Tool;
use openecraft_core::geom::p;
use openecraft_core::letter_codes;
use crate::io::Purpose;
use openecraft_core::symbols::{self, Prim};
use openecraft_core::symlib::{self, SymbolLibrary, UserPin, UserSymbol};
use egui::RichText;
use openecraft_panes::ui_kit::{card, card_header, toolbar};
pub(crate) use openecraft_panes::app::symbol_editor::*;

impl App {
    #[allow(clippy::too_many_lines)]
    pub(super) fn symbol_editor_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let (prj, se): (&openecraft_core::model::Project, _) = (&self.session.prj, &mut self.symed);
        let mut written = None;
        if se.sel.as_ref().map(|k| !prj.symbols.iter().any(|u| &u.key == k)).unwrap_or(true) {
            se.sel = prj.symbols.first().map(|u| u.key.clone());
            se.hit = None;
        }
        ui.scope(|ui| {
            // The properties sit in a side panel the user resizes (egui remembers its width); the canvas takes the
            // room that is left, in width and height.
            let selected = se.sel.as_ref().and_then(|k| prj.symbols.iter().position(|u| &u.key == k));
            let mut edited = selected.map(|si| prj.symbols[si].clone());
            if let (Some(si), Some(u)) = (selected, edited.as_mut()) {
                let (min, default, _) = PROPS_WIDTH;
                let max = props_max(ui.available_width(), ui.spacing().item_spacing.x);
                let panel = egui::Panel::right("symbol_editor_props").resizable(true).default_size(default).size_range(min..=max).show(ui, |ui| {
                    let usage = symlib::usage(prj, &prj.symbols[si].key);
                    egui::ScrollArea::vertical().id_salt("symprops").auto_shrink([false, false]).show(ui, |ui| {
                        card(ui, |ui| {
                            symbol_properties(ui, prj, u);
                        });
                        ui.add_space(6.0);
                        card(ui, |ui| {
                            if let Some(a) = element_properties(ui, prj, se, u) {
                                action = Some(a);
                            }
                        });
                        ui.add_space(6.0);
                        card(ui, |ui| {
                            for msg in symlib::problems(u) {
                                ui.colored_label(crate::style::lock(), format!("⚠ {msg}"));
                            }
                            ui.label(tr_fmt!("Placed {}× in the project", usage));
                            ui.horizontal_wrapped(|ui| {
                                if ui.add_enabled_ui(symlib::problems(u).is_empty(), |ui| icons::text_button(ui, Icon::Markup, tr("Place in schematic"))).inner.clicked() {
                                    action = Some(Action::Place(u.key.clone()));
                                }
                                if ui.button(tr("Duplicate")).clicked() {
                                    action = Some(Action::Duplicate(si, prj.symbols[si].key.clone()));
                                }
                                let del = ui.add_enabled_ui(usage == 0, |ui| icons::text_button(ui, Icon::Delete, tr("Delete"))).inner.on_disabled_hover_text(tr("The symbol is placed in the project"));
                                if del.clicked() {
                                    action = Some(Action::Delete(si, prj.symbols[si].key.clone()));
                                }
                            });
                        });
                    });
                });
                se.props = panel.response.rect;
            }
            ui.allocate_ui_with_layout(ui.available_size(), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                // ------------------------------------------------ symbol list
                let list = ui.vertical(|ui| {
                    ui.set_width(ui.available_width().min(LIST_WIDTH));
                    ui.horizontal_wrapped(|ui| {
                        if icons::text_button(ui, Icon::Plus, tr("New")).clicked() {
                            let mut u = UserSymbol::default();
                            u.key = symlib::new_key(&prj.symbols, &u.name);
                            u.prims.push(Prim::Poly { pts: vec![p(-4.0, -4.0), p(4.0, -4.0), p(4.0, 4.0), p(-4.0, 4.0)], closed: true, fill: false });
                            u.pins = vec![UserPin { pos: p(0.0, -8.0), label: "1".into(), internal: false }, UserPin { pos: p(0.0, 8.0), label: "2".into(), internal: false }];
                            u.prims.push(Prim::Line { a: p(0.0, -8.0), b: p(0.0, -4.0), dashed: false });
                            u.prims.push(Prim::Line { a: p(0.0, 4.0), b: p(0.0, 8.0), dashed: false });
                            action = Some(Action::Add("new_user_symbol", Box::new(u)));
                        }
                        ui.menu_button(tr("Copy built-in…"), |ui| {
                            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                                for cat in symbols::Category::ALL {
                                    ui.menu_button(cat.title(), |ui| {
                                        for def in symbols::library().iter().filter(|d| d.category == cat) {
                                            if ui.button(tr(def.name)).clicked() {
                                                let mut u = symlib::from_def(def, &prj.symbols);
                                                if u.class.is_empty() {
                                                    u.class = letter_codes::class_of_symbol(def).unwrap_or_default().to_string();
                                                }
                                                action = Some(Action::Add("copy_builtin_symbol", Box::new(u)));
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            });
                        });
                        if icons::text_button(ui, Icon::Image, tr("From image…")).on_hover_text(tr("New symbol showing a picture (PNG, JPEG) or an SVG drawing, named after the file; its connection points are added afterwards")).clicked() {
                            action = Some(Action::FromImage);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if icons::text_button(ui, Icon::Upload, tr("Import…")).on_hover_text(tr("Merge a symbol library file")).clicked() {
                            action = Some(Action::Import);
                        }
                        if ui.add_enabled_ui(!prj.symbols.is_empty(), |ui| icons::text_button(ui, Icon::Download, tr("Export…"))).inner.on_hover_text(tr("All user symbols as library file")).clicked() {
                            action = Some(Action::Export);
                        }
                    });
                    ui.add_space(4.0);
                    card(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("symlist").auto_shrink([false, false]).show(ui, |ui| {
                            let mut libs: Vec<&str> = prj.symbols.iter().map(|u| u.library.as_str()).collect();
                            libs.sort();
                            libs.dedup();
                            let mut pick = None;
                            for lib in libs {
                                card_header(ui, if lib.is_empty() { "(no library)" } else { lib });
                                for u in prj.symbols.iter().filter(|u| u.library == lib) {
                                    let n = symlib::usage(prj, &u.key);
                                    let text = if n > 0 { format!("{}  ({n}×)", u.name) } else { u.name.clone() };
                                    if ui.selectable_label(se.sel.as_ref() == Some(&u.key), text).clicked() {
                                        pick = Some(u.key.clone());
                                    }
                                }
                                ui.add_space(4.0);
                            }
                            if let Some(k) = pick {
                                se.sel = Some(k);
                                se.hit = None;
                                se.start = None;
                            }
                            if prj.symbols.is_empty() {
                                ui.weak(tr("No user symbols yet. Create one or copy a built-in symbol."));
                            }
                        });
                    });
                });
                se.list = list.response.rect;
                ui.separator();
                if let Some(u) = edited.as_mut() {
                    ui.vertical(|ui| {
                        toolbar(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (t, label, tip) in SymTool::ALL {
                                    if ui.selectable_label(se.tool == t, tr(label)).on_hover_text(tr(tip)).clicked() {
                                        se.set_tool(t);
                                    }
                                }
                            });
                            if se.tool == SymTool::Text {
                                ui.horizontal(|ui| {
                                    ui.label(tr("Text"));
                                    ui.text_edit_singleline(&mut se.text);
                                });
                            }
                        });
                        ui.add_space(4.0);
                        let reserve = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
                        canvas(ui, se, u, canvas_size(ui.available_size(), reserve));
                        // One line whatever the width, so that the room kept for it is the room it takes.
                        let hint = tr("Wheel: zoom · right click: cancel · graphics snap to 0.5 mm, connection points to the 4 mm grid");
                        ui.add(egui::Label::new(RichText::new(hint).weak()).truncate()).on_hover_text(hint);
                    });
                }
            });
            if let (Some(si), Some(edited)) = (selected, edited) {
                if !same_symbol(&edited, &prj.symbols[si]) {
                    written = Some((si, edited));
                }
            }
        });
        // Typing and dragging in the symbol: an edit that stays open until the gesture ends.
        if let Some((si, edited)) = written {
            if let Err(e) = open_symbol(&mut self.session, si, edited) {
                self.notify_error(ctx, e);
            }
        }
        match action {
            Some(Action::Import) => self.io.open(ctx, Purpose::Symbols),
            Some(Action::Export) => {
                let lib = SymbolLibrary { symbols: self.session.prj.symbols.to_vec() };
                let json = serde_json::to_string_pretty(&lib).unwrap_or_default();
                self.export(ctx, "symbols.json".into(), (tr("OpenECraft symbol library"), "json"), json);
            }
            Some(Action::Place(key)) => {
                if let Some((key, name)) = self.session.prj.symbol(&key).map(|def| (def.key, def.name)) {
                    self.set_workspace(super::Workspace::Schematic);
                    self.editor.set_tool(Tool::Place(key));
                    self.notify(ctx, tr_fmt!("Click into the page to place {}", tr(name)));
                }
            }
            Some(Action::Duplicate(index, key)) => self.symbol_step(ctx, Step::Copy { index, key }),
            Some(Action::Delete(index, key)) => self.symbol_step(ctx, Step::Remove { index, key }),
            Some(Action::Add(command, symbol)) => self.symbol_step(ctx, Step::Add { command, symbol }),
            Some(Action::FallbackImage) => {
                // The picture is chosen later (on the web while the page goes on): the target is the one of now.
                self.symed.picture_target = self.session.prj.symbols.iter().find(|u| Some(&u.key) == self.symed.sel.as_ref()).and_then(|u| self.symed.selected(u).map(|i| (u.key.clone(), i)));
                self.io.open(ctx, Purpose::SymbolPicture);
            }
            Some(Action::FromImage) => self.io.open(ctx, Purpose::SymbolImage),
            Some(Action::EditFormat(key)) => self.open_format(&key),
            None => {}
        }
    }

    /// Runs a step of the symbol library as one undo step and selects what it shows; a refused step changes nothing and
    /// says why.
    pub(super) fn symbol_step(&mut self, ctx: &egui::Context, step: Step) {
        let removing = matches!(step, Step::Remove { .. });
        match run_step(&mut self.session, step) {
            Ok(Some(key)) => self.symed.sel = Some(key),
            Ok(None) if removing => (self.symed.sel, self.symed.hit) = (None, None),
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Makes the bitmap `file` the fallback image of the part picture that was selected when the dialog was opened
    /// (`SymbolEditor::picture_target`); a picture gone meanwhile is refused and said.
    pub(super) fn symbol_picture_loaded(&mut self, ctx: &egui::Context, file: openecraft_core::document::Document) {
        let Some((key, prim)) = self.symed.picture_target.take() else {
            return self.notify_error(ctx, tr("The part picture is no longer in the symbol"));
        };
        self.symbol_step(ctx, Step::PartPicture { key, prim, file });
    }

    /// Adds a symbol showing the picture or SVG drawing `file`, named after it, and
    /// selects it, shown whole; its connection points are added in the symbol editor.
    pub(super) fn symbol_image_loaded(&mut self, ctx: &egui::Context, file: &str, bytes: &[u8]) {
        let name = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        match openecraft_core::symbol_image::symbol(&self.session.prj.symbols, name, file, bytes, openecraft_core::symbol_image::WIDTH, None, Vec::new()) {
            Ok(u) => {
                let shown = u.clone();
                self.symbol_step(ctx, Step::Add { command: "create_symbol_from_image", symbol: Box::new(u) });
                if self.symed.sel.as_ref() == Some(&shown.key) {
                    self.symed.fit_pending = true;
                }
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }
}

#[cfg(test)]
mod tests;
