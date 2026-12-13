# Releasing

How a version of OpenECraft is released. A tag `v<version>` starts
`.github/workflows/release.yml`: it checks the version, builds every package with the
jobs of `ci.yml` ([jobs](#jobs)) and creates a draft GitHub release with them.

## Steps

1. Set the version in `[workspace.package]` of the root `Cargo.toml` (all crates and
   installers take it from there) and run `cargo check` to update `Cargo.lock`.
2. Add `<release version="<version>" date="<yyyy-mm-dd>"/>` at the top of `<releases>`
   in `installer/linux/io.github.nilres.OpenECraft.metainfo.xml` (or correct its date).
3. Give the version's section in `CHANGELOG.md` the same date
   (`## [<version>] - <yyyy-mm-dd>`) and start a new `unreleased` section after the
   release.
4. Commit, then tag and push:

   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

5. When the workflow is done, check the draft under *Releases*: the files, their
   `SHA256SUMS` and the notes (the changelog section). Publish it.

The workflow refuses a tag that does not match the version, a version without a
`<release>` in the metainfo file, a changelog section without a date (`unreleased`)
and a metainfo date that differs from the changelog's. A tag with a suffix
(`v0.2.0-rc.1`) becomes a pre-release, and its Docker images do not get the tag
`latest`.

The notes of the release are the changelog section (one longer than GitHub's 125,000
characters is listed by the titles of its entries, with a link to the section in
`CHANGELOG.md`), followed by how to check the
downloads, the Docker images of the servers and, without the signing secrets (see
below), that the Windows setup is not signed and the macOS apps are not notarized.
For a public repository the workflow also
attests the build provenance of every file (`gh attestation verify <file> --repo
nilres/OpenECraft`); private repositories need GitHub Enterprise Cloud for that.

Publishing a release (not a pre-release) posts it in the `#announcements` channel of
the Discord server (`.github/workflows/discord.yml`, which also posts the new videos
of the YouTube channel); its webhook is the secret `DISCORD_WEBHOOK_URL` of the
repository, without it nothing is posted.

## Jobs

`ci.yml` compiles the release programs once per platform and the web pages once; the
packages and the Docker images are made from those builds, and the tests run beside
them. The release is drafted only when every job has passed.

| Job | Needs | Does |
| --- | --- | --- |
| `test` | | `cargo test` and `cargo clippy` on Windows, Linux and macOS (debug profile) |
| `build-windows` | | the programs with a static C runtime (`installer/windows/build.ps1 -Programs`), artifact `programs-windows` |
| `build-linux` | | the programs in Debian 12 (`installer/linux/build.sh programs`) and `THIRD-PARTY-LICENSES.html`, artifact `programs-linux` |
| `build-macos` | | the programs for Apple silicon and Intel (`installer/macos/build.sh programs`), artifact `programs-macos` |
| `web` | | clippy for WebAssembly, the web editor (also with relative addresses for the website's image, artifact `website-editor`), the parts manager and the website |
| `windows-installer` | `build-windows` | signs the programs, the setup and the MCP bundle of Windows |
| `linux-packages` | `build-linux` | tar.gz, deb, rpm, AppImage and the MCP bundle of Linux, in Debian 12 |
| `flatpak`, `snap` | `build-linux` | the Flatpak and the snap |
| `macos-dmg` | `build-macos` | the universal apps, signed and notarized, the disk image and the MCP bundle of macOS |
| `docker` | `build-linux`, `web` | the four images, checked, and pushed on master and for a release tag |

The build scripts take the programs built before with `OPENECRAFT_BIN_DIR=<dir>` (on
macOS `<dir>/<target>/release/`, as cargo writes them). The Docker images replace the
stages of `installer/docker/Dockerfile` that compile (`build`, `web-compressed`,
`website-build`) with a folder of these files (named build contexts, see the head of
the Dockerfile); built alone (`docker build`, the workflows `docker-*.yml`) they still
compile everything themselves.

## Pinned versions

Release builds are reproducible: cargo runs with `--locked` (`Cargo.lock` must be up to
date), and the versions of the tools are pinned. Raise them together:

| Tool | Where |
| --- | --- |
| Rust | `dtolnay/rust-toolchain@<version>` in `.github/workflows/ci.yml`; `ARG RUST_VERSION` in `installer/docker/Dockerfile` |
| cargo-about, trunk | `tool: cargo-about@…`, `trunk@…` in `ci.yml`; `cargo install cargo-about@…`, `trunk@…` in `installer/docker/Dockerfile`; the install hints of the installer scripts, `installer/web/` and the docs |
| appimagetool, AppImage runtime | versions and SHA-256 at `build_appimage` in `installer/linux/build.sh`; a new runtime needs `installer/linux/appimage/RUNTIME-LICENSES.txt` checked (its components and their versions) |

## Release files

| File | Built by |
| --- | --- |
| `OpenECraft-<version>-setup.exe` | `installer/windows/build.ps1` |
| `openecraft_<version>_amd64.deb`, `openecraft-<version>-1.x86_64.rpm`, `OpenECraft-<version>-x86_64.AppImage` (and its `.zsync`), `OpenECraft-<version>-linux-x86_64.tar.gz` | `installer/linux/build.sh` |
| `OpenECraft-<version>-x86_64.flatpak`, `openecraft_<version>_amd64.snap` | `installer/linux/build.sh flatpak snap` |
| `OpenECraft-<version>-macos.dmg` | `installer/macos/build.sh` |
| `OpenECraft-<version>-web.zip`, `OpenECraft-Parts-Manager-<version>-web.zip` | `trunk build --release` |
| `OpenECraft-MCP-<version>-windows-x86_64.mcpb`, `-linux-x86_64.mcpb`, `-macos-universal.mcpb`, `mcp-server.json` | `installer/mcp/build.py` ([MCP registry](#mcp-registry)) |
| `OpenECraft-KiCad-Symbols-<version>.zip`, `kicad-metadata.json` | `installer/kicad/build.py` ([KiCad packages](#kicad-packages)) |
| `THIRD-PARTY-LICENSES.html`, `SHA256SUMS`, `SHA256SUMS.txt` (the same list: launchers of other projects ask for that name) | the workflow |
| `ghcr.io/nilres/openecraft-parts-server:<version>`, `ghcr.io/nilres/openecraft-project-server:<version>`, `ghcr.io/nilres/openecraft-web:<version>`, `ghcr.io/nilres/openecraft-website:<version>` (also `<major>.<minor>` and `latest`) | `installer/docker/Dockerfile`, pushed by the job `docker` ([installation](installation.md)) |

The editor updates itself from the latest published release (no drafts, no
pre-releases): it needs `SHA256SUMS` and the file names above, so keep them when
changing the packages (`openecraft_client::update::Package`). AppImageUpdate and
similar tools do the same with the update information in the AppImage
(`gh-releases-zsync|<owner>|<repo>|latest|OpenECraft-*-x86_64.AppImage.zsync`, set by
`build_appimage`), so the AppImage keeps its name pattern and its `.zsync` file.

## MCP registry

The MCP server (`openecraft-cli mcp`) is released as MCP bundles, one per platform:
ZIP files with `manifest.json` (`installer/mcp/manifest.json` with the version, the
platform and the tools the program names), the program of the installer of that
platform and the licenses. `python installer/mcp/build.py bundle` builds the one of the
build machine into `target/installer/`. Clients tell the bundles apart by the platform
in the file name, so keep the names. `.github/workflows/mcp-bundles.yml`, started by
hand, builds only the three bundles as artifacts of its run (the Windows program not
code signed, the macOS one signed ad hoc), to try them before a release.

`mcp-server.json` of the release is the entry of the
[official MCP Registry](https://registry.modelcontextprotocol.io)
(`installer/mcp/server.json` with the version and, per bundle, its address in the
release and its SHA-256; description at most 100 characters). Publishing the release
starts `.github/workflows/mcp-registry.yml`, which enters it as
`io.github.nilres/openecraft` with `mcp-publisher`: the registry asks for the bundles,
which a draft does not show, and takes the workflow's GitHub token as proof of the
namespace, so no secret is needed. A version of the registry cannot be changed or
entered twice; pre-releases are not entered. After a failure start the workflow by hand
with the tag. The directories that do not read the official registry are listed in
[`installer/stores/README.md`](../installer/stores/README.md#mcp-registries).

## KiCad packages

The symbol library is released as a package of KiCad's Plugin and Content Manager, so
that KiCad users install it from KiCad (*Plugin and Content Manager › Libraries*): a
ZIP file with `metadata.json` (`installer/kicad/metadata.json` with the version), the
library `symbols/OpenECraft.kicad_sym` and `resources/icon.png`. The workflow builds
it from the library the website build writes (`symbols/kicad/OpenECraft.kicad_sym`,
[website](website.md#pages-the-build-writes)); by hand:

```bash
cd website && trunk build --release && cd ..
python installer/kicad/build.py package --library website/dist/symbols/kicad/OpenECraft.kicad_sym
```

`kicad-metadata.json` of the release is the entry of the package in KiCad's
repository of packages, with the address of the ZIP in the release, its SHA-256 and
sizes. KiCad does not take it automatically: once the release is public, add the
version to `packages/org.openecraft.symbols/metadata.json` of
[gitlab.com/kicad/addons/metadata](https://gitlab.com/kicad/addons/metadata) (the
first time the whole file and the icon) and open a merge request there.

## Licenses

OpenECraft is licensed under MIT (`LICENSE-MIT`) or Apache-2.0 (`LICENSE-APACHE`). The
installer scripts and the release build of the web pages (`installer/web/licenses.sh`,
run by trunk) generate `THIRD-PARTY-LICENSES.html` from the licenses of all libraries
in the programs with [cargo-about](https://github.com/EmbarkStudios/cargo-about)
(`cargo install cargo-about@0.9.3 --locked --features cli`; configuration
`installer/about.toml`, template `installer/about.hbs`), and ship it with both license
files and the license of the bundled Noto fonts (`OFL-NotoSans.txt`); the web ZIPs
have them next to `index.html`. The AppImage also has
`APPIMAGE-RUNTIME-LICENSES.txt` (`installer/linux/appimage/RUNTIME-LICENSES.txt`) for
the AppImage runtime it starts with.

cargo-about only knows the licenses a library declares. Files inside a library under
other terms need a notice in `installer/about.hbs` by hand: today the fonts of
`epaint_default_fonts` (Hack is under the Bitstream Vera License as well) and the note
on the MPL-2.0 library `acadrust` (used unmodified; a modified copy would need its
source published). Check the license files of a new library that bundles fonts, data
or C code.

A new dependency under a license that is not in `accepted` of `installer/about.toml`
stops the installer build. Add the license only if it allows distribution in closed
and open programs alike, like the ones listed. The package metadata (`project_license`
of the metainfo file, `license` of the snap, `License` of the RPM spec, the deb
`copyright` in `build.sh`) name the licenses of the programs as a whole; keep them in
step when a font or a library under another kind of license is added. The snap names
only licenses that snapd knows (`spdx/licenses.go` of snapd): `snap pack` refuses
`Ubuntu-font-1.0` and `Bitstream-Vera`, so those two are left out there.

## Code signing

Without the secrets below the packages are built unsigned: SmartScreen and Gatekeeper
then ask the user for confirmation on first start. Set them as repository secrets
(*Settings › Secrets and variables › Actions*) to sign in CI; pull requests from forks
never see them.

| Secret | Content |
| --- | --- |
| `WINDOWS_CERTIFICATE` | Code signing certificate as a `.pfx` file, base64 (`base64 -w0 cert.pfx`) |
| `WINDOWS_CERTIFICATE_PASSWORD` | Password of the `.pfx` file |
| `MACOS_CERTIFICATE` | *Developer ID Application* certificate with its key as a `.p12` file, base64 |
| `MACOS_CERTIFICATE_PASSWORD` | Password of the `.p12` file |
| `MACOS_SIGN_IDENTITY` | Name of the certificate, `Developer ID Application: <name> (<team id>)` |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | Apple account, team and app-specific password for notarization |

On Windows `build.ps1` signs the programs, the setup and the uninstaller with
`signtool` (`WINDOWS_SIGN_CERT=<.pfx file>`, `WINDOWS_SIGN_PASSWORD`). Certificate
authorities issue new code signing certificates only on hardware tokens or in cloud
signing services, which cannot be exported as a `.pfx`; such a certificate needs a
signing step of its provider in place of the `.pfx` (for Azure Trusted Signing the
`azure/trusted-signing-action`). On macOS `build.sh` signs the apps with the hardened
runtime and notarizes and staples the disk image (see [installation](installation.md)).
