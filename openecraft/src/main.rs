//! OpenECraft – an open source electrical CAE editor (schematics, device tags,
//! cross references, reports) inspired by EPLAN Electric P8.
//!
//! Runs natively on Windows, Linux and macOS and in the browser (WebAssembly).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

mod app;
#[cfg(test)]
mod conventions;
#[cfg(test)]
mod glyphs;

use openecraft_canvas::{editor, handles, jobs, panel_ui};
use openecraft_session::session;
use openecraft_panes::{io, mounting_ui, wiring_ui, parts_ui, insert_center, plugin_commands, frame_stats, recent, stored, vault, assistant, updater, autosave, browser_projects, shutdown};
use openecraft_remote::{remote, startup, server_save};
use openecraft_shell::{commands, dock, gestures, monitors, page_views, pane_windows, projects, ribbon, shortcuts, style, workspaces};

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    io::install_computer();
    io::install_ids();
    io::install_settings();
    // `--system-title-bar` keeps the title bar of the system from the start and turns its
    // setting on: for graphics drivers that draw the window shifted without it (#339).
    let system_title_bar = std::env::args().any(|a| a == "--system-title-bar");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OpenECraft")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([800.0, 500.0])
            // The quick access row is the title bar (`app/window_frame_ui.rs`).
            .with_decorations(!openecraft_ui::io::OWN_TITLE_BAR || system_title_bar)
            .with_icon(icon()),
        ..Default::default()
    };
    // `--wiring` opens the wiring assistant (touch screens in the workshop), another
    // argument is a project file to open (file association of the installer) or a share
    // link (`…#project=…`, `openecraft_core::share`).
    let wiring = std::env::args().any(|a| a == "--wiring");
    let argument = std::env::args().skip(1).find(|a| !a.starts_with("--"));
    let shared = argument.as_deref().and_then(openecraft_core::share::code_of).map(String::from);
    // Kept absolute: the next start may run in another folder (Reopen last project).
    let file = argument.filter(|_| shared.is_none()).map(|f| std::path::absolute(&f).map_or(f, |p| p.display().to_string()));
    // A server project of a link (`#server=…&open=…`) is opened by the web editor only.
    eframe::run_native(
        "OpenECraft",
        options,
        Box::new(move |cc| {
            app::App::write_caches_beside(&cc.egui_ctx);
            Ok(Box::new(app::App::new(cc).link(&cc.egui_ctx, None).start(wiring, system_title_bar, file).open_shared(&cc.egui_ctx, shared.as_deref()).open_workspace_of_command_line(&cc.egui_ctx)))
        }),
    )
}

/// Window and taskbar icon (`assets/icon.png`, generated with `installer/icon.py`).
#[cfg(not(target_arch = "wasm32"))]
fn icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../../assets/icon.png")).expect("bundled icon").into_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    eframe::WebLogger::init(log::LevelFilter::Info).ok();
    io::install_computer();
    io::install_ids();
    io::install_settings();
    openecraft_ui::io::send_site_cookies();
    // The language chosen before (as `App` stores it), otherwise the one of the browser.
    let stored = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(openecraft_ui::language::STORAGE_KEY).ok().flatten())
        .and_then(|code| openecraft_i18n::Lang::from_code(code.trim_matches('"')));
    let browser = || web_sys::window().and_then(|w| w.navigator().language()).and_then(|code| openecraft_i18n::Lang::from_code(&code));
    if let Some(lang) = stored.or_else(browser) {
        openecraft_i18n::set_lang(lang);
    }
    // The worker of the page (`worker.js`) has no window: it only searches routings and
    // runs jobs (`run_job`).
    let Some(window) = web_sys::window() else { return };
    // `…/#wiring` opens the wiring assistant (tablets in the workshop), `…/#project=…`
    // the project of a share link, `…/#server=…&open=…` a project of a project server
    // (`openecraft_core::share`); a server project wins over a share code beside it.
    let hash = window.location().hash().unwrap_or_default();
    let wiring = hash.split(['#', '&']).any(|part| part == "wiring");
    let origin = window.location().origin().unwrap_or_default();
    let linked = openecraft_core::share::server_project_of(&hash)
        .map(|(server, name)| openecraft_core::share::server_address(&server, &origin).map(|url| startup::ServerProject { url, name }));
    let shared = openecraft_core::share::code_of(&hash).map(String::from).filter(|_| !matches!(linked, Some(Ok(_))));
    wasm_bindgen_futures::spawn_local(async move {
        let document = window.document().expect("no document");
        let canvas = document
            .get_element_by_id("openecraft_canvas")
            .expect("canvas missing")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("not a canvas");
        // The texts of the language before anything is shown or generated in it.
        openecraft_ui::io::fetch_language(openecraft_i18n::chosen_lang()).await;
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    app::App::write_caches_beside(&cc.egui_ctx);
                    Ok(Box::new(app::App::new(cc).link(&cc.egui_ctx, linked).start(wiring, false, None).open_shared(&cc.egui_ctx, shared.as_deref()).open_workspace_of_command_line(&cc.egui_ctx)))
                }),
            )
            .await;
        if let Some(loading) = document.get_element_by_id("loading") {
            match result {
                Ok(()) => loading.remove(),
                Err(e) => {
                    loading.set_inner_html("<p>OpenECraft failed to start. See the browser console for details.</p>");
                    panic!("Failed to start eframe: {e:?}");
                }
            }
        }
    });
}

/// The 3D routing of a project in a language (`openecraft_session::session::search_routing`):
/// called in the worker of the page (`worker.js`), a second instance of this module.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn search_routing(project: &str, lang: &str, prebuilt: &str) -> Result<String, wasm_bindgen::JsValue> {
    openecraft_session::session::search_routing(project, lang, prebuilt).map_err(|e| wasm_bindgen::JsValue::from_str(&e))
}

/// Runs a job of a named kind (`openecraft_session::worker::KINDS`: the checks of the
/// project) on its input: called in the worker of the page (`worker.js`).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn run_job(kind: &str, input: &str) -> Result<String, wasm_bindgen::JsValue> {
    openecraft_session::worker::run(kind, input).map_err(|e| wasm_bindgen::JsValue::from_str(&e))
}

/// Whether this instance has the texts of a language (`worker.js` fetches the
/// catalog of one it lacks: `i18n/<code>.tsv`).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn language_loaded(lang: &str) -> bool {
    openecraft_i18n::Lang::from_code(lang).is_none_or(openecraft_i18n::loaded)
}

/// Hands this instance the catalog of a language (`worker.js`).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn install_language(lang: &str, catalog: String) {
    if let Some(lang) = openecraft_i18n::Lang::from_code(lang) {
        openecraft_i18n::install(lang, catalog);
    }
}
