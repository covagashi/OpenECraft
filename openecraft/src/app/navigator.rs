use super::*;
pub(crate) use openecraft_panes::app::navigator::*;

/// The icon of a page in the page list: a schematic page drawn, the others as a character.
pub(super) fn page_icon(kind: PageKind) -> egui::Atom<'static> {
    if kind == PageKind::Schematic {
        egui::Atom::paint(egui::Vec2::splat(16.0), |ui, args| icons::paint(ui.painter(), args.rect, Icon::SchematicPage, args.fallback_text_color))
    } else {
        egui::Atom::from(openecraft_view::page_icon(kind))
    }
}

impl App {
    #[allow(clippy::too_many_lines)]
    /// One navigator tab (a docked pane), with the work area chooser above it.
    pub(super) fn navigator(&mut self, ui: &mut egui::Ui, idx: &Index, tab: LeftTab) {
        let area = self.session.prj.structures.work_area(&self.work_area).cloned();
        self.navigator_header(ui, tab);
        match tab {
            LeftTab::Pages => {
                let stamp = self.page_stamp();
                self.page_marks.follow(stamp);
                self.page_rows_shown.borrow_mut().clear();
                openecraft_panes::ui_kit::toolbar(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        self.icon_cmd(ui, Cmd::NewSchematicPage);
                        self.icon_cmd(ui, Cmd::NewSection);
                        self.icon_cmd(ui, Cmd::PageProperties);
                        let tree = self.page_tree;
                        if icons::toggle_button(ui, Icon::Tree, tr("Group the pages by structure"), tree).clicked() {
                            self.page_tree = !tree;
                        }
                        self.icon_cmd(ui, Cmd::MovePageUp);
                        self.icon_cmd(ui, Cmd::MovePageDown);
                        self.icon_cmd(ui, Cmd::RenumberPages);
                    });
                });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut action = PageAction::None;
                    // Rows are dragged to move pages and sections, not in the list by structure.
                    let mut probe = if self.page_tree { page_dnd::Probe::off() } else { page_dnd::Probe::new(ui, &self.session.prj) };
                    page_dnd::Probe::scroll_at_edges(ui);
                    let shown: Vec<usize> = (0..self.session.prj.pages.len())
                        .filter(|&i| i == self.session.page || area.as_ref().is_none_or(|w| w.shows_page(&self.session.prj.pages[i])))
                        .collect();
                    if self.page_tree {
                        // The page tree of the structure management, groups in the order
                        // their first page occurs.
                        for g in openecraft_view::page_tree(&self.session.prj, &shown) {
                            action = action.or(self.page_group(ui, &g, &mut probe));
                        }
                    } else if !self.session.prj.sections.is_empty() {
                        action = self.section_tree(ui, &shown, &mut probe);
                        // While dragging: the row for the top level, after the sections.
                        let strip = probe.dragged.is_some().then(|| {
                            ui.add_space(4.0);
                            let r = ui.add(egui::Label::new(RichText::new(tr("(top level)")).weak()).selectable(false));
                            r.rect.expand2(egui::vec2(0.0, 2.0)).with_max_x(ui.clip_rect().right() - 2.0)
                        });
                        probe.below(strip);
                    } else {
                        action = self.page_rows(ui, &shown, &mut probe);
                        probe.below(None);
                    }
                    if let Some(a) = self.page_drop(ui, &probe) {
                        action = action.or(PageAction::Section(a));
                    }
                    let (goto, lock_action) = match action {
                        PageAction::Goto(i) => {
                            self.page_marks = Default::default();
                            (Some(i), None)
                        }
                        PageAction::Mark(i, shift) => {
                            let rows = self.page_rows_shown.borrow().clone();
                            self.page_marks.click(i, self.session.page, stamp, &rows, !shift, shift);
                            (None, None)
                        }
                        PageAction::Properties(i) => {
                            self.page_props = Some(i);
                            (None, None)
                        }
                        PageAction::Lock(t, r) => (None, Some((t, r))),
                        PageAction::Table => {
                            self.open_table(openecraft_core::tables::TableKind::Pages, "");
                            (None, None)
                        }
                        PageAction::Section(a) => {
                            self.section_action(ui.ctx(), a);
                            (None, None)
                        }
                        PageAction::Run(i, cmd) => {
                            // A page right-clicked outside the marked ones is the page the command acts on.
                            if !self.page_marks.is_marked(i) {
                                self.page_marks = Default::default();
                            }
                            self.goto_page(i, 0);
                            self.run(&ui.ctx().clone(), cmd);
                            (None, None)
                        }
                        PageAction::CopyTo(i, to) => {
                            if let Some(id) = self.session.prj.pages.get(i).map(|p| p.id) {
                                self.copy_pages_to(&ui.ctx().clone(), &[id], to);
                            }
                            (None, None)
                        }
                        PageAction::None => (None, None),
                    };
                    if let Some(i) = goto {
                        self.goto_page(i, 0);
                    }
                    if let Some((target, release)) = lock_action {
                        if release {
                            self.save_remote(vec![target]);
                        } else {
                            self.remote.lock(vec![target]);
                        }
                    }
                });
            }
            LeftTab::Devices => {
                openecraft_panes::ui_kit::toolbar(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let by_type = self.devices_by_type;
                        if icons::toggle_button(ui, Icon::Parts, tr("Group the devices by their type (%, the type number of their part)"), by_type).clicked() {
                            self.devices_by_type = !by_type;
                        }
                        let w = ui.available_width().max(80.0);
                        ui.add(egui::TextEdit::singleline(&mut self.device_filter).hint_text(tr("Filter devices…")).desired_width(w));
                    });
                });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut jump = None;
                    let f = self.device_filter.to_lowercase();
                    // Devices as a tree of their structure (=function+location and its levels), or by type.
                    let matches = |t: &String| t.to_lowercase().contains(&f) || structure::further_designations(&self.session.prj, t).iter().any(|d| d.to_lowercase().contains(&f));
                    let tags: Vec<&String> = idx.sorted_tags().into_iter().filter(|t| area.as_ref().is_none_or(|w| w.shows_device(t))).filter(|t| f.is_empty() || matches(t)).collect();
                    let by_type = self.devices_by_type;
                    let groups = if by_type { structure::type_groups(&self.session.prj, tags.iter().copied()) } else { openecraft_view::device_groups_in(&self.session.prj, tags.iter().copied()) };
                    let structured = !by_type && groups.iter().any(|g| !g.0.is_empty());
                    let prj = &self.session.prj;
                    let placing = self.editor.place_tag.clone();
                    let selected = self.selected_tag();
                    let scroll = self.scroll_nav;
                    let mut menu: Option<(String, drawing_ui::DeviceAction)> = None;
                    let mut device = |ui: &mut egui::Ui, tag: &String| {
                        let dev = &idx.devices[tag];
                        let title = openecraft_view::device_title(tag, structured);
                        let is_placing = placing.as_deref() == Some(tag.as_str());
                        let is_sel = selected.as_deref() == Some(tag.as_str());
                        let mut text = RichText::new(title).monospace().strong();
                        if is_placing {
                            text = text.color(openecraft_shell::style::surface(ui.visuals()).accent_fg);
                        }
                        if is_sel {
                            text = text.background_color(ui.visuals().selection.bg_fill);
                        }
                        // A device with further designations is shown in several groups.
                        let salt = (tag, ui.scope_id());
                        let header = openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(text), salt, |ui| {
                            for place in openecraft_view::places(prj, dev) {
                                if ui.link(place.text(tr)).clicked() {
                                    jump = Some((place.loc.page, place.loc.sym_id));
                                }
                            }
                        });
                        let further = structure::further_designations(prj, tag);
                        let response = if further.is_empty() { header.header_response } else { header.header_response.on_hover_text(format!("{tag}\n{}", further.join("\n"))) };
                        if is_sel && scroll {
                            response.scroll_to_me(None);
                        }
                        response.context_menu(|ui| {
                            if let Some(a) = drawing_ui::device_menu(ui, placing.as_deref() == Some(tag.as_str())) {
                                menu = Some((tag.clone(), a));
                            }
                        });
                    };
                    if by_type {
                        for (ty, tags) in &groups {
                            let title = if ty.is_empty() { tr("(no part)") } else { ty.as_str() };
                            openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(true), ("type", ty), |ui| {
                                for tag in tags {
                                    device(ui, tag);
                                }
                            });
                        }
                    } else if structured {
                        let tree = openecraft_view::structure_tree(prj, groups);
                        device_nodes(ui, &tree, &mut device);
                    } else {
                        for tag in groups.iter().flat_map(|g| &g.1) {
                            device(ui, tag);
                        }
                    }
                    if idx.devices.is_empty() {
                        ui.weak(tr("No devices yet. Pick a symbol in the Insert center and click into the page."));
                    }
                    if let Some((tag, a)) = menu {
                        self.device_action(&tag, a);
                    }
                    if let Some((pg, id)) = jump {
                        self.goto(pg, id);
                    }
                });
            }
            LeftTab::Review => {
                egui::ScrollArea::vertical().id_salt("review_tab").auto_shrink([false, false]).show(ui, |ui| self.review_tab(ui));
            }
            LeftTab::Connections => self.connections_tab(ui),
            LeftTab::Cables => self.cables_tab(ui),
            LeftTab::Layers => self.layers_tab(ui),
            LeftTab::Check => self.check_tab(ui),
            LeftTab::Unplaced => self.unplaced_tab(ui),
            LeftTab::Plc => self.plc_tab(ui),
            LeftTab::Strips => self.strips_tab(ui),
        }
    }
}

impl App {
    /// Title of a navigator with its Edit in table and help buttons.
    fn navigator_header(&mut self, ui: &mut egui::Ui, tab: LeftTab) {
        use openecraft_core::tables::TableKind;
        let table = match tab {
            LeftTab::Pages => Some(TableKind::Pages),
            LeftTab::Devices => Some(TableKind::Devices),
            LeftTab::Connections => Some(TableKind::Connections),
            LeftTab::Cables => Some(TableKind::Cables),
            LeftTab::Plc => Some(TableKind::Plc),
            LeftTab::Strips => Some(TableKind::Terminals),
            _ => None,
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.pane_title(Pane::Navigator(tab)).text()).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, Icon::Help, tr("Help")).clicked() {
                    self.help_for(Pane::Navigator(tab));
                }
                if let Some(k) = table {
                    if icons::button(ui, Icon::Table, tr("Edit in table…")).clicked() {
                        self.open_table(k, "");
                    }
                }
            });
        });
        ui.separator();
    }

    /// Opens Edit in table with a kind of rows (and a filter).
    pub(super) fn open_table(&mut self, kind: openecraft_core::tables::TableKind, filter: &str) {
        self.tables_ui.show(kind, filter);
        self.show_pane(Pane::Tool(ToolPane::Tables));
    }
}

impl App {
    /// A group of the page tree with its pages and subgroups.
    fn page_group(&self, ui: &mut egui::Ui, g: &openecraft_view::Group, probe: &mut page_dnd::Probe) -> PageAction {
        let title = if g.designation.is_empty() { tr("(no structure)").to_string() } else { openecraft_view::group_title(&self.session.prj, g) };
        let mut action = PageAction::None;
        openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(title).default_open(true), ("ptree", g.designation.as_str()), |ui| {
            action = std::mem::replace(&mut action, PageAction::None).or(self.page_rows(ui, &g.pages, probe));
            for child in &g.children {
                action = std::mem::replace(&mut action, PageAction::None).or(self.page_group(ui, child, probe));
            }
        });
        action
    }

    /// The rows of the pages `shown`; those of the panel layout under Panel layout, by
    /// panel.
    pub(super) fn page_rows(&self, ui: &mut egui::Ui, shown: &[usize], probe: &mut page_dnd::Probe) -> PageAction {
        let prj = &self.session.prj;
        let here = |pages: &[usize]| self.scroll_nav && pages.contains(&self.session.page);
        let mut action = PageAction::None;
        for row in openecraft_view::page_rows(prj, shown) {
            let panels = match row {
                openecraft_view::PageRow::Page(i) => {
                    action = action.or(self.page_row(ui, i, probe));
                    continue;
                }
                openecraft_view::PageRow::Panels(panels) => panels,
            };
            let first = prj.pages[panels[0].pages[0]].id;
            let open = panels.iter().any(|p| here(&p.pages)).then_some(true);
            let group = openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(tr("Panel layout")).default_open(true).open(open), ("panel_pages", first), |ui| {
                let mut action = PageAction::None;
                for panel in &panels {
                    let title = openecraft_view::panel_title(prj, panel.enclosure);
                    let header = openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(title).default_open(true).open(here(&panel.pages).then_some(true)), ("panel_pages", first, panel.enclosure), |ui| {
                        let mut action = PageAction::None;
                        for &i in &panel.pages {
                            action = action.or(self.page_row(ui, i, probe));
                        }
                        action
                    });
                    probe.over(header.header_response.rect);
                    action = action.or(header.body_returned.unwrap_or(PageAction::None));
                }
                action
            });
            probe.over(group.header_response.rect);
            action = action.or(group.body_returned.unwrap_or(PageAction::None));
        }
        action
    }

    /// One page of the page list; it is dragged to move it between pages or onto a
    /// section.
    pub(super) fn page_row(&self, ui: &mut egui::Ui, i: usize, probe: &mut page_dnd::Probe) -> PageAction {
        let pg = &self.session.prj.pages[i];
        let mut text = egui::text::LayoutJob::default();
        let dragged = probe.dragged == Some(page_dnd::Dragged::Page(i));
        let color = if dragged { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
        let style = egui::TextFormat { color, ..Default::default() };
        let name = if self.page_tree { pg.name.clone() } else { structure::page_full_name(pg) };
        text.append(&format!("{name}   {}", pg.description), 0.0, style.clone());
        if let Some((mark, color)) = self.page_lock_mark(pg.id) {
            text.append(&mark, 8.0, egui::TextFormat { color, ..style });
        }
        let sectioned = !self.session.prj.sections.is_empty();
        self.page_rows_shown.borrow_mut().push(i);
        let marked = i == self.session.page || self.page_marks.is_marked(i);
        let mut r = ui.add(egui::Button::selectable(marked, (page_icon(pg.kind), text)));
        if probe.enabled {
            r = r.interact(egui::Sense::drag());
            r.dnd_set_drag_payload(page_dnd::Dragged::Page(i));
            probe.page(&self.session.prj, r.rect, i);
        }
        if i == self.session.page && self.scroll_nav {
            r.scroll_to_me(None);
        }
        let mut action = PageAction::None;
        if r.clicked() {
            let m = ui.input(|input| input.modifiers);
            action = if m.shift || m.command { PageAction::Mark(i, m.shift) } else { PageAction::Goto(i) };
        }
        r.context_menu(|ui| {
            if ui.button(tr("Page properties…")).clicked() {
                action = PageAction::Properties(i);
                ui.close();
            }
            if ui.button(tr("Open in a new page tab")).clicked() {
                action = PageAction::Goto(i);
                ui.close();
            }
            if ui.button(tr("Edit in table…")).clicked() {
                action = PageAction::Table;
                ui.close();
            }
            ui.separator();
            use crate::commands::{def, Cmd};
            let copies = openecraft_core::transfer::copies(pg.kind);
            let commands = [
                (Cmd::NewSchematicPage, true),
                (Cmd::RenumberPages, true),
                (Cmd::DuplicatePage, copies),
                (Cmd::CopyPages, copies),
                (Cmd::PastePages, self.page_clip.is_some()),
                (Cmd::DeletePage, self.session.prj.pages.len() > 1 && !pg.locked),
            ];
            for (cmd, enabled) in commands {
                if ui.add_enabled(enabled, egui::Button::new(tr(def(cmd).title))).clicked() {
                    action = PageAction::Run(i, cmd);
                    ui.close();
                }
            }
            // Pages of the panel layout and of buildings stay in their project.
            let targets = if openecraft_core::transfer::copies(pg.kind) { self.copy_targets() } else { Vec::new() };
            if !targets.is_empty() {
                ui.menu_button(tr("Copy to project"), |ui| {
                    for (n, label) in targets {
                        if ui.button(label).clicked() {
                            action = PageAction::CopyTo(i, n);
                            ui.close();
                        }
                    }
                });
            }
            if sectioned {
                ui.menu_button(tr("Move to section"), |ui| {
                    let current = openecraft_core::sections::of_page(&self.session.prj, i);
                    for (id, title) in self.section_choices() {
                        if ui.add_enabled(id != current, egui::Button::new(title)).clicked() {
                            action = PageAction::Section(sections_ui::SectionAction::MovePage(i, id));
                            ui.close();
                        }
                    }
                });
            }
            if self.front_shared().is_some() {
                ui.separator();
                if let Some((t, release)) = self.page_lock_menu(ui, pg.id) {
                    action = PageAction::Lock(t, release);
                }
            }
        });
        if r.double_clicked() {
            action = PageAction::Properties(i);
        }
        action
    }
}

impl App {
    /// Unplaced PLC channels and part functions, grouped by device; a click places one.
    fn unplaced_tab(&mut self, ui: &mut egui::Ui) {
        let prj = &self.session.prj;
        let channels = openecraft_core::unplaced::plc_channels(prj);
        let functions = openecraft_core::unplaced::device_functions(prj, Some(&self.parts_db));
        let potentials = openecraft_core::unplaced::potentials(prj);
        let mut start = None;
        ui.weak(tr("Drag an entry into the page, or click it and then click into the page."));
        egui::ScrollArea::vertical().id_salt("unplaced").auto_shrink([false, false]).show(ui, |ui| {
            for (title, list) in [(tr("PLC channels"), &channels), (tr("Functions of the parts"), &functions), (tr("Defined potentials"), &potentials)] {
                openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(tr_fmt!("{} ({})", title, list.len())).strong()).default_open(true), title, |ui| {
                    let mut tags: Vec<&String> = list.iter().map(|u| &u.tag).collect();
                    tags.dedup();
                    for tag in tags {
                        let items: Vec<&openecraft_core::unplaced::Unplaced> = list.iter().filter(|u| &u.tag == tag).collect();
                        openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(format!("{tag}  ({})", items.len())).monospace()), (title, tag), |ui| {
                            for u in items {
                                let payload = crate::editor::PlacePayload { symbol: u.symbol, tag: u.tag.clone(), label: u.label.clone(), pins: u.pins.clone() };
                                let r = super::drag_source(ui, ui.make_persistent_id(("unplaced", &u.tag, &u.title)), payload, |ui| ui.link(&u.title).on_hover_text(tr("Click, or drag it into the page")));
                                if r.clicked() {
                                    start = Some(u.clone());
                                }
                            }
                        });
                    }
                    if list.is_empty() {
                        ui.weak(tr("(no entries)"));
                    }
                });
            }
        });
        if let Some(u) = start {
            self.editor.set_tool(Tool::Place(u.symbol));
            self.editor.place_tag = Some(u.tag.clone());
            self.editor.place_once = Some((u.label, u.pins));
        }
    }

    /// PLC cards with their channels in address order: placed ones with function text
    /// and connected devices (a click shows the symbol), unplaced ones of cards with a
    /// device description to drag into the page.
    fn plc_tab(&mut self, ui: &mut egui::Ui) {
        let prj = &self.session.prj;
        let points = openecraft_core::plc::points(prj, &self.session.analysis.netlist);
        let unplaced = openecraft_core::unplaced::plc_channels(prj);
        let mut cards: Vec<String> = points.iter().map(|p| p.card.clone()).chain(unplaced.iter().map(|u| u.tag.clone())).collect();
        cards.sort_by(|a, b| openecraft_core::model::natural_cmp(a, b));
        cards.dedup();
        let mut jump = None;
        let mut start = None;
        egui::ScrollArea::vertical().id_salt("plc_nav").auto_shrink([false, false]).show(ui, |ui| {
            if cards.is_empty() {
                ui.weak(tr("No PLC cards in the project."));
            }
            for card in &cards {
                let placed: Vec<&openecraft_core::plc::Point> = points.iter().filter(|p| &p.card == card).collect();
                let open: Vec<&openecraft_core::unplaced::Unplaced> = unplaced.iter().filter(|u| &u.tag == card).collect();
                let mut rows: Vec<(openecraft_core::plc::AddressKey, Option<&openecraft_core::plc::Point>, Option<&openecraft_core::unplaced::Unplaced>)> = placed
                    .iter()
                    .map(|p| (openecraft_core::plc::address_key(&p.address), Some(*p), None))
                    .chain(open.iter().map(|u| (openecraft_core::plc::address_key(&u.label), None, Some(*u))))
                    .collect();
                rows.sort_by(|a, b| a.0.cmp(&b.0));
                let title = if open.is_empty() { format!("{card}  ({})", placed.len()) } else { tr_fmt!("{}  ({} placed, {} free)", card, placed.len(), open.len()) };
                openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(title).monospace()), ("plc_card", card), |ui| {
                    for (_, p, u) in rows {
                        if let Some(p) = p {
                            let kind = p.io_kind();
                            let mut text = format!("{}  {kind}  {}", p.address, p.function_text);
                            if p.channel == p.address && !p.channel.is_empty() {
                                text = format!("{} ({})  {kind}  {}", p.channel, p.terminal, p.function_text);
                            } else if !p.channel.is_empty() {
                                text = format!("{} ({})  {text}", p.channel, p.terminal);
                            }
                            if !p.connected.is_empty() {
                                text = format!("{text}  › {}", p.connected);
                            }
                            if ui.selectable_label(false, text).on_hover_text(&p.location).clicked() {
                                jump = Some((p.page, p.id));
                            }
                        } else if let Some(u) = u {
                            let payload = crate::editor::PlacePayload { symbol: u.symbol, tag: u.tag.clone(), label: u.label.clone(), pins: u.pins.clone() };
                            let r = super::drag_source(ui, ui.make_persistent_id(("plc_free", &u.tag, &u.label)), payload, |ui| {
                                ui.selectable_label(false, RichText::new(format!("{}  –", u.label)).weak()).on_hover_text(tr("Click, or drag it into the page"))
                            });
                            if r.clicked() {
                                start = Some(u.clone());
                            }
                        }
                    }
                });
            }
        });
        if let Some((page, id)) = jump {
            self.goto(page, id);
        }
        if let Some(u) = start {
            self.editor.set_tool(Tool::Place(u.symbol));
            self.editor.place_tag = Some(u.tag.clone());
            self.editor.place_once = Some((u.label, u.pins));
        }
    }

    /// Terminal strips (terminals in rail order, spares) and plugs (pins, unused pins of
    /// the plug parts): a click shows a placed one, spare ones are dragged into the page.
    fn strips_tab(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::strips::{self, ElementKind};
        let can_add = self.cmd_enabled(Cmd::NewTerminalStrip);
        let (mut new_strip, mut spare) = (false, None);
        let prj = &self.session.prj;
        let mut jump = None;
        let mut start: Option<crate::editor::PlacePayload> = None;
        // Placed terminal symbols by strip and designation.
        let placed = |tag: &str, label: &str| {
            prj.pages.iter().enumerate().find_map(|(pi, pg)| {
                pg.symbols.iter().find(|s| s.tag == tag && s.label == label && prj.symbol(&s.sym).is_some_and(|d| d.func == openecraft_core::symbols::Func::Terminal)).map(|s| (pi, s.id))
            })
        };
        let free = |ui: &mut egui::Ui, id: (&str, &str, &str), payload: crate::editor::PlacePayload, text: String| -> bool {
            super::drag_source(ui, ui.make_persistent_id(id), payload, |ui| {
                ui.selectable_label(false, RichText::new(text).weak()).on_hover_text(tr("Click, or drag it into the page"))
            })
            .clicked()
        };
        openecraft_panes::ui_kit::toolbar(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Terminal strips")).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    new_strip = ui.add_enabled_ui(can_add, |ui| icons::button(ui, Icon::Plus, tr("New terminal strip…"))).inner.clicked();
                });
            });
        });
        egui::ScrollArea::vertical().id_salt("strips_nav").auto_shrink([false, false]).show(ui, |ui| {
            let tags = strips::strip_tags(prj);
            if tags.is_empty() {
                ui.weak(tr("(no entries)"));
            }
            for tag in &tags {
                let layout = strips::strip_layout(prj, tag);
                let n = layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_) | ElementKind::Spare(_))).count();
                let header = openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(format!("{tag}  ({n})")).monospace()), ("strip_nav", tag), |ui| {
                    for e in &layout {
                        match &e.kind {
                            ElementKind::Terminal(label) => {
                                let levels = e.designations().join(" / ");
                                let text = if e.levels.is_empty() { label.clone() } else { levels };
                                match placed(tag, label) {
                                    Some(at) => {
                                        if ui.selectable_label(false, text).clicked() {
                                            jump = Some(at);
                                        }
                                    }
                                    None => {
                                        ui.weak(text);
                                    }
                                }
                            }
                            ElementKind::Spare(label) => {
                                let payload = crate::editor::PlacePayload { symbol: "term", tag: tag.clone(), label: label.clone(), pins: Vec::new() };
                                if free(ui, ("strip_free", tag, label), payload.clone(), tr_fmt!("{} (spare)", label)) {
                                    start = Some(payload);
                                }
                            }
                            _ => {}
                        }
                    }
                });
                header.header_response.context_menu(|ui| {
                    if ui.add_enabled(can_add, egui::Button::new(tr("Add a spare terminal"))).clicked() {
                        spare = Some(tag.clone());
                        ui.close();
                    }
                });
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Plugs")).strong());
            let plugs = openecraft_core::plugs::plug_tags(prj);
            if plugs.is_empty() {
                ui.weak(tr("(no entries)"));
            }
            for plug in &plugs {
                let rows = openecraft_core::plugs::rows(prj, plug, &self.session.analysis.netlist, &self.session.analysis.open);
                openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(format!("{plug}  ({})", rows.len())).monospace()), ("plug_nav", plug), |ui| {
                    for r in &rows {
                        match r.pins.first() {
                            Some(p) => {
                                let targets = [r.socket.as_str(), r.pin.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" | ");
                                let text = if targets.is_empty() { r.label.clone() } else { format!("{}  › {targets}", r.label) };
                                if ui.selectable_label(false, text).clicked() {
                                    jump = Some((p.page, p.id));
                                }
                            }
                            None => {
                                let payload = crate::editor::PlacePayload { symbol: "plug_pair", tag: plug.clone(), label: r.label.clone(), pins: Vec::new() };
                                if free(ui, ("plug_free", plug, &r.label), payload.clone(), tr_fmt!("{} (unused)", r.label)) {
                                    start = Some(payload);
                                }
                            }
                        }
                    }
                });
            }
        });
        if let Some((page, id)) = jump {
            self.goto(page, id);
        }
        if new_strip {
            self.run(&ui.ctx().clone(), Cmd::NewTerminalStrip);
        }
        if let Some(tag) = spare {
            self.add_spare_terminal(&ui.ctx().clone(), &tag);
        }
        if let Some(pl) = start {
            self.editor.set_tool(Tool::Place(pl.symbol));
            self.editor.place_tag = Some(pl.tag);
            self.editor.place_once = Some((pl.label, pl.pins));
        }
    }
}
