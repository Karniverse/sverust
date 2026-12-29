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

## `cargo sverust pack [src] [options]`

Packs a static Svelte/Vite/SvelteKit (`adapter-static`) folder, a **single self-contained `.html` file** (mapped to `/`), or an **`http(s)://` URL** (`--desktop` or `--android` only) without modifying source files.

### General Flags

| Flag | Default | Description |
| --- | --- | --- |
| `[src]` | `.` | Source folder, single `.html` file, or `http(s)://` URL |
| `--dir <DIR>` | auto-detect | Override static output subfolder (`build/`, `dist/`, `public/`, etc.) |
| `--name <NAME>` | inferred | Output crate / binary / APK base name |
| `--out <DIR>` | temp workspace | Copy the final binary or APK into `<DIR>` |
| `--no-build` | off | Skip running `npm`/`bun`/`pnpm`/`yarn build` |
| `--spa` | auto | Force SPA fallback to `/index.html` |
| `--no-spa` | auto | Disable SPA fallback (serve `404.html` or `404`) |
| `--icon <IMG>` | built-in Sverust icon | Custom icon (`png`, `jpg`, `ico`, `webp`, `bmp`, `gif`) for `.exe`/taskbar/tray or Android launcher |
| `--title <TEXT>` | inferred name | Window title (`--desktop`) or app launcher name (`--android`) |
| `--bg-color <HEX>` | `#FFFFFF` (Android) / OS default (desktop) | Initial WebView/window background (`#RRGGBB`) to prevent white launch flash on dark apps; also sets adaptive icon background + non-fullscreen bar colors on Android |
| `--user-agent <UA>` | system WebView UA | Override the WebView `User-Agent` string (**both `--desktop` and `--android`**) |
| `--keep-external-links` | off (opens OS browser) | **Keep off-origin / `target="_blank"` links inside the app** instead of opening the default OS browser (**both `--desktop` and `--android`**) |
| `--inject-js <FILE>` | off (0 bytes added) | Inject a custom `.js` file into loaded pages (**both `--desktop` and `--android`**) |
| `--inject-css <FILE>` | off (0 bytes added) | Inject a custom `.css` file as `<style id="sverust-inject-css">` (**both `--desktop` and `--android`**) |
| `-h`, `--help` | — | Show help for `pack` |

### HTTP Server Mode *(default when neither `--desktop` nor `--android` is set)*

| Flag | Default | Description |
| --- | --- | --- |
| `--host <HOST>` | `127.0.0.1` | Default bind host baked into the packed binary |
| `-p`, `--port <PORT>` | `3100` | Default bind port baked into the packed binary |
| `--target <TRIPLE>` | host OS | Cross-compile target (e.g. `aarch64-unknown-linux-musl`) |

### Desktop Mode (`--desktop`, zero open network ports, build natively per OS)

| Flag | Default | Description |
| --- | --- | --- |
| `--desktop` | off | Build standalone native OS WebView window (`tao` + `wry`) |
| `--width <PX>` | `1024` | Initial window width (logical pixels) |
| `--height <PX>` | `720` | Initial window height (logical pixels) |
| `--no-tray` | tray ON | Disable system tray icon and minimize-to-tray |
| `--start-hidden` | off | Start minimized to the system tray (requires tray) |
| `--fullscreen` | off | Launch in borderless fullscreen mode |
| `--always-on-top` | off | Keep the window above other windows |
| `--disable-gpu` | GPU ON | Disable WebView2 GPU acceleration by default (useful if a GPU driver causes blank/crashed frames) |
| `--single-instance` | off (0 bytes added) | Prevent multiple running copies via OS `File::try_lock` (zero open ports) |
| `--keep-external-links` | off | Keep off-origin / `target="_blank"` links inside the window |

*(Window size/position is remembered automatically in `%LOCALAPPDATA%\sverust-desktop\<name>\window-state.json`.)*

### Android APK Mode (`--android`, zero Gradle, API 24+)

| Flag | Default | Description |
| --- | --- | --- |
| `--android` | off | Build a signed Android APK via `aapt2` → `javac` → `d8` → `jar uf` → `zipalign` → `apksigner` |
| `--package <ID>` | `com.sverust.<name>` | Android application package ID (must have 2+ dot-separated segments) |
| `--version-name <VER>` | `1.0.0` | Manifest `android:versionName` |
| `--version-code <N>` | `1` | Manifest `android:versionCode` (integer >= 1) |
| `--orientation <MODE>` | `sensor` | Lock screen orientation: `portrait`, `landscape`, or `sensor` |
| `--fullscreen` | **ON** | Immersive fullscreen mode (default) |
| `--no-fullscreen` | off | Keep Android status and navigation bars visible |
| `--cleartext` | off (auto-ON for `http://` URLs) | Allow plain `http://` / `ws://` LAN connections (e.g., AriaNg → Orange Pi) |
| `--allow-media` | off (0 extra perms/bytes) | Opt-in mic/camera permissions & WebRTC prompt forwarding (e.g., voice chat) |
| `--pull-to-refresh` | off (0 bytes) | Opt-in pure-Java swipe-down reload gesture (no AndroidX) |
| `--no-adaptive-icon` | adaptive ON | Legacy launcher icons only (`~57 KB` APK instead of `~121 KB`) |
| `--keep-external-links` | off | **Keep off-origin links inside the app WebView** instead of launching Android's browser |
| `--keystore <PATH>` | auto debug keystore | Custom signing keystore (`%LOCALAPPDATA%\sverust-android\debug.keystore` otherwise) |
| `--ks-pass <PASS>` | `android` (debug) | Keystore password (or set `SVERUST_KS_PASS` env var instead) |
| `--ks-alias <ALIAS>` | `key0` (custom) | Key alias inside `--keystore` |

### `pack` Examples

```sh
# Zero-JS static site HTTP server (cross-compiled for Orange Pi Zero 2W)
cargo sverust pack ../my-svelte-site --target aarch64-unknown-linux-musl --out ./out

# Single self-contained HTML file as a desktop window with custom icon
cargo sverust pack ./AriaNg.html --desktop --name ariang --title "AriaNg" --icon ./logo.png --out ./out

# Website URL as an Android APK keeping links inside the app
cargo sverust pack https://example.com --android --keep-external-links --out ./out

# Hide unwanted elements with custom CSS + JS (works on both --android and --desktop)
cargo sverust pack https://gemini.google.com --android --inject-css ./hide.css --inject-js ./patch.js --out ./out

# Local HTML as an Android APK with LAN http/ws allowed and visible status bar
cargo sverust pack ./AriaNg.html --android --cleartext --no-fullscreen --out ./out
```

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

| Flag | Env Var | `.sverust.config` | Default | Mode |
| --- | --- | --- | --- | --- |
| `--addr <HOST:PORT>` | `SVERUST_ADDR` | `[server] host` + `port` | `127.0.0.1:3000` | Server |
| `--host <HOST>` | — | `[server] host` | `127.0.0.1` | Server |
| `-p`, `--port <PORT>` | `SVERUST_PORT` | `[server] port` | `3000` *(or `3100` for `pack`)* | Server |
| `--public-url <URL>` | `SVERUST_PUBLIC_URL` | `[server] public_url` | `http://<addr>` | Server |
| `--workers <N>` | `SVERUST_WORKERS` | `[server] workers` | `1` | Server |
| `--idle-timeout <SECS>` | `SVERUST_IDLE_TIMEOUT` | `[server] idle_timeout` | `60` (`0` disables) | Server |
| `--runtime-threads <N>` | `SVERUST_RUNTIME_THREADS` | `[server] runtime_threads` | `1..=4` | Server |
| `--disable-gpu` / `--enable-gpu` | — | — | pack/code default | Desktop (WebView2) |
| — | `SVERUST_STATIC_HTML` | `static_html` | enabled (`0` disables) | Server |
| — | `SVERUST_STATIC_DIR` | — | none | Server |
