# Changelog

All notable changes to **Sverust** (`sverust` and `cargo-sverust`) are documented in this file.

## Unreleased (`v0.3.20`)

### Added
- **Android (`pack --android`):**
  - `--bg-color <HEX>` sets initial WebView/window background (and status/nav bar colors when not fullscreen) to eliminate white launch flash on dark apps.
  - Adaptive Android 8+ launcher icons (`mipmap-anydpi-v26/ic_launcher.xml`, safe-zone foreground PNGs, `values/colors.xml`) alongside legacy `mipmap-*/ic_launcher.png`.
  - `--user-agent <UA>` override (shared with `--desktop`).
  - Opt-in `--pull-to-refresh` (pure-Java swipe-down reload, 0 bytes when omitted).
- **Desktop (`pack --desktop` & `sverust` `features = ["desktop"]`):**
  - `--bg-color <HEX>` / `.background_color(r, g, b)` to eliminate first-paint white flash.
  - `--start-hidden`, `--fullscreen` (borderless), and `--always-on-top` window flags + `DesktopOptions` builders.
  - `--user-agent <UA>` / `.user_agent(...)`.
  - Maximized state persistence in `window-state.json`.
- **Core framework (`crates/sverust`):**
  - `App::with_security_headers()` (`nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`).
  - `App::with_health_check()` (`GET /healthz` returning `{ ok, build_id, workers }` with `no-store`).
- **Docs & Examples:** Added `docs/sqlite-crud.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `scripts/smoke-pack.ps1`, and `examples/calculator-desktop/` (zero-port offline Rust + Svelte 5 desktop calculator).
- **Android & Packing fixes:** Added `--no-adaptive-icon` (legacy icons only, `~57 KB` APK), enabled `--icon` in Windows HTTP server mode via `winresource`, fixed `build.rs` target check (`CARGO_CFG_TARGET_OS == "windows"`), and preserved explicit `--name` casing on final copied binaries/APKs.
- **Cross-OS desktop CI template (`docs/templates/desktop-release.yml`):** Ready-to-copy GitHub Actions workflow matrix building native Windows, Linux (`GTK3`/`WebKitGTK`/`AppIndicator`), and macOS (`WKWebView`) desktop binaries from your app repo (uses `sverust-pack.toml`, with commented snippet for `new --desktop`).
- **Single-instance window focus (`--single-instance` / `DesktopOptions::single_instance`):** Launching a second copy now wakes, un-hides (including from the system tray), un-minimizes, and focuses the existing window using **zero open network ports** and **zero extra crates** (named Win32 event on Windows; local Unix domain socket on Linux/macOS). Also checks the lock before creating the second window/tray icon to eliminate launch flicker.
- **`cargo sverust pack` preset files (`sverust-pack.toml`):** Added reusable TOML presets via `--config <FILE>`, passing a `.toml` file as `<input>`, or auto-loading `sverust-pack.toml` in the input directory. Rejects unknown keys, resolves relative paths next to the `.toml` file, lets CLI flags override any field, and adds **0 bytes** to output binaries/APKs.
- **`cargo sverust pack` UX overhaul:** Requires an explicit mode flag (`--server`, `--desktop`, or `--android`); rejects `--android --target` and `--desktop`/`--android` with `--host`/`--port`/`-p`/`--addr`; cross-OS `--desktop --target` pauses with target OS prerequisites and asks `[y/N]` before continuing (`*-musl` stays rejected); added `--addr <HOST:PORT>` default-bind baking for `--server` (overrides `--host` + `--port`, still overridable at runtime); standardized examples on `my-app` and added progressive-disclosure mode/flag tables to `README.md`, `docs/cli-reference.md`, and `pack --help`.

## `v0.3.18` – `v0.3.19`
- Android `DownloadManager` downloads (`setDownloadListener`), opt-in `--allow-media`, `--orientation`, and `SVERUST_KS_PASS` env var.
- Desktop `--single-instance` (stdlib `File::try_lock()`, zero open ports) and `Downloads` folder saving.
- Faster `cargo sverust dev` rebuilds (Rust-only edits skip JS/CSS bundling).
- Updated `1280×640` GitHub social preview and Cloudflare Pages Open Graph card.

## `v0.3.14` – `v0.3.17`
- Official **Crate S-Core** (`D1`) brand kit under `assets/brand/` and updated pure-Rust fallback icon in `cli/src/icon.rs`.
- Zero-dependency Cloudflare Pages landing + full docs site under `site/`.
- Fixed Android WebView soft-keyboard resize (`MarginLayoutParams` + `setDecorFitsSystemWindows(false)` + OEM `OnGlobalLayoutListener` fallback), `WebChromeClient.onShowFileChooser` single/multi file picker, and `--inject-js` / `--inject-css` (0 bytes when omitted).

## `v0.3.11` – `v0.3.13`
- Zero-Gradle `cargo sverust pack --android` (`aapt2` → `javac` → `d8` → `jar uf` → `zipalign` → `apksigner`, POSIX `/` asset paths fix).
- Desktop `window-state.json` persistence and external-link OS browser handoff (`--keep-external-links` opts out).
- Optional `features = ["compression"]` (`gzip` + `brotli`, skips SSE), `/sitemap.xml` + `/robots.txt` helpers, `doctor --check-updates`.
- Per-subcommand `cargo sverust <command> --help`, `docs/cli-reference.md`, and full Prerequisites matrix across docs and crate `//!` docs.

## `v0.3.0` – `v0.3.10`
- `cargo sverust pack` (static folders, single self-contained `.html`, `http(s)://` URLs, `--desktop` icon/tray/`--disable-gpu`, WebView2 `ProcessFailed` recovery, low-RAM tray mode).
- Optional `features = ["desktop"]` (`wry` + `tao`, zero open network ports) and `cargo sverust new --desktop`.
- Route-level JS code splitting (100% single binary), embedded `public/` assets, `App::extension`/`layer`, and auto `cargo-zigbuild` detection.

## `v0.1.0` – `v0.2.x`
- Initial `sverust` + `cargo-sverust` release: Rust + Axum 0.8 + reused-context pure-Rust Boa worker pool, idle worker retirement, Tokio cap `1..=4`, `x86_64`/`aarch64` `musl` cross-compiles, interactive `npm`/`bun`/`pnpm`/`yarn` PM support, full & `--minimal` starters, and documentation guides.
