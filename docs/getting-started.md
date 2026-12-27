# Getting Started

Sverust compiles **Svelte 5** pages and a native **Rust + Axum 0.8 + pure-Rust Boa** server into a single standalone executable. Node.js or Bun is only used at build time to compile `.svelte` files — **production deploys need zero JS runtime**.

## Prerequisites

| Target / Mode | Build-time Requirements | Runtime Requirements |
| --- | --- | --- |
| **CLI & Web server** | Rust (edition 2024) + Node.js **or** Bun | None (single native binary) |
| **Windows desktop** (`new --desktop`, `pack --desktop`) | Rust + MSVC Build Tools (*Desktop development with C++* / Windows SDK) | Microsoft Edge WebView2 Runtime (preinstalled on Win 11 & most Win 10) |
| **Linux desktop** | Rust + `libgtk-3-dev` `libwebkit2gtk-4.1-dev` (+ `libayatana-appindicator3-dev` / `libappindicator3-dev` for `pack --desktop` tray) | Same GTK3 / WebKitGTK 4.1 (+ AppIndicator) libs |
| **macOS desktop** | Rust + Xcode Command Line Tools (`xcode-select --install`) | Built-in WKWebView |
| **Static Linux `musl`** (`--target *-musl`) | `rustup target add ...` (+ `zig` & `cargo-zigbuild` if using C crates like `ring`/SQLite) | None (static binary) |
| **Android APK** (`pack --android`) | JDK 17+ (`javac`, `jar`, `keytool`, `JAVA_HOME`) + Android SDK (`build-tools` + `platforms/android-*`, `ANDROID_HOME`) — no Gradle/NDK | Android System WebView (API 24+) |

For `pack` with `--no-build`, a single self-contained `.html` file, or an `http(s)://` URL, **no Node.js or Bun is required**. See [Deployment & Cross-Compilation](deployment.md) for OS-specific install commands and signing details.

## Install the CLI

Global install (puts `cargo-sverust` in `~/.cargo/bin`):

```sh
cargo install cargo-sverust --locked
```

Project-local install (keeps `~/.cargo/bin` untouched):

```sh
cargo install cargo-sverust --locked --root .tools
./.tools/bin/cargo-sverust help
```

## Create a New App

```sh
cargo sverust new my-app
```

By default, `new` scaffolds a styled welcome dashboard (`/`), a built-in offline quick-reference page (`/docs`), a custom `404` page, and a `README.md`, then asks which detected package manager to run (pressing **Enter** defaults to `npm` if installed; otherwise the first detected tool).

### `new` Flags

| Flag | Purpose |
| --- | --- |
| `--minimal` | Scaffold a bare-bones single-page starter with minimal README |
| `--pm <npm\|bun\|pnpm\|yarn\|none>` | Skip prompt and use a specific package manager |
| `--no-install` | Skip installing `svelte` and `esbuild` |
| `-y`, `--yes` | Non-interactive mode; accepts default package manager |

## Package Managers & JS Build Runtimes

- **Package managers:** `npm`, `bun`, `pnpm`, and `yarn` are all supported. `bun install` is noticeably faster than `npm install` and shares a global cache; production binaries are identical either way.
- **JS build runtime:** `dist/build.mjs` runs with `node` when available, or `bun` (automatically selected when a `bun.lock` / `bun.lockb` exists or when `node` is not installed).
- **Missing deps in `dev`:** If `node_modules/svelte` or `node_modules/esbuild` is missing when running `cargo sverust dev`, Sverust offers to install them interactively (or pass `--pm` / `--no-install` / `-y`).

## Develop & Verify

```sh
cd my-app
cargo sverust dev                # Bundles, builds debug server, watches & auto-restarts
cargo sverust dev --port 8080    # Custom port
cargo sverust dev --no-watch     # Run once without file watcher
cargo sverust check              # Validate config/routes (+ svelte-check / tsc if installed)
cargo sverust doctor             # Inspect rustc, cargo, JS runtimes, PMs, config, routes
```

`cargo sverust dev` polls `app/`, `src/`, `Cargo.toml`, `.sverust.config`, and `package.json` for edits, debounces writes, kills the previous debug binary cleanly (freeing the port immediately), rebuilds, and restarts.

## Next Guides

- [Routing & Loaders](routing-and-loaders.md)
- [Rendering, Memory & Caching](rendering-and-caching.md)
- [Static HTML & Configuration](static-html-and-config.md)
- [Deployment & Cross-Compilation](deployment.md)
- [CLI Flags Reference](cli-reference.md)
- [API Reference](api-reference.md)
