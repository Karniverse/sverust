# Deployment & Cross-Compilation

## Prerequisites by Target / OS

| Target / Mode | Build-time Requirements | Runtime / Device Requirements | Code Signing |
| --- | --- | --- | --- |
| **Server binary** (host OS) | Rust (edition 2024) + Node.js or Bun (build-time only) | None — single standalone executable | Optional |
| **Static Linux `musl`** (`x86_64` / `aarch64`) | `rustup target add <triple>`; bundled `rust-lld` for pure Rust, or `zig` + `cargo-zigbuild` for C crates (`ring`, SQLite) — no Docker/WSL | None — static binary | Not required |
| **Windows desktop** (`new --desktop`, `pack --desktop`) | Rust + MSVC Build Tools (*Desktop development with C++* / Windows SDK) | **Microsoft Edge WebView2 Runtime** (built into Windows 11 & most Windows 10; install Evergreen Runtime if missing) | Runs unsigned locally; optional `signtool` + trusted cert to suppress SmartScreen |
| **Linux desktop** (`new --desktop`, `pack --desktop`) | Rust + Debian/Ubuntu: `sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev` *(or `libappindicator3-dev`)*; Arch: `sudo pacman -S gtk3 webkit2gtk-4.1 libayatana-appindicator` *(AppIndicator only needed for `pack --desktop` tray)* | Same GTK3 / WebKitGTK 4.1 (+ AppIndicator) runtime libraries | Not required |
| **macOS desktop** (`new --desktop`, `pack --desktop`) | Rust + Xcode Command Line Tools (`xcode-select --install`) | Built-in **WKWebView** | Optional Apple Developer ID signing/notarization for public distribution |
| **Android APK** (`pack --android`) | **JDK 17+** (`javac`, `jar`, `keytool`, `JAVA_HOME` or `PATH`) + **Android SDK** (`build-tools` w/ `aapt2`, `d8`, `zipalign`, `apksigner` and `platforms/android-*/android.jar`, `ANDROID_HOME` or `ANDROID_SDK_ROOT`) — **no Gradle, NDK, or Android Studio needed** | Built-in Android System WebView (API 24+ / Android 7.0+) | **Auto-signed** (v2+v3) via persistent `%LOCALAPPDATA%\sverust-android\debug.keystore`; override with `--keystore`, `--ks-pass`, `--ks-alias` |

> **Pack JS-runtime note:** `cargo sverust pack` only needs Node.js or Bun when it runs a source project's build script. Using `--no-build`, a single self-contained `.html` file, or an `http(s)://` URL needs **no** Node.js or Bun.
>
> **Desktop cross-compile note:** Build desktop binaries **natively per OS** (`--target *-musl` is rejected for `--desktop`; passing another OS's triple like `x86_64-unknown-linux-gnu` from Windows pauses with the required target dependencies and asks `[y/N]` before continuing). To build Linux, macOS, and Windows desktop binaries from one repo without local sysroots, copy [`docs/templates/desktop-release.yml`](templates/desktop-release.yml) into your app's `.github/workflows/`.

## Single-Binary Release Build

```sh
SVERUST_PUBLIC_URL=https://example.com cargo sverust build
```

Deploy `target/release/<app-name>` by itself — **no `node_modules/`, no `dist/`, no Node.js, and no Bun are needed on the server**.

## Static Linux Cross-Compilation (`x86_64` & `aarch64`)

Install the targets once:

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
```

Cross-compile in one command (auto-uses `cargo zigbuild` when `zig` + `cargo-zigbuild` are installed so C crates like `ring`/SQLite work natively on Windows; otherwise falls back to `cargo build` + bundled `rust-lld` for pure-Rust `*-musl` targets):

```sh
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl
```

On Windows, if your app depends on C/assembly crates (e.g. `reqwest` with `rustls-tls` → `ring`), install both tools once (no WSL or Docker needed):

```powershell
winget install zig.zig          # Note: archive extraction takes 2–5 min with no progress bar
cargo install cargo-zigbuild
# Open a new terminal so PATH picks up zig.exe, then check:
cargo sverust doctor
```

## Packing Existing Static Sites or Single HTML Files (`cargo sverust pack`)

Turn an existing static Svelte, Vite, or SvelteKit (`@sveltejs/adapter-static`) folder — or a **single self-contained `.html` file** — into one binary **without modifying the source** (no SSR, no Boa JS engine). Always pass **one** mode flag: `--server`, `--desktop`, or `--android`.

```sh
# Auto-runs npm/bun/pnpm/yarn build, detects build/ or dist/, compiles in a temp workspace
cargo sverust pack ./my-app --server --out ./out

# Skip running build, point at an existing output folder, and bake a default bind address
cargo sverust pack ./my-app/build --server --no-build --addr 0.0.0.0:8080 --name my-app --out ./out

# Pack a single self-contained .html file as a zero-JS HTTP server (served at /)
cargo sverust pack ./my-app.html --server --out ./out

# Cross-compile server binary straight to Orange Pi Zero 2W / Linux VPS
cargo sverust pack ./my-app --server --target aarch64-unknown-linux-musl --out ./out

# Wrap a folder or single self-contained .html into a standalone no-port desktop app window
# (default Sverust icon embedded in .exe, taskbar & tray; override with --icon png/jpg/ico/webp/bmp/gif)
cargo sverust pack ./my-app.html --desktop --name my-app --title "My App" --icon ./logo.png --out ./out

# Wrap any live http(s) website URL into a standalone desktop app window
cargo sverust pack https://example.com --desktop --title "Example" --icon ./logo.ico --disable-gpu --out ./out

# Pack into a tiny zero-Gradle Android APK (fullscreen by default; --target is rejected)
cargo sverust pack ./my-app.html --android --name my-app --title "My App" --icon ./logo.png --cleartext --out ./out
cargo sverust pack https://example.com --android --package com.example.app --no-fullscreen --out ./out
```

> **Strict mode checks:** Passing 0 modes, >1 mode, `--android --target <TRIPLE>`, or `--host`/`--port`/`-p`/`--addr` with `--desktop` or `--android` stops immediately with an error. Runtime flags (`--host`, `--port`/`-p`, `--addr`) remain available on `--server` binaries.
>
> **Reusable presets:** Save repeated options in `sverust-pack.toml` (auto-loaded from the input folder, or pass `--config <FILE>` / `cargo sverust pack ./my-app.pack.toml`). Relative paths resolve next to the `.toml` file, CLI flags override any field, and **0 extra bytes** are added to the output. See [CLI Flags Reference](cli-reference.md#reusable-preset-file-sverust-packtoml).

> **Need the full flag list?** Run `cargo sverust pack --help` or see the complete [CLI Flags Reference](cli-reference.md).

> **Note on `--android` mode:** Calls Android SDK build tools (`aapt2`, `d8`, `zipalign`, `apksigner`) and JDK `javac`/`jar`/`keytool` directly — **zero Gradle, zero Kotlin/AndroidX, zero NDK**. Set `JAVA_HOME` (or put JDK `bin/` on `PATH`) and `ANDROID_HOME` / `ANDROID_SDK_ROOT` (Windows also checks `%LOCALAPPDATA%\Android\Sdk`; Linux/macOS also check `~/Android/Sdk` and `~/Library/Android/sdk`). Static files live in `assets/www/` and load offline over `http://sverust.localhost/` via `shouldInterceptRequest`. Default package ID is `com.sverust.<name>` (override via `--package`). Fullscreen is enabled by default (opt out with `--no-fullscreen`). Soft-keyboard resizing (`adjustResize` + `WindowInsets.Type.ime()` padding) and `<input type="file">` pickers (`WebChromeClient.onShowFileChooser`, single & multiple files, zero storage permissions) work natively out of the box. Pass `--cleartext` to allow plain `http://`/`ws://` LAN connections (auto-enabled for `http://` URLs), `--keep-external-links` to open off-origin links inside the app WebView instead of the default browser, and optional `--inject-css <file>` / `--inject-js <file>` (merged at pack time into one asset; **0 bytes added when omitted**) to hide/modify elements on packed sites (also supported on `--desktop` via `with_initialization_script`). APKs are automatically signed (v2 + v3) using a persistent debug keystore in `%LOCALAPPDATA%\sverust-android\debug.keystore` (Linux/macOS: `~/.local/share/sverust-android/debug.keystore`) — pass `--keystore <path> --ks-pass <pass> [--ks-alias <alias>]` for your own release keystore (create one once with `keytool -genkeypair -v -keystore my-release.jks -alias mykey -keyalg RSA -keysize 2048 -validity 10000`). Sideloaded APKs still trigger Android's "Install unknown apps" / Play Protect prompt outside Google Play.

> **Note on desktop UX:** Both `pack --desktop` and `features = ["desktop"]` remember window size/position (`%LOCALAPPDATA%\sverust-desktop\<app>\window-state.json`) and open `target="_blank"` / off-origin `http(s)`/`mailto:` links in the default browser (disable with `--keep-external-links` / `.open_external_links(false)`).

> **Note on single `.html` mode:** Only that one `.html` file is embedded (mapped to `/`). Local relative assets or `<meta>`/JS redirects are not automatically scraped — if your app spans multiple local files, pass the folder instead.

> **Note on `--desktop` mode:** Uses `tao` + `wry` (+ `tray-icon` unless `--no-tray`, and `winresource` on Windows for the `.exe` icon) — no `axum`, `tokio`, `boa`, or open network port. On Windows release builds, `windows_subsystem = "windows"` suppresses the console window, and the custom origin is `http://sverust.localhost` so apps like AriaNg can reach LAN `http://` / `ws://` RPC endpoints without mixed-content blocking. Build desktop apps natively per OS (`--target *-musl` is rejected for `--desktop`). Note that the Rust host process itself is ~2–3 MB RAM, while Task Manager groups Microsoft Edge WebView2 (Chromium) child processes under the app (~60–115 MB total depending on the page's JS).

Features baked into the packed binary: `ETag` + `304 Not Modified`, `immutable` caching for `/_app/immutable/*` and `/assets/*` JS/CSS/fonts, clean URL resolution (`/about` → `/about/index.html` or `/about.html`), automatic SPA fallback (unless `404.html` exists; override with `--spa` / `--no-spa`), `HEAD` support, `nosniff`, and `-p`/`--port`/`--host`/`--addr` flags. Dynamic SvelteKit Node server builds (`build/index.js` without HTML files) are rejected cleanly with guidance to switch to `@sveltejs/adapter-static`.

Outputs:
- `target/x86_64-unknown-linux-musl/release/<app-name>`
- `target/aarch64-unknown-linux-musl/release/<app-name>`

### Verified Release Sizes (`examples/starter`)

| Target | Size (thin LTO + stripped) |
| --- | :---: |
| `x86_64-pc-windows-msvc` | `11.03 MB` |
| `x86_64-unknown-linux-musl` | `9.74 MB` |
| `aarch64-unknown-linux-musl` (Orange Pi Zero 2W) | `8.18 MB` |

Optional size-focused release profile in `Cargo.toml`:

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

### Windows Global Linker Tip (Optional)

If you want plain `cargo build --release --target ...-musl` (outside `cargo sverust build`) to work in every pure-Rust repo on Windows without env vars, configure `rust-lld.exe` once in `%USERPROFILE%\.cargo\config.toml`:

```toml
[target.x86_64-unknown-linux-musl]
linker = "C:\\Users\\<YOU>\\.rustup\\toolchains\\stable-x86_64-pc-windows-msvc\\lib\\rustlib\\x86_64-pc-windows-msvc\\bin\\rust-lld.exe"

[target.aarch64-unknown-linux-musl]
linker = "C:\\Users\\<YOU>\\.rustup\\toolchains\\stable-x86_64-pc-windows-msvc\\lib\\rustlib\\x86_64-pc-windows-msvc\\bin\\rust-lld.exe"
```

## Runtime Launch Flags & Environment Variables

Precedence: **CLI flags > env vars > `.sverust.config` / defaults**

| Flag | Env / Config | Default | Purpose |
| --- | --- | --- | --- |
| `--addr` | `SVERUST_ADDR`<br>`[server] host` + `port` | `127.0.0.1:3000` | Full bind address |
| `--host` | `[server] host` | `127.0.0.1` | Bind host (`0.0.0.0`/`[::]` falls back to loopback canonical URL) |
| `--port`, `-p` | `SVERUST_PORT`<br>`[server] port` | `3000` | Bind port (`0..=65535`) |
| `--public-url` | `SVERUST_PUBLIC_URL`<br>`[server] public_url` | `http://<addr>` | Canonical origin (match build + runtime for static HTML) |
| `--workers` | `SVERUST_WORKERS`<br>`[server] workers` | `1` | Persistent Boa worker threads |
| `--idle-timeout` | `SVERUST_IDLE_TIMEOUT`<br>`[server] idle_timeout` | `60` | Idle retirement seconds (`0` disables) |
| `--runtime-threads` | `SVERUST_RUNTIME_THREADS`<br>`[server] runtime_threads` | `1..=4` | Built-in Tokio worker threads |
| — | `SVERUST_STATIC_HTML`<br>`static_html` | enabled | Set `0` to bypass static HTML |
| — | `SVERUST_STATIC_DIR` | none | External prerender manifest dir |

## `systemd` Service Example (Linux / ARM64)

```ini
[Unit]
Description=My Sverust App
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=www-data
WorkingDirectory=/opt/my-app
Environment=SVERUST_PUBLIC_URL=https://example.com
ExecStart=/opt/my-app/my-app --host 127.0.0.1 --port 3000
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
```

Put Caddy or Nginx in front for TLS termination, forwarding `http://127.0.0.1:3000`.
