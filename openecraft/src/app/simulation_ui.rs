use super::*;
use openecraft_core::model::page_graphics::drawings_read;
use openecraft_core::model::simulation::{Fault, Step};
use openecraft_canvas::simulation::{fault_title, reading_ui, rgb};
use openecraft_core::simulation::st::{Type, Value};
use openecraft_core::simulation::{live, reports, scenario, snapshot, trace};
use openecraft_session::simulator::{Operated, Target, SPEEDS};
pub(crate) use openecraft_panes::app::simulation_ui::*;

impl App {
    /// Once per frame: the simulation follows the project and the clock.
    pub(super) fn simulation_frame(&mut self, ctx: &egui::Context) {
        if self.closed {
            self.simulation.sim.stop();
            self.simulation.wanted = false;
        }
        if self.simulation.wanted && self.session.opening().is_none() {
            self.simulation_start();
        }
        if !self.simulation.sim.running() {
            return;
        }
        if self.simulation.sim.follow(&self.session.prj, &self.session.analysis, &self.plugins) {
            self.notify(ctx, tr("The project changed: the simulation starts at rest again"));
        }
        let sim = &mut self.simulation.sim;
        if !sim.paused {
            sim.tick(f64::from(ctx.input(|i| i.stable_dt).min(0.1)));
            self.simulation.phase = ctx.input(|i| i.time).fract() as f32;
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        // A short circuit comes before the trip it causes.
        for message in self.simulation.sim.shorted() {
            self.notify_warning(ctx, message);
        }
        for (tag, _, current) in self.simulation.sim.tripped() {
            self.notify_warning(ctx, tr_fmt!("{} has tripped at {} A", tag, scenario::rounded(current)));
        }
    }

    /// Starts the simulation of the project at rest; of a project just opened as
    /// soon as its analysis is there, the circuit is built from it.
    pub(super) fn simulation_start(&mut self) {
        self.simulation.started = true;
        self.simulation.wanted = self.session.opening().is_some();
        if self.simulation.wanted {
            return;
        }
        self.simulation.sim.start(&self.session.prj, &self.session.analysis, &self.plugins);
        self.editor.cancel();
        self.editor.tool = Tool::Select;
        self.editor.selection.clear();
    }

    /// The simulation runs, or starts as soon as the project is analysed.
    pub(super) fn simulation_wanted(&self) -> bool {
        self.simulation.sim.running() || self.simulation.wanted
    }

    /// Run: starts the simulation in its workspace, or ends it.
    pub(super) fn simulation_toggle(&mut self) {
        if self.simulation.sim.running() || self.simulation.wanted {
            self.simulation.sim.stop();
            self.simulation.wanted = false;
        } else if self.workspace == Workspace::Simulation {
            self.simulation_start();
        } else {
            // The workspace starts it.
            self.set_workspace(Workspace::Simulation);
        }
    }

    /// The simulation belongs to its workspace: it starts with it and ends when
    /// another one is chosen.
    pub(super) fn simulation_follows_workspace(&mut self, from: Workspace, to: Workspace) {
        if to == Workspace::Simulation && !self.simulation.sim.running() && !self.closed {
            self.simulation_start();
        } else if from == Workspace::Simulation && to != Workspace::Simulation {
            self.simulation.sim.stop();
            self.simulation.wanted = false;
        }
    }

    /// Another project: the simulation of the one before ends, and in the workspace
    /// of the simulation the new one is simulated from rest, once the simulation was
    /// started in this session.
    pub(super) fn simulation_follows_project(&mut self) {
        self.simulation.sim.stop();
        self.simulation.edit = None;
        self.simulation.motion = None;
        self.simulation.wanted = self.workspace == Workspace::Simulation && self.simulation.started;
    }

    /// What the page shows of the running simulation; while it runs the page cannot
    /// be edited.
    pub(super) fn simulation_on_page(&mut self, page: usize) {
        let live = self.simulation.sim.live(&self.session.prj, &self.session.analysis, page);
        self.editor.show_live(live, self.simulation.phase);
    }

    /// A click on the page while the simulation runs operates the device there; with
    /// Alt it puts a probe at the wire or the symbol, or takes it away.
    pub(super) fn simulation_click(&mut self, ctx: &egui::Context, page: usize, at: openecraft_core::geom::P) {
        self.editor.selection.clear();
        let (hold, probe) = ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let hit = self.editor.hit_for_action(&self.session.prj, page, at);
        if probe {
            let message = match hit.and_then(|id| self.simulation.sim.probe(&self.session.analysis, id)) {
                Some(true) => tr("The timing diagram follows this value now"),
                Some(false) => tr("This value is no longer followed"),
                None => tr("Nothing is measured here"),
            };
            self.notify(ctx, message);
        } else {
            match hit.and_then(|id| self.simulation.sim.target(&self.session.prj, id, at)) {
                Some(Target::Point(point)) => self.simulation_force(ctx, point),
                Some(Target::Device(device)) => self.simulation_operate(ctx, device, hold),
                None => {}
            }
        }
    }

    /// A click on an input or output of the PLC sets it by hand, the next one lets it
    /// go again.
    fn simulation_force(&mut self, ctx: &egui::Context, point: usize) {
        let Some(p) = self.simulation.sim.run().map(|r| r.circuit().points[point].clone()) else { return };
        let name = format!("{} {}", p.address, p.name).trim().to_string();
        let message = if p.analog() {
            tr_fmt!("{} takes a number: set it in the PLC program pane", name)
        } else {
            match self.simulation.sim.force_point(point) {
                Some(value) if value.truth() => tr_fmt!("{} is set on by hand; the next click lets it go", name),
                Some(_) => tr_fmt!("{} is set off by hand; the next click lets it go", name),
                None => tr_fmt!("{} follows the PLC again", name),
            }
        };
        self.notify(ctx, message);
        ctx.request_repaint();
    }

    /// What is wrong with the program of the PLC in the project.
    fn simulation_program_problem(&self) -> String {
        let models: Vec<_> = self.plugins.device_models().cloned().collect();
        reports::program_issues(&self.session.prj, &self.session.analysis.netlist, &models).first().map(|i| i.message()).unwrap_or_default()
    }

    /// Writes the program of the pane into the project; the simulation starts anew
    /// with it.
    pub(super) fn simulation_apply_program(&mut self, ctx: &egui::Context) {
        let edit = &self.simulation.program;
        let args = Map::from_iter([("program".to_string(), edit.text.clone().into()), ("cycle_ms".to_string(), edit.cycle_ms.max(1).into())]);
        if let Err(e) = self.simulation_command("set_plc_program", &args) {
            self.notify_error(ctx, e);
        }
    }

    /// The program of the PLC (Structured Text) and, while the simulation runs, its
    /// inputs, outputs and variables to watch and to set by hand.
    pub(super) fn simulation_plc_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let stored = (self.session.prj.simulation.program.clone(), self.session.prj.simulation.cycle_ms);
        let shown = (stored.0.clone(), if stored.1 == 0 { CYCLE_MS } else { stored.1 });
        let taken = self.simulation.program.of.as_ref() == Some(&stored);
        if !taken || self.simulation.program.checked != self.session.analysis.id {
            let problem = self.simulation_program_problem();
            let edit = &mut self.simulation.program;
            if !taken {
                (edit.text, edit.cycle_ms) = shown.clone();
                edit.of = Some(stored);
            }
            edit.problem = problem;
            edit.checked = self.session.analysis.id;
        }
        let (mut apply, mut discard, mut set) = (false, false, None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let edit = &mut self.simulation.program;
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.weak(tr("Structured Text (IEC 61131-3): the inputs and outputs of the PLC by their name or address, timers, counters and edges declared between VAR and END_VAR."));
                ui.add(egui::TextEdit::multiline(&mut edit.text).code_editor().desired_rows(12).desired_width(f32::INFINITY).hint_text(PROGRAM_EXAMPLE));
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Cycle time"));
                    ui.add(egui::DragValue::new(&mut edit.cycle_ms).range(1..=10_000).clamp_existing_to_range(false).suffix(" ms"));
                    let changed = (edit.text.as_str(), edit.cycle_ms) != (shown.0.as_str(), shown.1);
                    apply = ui.add_enabled(changed, egui::Button::new(tr("Apply"))).on_hover_text(tr("Writes the program into the project; a running simulation starts at rest with it")).clicked();
                    discard = ui.add_enabled(changed, egui::Button::new(tr("Discard"))).clicked();
                });
                let plc = self.simulation.sim.run().map(|r| r.plc());
                match (plc, plc.and_then(|p| p.error())) {
                    (_, Some(e)) => {
                        ui.colored_label(crate::style::error(), tr_fmt!("The PLC stopped in line {}: {}", e.line, e.message));
                    }
                    (Some(p), None) if p.running() => {
                        ui.colored_label(crate::style::ok(), tr_fmt!("The PLC runs: {} cycles of {} ms", p.scans(), scenario::rounded(p.cycle() * 1000.0)));
                    }
                    (Some(_), None) => {
                        ui.weak(tr("No program: the outputs are what is set by hand."));
                    }
                    (None, None) if !edit.problem.is_empty() => {
                        ui.colored_label(crate::style::error(), &edit.problem);
                    }
                    (None, None) => {
                        ui.weak(tr("Run the simulation to watch the inputs, outputs and variables of the PLC and to set them by hand."));
                    }
                }
            });
            let rows = self.simulation.sim.watch();
            if rows.is_empty() {
                return;
            }
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("simulation_watch_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("simulation_watch").striped(true).num_columns(5).spacing([10.0, 3.0]).show(ui, |ui| {
                        for h in [tr("Variable"), tr("Address"), tr("Type"), tr("Value"), tr("Set by hand")] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for w in &rows {
                            ui.label(&w.name).on_hover_text(match w.input {
                                Some(true) => tr("Input of the PLC"),
                                Some(false) => tr("Output of the PLC"),
                                None => tr("Variable of the program"),
                            });
                            ui.label(&w.address);
                            ui.weak(w.type_name);
                            let value = if w.block.is_empty() { w.value.text() } else { w.block.clone() };
                            if w.forced {
                                ui.colored_label(rgb(live::ACTUATED), value).on_hover_text(tr("This value is set by hand"));
                            } else if w.ty == Type::Bool && w.value.truth() {
                                ui.colored_label(crate::style::ok(), value);
                            } else {
                                ui.label(value);
                            }
                            ui.horizontal(|ui| {
                                // What a function block holds is its own.
                                if !w.block.is_empty() {
                                    return;
                                }
                                if w.ty == Type::Bool {
                                    for value in [Value::Bool(true), Value::Bool(false)] {
                                        if ui.selectable_label(w.forced && w.value == value, value.text()).clicked() {
                                            set = Some((w.variable, Some(value)));
                                        }
                                    }
                                } else {
                                    let mut number = w.value.number();
                                    if ui.add(egui::DragValue::new(&mut number).speed(if w.ty == Type::Int { 1.0 } else { 0.1 })).changed() {
                                        set = Some((w.variable, Some(Value::Real(number))));
                                    }
                                }
                                if w.forced && ui.small_button(tr("Let go")).on_hover_text(tr("The input reads its connection again, the output follows the program")).clicked() {
                                    set = Some((w.variable, None));
                                }
                            });
                            ui.end_row();
                        }
                    });
                });
                ui.weak(tr("An input or output stays as it is set until it is let go, also with a click on its symbol on the page; a variable of the program is written once."));
            });
        });
        if discard {
            self.simulation.program.of = None;
        } else if apply {
            self.simulation_apply_program(&ctx);
        }
        if let Some((variable, value)) = set {
            self.simulation.sim.set_variable(variable, value);
            ctx.request_repaint();
        }
    }

    /// What an instrument reads at the wire or the symbol under the pointer.
    pub(super) fn simulation_hover(&mut self, resp: &egui::Response, page: usize) {
        if !self.simulation.sim.running() || !resp.hovered() {
            return;
        }
        let Some(id) = self.editor.hovered(&self.session.prj, page) else { return };
        if let Some(reading) = self.simulation.sim.reading(&self.session.prj, &self.session.analysis, page, id) {
            resp.clone().on_hover_ui_at_pointer(|ui| {
                reading_ui(ui, &reading);
                if reading.position.is_none() {
                    ui.weak(tr("Alt+click follows this value in the timing diagram"));
                }
            });
        }
    }

    /// The timing diagram: a row for every device that changed its state and for
    /// every probe.
    pub(super) fn simulation_timing_pane(&mut self, ui: &mut egui::Ui) {
        let Some(now) = self.simulation.sim.run().map(|r| r.time()) else {
            ui.weak(tr("Run the simulation to record its timing diagram."));
            return;
        };
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Time span"));
                let name = |span: f64| if span == 0.0 { tr("Everything").to_string() } else { tr_fmt!("Last {} s", span) };
                egui::ComboBox::from_id_salt("simulation_span").selected_text(name(SPANS[self.simulation.span])).show_ui(ui, |ui| {
                    for (i, span) in SPANS.into_iter().enumerate() {
                        ui.selectable_value(&mut self.simulation.span, i, name(span));
                    }
                });
                ui.label(tr_fmt!("Time: {} s", format!("{now:.2}")));
            });
        });
        let rec = self.simulation.sim.diagram();
        if rec.traces.is_empty() {
            ui.weak(tr("Nothing has changed yet. Operate a device, or Alt+click a wire or a symbol on the page to follow its voltage or current."));
            return;
        }
        let span = SPANS[self.simulation.span];
        let (from, to) = (if span > 0.0 { (now - span).max(0.0) } else { 0.0 }, now.max(1e-3));
        let mut removed = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width().max(200.0);
            let size = egui::vec2(width, trace::height(rec.traces.len()) * DIAGRAM_ZOOM);
            let (resp, painter) = ui.allocate_painter(size, egui::Sense::click());
            let pal = crate::editor::Palette::new(ui.visuals().dark_mode);
            let mut d = crate::editor::EguiDraw { painter: &painter, origin: resp.rect.min, zoom: DIAGRAM_ZOOM, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
            trace::draw(&mut d, &rec, from, to, width / DIAGRAM_ZOOM);
            // The name of a probe takes it away.
            let probe = resp.hover_pos().and_then(|pos| {
                let (x, y) = ((pos.x - resp.rect.min.x) / DIAGRAM_ZOOM, (pos.y - resp.rect.min.y) / DIAGRAM_ZOOM);
                rec.traces.get((y / trace::ROW) as usize).filter(|t| x < trace::NAMES && !t.signal.digital()).map(|t| t.signal)
            });
            if probe.is_some() && resp.clicked() {
                removed = probe;
            } else if probe.is_some() {
                resp.on_hover_text(tr("Click to take this probe away"));
            }
        });
        if let Some(signal) = removed {
            self.simulation.sim.remove_probe(signal);
        }
    }

    /// The entries of Export: the running simulation as pictures and values.
    pub(super) fn simulation_export_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (prj, an, page) = (&self.session.prj, &self.session.analysis, self.session.page);
        let Some(run) = self.simulation.sim.run() else {
            ui.weak(tr("Run the simulation first"));
            return;
        };
        let mut file = None;
        if ui.button(tr("This page in the simulated state (SVG)")).clicked() {
            file = Some(("simulation.svg", ("SVG", "svg"), drawings_read(|| snapshot::page_svg(run, prj, an, page))));
        }
        if ui.button(tr("All pages in the simulated state (PDF)")).clicked() {
            let all: Vec<usize> = (0..prj.pages.len()).collect();
            file = Some(("simulation.pdf", ("PDF", "pdf"), drawings_read(|| openecraft_formats::simulation::pages_pdf(run, prj, an, &all))));
        }
        if ui.button(tr("Timing diagram (SVG)")).clicked() {
            file = Some(("timing_diagram.svg", ("SVG", "svg"), Ok(snapshot::timing_svg(&self.simulation.sim.diagram(), run.time()))));
        }
        if ui.button(tr("Recorded values (CSV)")).clicked() {
            file = Some(("simulation.csv", ("CSV", "csv"), Ok(self.simulation.sim.diagram().csv(run.time()))));
        }
        if let Some((name, filter, content)) = file {
            match content {
                Ok(content) => self.export(&ctx, name.into(), filter, content),
                Err(e) => self.notify_error(&ctx, tr_fmt!("Export failed: {}", e)),
            }
            ui.close();
        }
    }

    fn simulation_operate(&mut self, ctx: &egui::Context, device: usize, hold: bool) {
        if self.simulation.sim.operate(device, hold) == Operated::Fixed {
            let tag = self.simulation.sim.run().map(|r| r.circuit().devices[device].tag.clone()).unwrap_or_default();
            self.notify(ctx, tr_fmt!("{} cannot be operated by hand", tag));
        }
        ctx.request_repaint();
    }

    /// The entries of Simulation speed.
    pub(super) fn simulation_speed_menu(&mut self, ui: &mut egui::Ui) {
        for speed in SPEEDS {
            let label = if speed == 1.0 { tr("Real time").to_string() } else { format!("1/{}", (1.0 / speed).round()) };
            if ui.selectable_label(self.simulation.sim.speed() == speed, label).clicked() {
                self.simulation.sim.set_speed(speed);
                ui.close();
            }
        }
    }

    pub(super) fn simulation_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for c in [Cmd::SimulationRun, Cmd::SimulationPause, Cmd::SimulationStep, Cmd::SimulationReset] {
                    self.cmd_button(ui, c);
                }
                if let Some(run) = self.simulation.sim.run() {
                    ui.label(tr_fmt!("Time: {} s", format!("{:.2}", run.time())));
                }
            });
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                if self.simulation.sim.running() {
                    legend(ui);
                    openecraft_ui::ui_kit::hairline(ui);
                    self.simulation_devices(ui, &ctx);
                } else {
                    ui.weak(tr("Run the simulation to operate the push buttons and switches on the page and to see which wires are live."));
                }
                openecraft_ui::ui_kit::hairline(ui);
                let mut bounce = self.session.prj.simulation.bounce;
                if ui.checkbox(&mut bounce, tr("Contacts bounce when they close")).changed() {
                    let args = Map::from_iter([("contact_bounce".to_string(), bounce.into())]);
                    if let Err(e) = self.simulation_command("set_simulation_options", &args) {
                        self.notify_error(&ctx, e);
                    }
                }
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| self.simulation_motions(ui, &ctx));
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| self.simulation_scenarios(ui, &ctx));
        });
    }

    fn simulation_devices(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rows = self.simulation.sim.devices();
        let (mut operate, mut goto, mut fault) = (None, None, None);
        egui::ScrollArea::horizontal().id_salt("simulation_devices_scroll").show(ui, |ui| {
            egui::Grid::new("simulation_devices").striped(true).num_columns(5).spacing([10.0, 3.0]).show(ui, |ui| {
                for h in [tr("Device"), "", tr("State"), tr("Voltage"), tr("Current")] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for row in &rows {
                    let tag = ui.link(&row.tag).on_hover_text(tr("Show on the page; the right mouse button puts a fault into the device"));
                    if tag.clicked() {
                        goto = row.place;
                    }
                    tag.context_menu(|ui| {
                        let blocked = row.motor.then_some(Fault::Blocked);
                        for kind in [Fault::Short, Fault::Open, Fault::Earth].into_iter().chain(blocked) {
                            if ui.selectable_label(row.fault == Some(kind), fault_title(kind)).clicked() {
                                fault = Some((row.device, Some(kind)));
                                ui.close();
                            }
                        }
                        if ui.add_enabled(row.fault.is_some(), egui::Button::new(tr("No fault"))).clicked() {
                            fault = Some((row.device, None));
                            ui.close();
                        }
                    });
                    if row.operable {
                        if ui.small_button(tr("Operate")).on_hover_text(tr("As a click on the page: a switch changes over, a push button is pressed for a moment")).clicked() {
                            operate = Some(row.device);
                        }
                    } else {
                        ui.label(String::new());
                    }
                    match (row.fault, row.forward) {
                        (Some(kind), _) => ui.colored_label(rgb(live::FAULT), fault_title(kind)),
                        (None, Some(true)) => ui.colored_label(crate::style::ok(), tr("Forward")),
                        (None, Some(false)) => ui.colored_label(crate::style::ok(), tr("Reverse")),
                        (None, None) if row.on => ui.colored_label(crate::style::ok(), tr("On")),
                        (None, None) => ui.weak(tr("Off")),
                    };
                    ui.label(format!("{} V", scenario::rounded(row.voltage)));
                    ui.label(format!("{} A", scenario::rounded(row.current)));
                    ui.end_row();
                }
            });
        });
        if let Some(device) = operate {
            self.simulation_operate(ctx, device, false);
        }
        if let Some((device, kind)) = fault {
            self.simulation.sim.set_fault(device, kind);
            ctx.request_repaint();
        }
        if let Some((page, id)) = goto {
            self.goto(page, id);
        }
    }

    /// What the circuit moves: where it is now, and the motions the project stores.
    fn simulation_motions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new(tr("Motions")).strong());
        ui.weak(tr("A motion is what the circuit moves: a cylinder extends while its valve is on, a part travels while the motor runs. Position switches are actuated on a part of the way."));
        let rows = self.simulation.sim.motions();
        let running = self.simulation.sim.running();
        // Without a running simulation: the motions of the project.
        let stored: Vec<String> = if running { Vec::new() } else { self.session.prj.simulation.motions.iter().map(|m| m.name.clone()).collect() };
        let (mut put, mut chosen, mut delete) = (None, None, None);
        for row in &rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(&row.name);
                let mut percent = (row.position * 100.0).round();
                if ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).fixed_decimals(0).suffix(" %")).on_hover_text(tr("Where it is on its way; drag to put it there by hand")).changed() {
                    put = Some((row.motion, percent / 100.0));
                }
                match row.direction {
                    1 => ui.colored_label(crate::style::ok(), tr("Moves forward")),
                    -1 => ui.colored_label(crate::style::ok(), tr("Moves back")),
                    _ => ui.label(String::new()),
                };
                if ui.small_button(tr("Edit")).clicked() {
                    chosen = Some((row.name.clone(), Some(row.motion)));
                }
                if !row.derived && ui.small_button(tr("Delete")).clicked() {
                    delete = Some(row.name.clone());
                }
            });
        }
        for name in &stored {
            ui.horizontal(|ui| {
                ui.label(name);
                if ui.small_button(tr("Edit")).clicked() {
                    chosen = Some((name.clone(), None));
                }
                if ui.small_button(tr("Delete")).clicked() {
                    delete = Some(name.clone());
                }
            });
        }
        if icons::text_button(ui, Icon::Plus, tr("New motion")).clicked() {
            self.simulation.motion = Some(MotionEdit::of(&Default::default(), None));
        }
        if let Some((motion, position)) = put {
            self.simulation.sim.set_position(motion, position);
            ctx.request_repaint();
        }
        if let Some((name, row)) = chosen {
            let prj = &self.session.prj;
            let model = prj.simulation.motion(&name).cloned().or_else(|| self.simulation.sim.motion_model(prj, row?));
            let original = prj.simulation.motion(&name).map(|m| m.name.clone());
            self.simulation.motion = model.map(|m| MotionEdit::of(&m, original));
        }
        if let Some(name) = delete {
            let args = Map::from_iter([("name".to_string(), name.into())]);
            if let Err(e) = self.simulation_command("delete_simulation_motion", &args) {
                self.notify_error(ctx, e);
            }
            self.simulation.motion = None;
        }
        self.simulation_motion_form(ui);
    }

    fn simulation_motion_form(&mut self, ui: &mut egui::Ui) {
        let Some(edit) = &mut self.simulation.motion else { return };
        let (mut save, mut cancel) = (false, false);
        ui.separator();
        egui::Grid::new("simulation_motion").num_columns(2).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut edit.name).desired_width(f32::INFINITY));
            ui.end_row();
            ui.label(tr("Moved forward by"));
            ui.add(egui::TextEdit::singleline(&mut edit.forward).desired_width(f32::INFINITY));
            ui.end_row();
            ui.label(tr("Moved back by"));
            ui.add(egui::TextEdit::singleline(&mut edit.back).desired_width(f32::INFINITY));
            ui.end_row();
            ui.label(tr("Time for the way"));
            ui.add(egui::DragValue::new(&mut edit.time).range(0.01..=3600.0).clamp_existing_to_range(false).speed(0.1).suffix(" s"));
            ui.end_row();
            ui.label(tr("Position switches"));
            ui.add(egui::TextEdit::singleline(&mut edit.switches).desired_width(f32::INFINITY).hint_text(SWITCHES_EXAMPLE));
            ui.end_row();
        });
        ui.checkbox(&mut edit.returns, tr("Goes back by itself while nothing moves it forward"));
        ui.weak(tr("Devices by their tags, separated by spaces: a motor that turns in reverse moves back. A position switch is its tag and the part of the way in percent it is actuated on."));
        if !edit.error.is_empty() {
            ui.colored_label(crate::style::error(), &edit.error);
        }
        ui.horizontal(|ui| {
            save = ui.button(tr("Save")).clicked();
            cancel = ui.button(tr("Cancel")).clicked();
        });
        if cancel {
            self.simulation.motion = None;
        } else if save {
            self.simulation_motion_save();
        }
    }

    /// Stores the motion of the form in the project; what is wrong with it stays
    /// in the form.
    fn simulation_motion_save(&mut self) {
        let Some(edit) = &self.simulation.motion else { return };
        let name = edit.name.trim().to_string();
        let known = self.session.prj.simulation.motion(&name).is_some();
        let mut args = Map::new();
        args.insert("name".into(), edit.original.clone().unwrap_or_else(|| name.clone()).into());
        args.insert("new_name".into(), name.clone().into());
        args.insert("forward".into(), edit.forward.clone().into());
        args.insert("back".into(), edit.back.clone().into());
        args.insert("time".into(), edit.time.into());
        args.insert("returns".into(), edit.returns.into());
        args.insert("switches".into(), edit.switches.clone().into());
        let result = if edit.original.is_none() && known { Err(tr_fmt!("A motion named {} already exists", name)) } else { self.simulation_command("set_simulation_motion", &args) };
        match result {
            Ok(()) => self.simulation.motion = None,
            Err(e) => {
                if let Some(edit) = &mut self.simulation.motion {
                    edit.error = e;
                }
            }
        }
    }

    fn simulation_scenarios(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new(tr("Scenarios")).strong());
        ui.weak(tr("A scenario operates devices, lets time pass and says what is expected; the project check plays every scenario."));
        let mut chosen = None;
        for (i, s) in self.session.prj.simulation.scenarios.iter().enumerate() {
            ui.horizontal(|ui| {
                if icons::button(ui, Icon::Play, tr("Play")).clicked() {
                    chosen = Some(Chosen::Play(s.name.clone()));
                }
                ui.label(&s.name).on_hover_text(&s.description);
                if ui.small_button(tr("Edit")).clicked() {
                    chosen = Some(Chosen::Edit(i));
                }
                if ui.small_button(tr("Delete")).clicked() {
                    chosen = Some(Chosen::Delete(s.name.clone()));
                }
            });
            let Some((_, played)) = self.simulation.sim.played.as_ref().filter(|(name, _)| *name == s.name) else { continue };
            ui.indent(("played", i), |ui| {
                for (n, (step, p)) in s.steps.iter().zip(played).enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(format!("{} s", scenario::rounded(p.time)));
                        ui.label(scenario::step_text(step));
                        match (p.failure, step) {
                            (Some(failure), _) => {
                                ui.colored_label(crate::style::error(), scenario::failure_issue(&s.name, n + 1, step, failure, None).message());
                            }
                            (None, Step::Expect { .. }) => {
                                ui.colored_label(crate::style::ok(), tr("Passed"));
                            }
                            (None, _) => {}
                        }
                    });
                }
            });
        }
        if icons::text_button(ui, Icon::Plus, tr("New scenario")).clicked() {
            chosen = Some(Chosen::New);
        }
        match chosen {
            Some(Chosen::Play(name)) => self.simulation_play(&name),
            Some(Chosen::Edit(i)) => {
                let s = &self.session.prj.simulation.scenarios[i];
                self.simulation.edit = Some(Edit { original: Some(s.name.clone()), name: s.name.clone(), description: s.description.clone(), steps: scenario::format(&s.steps), error: String::new() });
            }
            Some(Chosen::Delete(name)) => {
                let args = Map::from_iter([("name".to_string(), name.into())]);
                if let Err(e) = self.simulation_command("delete_simulation_scenario", &args) {
                    self.notify_error(ctx, e);
                }
                self.simulation.sim.played = None;
            }
            Some(Chosen::New) => self.simulation.edit = Some(Edit { original: None, name: String::new(), description: String::new(), steps: String::new(), error: String::new() }),
            None => {}
        }
        self.simulation_scenario_form(ui);
    }

    /// Plays a scenario from rest; its end stays shown on the page.
    fn simulation_play(&mut self, name: &str) {
        self.simulation.sim.play(&self.session.prj, &self.session.analysis, &self.plugins, name);
        self.editor.selection.clear();
        if self.workspace != Workspace::Simulation {
            self.set_workspace(Workspace::Simulation);
        }
    }

    /// Runs a command of the simulation plugin on the project.
    fn simulation_command(&mut self, name: &str, args: &Map<String, serde_json::Value>) -> Result<(), String> {
        let command = self.plugins.command(name).ok_or_else(|| tr("The plugin of the simulation is switched off").to_string())?;
        self.session.run_command(&self.plugins, command, openecraft_core::engine::Origin::Editor, args).map(|_| ())
    }

    fn simulation_scenario_form(&mut self, ui: &mut egui::Ui) {
        let Some(edit) = &mut self.simulation.edit else { return };
        let (mut save, mut cancel) = (false, false);
        ui.separator();
        egui::Grid::new("simulation_scenario").num_columns(2).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut edit.name).desired_width(f32::INFINITY));
            ui.end_row();
            ui.label(tr("Description"));
            ui.add(egui::TextEdit::singleline(&mut edit.description).desired_width(f32::INFINITY));
            ui.end_row();
        });
        ui.add(egui::TextEdit::multiline(&mut edit.steps).desired_rows(6).desired_width(f32::INFINITY).hint_text(STEPS_EXAMPLE));
        ui.weak(tr(openecraft_api::builtin::simulation::STEPS));
        if !edit.error.is_empty() {
            ui.colored_label(crate::style::error(), &edit.error);
        }
        ui.horizontal(|ui| {
            save = ui.button(tr("Save")).clicked();
            cancel = ui.button(tr("Cancel")).clicked();
        });
        if cancel {
            self.simulation.edit = None;
        } else if save {
            let name = edit.name.trim().to_string();
            let known = self.session.prj.simulation.scenario(&name).is_some();
            let mut args = Map::new();
            args.insert("name".into(), edit.original.clone().unwrap_or_else(|| name.clone()).into());
            args.insert("new_name".into(), name.clone().into());
            args.insert("steps".into(), edit.steps.clone().into());
            args.insert("description".into(), edit.description.clone().into());
            let result = if edit.original.is_none() && known { Err(tr_fmt!("A scenario named {} already exists", name)) } else { self.simulation_command("set_simulation_scenario", &args) };
            match result {
                Ok(()) => {
                    self.simulation.edit = None;
                    self.simulation.sim.played = None;
                }
                Err(e) => {
                    if let Some(edit) = &mut self.simulation.edit {
                        edit.error = e;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
