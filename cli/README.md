# cargo-sverust

CLI for creating, developing, validating, and building single-binary [Sverust](https://crates.io/crates/sverust) (Rust + Axum 0.8 + Svelte 5 SSR) applications.

## Install

```sh
# Global
cargo install cargo-sverust --locked

# Or project-local (keeps ~/.cargo/bin clean)
cargo install cargo-sverust --locked --root .tools
```

## Quick Start

```sh
cargo sverust new my-app       # Full starter (/ + offline /docs) + interactive PM prompt (Enter = npm)
cd my-app
cargo sverust dev
```

## Commands

| Command | Description |
| --- | --- |
| `cargo sverust new [name] [opts]` | Scaffold full, `--minimal`, or `--desktop` (zero-port offline Rust + Svelte 5 window) app; interactive PM picker (`--pm <npm\|bun\|pnpm\|yarn\|none>`, `--no-install`, `-y`/`--yes`) |
| `cargo sverust dev [options]` | Auto-prompt missing deps, warn on `Cargo.lock` `sverust` mismatch, bundle, run debug server, and auto-restart on edits (`--no-watch`, `--no-install`, `--pm`, `-y`, `--port`/`-p`, `--host`, `--addr`, `--public-url`, `--workers`, `--idle-timeout`, `--runtime-threads`) |
| `cargo sverust build [--target TRIPLE]` | Bundle, generate static HTML on host, and compile release binary (auto-uses `cargo zigbuild` / bundled `rust-lld`) |
| `cargo sverust pack [src] [options]` | Pack a static folder, single self-contained `.html` file, or `http(s)://` URL into a zero-JS HTTP binary, `--desktop` no-port window (icon/tray/state/downloads/`--single-instance`/`--keep-external-links`/`--disable-gpu`/`--inject-js`/`--inject-css`), or zero-Gradle `--android` APK (fullscreen default, keyboard resize, file picker, downloads, `--allow-media`, `--orientation`, `--package`, `--cleartext`, `--no-fullscreen`, `--keep-external-links`, `--inject-js`, `--inject-css`, `--keystore`/`SVERUST_KS_PASS`) |
| `cargo sverust check` | Validate config/routes and run local `svelte-check` / `tsc` |
| `cargo sverust bundle [--release]` | Generate `dist/` bundles and Rust modules without `cargo build` |
| `cargo sverust doctor [--check-updates]` | Validate toolchain, JS runtimes (`node`/`bun`), package managers, Android SDK, `.sverust.config`, deps, routes, and optionally check crates.io for CLI updates |

Run `cargo sverust <command> --help` (or `cargo sverust help <command>`) for every flag, default, and example. Full reference: [`docs/cli-reference.md`](https://github.com/Karniverse/sverust/blob/main/docs/cli-reference.md).

## Prerequisites

| Target / Mode | Required Tools |
| --- | --- |
| **Core CLI & Server** | Rust toolchain (edition 2024) + Node.js **or** Bun (build-time only; production runs as a single native executable) |
| **Pack static site / `.html` / URL** | Rust only for `--no-build`, single `.html`, and `http(s)://` URLs (Node.js/Bun only when running a site's build script) |
| **Windows desktop** (`new --desktop`, `pack --desktop`) | MSVC Build Tools (*Desktop development with C++* / Windows SDK) + Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 & most Windows 10). Optional `signtool` + cert to sign distributed `.exe` files |
| **Linux desktop** | `libgtk-3-dev` `libwebkit2gtk-4.1-dev` (+ `libayatana-appindicator3-dev` or `libappindicator3-dev` for `pack --desktop` tray); Arch: `gtk3 webkit2gtk-4.1 libayatana-appindicator` |
| **macOS desktop** | Xcode Command Line Tools (`xcode-select --install`); uses built-in WKWebView |
| **Static Linux cross-compile** (`--target *-musl`) | `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` (bundled `rust-lld` for pure Rust; add `zig` + `cargo-zigbuild` for C crates like `ring`/SQLite — no Docker/WSL) |
| **Android APK** (`pack --android`) | JDK 17+ (`javac`, `jar`, `keytool`, `JAVA_HOME`) + Android SDK (`build-tools` w/ `aapt2`, `d8`, `zipalign`, `apksigner` + `platforms/android-*/android.jar`, `ANDROID_HOME`) — no Gradle/NDK/Android Studio needed. Auto-signed with a persistent debug keystore unless `--keystore` is passed |

## Documentation

Full guides: https://github.com/Karniverse/sverust/tree/main/docs

## License

MIT — see [repository](https://github.com/Karniverse/sverust).
