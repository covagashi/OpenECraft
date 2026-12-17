use openecraft_i18n::tr_fmt;
use super::App;
use crate::io;
use openecraft_core::report_blocks::{self};
pub(crate) use openecraft_panes::app::report_blocks_ui::*;

impl App {
    /// Generates the pages of block `i` from the analysis of the project as it is now.
    pub(super) fn generate_report_block(&mut self, i: usize) -> Result<String, String> {
        let Some(name) = self.session.prj.report_blocks.get(i).map(|b| b.name.clone()) else { return Err(tr_fmt!("No report block {}", i + 1)) };
        // Typing in the block settings still open is a step of its own, not part of the generation.
        if self.session.has_open_ops() {
            self.session.commit(true);
        }
        self.session.analysis_now(&self.plugins);
        // The analysis is only read; it is moved out while the session commits.
        let analysis = std::mem::take(&mut self.session.analysis);
        let result = generate_block(&mut self.session, &analysis, i, &name);
        self.session.analysis = analysis;
        result.map(|n| tr_fmt!("Report block {}: {} pages generated", name, n))
    }

    /// Generates the pages of the report blocks at and below `level` from the analysis of the project as it is now.
    pub(super) fn generate_report_level(&mut self, level: &LevelBlocks) -> Result<String, String> {
        if self.session.has_open_ops() {
            self.session.commit(true);
        }
        self.session.analysis_now(&self.plugins);
        let analysis = std::mem::take(&mut self.session.analysis);
        let result = generate_level(&mut self.session, &analysis, level);
        self.session.analysis = analysis;
        self.session.page = self.session.page.min(self.session.prj.pages.len() - 1);
        result.map(|done| level_notice(&level.designation, &done))
    }

    pub(super) fn generate_report_blocks(&mut self, ctx: &egui::Context) {
        if self.session.has_open_ops() {
            self.session.commit(true);
        }
        self.session.analysis_now(&self.plugins);
        match generate_all(&mut self.session) {
            Ok(n) => self.notify(ctx, tr_fmt!("Report blocks updated: {} pages", n)),
            Err(e) => self.notify_error(ctx, e),
        }
        self.session.page = self.session.page.min(self.session.prj.pages.len() - 1);
    }

    /// Writes the chosen report pages into the loaded project file.
    pub(super) fn output_reports(&mut self, ctx: &egui::Context, loaded: &io::Loaded) {
        let pages = self.report_blocks_ui.pending_output.take().unwrap_or_else(|| report_blocks::report_pages(&self.session.prj, None));
        self.session.analysis_now(&self.plugins);
        let result = report_blocks::output_to_file(&self.session.prj, &self.session.analysis, &pages, &loaded.text())
            .and_then(|(json, n)| self.io.save_to(&loaded.name, &json).map(|_| n));
        match result {
            Ok(n) => self.notify(ctx, tr_fmt!("{} report pages output to {}", n, io::short_name(&loaded.name))),
            Err(e) => self.notify_error(ctx, tr_fmt!("Output failed: {}", e)),
        }
    }
}

#[cfg(test)]
mod tests;
