//! The options of a report page in the page properties (groups, columns, aspects of the
//! device tags, tree, graphical form, continuation on following pages) and the switches
//! of a device for the distribution board overview in its properties.

use eframe::egui;
use egui::RichText;
use openecraft_core::model::report_blocks::{ReportPart, ReportView};
use openecraft_core::model::{Page, PageKind, Project, TagParts};
use openecraft_core::analysis::Analysis;
use openecraft_i18n::{tr, tr_fmt};

/// What the page properties show of the report of a page.
pub struct ReportInfo {
    /// Column keys (as stored in forms) and their headers in the current language.
    pub cols: Vec<(String, String)>,
    /// Values of the group column (boards, strips …) in order.
    pub groups: Vec<String>,
    pub tree: bool,
    pub graphic: bool,
    /// Drawn graphically when the page does not choose the form.
    pub default_graphic: bool,
    /// Column keys the graphic can leave out.
    pub graphic_cols: Vec<String>,
    /// The terminal diagram: only the devices wired directly can be chosen.
    pub terminals: bool,
    /// A device tag of the report as the example of the tag aspects.
    pub example: Option<String>,
    /// The page's report block: every group on pages of its own, following the project.
    pub block: Option<(bool, bool)>,
}

/// What the user asked for that changes more than the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportAction {
    /// Continue on following pages; every group on pages of its own.
    Continue(bool),
    /// The page's report block: every group on pages of its own, following the project.
    Block { per_group: bool, auto: bool },
    /// The groups of the page's report block (it shows them on all its pages).
    Groups(String),
}

/// The report of page `pi` as the page properties show it; `None` for other pages.
pub fn report_info(prj: &Project, an: &Analysis, pi: usize) -> Option<ReportInfo> {
    let PageKind::Report(kind) = prj.pages.get(pi)?.kind else { return None };
    let table = an.report(prj, kind)?;
    let helpers = openecraft_core::report_blocks::helper_columns(kind);
    let cols = table.header_keys().into_iter().map(String::from).zip(table.header_texts().into_iter().map(String::from)).filter(|(k, _)| !helpers.contains(&k.as_str())).collect();
    let groups = openecraft_core::report_blocks::groups(&table, 0);
    let example = table.tag_columns.iter().find_map(|&c| table.rows.iter().map(|r| r.get(c).map(String::as_str).unwrap_or("")).find(|t| t.starts_with(['=', '+', '-'])).map(String::from));
    let part = prj.pages[pi].report.as_ref();
    let block = part.and_then(|r| prj.report_blocks.iter().find(|b| !r.block.is_empty() && b.name == r.block)).map(|b| (b.per_group, b.auto));
    let graphic_cols = openecraft_core::report_blocks::graphic_columns(kind).iter().map(|c| c.to_string()).collect();
    Some(ReportInfo {
        cols,
        groups,
        tree: table.tree_column.is_some(),
        graphic: openecraft_core::report_blocks::has_graphic(kind),
        default_graphic: openecraft_core::report_blocks::page_default_graphic(prj, pi),
        graphic_cols,
        terminals: kind == openecraft_core::model::ReportKind::TerminalDiagram.into(),
        example,
        block,
    })
}

/// The comma separated entries of a groups pattern.
pub fn entries(pattern: &str) -> Vec<String> {
    pattern.split([',', ';']).map(str::trim).filter(|g| !g.is_empty()).map(String::from).collect()
}

/// The options of the report page `pg`.
/// The page gets a report part only when an option changes (looking at them is no change).
pub fn report_page_options(ui: &mut egui::Ui, pg: &mut Page, info: &ReportInfo) -> Option<ReportAction> {
    let mut edited = pg.report.clone().unwrap_or_default();
    let action = options(ui, &mut edited, info);
    store(&mut pg.report, edited);
    action
}

/// The report part `edited` back into the page: a page without one gets it only when it
/// differs from the default.
pub fn store(report: &mut Option<ReportPart>, edited: ReportPart) {
    if report.as_ref() != Some(&edited) && (report.is_some() || edited != ReportPart::default()) {
        *report = Some(edited);
    }
}

pub fn options(ui: &mut egui::Ui, part: &mut ReportPart, info: &ReportInfo) -> Option<ReportAction> {
    let mut action = None;
    if part.frozen.is_some() {
        ui.weak(tr("Fixed page output from another project"));
        return None;
    }
    ui.separator();
    ui.label(RichText::new(tr("Report page")).strong());
    // The form first: it decides which columns can be chosen.
    if info.graphic {
        ui.horizontal(|ui| {
            ui.label(tr("Form"));
            let text = |g: Option<bool>| match g {
                None => tr("As the report form says"),
                Some(true) => tr("Graphic"),
                Some(false) => tr("Table"),
            };
            egui::ComboBox::from_id_salt("rpgraphic").selected_text(text(part.view.graphic)).show_ui(ui, |ui| {
                for g in [None, Some(true), Some(false)] {
                    ui.selectable_value(&mut part.view.graphic, g, text(g));
                }
            });
        });
    }
    // Groups: the boards, strips … of the first column.
    if part.group.is_none() && !info.groups.is_empty() {
        ui.label(tr("Groups shown (none ticked: all)"));
        let mut chosen = entries(&part.groups);
        egui::ScrollArea::vertical().id_salt("rpgroups").max_height(120.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for g in &info.groups {
                    let mut on = chosen.contains(g);
                    if ui.checkbox(&mut on, if g.is_empty() { tr("(none)").to_string() } else { g.clone() }).changed() {
                        if on {
                            chosen.push(g.clone());
                        } else {
                            chosen.retain(|c| c != g);
                        }
                    }
                }
            });
        });
        let wanted = chosen.join(", ");
        let ticked = entries(&wanted) != entries(&part.groups);
        if ticked {
            part.groups = wanted;
        }
        let typed = ui
            .horizontal(|ui| {
                ui.label(tr("Groups"));
                let r = ui.add(egui::TextEdit::singleline(&mut part.groups).hint_text(tr("all, or e.g. -X*, -W1")).desired_width(240.0));
                r.lost_focus()
            })
            .inner;
        // On a page of a report block the groups are the block's: all its pages show them.
        if !part.block.is_empty() && info.block.is_some() && (ticked || typed) {
            action = Some(ReportAction::Groups(part.groups.clone()));
        }
    }
    let view: &mut ReportView = &mut part.view;
    // Columns: of the table, or those the graphic can leave out.
    let graphic = info.graphic && view.graphic.unwrap_or(info.default_graphic);
    if graphic {
        ui.checkbox(&mut view.colors, tr("Conductors in the colours of IEC 60445")).on_hover_text(tr("L1 brown, L2 black, L3 grey, N blue, PE green and yellow; without, everything black as printed (the conductor is written at every terminal)"));
    }
    if info.terminals {
        let mut direct = !view.potential;
        if ui.checkbox(&mut direct, tr("Only the devices wired directly (with cable and core)")).on_hover_text(tr("Each side names only what a wire connects to the terminal there (device and connection point, cable and core) instead of every device of its potential")).changed() {
            view.potential = !direct;
        }
        if graphic {
            let mut numbers = !view.hide_jumper_numbers;
            if ui.checkbox(&mut numbers, tr("Jumper numbers")).changed() {
                view.hide_jumper_numbers = !numbers;
            }
        }
    }
    let offered: Vec<&(String, String)> = info.cols.iter().filter(|(key, _)| !graphic || info.graphic_cols.contains(key)).collect();
    ui.collapsing(tr("Columns"), |ui| {
        if offered.is_empty() {
            ui.weak(tr("The graphic shows every column; choose the table to hide columns"));
        }
        ui.horizontal_wrapped(|ui| {
            for (key, text) in offered {
                let mut on = !view.hidden.contains(key);
                if ui.checkbox(&mut on, text).changed() {
                    if on {
                        view.hidden.retain(|h| h != key);
                    } else {
                        view.hidden.push(key.clone());
                    }
                }
            }
        });
    });
    if let Some(example) = &info.example {
        ui.horizontal(|ui| {
            ui.label(tr("Tags shown as"));
            let current = view.tag_parts.unwrap_or_default();
            let preset = TagParts::PRESETS.iter().find(|(_, t)| *t == current).map(|(n, _)| tr(n).to_string());
            let shown = format!("{}  ({})", preset.unwrap_or_else(|| tr("Custom").to_string()), current.apply(example));
            egui::ComboBox::from_id_salt("rptags").selected_text(shown).show_ui(ui, |ui| {
                for (name, t) in TagParts::PRESETS {
                    if ui.selectable_label(current == t, format!("{}  ({})", tr(name), t.apply(example))).clicked() {
                        view.tag_parts = if t.is_all() { None } else { Some(t) };
                    }
                }
            });
        });
    }
    if info.tree {
        ui.checkbox(&mut view.tree, tr("As a tree: every device below the one it is fed from"));
    }
    if part.block.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Continue on following pages")).on_hover_text(tr("Pages are added after this one for the rows that do not fit, and removed again when the rows shrink")).clicked() {
                action = Some(ReportAction::Continue(false));
            }
            if !info.groups.is_empty() && ui.button(tr("Every group on pages of its own")).clicked() {
                action = Some(ReportAction::Continue(true));
            }
        });
    } else if let Some((mut per_group, mut auto)) = info.block {
        ui.weak(tr_fmt!("Page of the report block {}", part.block));
        let before = (per_group, auto);
        ui.checkbox(&mut per_group, tr("Every group on pages of its own"));
        ui.checkbox(&mut auto, tr("Follows the project: pages added and removed with the rows"));
        if (per_group, auto) != before {
            action = Some(ReportAction::Block { per_group, auto });
        }
    }
    action
}

/// The switch of device `tag` for the distribution board overview: shown as its part
/// says, always or never. Gives the value picked (empty: automatic).
pub fn board_overview_row(ui: &mut egui::Ui, prj: &Project, tag: &str) -> Option<String> {
    ui.horizontal(|ui| {
        ui.label(tr("Distribution board overview"));
        board_overview_field(ui, prj, tag)
    })
    .inner
}

/// Only the combo box of [`board_overview_row`], for aligned two-column grids.
pub fn board_overview_field(ui: &mut egui::Ui, prj: &Project, tag: &str) -> Option<String> {
    use openecraft_core::properties::{self, Object};
    let obj = Object::Device(tag.to_string());
    let current = properties::stored(prj, &obj, "device.board_overview").as_deref().unwrap_or("").to_string();
    let text = |v: &str| match v {
        "Show" => tr("Show"),
        "Hide" => tr("Hide"),
        _ => tr("Automatic"),
    };
    let mut chosen = current.clone();
    egui::ComboBox::from_id_salt("devboard").selected_text(text(&chosen)).show_ui(ui, |ui| {
        for v in ["", "Show", "Hide"] {
            ui.selectable_value(&mut chosen, v.to_string(), text(v));
        }
    })
    .response
    .on_hover_text(tr("Automatic: as the part says – its tech data \"Distribution board overview: Show\" or \"Hide\", else its functions (protective, residual current, surge protective and arc fault detection devices, switches on the mains of a board)"));
    (chosen != current).then_some(chosen)
}

/// After the page properties of report page `pi`: `action` makes it continue on
/// following pages, switches every group onto pages of its own or back, or stops the
/// block following the project. The settings of the page stay its own.
/// Fails (with the message to show) e.g. for a locked page of the block.
pub fn follow_page(prj: &mut Project, an: &Analysis, pi: usize, action: ReportAction) -> Result<(), String> {
    let block = prj.pages.get(pi).and_then(|p| p.report.as_ref()).map(|r| r.block.clone()).unwrap_or_default();
    match action {
        ReportAction::Continue(per_group) => {
            openecraft_core::report_blocks::continue_page(prj, an, pi, per_group)?;
        }
        ReportAction::Block { per_group, auto } => {
            if let Some(i) = prj.report_blocks.iter().position(|b| b.name == block) {
                prj.report_blocks[i].per_group = per_group;
                prj.report_blocks[i].auto = auto;
                openecraft_core::report_blocks::generate(prj, an, i)?;
            }
        }
        ReportAction::Groups(groups) => {
            openecraft_core::report_blocks::set_groups(prj, an, &block, &groups)?;
        }
    }
    Ok(())
}
