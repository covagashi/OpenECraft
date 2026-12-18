# APIs of egui, wgpu, winit and axum

- **Dependency APIs:** before writing or changing code that calls `egui`, `eframe`,
  `egui_tiles`, `wgpu`, `winit` or `axum`, look the API up at the version pinned in
  `Cargo.lock` (docs.rs, or a docs server such as `docs-mcp` when your agent has one)
  instead of relying on memory: these crates change their APIs between releases.
  `docs-mcp` finds items by the path where they are defined (`egui::ui::Ui`, not
  `egui::Ui`) and its signatures drop `mut` and closure arguments: check receivers,
  `&mut` parameters and closure types in the crate's source under `~/.cargo/registry`.
