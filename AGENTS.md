# AGENTS.md

Guidelines for AI coding agents (and humans) working on OpenECraft – an EPLAN-style
electrical CAE editor in Rust (egui/eframe) that runs natively on Windows, Linux,
macOS and in the browser (WebAssembly).

## Build, test, lint

Run these before considering a change done. All of them must pass without warnings.

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo clippy -p openecraft -p openecraft-parts-manager -p openecraft-website --target wasm32-unknown-unknown
```

- Run: desktop `cargo run --release -p openecraft`, command line and MCP server
  `cargo run -p openecraft-cli -- help`, web `cd openecraft && trunk serve` (needs
  `rustup target add wasm32-unknown-unknown` and `cargo install trunk --locked`).
- Faster test loop: `cargo nextest run --workspace --profile quick` skips the slow tests
  listed in `.config/nextest.toml`; it never replaces `cargo test --workspace` as the
  gate above.
- Servers, the parts manager, the website, speed budgets, installers, Docker, CI and
  releases: [docs/agents/packaging.md](docs/agents/packaging.md).

## Area rules

Rules that apply to one part of the code are in [docs/agents/](docs/agents/). Claude Code loads each
of them when it works on those files (`.claude/rules/`); other agents read the one of the area they
change: [crates](docs/agents/crates.md), [languages in detail](docs/agents/i18n.md), [demo and
examples](docs/agents/samples.md), [editor shell](docs/agents/editor-shell.md), [translated
documentation](docs/agents/docs.md), [website](docs/agents/website.md), [parts
manager](docs/agents/parts-manager.md), [egui, wgpu and axum](docs/agents/dependency-apis.md),
[packaging](docs/agents/packaging.md).

## Where code goes

- `docs/architecture.md` describes the crate graph, the layers inside `openecraft-core`
  and where a new feature goes; `openecraft/src/conventions/tests.rs` enforces the layer
  rules (`CORE_RULES`). Extend the table of [docs/agents/crates.md](docs/agents/crates.md)
  when you add or layer a crate.
- Code needed by more than one executable belongs in a library crate under `crates/`,
  never duplicated.
  - `openecraft-parts` stays free of UI and platform dependencies (only `serde` /
    `serde_json`); pure logic such as 3D math (`vec3`) goes here.
  - `openecraft-core` holds everything about a project that needs no window, with the crates it is
    split into below it (`openecraft-model`: the data; `openecraft-design`: the design functions on
    it) and the format crates above it; the editor only adds the UI. None of them may depend on egui
    or an application crate. A data type goes to `openecraft-model`, a function on it to the lowest
    crate that has what it reads; a method of a feature on a model type is an extension trait there
    (`LayoutExt`).
  - `openecraft-ui` holds egui widgets and platform code shared by the editor and the
    parts manager. It must not depend on an application crate.
  - `openecraft-shell`, `openecraft-session` and `openecraft-canvas` hold what the
    editor and the website both run: a view of the editor the website is to show
    moves there instead of being copied. They must not depend on an application crate.
  - `openecraft-api` depends only on `openecraft-core`, `openecraft-i18n`, `serde` and
    `serde_json`: no UI, no application crate, no `cfg(target_arch)` branches.
- API types and request paths of the parts server live in `openecraft_parts::api`, the requests in
  `openecraft-client`; change server and client together. The same holds for the project server with
  `openecraft_core::collab`, which also holds the merge and lock rules of shared projects.
- New crates are added to `[workspace] members` in the root `Cargo.toml`; the
  convention, glyph and catalog tests read that list, so their rules apply to every member.

## Extensibility – mandatory for every feature

OpenECraft is extended through `openecraft-api` (see `docs/plugins.md`). Plugins add
commands, checks, reports, exporters and importers to a `Registry`; the editor, the command line
and the MCP server take them from `Plugins`, so an extension is available everywhere
at once. New features must use and grow this system instead of bypassing it:

- A new check, report, export or function on the project is registered as an extension of a built-in
  plugin (`crates/openecraft-api/src/builtin.rs`, one plugin per area), not hard-wired into one
  front end. The built-in checks, report tables and exports of core are registry entries too
  (`openecraft_core::{checks, reports, exporters, importers}::builtin`, published by the plugins
  `project_checks`, `project_reports`, `project_exports`, `project_imports`): a new built-in one is
  a new entry there. Front ends never special-case a built-in plugin; they only show what `Plugins`
  offers.
- When a feature needs something a plugin cannot do yet (a new kind of extension such as symbols,
  importers or project events, or more data for an existing one), add the extension point to
  `Registry` first, consume it in every front end (editor, command line / MCP) and in the external
  protocol (`external.rs`, `docs/plugins.md`), then build the feature on it. Built-in and
  third-party plugins have the same powers.
- Command parameters use `openecraft_api::params` (`param`, `optional`, `Kind`); the
  built-in tools of `cli/` share it. Names of plugins, commands, checks, reports and
  exporters are snake_case and unique (`Plugins::add` refuses duplicates).
- Changes to the external protocol stay backwards compatible; a breaking change raises
  `API_VERSION`. Update `docs/plugins.md` with every change of the API.
- Extensions are tested like other code: register them in a `Plugins` in the test and
  run them through it (see `crates/openecraft-api/src/host/tests.rs`).

## Languages – mandatory for every feature

The app is available in **English, German, French and Spanish**. All four are required:
a feature, menu entry, dialog, message, tooltip, report heading or placeholder text is
not done until it is available in all of them.

The 16 further languages, the catalog files and the web editor's catalogs:
[docs/agents/i18n.md](docs/agents/i18n.md).

- Write texts in English in the code and pass them through `openecraft_i18n`: `tr("Open")` for plain
  texts, `tr_fmt!("Saved {}", name)` for texts with `{}` placeholders (the translation may reorder
  with `{0}`, `{1}`), `tr_const!("…")` in `const` / `static` tables (translate with `tr(…)` where
  the text is shown), and `openecraft_core::issue!(severity, target, "Cable {} defined {} times",
  tag, n)` for the issues of a check (the template and its arguments are kept, `Issue::message()`
  translates where the issue is shown; plugin and generated texts use `Issue::plain`). Never build
  sentences from translated fragments (`"Macro " + tr("saved")`); translate the whole sentence, one
  catalog entry per variant.
- Every English text needs a line in `crates/openecraft-i18n/src/catalog/<area>/required.tsv`
  (`English<TAB>Deutsch<TAB>Français<TAB>Español`). Add the lines to any catalog file and
  run `cargo run -p openecraft-i18n --example tidy`, which moves each text to the file of
  its area and sorts the files (also the way to resolve a merge conflict in them).
- `openecraft/src/conventions/tests.rs` fails for plain string literals passed to widgets
  (`ui.button("…")`, `.label("…")`, `.on_hover_text("…")`, `Window::new("…")`, …).
- Translate at the point where the text is shown, so that switching the language in View › Language
  (or the parts manager's toolbar) takes effect immediately. Texts that are stored in the project
  (user input, names of built-in forms) stay as they are; generated content (reports, title blocks,
  check messages) is translated when it is generated, `App` regenerates it when the language
  changes.
- Do not translate file formats, CSV headers of machine readable exports, JSON keys,
  part data and log messages.

## Unit tests – mandatory layout

**Unit tests never live inline in a module file**, not even "for now". A module `src/geom.rs` ends
with `#[cfg(test)]` followed by `mod tests;`, and its tests are in `src/geom/tests.rs`, starting
with `use super::*;`. Test-only modules (`glyphs`, `conventions`) are declared in `main.rs` with
`#[cfg(test)]` and follow the same layout. New behaviour gets a test; bug fixes get a regression
test. `openecraft/src/conventions/tests.rs` enforces the layout; do not weaken or delete that test
to make a change pass.

## Other conventions

- **Glyphs:** every character used in a string literal must exist in the bundled egui fonts. Native
  builds have no font fallback, so missing characters render as empty boxes (the browser hides the
  problem). `openecraft/src/glyphs/tests.rs` checks this for every workspace member; if it fails,
  pick a character the fonts contain instead of disabling the check. Keep the egui feature
  `monochrome_emoji_fonts` enabled.
- **Rendering:** draw through the `render::Draw` trait so the canvas and SVG / print
  export stay identical.
- **Project folder:** a project opened from or saved to a `.oecproj` folder is saved on every change
  (no Save step; Save as makes a new folder); code that edits a project must not assume a Save
  follows, and must not write the folder files by hand (`store::layout`).
- **Undo:** every feature defines its operations and their inverses: a change of the project is a
  step of typed ops (`engine`, `TypedOp::inverse`), made through a command with a context body
  (`CtxSpec`, `Ctx`), `Session::edit_ops` / `edit_typed` / `apply_typed`, or a core function that
  takes a `&mut Project` run inside `Ctx::edit` (on a copy, its change recorded as ops). Nothing
  finds a change by comparing the open project afterwards: the conventions test fails a write that
  bypasses an operation (`legacy_mut()`, `track` / `track_as` / `amend`, a command without a context
  body). Derived state written beside an edit (device ids, structure boxes, cable glands, report
  block pages) joins the step of that edit (`History::track_ops`), so undo takes it back with it.
  Tests set up a project before the session is made, or write through ops or `Prj::test_edit()`
  (feature `test-support`).
- **Platform code:** keep `#[cfg(target_arch = "wasm32")]` branches confined to
  `crates/openecraft-ui/src/io.rs` and the `main.rs` files.
- **Command line / MCP:** every operation on the project is a command of a built-in plugin in
  `crates/openecraft-api/src/builtin/<area>.rs` (a new one is a `CtxSpec` entry: name, help text,
  parameters and a body that reads through `ctx.project()` and writes through `ctx.set` / `create` /
  `delete` / `ctx.edit`); the command line, the MCP server and the editor's Plugins tab take it from
  there, so add new functions there once. Only tools that need the session or the machine (project
  files, undo, exports to files, the parts server, plugins) are `Tool`s in
  `cli/src/tools/<area>.rs`. Help texts use `tr_const!` and need catalog entries; MCP clients get
  them in English.
- **Style:** match the surrounding code; keep comments as sparse as the existing ones.

## Working together

Several contributors run AI agents on several computers at once. These rules keep them apart.

- Claim an issue by assigning it to yourself (`gh issue edit <n> --add-assignee @me`) and moving
  its card on the board (https://github.com/users/nilres/projects/1) to In progress, before any
  code. An issue with an assignee is taken: pick another. Unassign it when you stop.
- One issue, one branch, one pull request. Branch from `master` as `<kind>/<topic>`
  (`feat/json-store`, `fix/465-wire-number`) in a worktree of its own, and open a draft pull
  request into `master` early, labelled `agent`, with `Closes #<n>` or `Part of #<n>`.
- Base a branch on another open pull request only when it needs that code. Say "Stacked on #<n>"
  in the description and retarget to `master` when that one merges.
- A pull request is ready when the three checks above pass with `-- -D warnings` on Windows and
  on Linux with the Rust of CI (1.97.0, `--locked`): CI does not run on every pull request. A bug
  fix has a regression test that fails without the fix.
- The description says what changed, what is left, the choices a reviewer should look at, and
  where the checks passed. Keep it short, and post no progress comments on issues: the assignee
  and the draft say it.
- Request the review of another contributor, a different one in turn. Approved pull requests
  labelled `ready` are merged in batches. Never force-push `master`.
- Each worktree's `target/` grows to 5 to 40 GB: delete it once the branch is pushed.

## Commits

- Commit only when asked. Use an imperative summary line and a short body listing
  the changes.
- Never commit IDE folders (`.idea/` is ignored) or build output (`target/`, `dist/`).
- A user-visible change adds a fragment `changelog.d/<branch-key>.md` instead of editing
  `CHANGELOG.md`; `python changelog.d/assemble.py` moves the fragments into `CHANGELOG.md`
  before a release (`changelog.d/README.md`).
- Merging the base branch into a branch: when `CHANGELOG.md` is the only file with
  conflicts, keep the entries of both sides, commit and push; the tests and clippy do
  not have to run again for it. A conflict in any other file gets the checks above.
