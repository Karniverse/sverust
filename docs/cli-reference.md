# CLI Flags Reference

Run `cargo sverust --help` for the command overview, or get detailed flags and examples for any command right in your terminal:

```sh
cargo sverust <command> --help
cargo sverust help <command>
# e.g. cargo sverust pack --help
```

---

## `cargo sverust new [name] [options]`

Scaffolds a new Sverust project (defaults to `my-app` when `[name]` is omitted).

| Flag | Default | Description |
| --- | --- | --- |
| `--desktop` | off | Scaffold an offline, zero-port Rust + Svelte 5 desktop app (`features = ["desktop"]`) |
| `--minimal` | off | Bare-bones single-page starter with minimal README |
| `--pm <TOOL>` | interactive prompt (`npm`) | Use `npm`, `bun`, `pnpm`, `yarn`, or `none` |
| `--no-install` | off | Skip installing `svelte` and `esbuild` |
| `-y`, `--yes` | off | Non-interactive mode; accepts default package manager |
| `-h`, `--help` | — | Show help for `new` |

---

## `cargo sverust dev [options] [-- <server-args>]`

Checks/prompts for missing `node_modules`, warns on `Cargo.lock` `sverust` version mismatch, bundles, builds the debug binary, runs it, and restarts on edits to `app/`, `src/`, `public/`, `Cargo.toml`, `.sverust.config`, and `package.json`.

| Flag | Default | Description |
| --- | --- | --- |
| `--no-watch` | watching ON | Run once without the file watcher |
| `--pm <TOOL>` | interactive prompt (`npm`) | Package manager to use if deps are missing |
| `--no-install` | off | Do not prompt to install missing deps |
| `-y`, `--yes` | off | Non-interactive mode; accepts default package manager |
| `-p`, `--port <PORT>` | config / `3000` | Listen port (`0..=65535`), forwarded to server |
| `--host <HOST>` | config / `127.0.0.1` | Bind host, forwarded to server |
| `--addr <HOST:PORT>` | config / `127.0.0.1:3000` | Full bind address (overrides host + port) |
| `--public-url <URL>` | derived | Canonical origin URL |
| `--workers <N>` | config / `1` | Persistent Boa SSR worker threads |
| `--idle-timeout <SECS>` | config / `60` | Boa idle retirement timeout (`0` disables) |
| `--runtime-threads <N>` | config / `1..=4` | Built-in Tokio worker thread count |
| `-h`, `--help` | — | Show help for `dev` |

---

## `cargo sverust build [--target <TRIPLE>]`

Bundles JS/CSS, generates embedded static HTML on the host (when enabled), compiles a release binary, and prints the exact final binary path and size.

| Flag | Default | Description |
| --- | --- | --- |
| `--target <TRIPLE>` | host OS | Cross-compile target (e.g. `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`). Auto-uses `cargo zigbuild` for Linux when `zig` + `cargo-zigbuild` are on `PATH`, else bundled `rust-lld` for pure-Rust `*-musl` |
| `-h`, `--help` | — | Show help for `build` |

---

## `cargo sverust pack <input> <--server|--desktop|--android> [options]`

Packs a static Svelte/Vite/SvelteKit (`adapter-static`) folder, a **single self-contained `.html` file** (mapped to `/`), or an **`http(s)://` URL** (`--desktop` or `--android` only) without modifying source files.

> **SSR vs static:** Use `cargo sverust build` for full-stack Svelte 5 SSR apps. `cargo sverust pack` links **no Boa JS engine** and performs **no SSR**.

### Modes (required — choose exactly one)

| Flag | Output | Notes |
| --- | --- | --- |
| `--server` | Zero-JS static HTTP server binary | Builds for host OS unless `--target <TRIPLE>` is passed |
| `--desktop` | Standalone OS WebView window (`tao` + `wry`) | Zero open network ports; cross-OS `--target` warns & asks `[y/N]` (`*-musl` rejected) |
| `--android` | Signed zero-Gradle Android APK (API 24+) | Uses `aapt2` → `javac` → `d8` → `jar uf` → `zipalign` → `apksigner` (`--target` rejected) |

> Passing 0 modes, >1 mode, `--android --target ...`, or `--host`/`--port`/`-p`/`--addr` with `--desktop`/`--android` stops immediately with an error.

### Common Flags

| Flag | Default | Applies to | Description |
| --- | --- | --- | --- |
| `<input>` | `.` | all | Project folder, static dir, single `.html`, `http(s)://` URL, or `.toml` preset |
| `--config` | auto `sverust-pack.toml` | all | Load preset options from a TOML file (CLI flags override) |
| `--name <NAME>` | inferred | all | Output binary / APK base name (preserves explicit casing) |
| `--out <DIR>` | temp workspace | all | Copy the final binary or APK into `<DIR>` |
| `--icon <IMG>` | built-in Sverust icon | all (Win on `--server`) | Custom icon (`png`, `jpg`, `ico`, `webp`, `bmp`, `gif`) |
| `--dir <DIR>` | auto-detect | all (folders) | Override static output subfolder (`build/`, `dist/`, `public/`, etc.) |
| `--no-build` | off | all (folders) | Skip running `npm`/`bun`/`pnpm`/`yarn build` |
| `--spa` / `--no-spa` | auto | all (folders/HTML) | Force or disable SPA fallback to `/index.html` |
| `--title <TEXT>` | inferred name | `--desktop`, `--android` | Window title or Android launcher app name |
| `--bg-color <HEX>` | OS default / `#FFFFFF` | `--desktop`, `--android` | Initial background (`#RRGGBB`) to avoid white launch flash |
| `--keep-external-links` | off (opens OS browser) | `--desktop`, `--android` | Keep off-origin / `target="_blank"` links inside the app |
| `-h`, `--help` | — | all | Show help for `pack` |

### Server Mode (`--server`)

Baked defaults only — the output binary still accepts `--host`, `--port`/`-p`, `--addr`, and `SVERUST_ADDR` at runtime.

| Flag | Default | Description |
| --- | --- | --- |
| `--host <HOST>` | `127.0.0.1` | Default bind host baked into the packed binary |
| `-p`, `--port <PORT>` | `3100` | Default bind port baked into the packed binary |
| `--addr <HOST:PORT>` | — | Full bind address (`0.0.0.0:8080`, `[::1]:8080`); overrides `--host` + `--port` |
| `--target <TRIPLE>` | host OS | Cross-compile target (e.g. `aarch64-unknown-linux-musl`) |

### Desktop Mode (`--desktop`)

**Common:**

| Flag | Default | Description |
| --- | --- | --- |
| `--width` | `1024` | Initial window width (logical pixels) |
| `--height` | `720` | Initial window height (logical pixels) |

**Advanced:**

| Flag | Default | Description |
| --- | --- | --- |
| `--no-tray` | tray ON | Disable system tray icon and minimize-to-tray |
| `--start-hidden` | off | Start minimized to the system tray (requires tray) |
| `--fullscreen` | off | Launch in borderless fullscreen mode |
| `--always-on-top` | off | Keep the window above other windows |
| `--disable-gpu` | GPU ON | Disable WebView2 GPU acceleration by default |
| `--single-instance` | off (0 B) | Focus existing window on second launch via OS lock + local IPC (zero open ports) |
| `--user-agent` | system UA | Override the WebView `User-Agent` string |
| `--inject-js` | off (0 B) | Inject a custom `.js` file into loaded pages |
| `--inject-css` | off (0 B) | Inject a custom `.css` file as `<style id="sverust-inject-css">` |
| `--target` | host OS | Native target (cross-OS warns & asks `[y/N]`; `*-musl` rejected) |

*(Window size/position/maximized state is remembered automatically in `%LOCALAPPDATA%\sverust-desktop\<name>\window-state.json`.)*

### Android APK Mode (`--android`)

**Common:**

| Flag | Default | Description |
| --- | --- | --- |
| `--package` | `com.sverust.<name>` | Android application package ID (2+ dot-separated segments) |
| `--cleartext` | off *(auto for `http://`)* | Allow plain `http://` / `ws://` LAN connections |
| `--fullscreen`<br>`--no-fullscreen` | **ON** | Immersive fullscreen (`--no-fullscreen` shows status & nav bars) |

**Advanced:**

| Flag | Default | Description |
| --- | --- | --- |
| `--version-name` | `1.0.0` | Manifest `android:versionName` |
| `--version-code` | `1` | Manifest `android:versionCode` (integer >= 1) |
| `--orientation` | `sensor` | Lock orientation: `portrait`, `landscape`, or `sensor` |
| `--allow-media` | off (0 extra perms) | Opt-in mic/camera permissions & WebRTC prompt forwarding |
| `--pull-to-refresh` | off (0 B) | Opt-in pure-Java swipe-down reload gesture (no AndroidX) |
| `--no-adaptive-icon` | adaptive ON | Legacy launcher icons only (`~57 KB` APK instead of `~121 KB`) |
| `--user-agent` | system UA | Override the WebView `User-Agent` string |
| `--inject-js` | off (0 B) | Inject a custom `.js` file into loaded pages |
| `--inject-css` | off (0 B) | Inject a custom `.css` file as `<style id="sverust-inject-css">` |
| `--keystore` | debug keystore | Custom signing keystore (`%LOCALAPPDATA%\sverust-android\debug.keystore` otherwise) |
| `--ks-pass` | `android` (debug) | Keystore password (or set `SVERUST_KS_PASS` env var) |
| `--ks-alias` | `key0` (custom) | Key alias inside `--keystore` |

### `pack` Examples

```sh
# Zero-JS static site HTTP server (host OS)
cargo sverust pack ./my-app --server --out ./out

# Cross-compiled HTTP server with baked default listen address
cargo sverust pack ./my-app --server --addr 0.0.0.0:8080 --target aarch64-unknown-linux-musl --out ./out

# Single self-contained HTML file as a desktop window with custom icon
cargo sverust pack ./my-app.html --desktop --name my-app --title "My App" --icon ./logo.png --out ./out

# Website URL as an Android APK keeping links inside the app
cargo sverust pack https://example.com --android --keep-external-links --out ./out

# Hide unwanted elements with custom CSS + JS (works on both --android and --desktop)
cargo sverust pack https://example.com --android --inject-css ./hide.css --inject-js ./patch.js --out ./out

# Local HTML as an Android APK with LAN http/ws allowed and visible status bar
cargo sverust pack ./my-app.html --android --cleartext --no-fullscreen --out ./out

# Reusable TOML preset (0 extra bytes in output; CLI flags override any field)
cargo sverust pack ./sverust-pack.toml
cargo sverust pack --config ./my-app.pack.toml --out ./release
cargo sverust pack   # auto-loads ./sverust-pack.toml when present
```

### Reusable Preset File (`sverust-pack.toml`)

Save repeated `pack` options in a TOML file (**0 extra bytes** in the built binary or APK; unknown keys are rejected, and relative paths resolve next to the `.toml` file). Pass `--config <FILE>`, pass the `.toml` path as `<input>`, or drop `sverust-pack.toml` in your input folder for auto-detection. Any CLI flag passed alongside overrides the preset.

```toml
# sverust-pack.toml (include only the keys you need)
input = "./my-app.html"       # folder, single .html, or http(s):// URL (default: config dir)
mode = "android"              # "server" | "desktop" | "android"
name = "my-app"
out = "./out"
icon = "./logo.png"

# Optional shared (desktop + android)
title = "My App"
bg_color = "#0e1015"
keep_external_links = true
inject_css = "./hide.css"
inject_js = "./patch.js"

# Optional android
package = "com.example.myapp"
cleartext = true
fullscreen = false            # Android default: true; Desktop default: false
orientation = "sensor"        # portrait | landscape | sensor
# Prefer SVERUST_KS_PASS env var instead of storing ks_pass in git
```

Server keys: `host`, `port`, `addr` (overrides `host` + `port`), `target`. Other keys: `dir`, `no_build`, `spa`, `width`, `height`, `no_tray`, `start_hidden`, `always_on_top`, `disable_gpu`, `single_instance`, `user_agent`, `allow_media`, `pull_to_refresh`, `no_adaptive_icon`, `version_name`, `version_code`, `keystore`, `ks_pass`, `ks_alias`.

*(Tip for dynamic SPAs like Gemini: CSS rules with `display: none !important` hide static buttons immediately, while JS can watch dynamic elements cleanly with a `MutationObserver`:)*

```js
// patch.js — idempotent guard avoids double observers on SPA reloads
if (!window.__sverustPatch) {
  window.__sverustPatch = true;
  const hide = () => document.querySelectorAll('a[href*="get-app"]').forEach((el) => el.remove());
  hide();
  new MutationObserver(hide).observe(document.documentElement, { childList: true, subtree: true });
}
```

Android APKs automatically enable soft-keyboard resizing (`adjustResize` + `WindowInsets.Type.ime()` padding, including fullscreen mode) and native `<input type="file">` pickers (`WebChromeClient.onShowFileChooser`, single & multiple files, zero extra storage permissions). When neither `--inject-js` nor `--inject-css` is passed, zero injection code or asset bytes are added.

---

## Other CLI Commands

| Command | Flag | Description |
| --- | --- | --- |
| `cargo sverust check` | `-h`, `--help` | Validate config/routes and run local `svelte-check` / `tsc` |
| `cargo sverust bundle` | `--release`, `-h`, `--help` | Generate `dist/` JS/CSS/Rust modules without `cargo build` |
| `cargo sverust doctor` | `--check-updates`, `-h`, `--help` | Inspect Rust, JS runtimes, PMs, `Cargo.lock` match, `zig`, Android SDK/JDK, routes; `--check-updates` queries crates.io (5s timeout) |
| `cargo sverust version` | `-V`, `--version` | Print installed `cargo-sverust` version |

---

## Built App Runtime Flags

Precedence: **CLI flags > env vars > `.sverust.config` / defaults**

| Flag | Env / Config | Default | Mode |
| --- | --- | --- | --- |
| `--addr` | `SVERUST_ADDR`<br>`[server] host` + `port` | `127.0.0.1:3000` | Server |
| `--host` | `[server] host` | `127.0.0.1` | Server |
| `--port`, `-p` | `SVERUST_PORT`<br>`[server] port` | `3000` *(or `3100` for `pack`)* | Server |
| `--public-url` | `SVERUST_PUBLIC_URL`<br>`[server] public_url` | `http://<addr>` | Server |
| `--workers` | `SVERUST_WORKERS`<br>`[server] workers` | `1` | Server |
| `--idle-timeout` | `SVERUST_IDLE_TIMEOUT`<br>`[server] idle_timeout` | `60` (`0` disables) | Server |
| `--runtime-threads` | `SVERUST_RUNTIME_THREADS`<br>`[server] runtime_threads` | `1..=4` | Server |
| `--disable-gpu`<br>`--enable-gpu` | — | pack/code default | Desktop (WebView2) |
| — | `SVERUST_STATIC_HTML`<br>`static_html` | enabled (`0` disables) | Server |
| — | `SVERUST_STATIC_DIR` | none | Server |
