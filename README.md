<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Karniverse/sverust/main/assets/brand/sverust-lockup-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Karniverse/sverust/main/assets/brand/sverust-lockup-light.svg" />
    <img alt="Sverust" src="https://raw.githubusercontent.com/Karniverse/sverust/main/assets/brand/sverust-lockup-light.svg" width="420" />
  </picture>
</p>

<p align="center">

[![sverust on crates.io](https://img.shields.io/crates/v/sverust?label=sverust&style=flat&logo=rust)](https://crates.io/crates/sverust)
[![cargo-sverust on crates.io](https://img.shields.io/crates/v/cargo-sverust?label=cargo-sverust&style=flat&logo=rust)](https://crates.io/crates/cargo-sverust)
[![docs.rs](https://img.shields.io/docsrs/sverust?style=flat&logo=docsdotrs)](https://docs.rs/sverust)
[![CI](https://img.shields.io/github/actions/workflow/status/Karniverse/sverust/ci.yml?branch=main&label=CI&style=flat&logo=githubactions&logoColor=white)](https://github.com/Karniverse/sverust/actions/workflows/ci.yml)
[![crates.io downloads](https://img.shields.io/crates/d/sverust?label=downloads&style=flat)](https://crates.io/crates/sverust)
[![Svelte 5](https://img.shields.io/badge/UI-Svelte%205-FF3E00?style=flat&logo=svelte&logoColor=white)](https://svelte.dev)
[![Rust edition 2024](https://img.shields.io/badge/Rust-edition%202024-DEA584?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![MIT license](https://img.shields.io/github/license/Karniverse/sverust?style=flat)](https://github.com/Karniverse/sverust/blob/main/LICENSE)
[![GitHub last commit](https://img.shields.io/github/last-commit/Karniverse/sverust?style=flat&logo=github)](https://github.com/Karniverse/sverust/commits/main)

</p>

**Single-binary server-rendered Svelte 5 applications on Rust + Axum 0.8 + a pure-Rust Boa worker pool.**

Sverust follows the [RustJX](https://github.com/RustJX/rustjx) architecture — Rust owns routing, data loaders (`page.rs`), redirects, metadata, APIs, static HTML embedding, and SSE cache revalidation — while swapping React 19 for **Svelte 5** and defaulting to **reused-context pure-Rust Boa workers**.

- **Zero Node.js or Bun at runtime:** Build-time compilation uses `svelte/compiler` + `esbuild` via `node` or `bun`; production deploys as a single native executable.
- **Interactive `npm` / `bun` / `pnpm` / `yarn` support:** `cargo sverust new` detects installed package managers, prompts interactively (`Enter` defaults to `npm`), and auto-installs dependencies (or skip with `--no-install` / `--pm`). Missing deps in `dev` trigger the same prompt.
- **Pure Rust by default:** Uses `boa_engine 0.22.0` (`default-features = false, features = ["float16", "xsum"]`) — no C compiler, no V8 download, effortless static `musl` / `aarch64` cross-compilation. Opt-in `boa-intl` enables `boa_engine/intl_bundled`.
- **Ultra-low memory footprint:** Defaults to **1 lazy Boa worker** (GC'd after `server.js` init, retired after **60s idle**) and Tokio capped to `1..=4` threads. Measured on `examples/starter` (release): **1.09 MB Private** idle / **6.06 MB Private** active dynamic SSR / **3.14 MB Private** after idle retirement (**3.26 MiB** observed on real Orange Pi Zero 2W `aarch64`).
- **Fast pure-Rust SSR:** Reusing one `Context` per worker thread delivered **1.49 ms p50 (~598 req/s single-thread)** in the Day-1 spike ([spikes/boa-svelte5](https://github.com/Karniverse/sverust/tree/main/spikes/boa-svelte5)), **25× faster** than re-parsing per request.
- **Native layout wrapping:** `cargo-sverust` generates real Svelte 5 wrapper components nesting `layout.svelte` → `page.svelte` for single-pass SSR and clean hydration.

## Prerequisites

Only install what you need for the target you are building:

| Target / Mode | Build-time Prerequisites | Runtime Prerequisites |
| --- | --- | --- |
| **CLI & Server app** (`new`, `dev`, `build`) | **Rust** (edition 2024) + **Node.js** or **Bun** (`svelte/compiler` + `esbuild`) | **None** — single native binary |
| **Pack static site** (`pack <folder>`) | **Rust** (+ Node.js/Bun only if `pack` runs the project's build script; not needed with `--no-build`) | **None** |
| **Pack single `.html` or URL** (`pack <file.html\|url>`) | **Rust** only (**no** Node.js or Bun required) | **None** (HTTP mode) / system WebView (desktop/Android) |
| **Windows desktop** (`new --desktop`, `pack --desktop`) | **Rust** + MSVC Build Tools (*Desktop development with C++* / Windows SDK) | **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11 & most Windows 10) |
| **Linux desktop** (`new --desktop`, `pack --desktop`) | **Rust** + `libgtk-3-dev` `libwebkit2gtk-4.1-dev` (+ `libayatana-appindicator3-dev` or `libappindicator3-dev` for `pack --desktop` tray) — Arch: `gtk3 webkit2gtk-4.1 libayatana-appindicator` | Same GTK3 / WebKitGTK 4.1 (+ AppIndicator) shared libs |
| **macOS desktop** (`new --desktop`, `pack --desktop`) | **Rust** + Xcode Command Line Tools (`xcode-select --install`) | Built-in system **WKWebView** |
| **Static Linux cross-compile** (`--target *-musl`) | `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` (bundled `rust-lld` works for pure Rust; add **`zig`** + **`cargo-zigbuild`** for C crates like `ring`/SQLite — no Docker/WSL) | **None** — static binary |
| **Android APK** (`pack --android`) | **JDK 17+** (`javac`, `jar`, `keytool`, `JAVA_HOME`) + **Android SDK** (`build-tools` w/ `aapt2`/`d8`/`zipalign`/`apksigner`, `platforms/android-*`, `ANDROID_HOME`) — **no Gradle, NDK, or Android Studio required** | Built-in Android System WebView (API 24+ / Android 7.0+) |

> **Signing note:** Android APKs are signed automatically (`apksigner` v2+v3) using a persistent debug keystore at `%LOCALAPPDATA%\sverust-android\debug.keystore` (override with `--keystore`, `--ks-pass`, `--ks-alias`). Windows `.exe` files run unsigned locally; removing SmartScreen warnings requires your own code-signing cert with `signtool`. Run `cargo sverust doctor` to verify detected tools.

## Quick Start (via crates.io)

```sh
cargo install cargo-sverust --locked
cargo sverust new my-app           # Full starter (/ welcome + offline /docs) + interactive PM install
cargo sverust new my-tool --desktop # Offline full-stack Rust + Svelte 5 desktop app (zero open ports)
# Options: --desktop, --minimal, --pm <npm|bun|pnpm|yarn|none>, --no-install, -y
cd my-app
cargo sverust dev
```

For project-local CLI installs without touching `~/.cargo/bin`:

```sh
cargo install cargo-sverust --locked --root .tools
./.tools/bin/cargo-sverust new my-app
```

## Build an SSR App (`cargo sverust build`)

For full-stack Svelte 5 **SSR** projects scaffolded with `cargo sverust new`:

```sh
# Optional: bake matching production origin for embedded static HTML
SVERUST_PUBLIC_URL=https://your-domain.com cargo sverust build

# Static Linux cross-compiles (auto-uses cargo-zigbuild if zig is installed, else bundled rust-lld for pure Rust)
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl
```

## Pack a Static Site, `.html` File, or URL (`cargo sverust pack`)

`cargo sverust pack` wraps an already-built static site, single self-contained `.html` file, or live URL — **no SSR and no Boa JS engine**:

```text
cargo sverust pack <input> <--server|--desktop|--android> [options]
```

**`<input>` accepts:** a static/project folder (`./my-app`), a single self-contained `.html` file (`./my-app.html`), or a live URL (`https://example.com` — `--desktop` / `--android` only).

**Choose exactly one mode (required):**

| Mode | Output | Cross-compile (`--target`) |
| --- | --- | --- |
| `--server` | Zero-JS static HTTP server binary | Omit for host OS, or pass `--target <TRIPLE>` |
| `--desktop` | Native OS WebView window (no open network port) | Native per OS (cross-OS warns & asks `[y/N]`; `*-musl` rejected) |
| `--android` | Signed zero-Gradle Android APK (API 24+) | **Not allowed** (stops with error) |

**Common flags at a glance:**

| Flag | `--server` | `--desktop` | `--android` | Purpose |
| --- | :---: | :---: | :---: | --- |
| `--name <NAME>` | Yes | Yes | Yes | Output filename (preserves casing) |
| `--out <DIR>` | Yes | Yes | Yes | Copy final binary or APK to `<DIR>` |
| `--icon <IMG>` | Yes (Win) | Yes | Yes | Custom PNG/JPG/ICO/WebP icon |
| `--target <TRIPLE>` | Yes | Native only | Error | Target machine (default: host OS) |
| `--host`, `-p`/`--port`, `--addr` | Yes | Error | Error | Default bind address baked into binary (still overridable at runtime) |
| `--title <TEXT>` | — | Yes | Yes | Window title or Android app label |
| `--bg-color <HEX>` | — | Yes | Yes | Initial background color (`#RRGGBB`) |
| `--keep-external-links` | — | Yes | Yes | Open off-origin links inside the app |
| `--cleartext` | — | — | Yes | Allow plain `http://` / `ws://` LAN traffic |
| `--no-fullscreen` | — | — | Yes | Show status/nav bars (fullscreen is default) |

```sh
# Server binary (host OS, or cross-compiled for ARM64 Linux)
cargo sverust pack ./my-app --server --out ./out
cargo sverust pack ./my-app --server --addr 0.0.0.0:8080 --target aarch64-unknown-linux-musl --out ./out

# Desktop window (single .html file or live URL)
cargo sverust pack ./my-app.html --desktop --icon ./logo.png --out ./out
cargo sverust pack https://example.com --desktop --title "My App" --out ./out

# Android APK (single .html file or live URL)
cargo sverust pack ./my-app.html --android --cleartext --out ./out
cargo sverust pack https://example.com --android --keep-external-links --out ./out
```

Run `cargo sverust pack --help` or see [CLI Flags Reference](docs/cli-reference.md) for all advanced flags (`--dir`, `--no-build`, `--spa`/`--no-spa`, `--width`/`--height`, `--no-tray`, `--start-hidden`, `--fullscreen`, `--always-on-top`, `--disable-gpu`, `--single-instance`, `--user-agent`, `--inject-js`/`--inject-css`, `--package`, `--orientation`, `--allow-media`, `--pull-to-refresh`, `--no-adaptive-icon`, `--keystore`).

Verified release sizes (`examples/starter`, thin LTO + stripped, default `opt-level`):

| Target | Binary Size |
| --- | :---: |
| `x86_64-pc-windows-msvc` | `11.03 MB` |
| `x86_64-unknown-linux-musl` | `9.74 MB` |
| `aarch64-unknown-linux-musl` (Orange Pi Zero 2W) | `8.18 MB` |

## Launch Flags & Memory Tuning

Precedence: **CLI flags > env vars > `.sverust.config`**

```sh
./my-app --port 8080
./my-app -p 8080 --host 0.0.0.0
./my-app --addr 127.0.0.1:9000
./my-app --workers 2 --idle-timeout 120   # 0 keeps Boa warm forever
cargo sverust dev --port 8080 --no-watch
```

| Setting | CLI Flag | Env Var | `.sverust.config` | Default |
| --- | --- | --- | --- | --- |
| Listen address | `--addr <HOST:PORT>` | `SVERUST_ADDR` | `[server] host` + `port` | `127.0.0.1:3000` |
| Listen port | `--port <PORT>`, `-p` | `SVERUST_PORT` | `[server] port` | `3000` |
| Public origin | `--public-url <URL>` | `SVERUST_PUBLIC_URL` | `[server] public_url` | `http://<addr>` (or loopback for `0.0.0.0`/`[::]`) |
| Boa SSR workers | `--workers <N>` | `SVERUST_WORKERS` | `[server] workers` | `1` |
| Boa idle retire | `--idle-timeout <SECS>` | `SVERUST_IDLE_TIMEOUT` | `[server] idle_timeout` | `60` (`0` disables) |
| Tokio threads | `--runtime-threads <N>` | `SVERUST_RUNTIME_THREADS` | `[server] runtime_threads` | `1..=4` |

## Optional Features (`desktop`, `compression`, `boa-intl`)

- **`desktop`** (`wry` + `tao`, zero open network ports): native OS WebView window backed directly in memory by your Axum router, with `ProcessFailed` recovery, low-RAM minimize mode, saved window size/position, and external links opening in the default browser.
- **`compression`** (`tower-http`): opt-in `gzip` + `brotli` response compression (automatically skips `text/event-stream` SSE).
- **`boa-intl`**: bundled ECMA-402 `Intl` data inside Boa.

```toml
sverust = { version = "0.3", features = ["desktop"] }
# or for VPS web apps:
sverust = { version = "0.3", features = ["compression"] }
```

```rust
let app = sverust::app!()
    .with_sitemap()      // GET /sitemap.xml
    .robots_allow_all(); // GET /robots.txt (includes Sitemap: line)

app.serve_desktop_with(sverust::DesktopOptions::new("My App").size(1200.0, 800.0))
```

## Documentation

- [Getting Started](docs/getting-started.md) — install, interactive `npm`/`bun`/`pnpm`/`yarn`, `new`, `dev`, `check`, `doctor`
- [Routing & Loaders](docs/routing-and-loaders.md) — `app/**/page.svelte`, `[param]`, `[locale]`, `layout.svelte`, `page.rs`, APIs, redirects
- [Rendering, Memory & Caching](docs/rendering-and-caching.md) — Boa worker pool, GC, idle retirement, `boa-intl`, `server_only()`, `client_cache()`, SSE `Revalidator`
- [Static HTML & Configuration](docs/static-html-and-config.md) — `.sverust.config`, `static_paths`, `prerender()`, `with_static_dir()`, `schema_version()`, `retain_assets()`
- [Deployment & Cross-Compilation](docs/deployment.md) — single-binary release, `cargo sverust pack`, `x86_64`/`aarch64` `musl`, `zig`, `[profile.release]` tuning, `systemd`
- [CLI Flags Reference](docs/cli-reference.md) — every `cargo sverust` subcommand, flag, default, runtime flag, and `<command> --help`
- [SQLite & Form CRUD Recipe](docs/sqlite-crud.md) — full-stack `rusqlite`, `App::extension`, HTML forms, and `page.rs` loaders
- [API Reference](docs/api-reference.md) — `App`, `Page`, `Metadata`, `Revalidator`, `DesktopOptions`, `Site`, `render()`, macros

## Workspace Layout

- `crates/sverust` — Runtime engine (`App`, `Page`, `Metadata`, `RedirectKind`, `Revalidator`, `SsrWorkerPool`, `render()`, optional `desktop` feature via `wry` + `tao`, `app!()` / `assets!()` / `built_html!()`).
- `cli` — `cargo-sverust` CLI (`new`, `dev`, `build`, `pack`, `check`, `bundle`, `doctor`).
- `examples/starter` — Sample app with static HTML, dynamic `page.rs`, Svelte 5 runes, `/api/health`, `308` redirect, soft navigation, and custom 404.
- `spikes/boa-svelte5` — Day-1 proof-of-concept and fresh-vs-reused Boa benchmark.

## Quick Try (from workspace root)

```sh
cd examples/starter
npm install   # or: bun install
cargo run --manifest-path ../../cli/Cargo.toml -- doctor
cargo run --manifest-path ../../cli/Cargo.toml -- build
```

Then run `../../target/release/sverust-starter` and open `http://127.0.0.1:3100`.

## Engine Choice (Boa Default, No V8 Needed Yet)

Sverust defaults to pure-Rust `boa_engine` with reused per-thread contexts. Because Svelte 5 compiles to lightweight string-builder functions rather than a Virtual DOM runtime, Boa delivers fast SSR with minimal idle RAM, zero C/C++ toolchains, and straightforward static `musl` / `aarch64` cross-compilation. An optional `v8` backend is deferred until real JS-heavy workloads demand JIT throughput.

## Roadmap

- Optional `v8` backend (`default-features = false, features = ["v8"]`) only if JS-heavy workloads require it
