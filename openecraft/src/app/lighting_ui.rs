//! The lighting area in the window: its panes take the session and the state of the area
//! (`openecraft_panes::app::lighting_ui`); `dock_ui.rs` shows them, `commands_ui.rs` runs
//! the commands of its ribbon tab.

pub(crate) use openecraft_panes::app::lighting_ui::*;

impl super::App {
    /// Does what the pane of the year or the menu of the weather asked of the window.
    pub(super) fn lighting_year_asked(&mut self, ctx: &egui::Context, ask: YearAsk) {
        match ask {
            YearAsk::Nothing => {}
            YearAsk::WeatherFile => self.io.open(ctx, crate::io::Purpose::Weather),
            YearAsk::Show => self.show_pane(crate::dock::Pane::LightingView),
            YearAsk::Failed(e) => self.notify_error(ctx, e),
        }
    }

    /// The weather file `name` with its `text` becomes the year of weather of the plot.
    pub(super) fn weather_file_loaded(&mut self, ctx: &egui::Context, name: &str, text: &str) {
        match weather_loaded(&mut self.session, &self.plugins, crate::io::short_name(name), text) {
            Ok(text) => self.notify(ctx, text),
            Err(e) => self.notify_error(ctx, e),
        }
    }
}
