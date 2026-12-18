//! Wiring assistant workspace for the workshop (tablet friendly): checklist of the
//! routed wires, the current wire with its end treatment, highlighted in 3D, and the
//! wiring progress.

use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use openecraft_core::model::Project;
use openecraft_core::panel::RoutedWire;
use crate::panel_ui::PanelUi;
use openecraft_core::potentials::Palette;
use openecraft_core::analysis::Analysis;
use openecraft_core::wiring::{self, Mark, Order, Status, Step};
use crate::session::Session;
use crate::style::WORKBENCH_TARGET;
use openecraft_core::engine::TypedOp;
use egui::{vec2, Color32, RichText, Stroke};

/// A click of the assistant that changes the project: one undo step each, run by the app
/// after drawing ([`WiringUi::apply`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Marks the routed wire of the row (`wire`) and the ends (`key`, from and to) as wired
    /// or as a problem with the note, or as open again (`None`); with `advance` the next
    /// wire that needs work becomes the current one.
    Mark { wire: usize, key: (String, String), mark: Option<Mark>, note: String, advance: bool },
    /// Removes the marks of wires that no longer exist.
    RemoveStale,
    /// What the 3D view changed (a drag, a drop, a deletion), as the ops from the project it
    /// was drawn on.
    View(Vec<TypedOp>),
}

/// Draws the 3D view of the current enclosure on a copy of `prj` (the view takes the project
/// to change); gives the ops of what it changed. The copy is compared by `engine::diff`, which
/// takes a cable length that is no number as equal to itself.
pub fn view_3d(ui: &mut egui::Ui, prj: &Project, an: &Analysis, panel: &mut PanelUi) -> Option<Vec<TypedOp>> {
    let mut copy = prj.clone();
    panel.view_3d_current(ui, &mut copy, an);
    let ops = openecraft_core::engine::diff(prj, &copy);
    (!ops.is_empty()).then_some(ops)
}

/// The edits of the 3D view as an edit still open while the user drags: one undo step at
/// the commit after the gesture. Ops that no longer fit change nothing.
pub fn view_edit(session: &mut Session, ops: Vec<TypedOp>) -> Result<(), String> {
    session.apply_ops(ops.into_iter().map(openecraft_core::engine::Op::Typed).collect()).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Filter {
    /// Open, changed and problem wires.
    #[default]
    Todo,
    Wired,
    All,
}

impl Filter {
    const ALL: [Filter; 3] = [Filter::Todo, Filter::Wired, Filter::All];

    fn title(self) -> &'static str {
        match self {
            Filter::Todo => tr("To do"),
            Filter::Wired => tr("Wired"),
            Filter::All => tr("All"),
        }
    }

    fn shows(self, s: Status) -> bool {
        match self {
            Filter::Todo => s != Status::Done,
            Filter::Wired => matches!(s, Status::Done | Status::Changed),
            Filter::All => true,
        }
    }
}

#[derive(Default)]
pub struct WiringUi {
    pub order: Order,
    pub filter: Filter,
    /// Enclosure shown; None = all.
    pub enclosure: Option<usize>,
    /// Current wire (from, to).
    pub current: Option<(String, String)>,
    pub show_others: bool,
    /// The details of the current wire are hidden (the app keeps it).
    pub details_hidden: bool,
    note: String,
    /// Export of the checklist as CSV requested.
    pub export: bool,
}

/// Visual state for workshop checklist rows and hero badges.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StepBadge {
    Open,
    Done,
    Changed,
    Problem,
}

/// Touch status button drawn with crisp vector icons instead of Unicode symbols.
pub(crate) fn status_button(ui: &mut egui::Ui, badge: StepBadge, tip: &str) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let s = crate::style::tones(ui.visuals());
    let c = crate::style::colors(dark);
    let (bg, fg) = match badge {
        StepBadge::Open => (ui.visuals().widgets.inactive.weak_bg_fill, ui.visuals().weak_text_color()),
        StepBadge::Done => (s.ok_bg, c.ok),
        StepBadge::Changed => (s.warning_bg, c.warning),
        StepBadge::Problem => (s.error_bg, c.error),
    };
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(WORKBENCH_TARGET), egui::Sense::click());
    let stroke = if resp.hovered() { Stroke::new(1.5, fg) } else { Stroke::new(1.0, s.card_border) };
    ui.painter().rect_filled(rect, egui::CornerRadius::same(8), bg);
    ui.painter().rect_stroke(rect, egui::CornerRadius::same(8), stroke, egui::StrokeKind::Inside);
    let inner = rect.shrink(12.0);
    match badge {
        StepBadge::Open => {
            ui.painter().rect_stroke(inner.shrink(1.0), egui::CornerRadius::same(4), Stroke::new(2.0, fg), egui::StrokeKind::Inside);
        }
        StepBadge::Done => icons::paint(ui.painter(), inner, Icon::Check, fg),
        StepBadge::Changed => icons::paint(ui.painter(), inner, Icon::Rotate, fg),
        StepBadge::Problem => icons::paint(ui.painter(), inner, Icon::Warning, fg),
    }
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    resp.on_hover_text(tip)
}

/// Tonal status pill for the current step hero card.
pub(crate) fn status_pill(ui: &mut egui::Ui, badge: StepBadge, label: &str) {
    let dark = ui.visuals().dark_mode;
    let s = crate::style::tones(ui.visuals());
    let c = crate::style::colors(dark);
    let (bg, fg, icon) = match badge {
        StepBadge::Open => (s.header, ui.visuals().weak_text_color(), None),
        StepBadge::Done => (s.ok_bg, c.ok, Some(Icon::Check)),
        StepBadge::Changed => (s.warning_bg, c.warning, Some(Icon::Rotate)),
        StepBadge::Problem => (s.error_bg, c.error, Some(Icon::Warning)),
    };
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(icon) = icon {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                    icons::paint(ui.painter(), r, icon, fg);
                }
                ui.label(RichText::new(label).strong().color(fg));
            });
        });
}

/// The main button of the workbench ("Wired" / "Mounted").
pub(crate) fn primary_ok_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let s = crate::style::tones(ui.visuals());
    let (bg, fg) = (s.ok_button, s.ok_button_text);
    let atom = egui::Atom::paint(vec2(16.0, 16.0), move |ui, args| icons::paint(ui.painter(), args.rect, Icon::Check, fg));
    ui.add(
        egui::Button::new((atom, RichText::new(label).strong().color(fg)))
            .fill(bg)
            .stroke(Stroke::NONE)
            .corner_radius(egui::CornerRadius::same(8))
            .min_size(vec2(110.0, WORKBENCH_TARGET)),
    )
}

/// Touch-sized icon + text button for secondary workshop actions.
pub(crate) fn touch_icon_button(ui: &mut egui::Ui, icon: Icon, label: &str, tint: Option<Color32>) -> egui::Response {
    let color = tint.unwrap_or_else(|| ui.visuals().text_color());
    let atom = egui::Atom::paint(vec2(16.0, 16.0), move |ui, args| icons::paint(ui.painter(), args.rect, icon, color));
    let btn = egui::Button::new((atom, RichText::new(label).strong().color(color)))
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(vec2(0.0, WORKBENCH_TARGET));
    ui.add(btn)
}

/// Touch-sized navigation icon button (Previous / Next).
pub(crate) fn touch_nav_button(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    let color = ui.visuals().text_color();
    let atom = egui::Atom::paint(vec2(16.0, 16.0), move |ui, args| icons::paint(ui.painter(), args.rect, icon, color));
    ui.add(
        egui::Button::new(atom)
            .corner_radius(egui::CornerRadius::same(8))
            .min_size(egui::Vec2::splat(WORKBENCH_TARGET)),
    )
    .on_hover_text(tip)
}

/// Prominent accented tonal hero card for the active workshop step.
pub(crate) fn hero_card<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let s = crate::style::tones(ui.visuals());
    egui::Frame::new()
        .fill(s.card)
        .stroke(Stroke::new(1.5, s.accent_fg))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui)
        })
        .inner
}

/// Compact metric chip for workshop step details (replaces vertical separators in wrapped rows).
pub(crate) fn metric_chip(ui: &mut egui::Ui, text: &str, strong: bool) {
    let s = crate::style::tones(ui.visuals());
    egui::Frame::new()
        .fill(s.header)
        .stroke(Stroke::new(1.0, s.card_border))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            let rt = if strong { RichText::new(text).strong() } else { RichText::new(text) };
            ui.label(rt);
        });
}

fn badge_of(s: Status) -> StepBadge {
    match s {
        Status::Open => StepBadge::Open,
        Status::Done => StepBadge::Done,
        Status::Changed => StepBadge::Changed,
        Status::Problem => StepBadge::Problem,
    }
}

/// Colour swatch of a wire colour code (two halves for two-colour codes).
fn swatch(ui: &mut egui::Ui, palette: Palette, code: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let parts = palette.parts(code);
    let painter = ui.painter();
    match parts.as_slice() {
        [c] => {
            painter.rect_filled(rect, 3.0, Color32::from_rgb(c[0], c[1], c[2]));
        }
        [a, b] => {
            let (l, r) = rect.split_left_right_at_fraction(0.5);
            painter.rect_filled(l, 0.0, Color32::from_rgb(a[0], a[1], a[2]));
            painter.rect_filled(r, 0.0, Color32::from_rgb(b[0], b[1], b[2]));
        }
        _ => {}
    }
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside);
}

impl WiringUi {
    fn steps(&self, prj: &Project, an: &Analysis) -> Vec<Step> {
        wiring::steps(prj, &an.ends, &an.wiring, self.enclosure, self.order)
    }

    fn current_index(&self, an: &Analysis) -> Option<usize> {
        let key = self.current.as_ref()?;
        an.wiring.iter().position(|w| &w.key() == key)
    }

    fn select(&mut self, prj: &Project, panel: &mut PanelUi, w: &RoutedWire) {
        self.current = Some(w.key());
        self.note = wiring::mark_of(prj, w).map(|m| m.note.clone()).unwrap_or_default();
        panel.focus_wire(prj, w);
    }

    /// Goes on with the next wire that needs work after `wire` (an index of `an.wiring`).
    fn advance(&mut self, prj: &Project, an: &Analysis, panel: &mut PanelUi, wire: usize) {
        let steps = self.steps(prj, an);
        let at = steps.iter().position(|s| s.wire == wire);
        match wiring::next_open(&steps, at) {
            Some(i) => self.select(prj, panel, &an.wiring[steps[i].wire]),
            None => {
                self.current = None;
                panel.selected_wire = None;
            }
        }
    }

    /// Keeps the current wire valid and in sync with picking in the 3D view.
    pub fn sync(&mut self, prj: &Project, an: &Analysis, panel: &mut PanelUi) {
        if panel.selected_wire.is_some() && panel.selected_wire != self.current {
            self.current = panel.selected_wire.clone();
            if let Some(i) = self.current_index(an) {
                self.note = wiring::mark_of(prj, &an.wiring[i]).map(|m| m.note.clone()).unwrap_or_default();
            }
        }
        if self.current.is_some() && self.current_index(an).is_none() {
            self.current = None;
        }
        if self.current.is_none() {
            let steps = self.steps(prj, an);
            if let Some(i) = wiring::next_open(&steps, None) {
                self.select(prj, panel, &an.wiring[steps[i].wire]);
            }
        }
        self.enclosure = self.enclosure.filter(|e| *e < prj.layout.enclosures.len());
        panel.done_wires = an.wiring.iter().filter(|w| matches!(wiring::status(prj, w), Status::Done | Status::Changed)).map(|w| w.key()).collect();
    }

    /// Runs the click `action` as one undo step: a mark (`set_wire_mark`) and the removal of
    /// old marks (`remove_stale_wire_marks`) on a copy, from the wires the session's analysis
    /// holds (the commands `mark_wire` and `remove_old_wiring_marks` analyse the project
    /// anew), the edits of the 3D view as an edit still open. A wire whose row and ends are
    /// both gone from the analysis is refused; a refused action changes nothing.
    pub fn apply(&mut self, session: &mut Session, panel: &mut PanelUi, action: Action) -> Result<(), String> {
        match action {
            Action::Mark { wire, key, mark, note, advance } => {
                let an = &session.analysis;
                // The wire of the row clicked, unless the wiring changed since: then the wire of the ends.
                let Some(wire) = an.wiring.get(wire).filter(|w| w.key() == key).map(|_| wire).or_else(|| an.wiring.iter().position(|w| w.key() == key)) else {
                    return Err(tr_fmt!("No routed wire {} – {}", key.0, key.1));
                };
                let w = an.wiring[wire].clone();
                crate::app::edit_copy(session, "set_wire_mark", |prj| {
                    wiring::set_mark(prj, &w, mark, &note);
                    Ok(())
                })?;
                if advance {
                    self.advance(&session.prj, &session.analysis, panel, wire);
                }
                Ok(())
            }
            Action::RemoveStale => {
                let wires = session.analysis.wiring.clone();
                crate::app::edit_copy(session, "remove_stale_wire_marks", |prj| {
                    wiring::remove_stale(prj, &wires);
                    Ok(())
                })
            }
            Action::View(ops) => view_edit(session, ops),
        }
    }

    /// Progress, filters and the checklist (left side); gives the clicks that change the
    /// project.
    pub fn checklist(&mut self, ui: &mut egui::Ui, prj: &Project, an: &Analysis, panel: &mut PanelUi) -> Vec<Action> {
        crate::style::workbench(ui.spacing_mut());
        let mut actions = Vec::new();
        let prog = wiring::progress(prj, &an.wiring, self.enclosure);
        ui.add_space(4.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.heading(tr("Wiring"));
            ui.add(
                egui::ProgressBar::new(prog.fraction())
                    .desired_height(28.0)
                    .text(RichText::new(tr_fmt!("{} of {} wires", prog.done - prog.changed, prog.total)).strong()),
            );
            ui.label(tr_fmt!("{} m of {} m wired", format!("{:.1}", prog.length_done / 1000.0), format!("{:.1}", prog.length_total / 1000.0)));
            if prog.changed > 0 || prog.problems > 0 {
                ui.colored_label(crate::style::warning(), tr_fmt!("{} changed since wired · {} problems", prog.changed, prog.problems));
            }
            openecraft_ui::ui_kit::hairline(ui);
            let all = tr("All enclosures");
            let name = |e: Option<usize>| e.and_then(|e| prj.layout.enclosures.get(e)).map(|e| e.name.clone()).unwrap_or_else(|| all.to_string());
            egui::ComboBox::from_id_salt("wiring_enc").width(ui.available_width()).selected_text(name(self.enclosure)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.enclosure, None, all);
                for (i, e) in prj.layout.enclosures.iter().enumerate() {
                    ui.selectable_value(&mut self.enclosure, Some(i), &e.name);
                }
            });
            egui::ComboBox::from_id_salt("wiring_order").width(ui.available_width()).selected_text(self.order.title()).show_ui(ui, |ui| {
                for o in Order::ALL {
                    ui.selectable_value(&mut self.order, o, o.title());
                }
            });
            let filters: Vec<(Filter, &str)> = Filter::ALL.into_iter().map(|f| (f, f.title())).collect();
            openecraft_ui::ui_kit::segmented_tabs(ui, "wiring_filter_tabs", &filters, &mut self.filter);
        });
        ui.add_space(6.0);
        // Pin the footer BEFORE the scroll area so Export CSV / Remove old marks are never clipped.
        let stale = wiring::stale(prj, &an.wiring).len();
        let footer_frame = egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 6, bottom: 2 });
        egui::Panel::bottom("wiring_checklist_footer").frame(footer_frame).show_separator_line(true).show(ui, |ui| {
            crate::style::workbench(ui.spacing_mut());
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Export CSV")).on_hover_text(tr("Checklist with the wiring state")).clicked() {
                    self.export = true;
                }
                if stale > 0 && ui.button(tr_fmt!("Remove {} old marks", stale)).on_hover_text(tr("Marks of wires that no longer exist")).clicked() {
                    actions.push(Action::RemoveStale);
                }
            });
        });
        let steps = self.steps(prj, an);
        let current = self.current_index(an);
        let mut clicked: Option<usize> = None;
        let mut toggled: Option<usize> = None;
        let surf = crate::style::tones(ui.visuals());
        egui::ScrollArea::vertical().id_salt("wiring_steps").auto_shrink([false, false]).show(ui, |ui| {
            let shown: Vec<&Step> = steps.iter().filter(|s| self.filter.shows(s.status)).collect();
            if shown.is_empty() {
                ui.weak(if an.wiring.is_empty() { tr("No routed wires: place the devices in the panel layout.") } else { tr("Nothing left in this list.") });
            }
            for s in shown {
                let w = &an.wiring[s.wire];
                let selected = Some(s.wire) == current;
                let frame = egui::Frame::new()
                    .fill(if selected { surf.accent_soft } else { surf.card })
                    .stroke(Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { surf.accent_fg } else { surf.card_border }))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(8, 6));
                frame.show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let tip = if s.status == Status::Open { tr("Mark as wired") } else { tr("Mark as open") };
                        if status_button(ui, badge_of(s.status), tip).clicked() {
                            toggled = Some(s.wire);
                        }
                        swatch(ui, Palette::of(prj), &w.color, 16.0);
                        let mut text = egui::text::LayoutJob::default();
                        let strong = egui::TextFormat { font_id: egui::FontId::proportional(16.0), color: ui.visuals().strong_text_color(), ..Default::default() };
                        let weak = egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: ui.visuals().weak_text_color(), ..Default::default() };
                        text.append(&format!("{} – {}\n", w.from, w.to), 0.0, strong);
                        let number = if w.number.is_empty() { String::new() } else { format!("{} · ", w.number) };
                        text.append(&format!("{number}{} · {} · {:.0} mm", w.color, w.cross_section, w.length), 0.0, weak);
                        if ui.add(egui::Button::selectable(selected, text).fill(Color32::TRANSPARENT).min_size(vec2(ui.available_width(), WORKBENCH_TARGET))).clicked() {
                            clicked = Some(s.wire);
                        }
                    });
                });
            }
        });
        if let Some(i) = toggled {
            let w = &an.wiring[i];
            let mark = if wiring::status(prj, w) == Status::Open { Some(Mark::Done) } else { None };
            actions.push(Action::Mark { wire: i, key: w.key(), mark, note: String::new(), advance: false });
        }
        if let Some(i) = clicked {
            self.select(prj, panel, &an.wiring[i]);
        }
        actions
    }
}

/// The button at the right of the title of the current step that hides its details,
/// its buttons and its note, so that the 3D view gets the room.
pub fn details_toggle(ui: &mut egui::Ui, hidden: &mut bool) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let (icon, tip) = if *hidden { (Icon::ChevronDown, tr("Show the details, the buttons and the note")) } else { (Icon::ChevronUp, tr("Hide the details, the buttons and the note")) };
        if icons::button(ui, icon, tip).clicked() {
            *hidden = !*hidden;
        }
    });
}

impl WiringUi {
    /// The current wire under a heading with its actions, above the 3D view; gives the clicks
    /// that change the project.
    pub fn workbench(&mut self, ui: &mut egui::Ui, prj: &Project, an: &Analysis, panel: &mut PanelUi) -> Vec<Action> {
        crate::style::workbench(ui.spacing_mut());
        let mut actions = Vec::new();
        let Some(wi) = self.current_index(an) else {
            ui.add_space(8.0);
            let done = !an.wiring.is_empty() && wiring::progress(prj, &an.wiring, self.enclosure).fraction() >= 1.0;
            ui.heading(if done { tr("✔ All wires are wired.") } else { tr("Select a wire in the list or in the 3D view.") });
            ui.separator();
            actions.extend(self.view(ui, prj, an, panel));
            return actions;
        };
        let w = an.wiring[wi].clone();
        let status = wiring::status(prj, &w);
        let wire_ends = &an.ends;
        let ends = [(&w.from, &w.to), (&w.to, &w.from)].map(|(at, other)| wire_ends.end(prj, at, other, &w.cross_section));
        let twins = [(&w.from, &w.to), (&w.to, &w.from)].map(|(at, other)| wire_ends.twin(prj, at, other));
        hero_card(ui, |ui| {
            ui.horizontal(|ui| {
                swatch(ui, Palette::of(prj), &w.color, ui.text_style_height(&egui::TextStyle::Heading));
                ui.label(RichText::new(format!("{}  –  {}", w.from, w.to)).heading().strong());
                status_pill(ui, badge_of(status), status.title());
                details_toggle(ui, &mut self.details_hidden);
            });
            if self.details_hidden {
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if !w.number.is_empty() {
                    metric_chip(ui, &tr_fmt!("Wire no. {}", w.number), true);
                }
                metric_chip(ui, &format!("{} · {}", w.color, w.cross_section), false);
                metric_chip(ui, &tr_fmt!("Length {} mm", format!("{:.0}", w.length)), true);
                // What the ends get: once where both get the same.
                let what = |e: &openecraft_core::production::EndTreatment| if e.part().is_empty() { e.describe() } else { format!("{} ({})", e.describe(), e.part()) };
                match ends {
                    [Some(a), Some(b)] if a == b => {
                        metric_chip(ui, &tr_fmt!("Strip {} mm", format!("{:.0}", a.strip)), false);
                        metric_chip(ui, &what(&a), false);
                    }
                    _ => {
                        for (at, e) in [(&w.from, ends[0]), (&w.to, ends[1])] {
                            if let Some(e) = e {
                                metric_chip(ui, &tr_fmt!("{}: strip {} mm, {}", at, format!("{:.0}", e.strip), what(&e)), false);
                            }
                        }
                    }
                }
                // Wires sharing a twin ferrule are crimped together.
                for (at, t) in [&w.from, &w.to].into_iter().zip(&twins) {
                    if let Some(t) = t {
                        metric_chip(ui, &tr_fmt!("{}: crimp together with the wire to {}", at, t.with), true);
                    }
                }
                metric_chip(ui, w.routing(), false);
                if w.net != w.number && !w.net.is_empty() {
                    metric_chip(ui, &tr_fmt!("Potential {}", w.net), false);
                }
            });
            if status == Status::Changed {
                if let Some(m) = wiring::mark_of(prj, &w) {
                    ui.colored_label(
                        crate::style::warning(),
                        tr_fmt!("Changed since wired: was {} · {} · {}", m.color, m.cross_section, if m.number.is_empty() { "–" } else { &m.number }),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                let mark = |mark: Option<Mark>, note: &str, advance: bool| Action::Mark { wire: wi, key: w.key(), mark, note: note.to_string(), advance };
                if primary_ok_button(ui, tr("Wired")).clicked() {
                    actions.push(mark(Some(Mark::Done), &self.note, true));
                }
                let warn_color = crate::style::colors(ui.visuals().dark_mode).error;
                if touch_icon_button(ui, Icon::Warning, tr("Problem"), Some(warn_color)).on_hover_text(tr("Mark as not wirable; describe the problem in the note")).clicked() {
                    actions.push(mark(Some(Mark::Problem), &self.note, true));
                }
                if status != Status::Open && ui.add(egui::Button::new(tr("Reset")).corner_radius(egui::CornerRadius::same(8)).min_size(vec2(0.0, WORKBENCH_TARGET))).on_hover_text(tr("Mark as open")).clicked() {
                    actions.push(mark(None, "", false));
                }
                let steps = self.steps(prj, an);
                let at = steps.iter().position(|s| s.wire == wi);
                let n = steps.len();
                if let Some(at) = at.filter(|_| n > 1) {
                    if touch_nav_button(ui, Icon::ChevronLeft, tr("Previous wire")).clicked() {
                        self.select(prj, panel, &an.wiring[steps[(at + n - 1) % n].wire]);
                    }
                    if touch_nav_button(ui, Icon::ChevronRight, tr("Next wire")).clicked() {
                        self.select(prj, panel, &an.wiring[steps[(at + 1) % n].wire]);
                    }
                    ui.label(RichText::new(format!("{} / {n}", at + 1)).strong());
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Note"));
                ui.add(egui::TextEdit::singleline(&mut self.note).desired_width(f32::INFINITY).hint_text(tr("e.g. wire too short, terminal missing")));
            });
        });
        actions.extend(self.view(ui, prj, an, panel));
        actions
    }

    /// The 3D view of the current enclosure; it is drawn on a copy of the project, whose
    /// changes it gives as [`Action::View`].
    fn view(&mut self, ui: &mut egui::Ui, prj: &Project, an: &Analysis, panel: &mut PanelUi) -> Option<Action> {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_others, tr("Show the other wires"));
            panel.door_button(ui);
            if icons::text_button(ui, Icon::Fit, tr("Fit")).clicked() {
                panel.reset_camera();
                if let Some(w) = self.current_index(an).map(|i| an.wiring[i].clone()) {
                    panel.focus_wire(prj, &w);
                }
            }
        });
        let show = panel.show_wires;
        panel.show_wires = self.show_others;
        let after = view_3d(ui, prj, an, panel);
        panel.show_wires = show;
        after.map(Action::View)
    }
}

#[cfg(test)]
mod tests;
