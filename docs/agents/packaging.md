# Building, running and packaging

Commands beyond the three checks of `AGENTS.md`: the programs, the web pages, the benchmarks,
the installers, the Docker images, CI and releases.

- Speed budgets: `cargo bench -p openecraft-analysis --bench speed` measures open, edit + analysis
  refresh, drawing and switching a page and the full checks on the generated 1,000-page project and exits
  with an error over a limit (`-- all` or `-- 5000` adds the 5,000-page one, minutes and several
  GB of memory); CI's job `bench` runs the 1,000-page one, `bench.yml` both nightly and on the
  label `bench-5000` (`docs/architecture.md`, "Benchmarks")
- Frame budgets: `cargo bench -p openecraft-canvas --bench frame` measures a frame of the page editor
  (`Editor::ui` and egui's tessellation; pan, zoom, drag and two scales) on a page of the 1,000-page
  project and exits with an error over a limit (`-- 5000`, `-- big`: the page of 100,000 entities,
  `-- all`); CI's job `bench` runs the 1,000-page one, `bench.yml` all three nightly
- `cargo bench -p openecraft-analysis --bench reads` times every built-in check and report that still reads
  everything on the 2,000-page project: the lines of `openecraft/src/conventions/reads_everything.txt`,
  slowest first
- `cargo bench -p openecraft-core --bench storage -- 500 2000 5000` measures the project files on disk
  (today's split format, the line format, kind blocks) saved, opened and committed to git; no limits,
  not run by CI, over an hour at all three sizes (`docs/architecture/storage.md`)
- Desktop: `cargo run --release -p openecraft`
- Parts server: `cargo run -p openecraft-parts-server -- --token <secret>` (http://127.0.0.1:8090)
- Project server: `cargo run -p openecraft-project-server -- --token <secret>` (http://127.0.0.1:8091;
  `--web` serves its web page: projects read only, administration)
- Both servers also take `--config <file.toml>` with the settings of their options
  (`parts-server/parts-server.example.toml`, `project-server/project-server.example.toml`);
  a new option gets a key in the server's `settings.rs` `File` too
- Parts manager: `cargo run -p openecraft-parts-manager`; web: `cd parts-manager && trunk serve` (http://127.0.0.1:8082)
- Command line / MCP server: `cargo run -p openecraft-cli -- help`, `cargo run -p openecraft-cli -- mcp`
- Web: `cd openecraft && trunk serve` (dev server on http://127.0.0.1:8080), `cd openecraft && trunk build --release`
  (a release build of a page – editor, parts manager, website – uses the cargo profile
  `web`, optimised for size: `data-cargo-profile-release` in its `index.html`; the
  desktop builds keep `release`, optimised for speed)
- Website: `cd website && trunk serve --release` (http://127.0.0.1:8084), `cd website && trunk build --release`
  (`docs/website.md`); `cargo run -p openecraft-website` shows its demos in a window
- Windows installer: `powershell -ExecutionPolicy Bypass -File installer/windows/build.ps1`
  (Inno Setup 6, script `installer/windows/openecraft.iss`, output `target/installer/`);
  installer texts are in all four languages too (`[CustomMessages]`)
- Linux packages: `bash installer/linux/build.sh [tar.gz] [deb] [rpm] [appimage] [flatpak] [snap]`
  (desktop entries, MIME types and AppStream metainfo in `installer/linux/`, translated
  into all four languages; a new version needs a `<release>` in the metainfo)
- macOS disk image: `bash installer/macos/build.sh` (universal app bundles, output
  `target/installer/`)
- MCP bundle and registry entry: `python installer/mcp/build.py bundle` (the MCP
  server of the build machine as `target/installer/OpenECraft-MCP-<version>-<platform>.mcpb`,
  manifest `installer/mcp/manifest.json`); a published release enters its bundles in
  the official MCP Registry (`installer/mcp/server.json`, `.github/workflows/mcp-registry.yml`,
  `docs/releasing.md`); `.github/workflows/mcp-bundles.yml` builds the three bundles
  alone, started by hand
- Docker images of the servers and the web editor: `docker build -f
  installer/docker/Dockerfile --target parts-server|project-server|editor-web|website .`
  (the servers' settings in `installer/docker/*.toml`, the nginx sites of the editor and
  the website in `installer/docker/editor-web.conf` and `website.conf`; CI pushes them
  to ghcr.io on master and for release tags; `.github/workflows/docker-parts-server.yml`,
  `docker-project-server.yml`, `docker-web.yml` and `docker-website.yml` rebuild one
  image alone, started by hand: they only name their image and call `docker-image.yml`,
  and every image has a check script `installer/docker/check-*.sh` that CI runs too)
- The installer scripts and `trunk build --release` need cargo-about for the third-party
  licenses (`cargo install cargo-about@0.9.3 --locked --features cli`, configuration
  `installer/about.toml`); the installer scripts take the version from
  `[workspace.package]` of the root `Cargo.toml`, which every crate inherits
  (`version.workspace = true`)
- CI (`.github/workflows/ci.yml`) compiles the programs once per platform and the web
  pages once; the packages and the images take those builds (`OPENECRAFT_BIN_DIR` of
  the installer scripts) while the tests run beside them (`docs/releasing.md#jobs`)
- Releases: a tag `v<version>` builds a draft GitHub release (`docs/releasing.md`);
  user-visible changes reach `CHANGELOG.md` through `changelog.d` fragments (`AGENTS.md`, "Commits")
- The web target needs `rustup target add wasm32-unknown-unknown` and `cargo install trunk --locked`.
- **eframe features:** default features are disabled in both app manifests; when changing
  the feature list keep `clipboard` (desktop copy/paste), `persistence`,
  `default_fonts` and `glow`.
