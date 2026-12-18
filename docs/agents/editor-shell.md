# Editor shell

- **Editor shell:** every function of the editor is a command of
  `crates/openecraft-shell/src/commands.rs` with a place in the ribbon, the backstage or View › Panes
  (`crates/openecraft-shell/src/ribbon.rs`); a tool is a pane (`ToolPane` in `crates/openecraft-shell/src/dock.rs`)
  shown by a command. The tests of both modules fail for a command without a place
  or a pane without a command. Icons are vector paths in `openecraft_ui::icons`
  (no new glyphs); state colours, the tones of the surfaces
  and the density come from `crates/openecraft-ui/src/style.rs`, cards, chips, segmented tabs and table headers from
  `openecraft_ui::ui_kit`.
- The editor's panes, dialogs and tools keep their state, drawing and helpers in
  `openecraft-panes` (`app::<pane>`); the editor's `app/<pane>.rs` holds only the
  `impl App` items that join them to the window (roadmap 2.46 turns these into
  functions of the panes).
