# Deployment & Cross-Compilation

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

Turn an existing static Svelte, Vite, or SvelteKit (`@sveltejs/adapter-static`) folder — or a **single self-contained `.html` file** (like AriaNg AllInOne) — into one binary **without modifying the source**:

```sh
# Auto-runs npm/bun/pnpm/yarn build, detects build/ or dist/, compiles in a temp workspace
cargo sverust pack ../my-svelte-site --out ./out

# Skip running build and point directly at an existing output folder
cargo sverust pack ../my-svelte-site/build --no-build --name my-site --out ./out

# Pack a single self-contained .html file (served at /; must NOT rely on missing local files)
cargo sverust pack ./AriaNg.html --out ./out

# Wrap a folder or single self-contained .html into a standalone no-port desktop app window
# (default Sverust icon embedded in .exe, taskbar & tray; override with --icon png/jpg/ico/webp/bmp/gif)
cargo sverust pack ./AriaNg.html --desktop --name ariang --title "AriaNg" --icon ./logo.png --out ./out

# Wrap any live http(s) website URL into a standalone desktop app window
# (add --disable-gpu if WebView2 turns blank/crashes on a GPU driver; runtime --disable-gpu / --enable-gpu also work)
cargo sverust pack https://example.com --desktop --title "Example" --icon ./logo.ico --disable-gpu --out ./out

# Pack into a tiny zero-Gradle Android APK (uses aapt2 + javac + d8 + zipalign + apksigner directly; fullscreen by default)
cargo sverust pack ./AriaNg.html --android --name ariang --title "AriaNg" --icon ./logo.png --cleartext --out ./out
cargo sverust pack https://example.com --android --package com.example.app --no-fullscreen --out ./out

# Cross-compile server binary straight to Orange Pi Zero 2W / Linux VPS
cargo sverust pack ../my-svelte-site --target aarch64-unknown-linux-musl --out ./out
```

> **Note on `--android` mode:** Calls Android SDK build tools (`aapt2`, `d8`, `zipalign`, `apksigner`) and JDK `javac`/`jar`/`keytool` directly — **zero Gradle, zero Kotlin/AndroidX, zero NDK**. Static files live in `assets/www/` and load offline over `http://sverust.localhost/` via `shouldInterceptRequest`. Default package ID is `com.sverust.<name>` (override via `--package`). Fullscreen is enabled by default (opt out with `--no-fullscreen`). Pass `--cleartext` to allow plain `http://`/`ws://` LAN connections (auto-enabled for `http://` URLs). Uses a persistent dev keystore in `%LOCALAPPDATA%\sverust-android\debug.keystore` unless `--keystore <path> --ks-pass <pass> [--ks-alias <alias>]` is supplied.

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

| Flag | Env Var | `.sverust.config` | Default | Purpose |
| --- | --- | --- | --- | --- |
| `--addr <HOST:PORT>` | `SVERUST_ADDR` | `[server] host` + `port` | `127.0.0.1:3000` | Full bind address |
| `--host <HOST>` | — | `[server] host` | `127.0.0.1` | Bind host (`0.0.0.0` / `[::]` allowed without `SVERUST_PUBLIC_URL`; prints notice and uses loopback canonical URL) |
| `--port <PORT>`, `-p` | `SVERUST_PORT` | `[server] port` | `3000` | Bind port (`0..=65535`) |
| `--public-url <URL>` | `SVERUST_PUBLIC_URL` | `[server] public_url` | `http://<addr>` | Canonical origin (set identically at build + runtime for static HTML hits) |
| `--workers <N>` | `SVERUST_WORKERS` | `[server] workers` | `1` | Persistent Boa worker threads |
| `--idle-timeout <SECS>` | `SVERUST_IDLE_TIMEOUT` | `[server] idle_timeout` | `60` | Idle retirement timeout (`0` disables) |
| `--runtime-threads <N>` | `SVERUST_RUNTIME_THREADS` | `[server] runtime_threads` | `1..=4` | Built-in Tokio worker thread count |
| — | `SVERUST_STATIC_HTML` | `static_html` | enabled | Set `0` to bypass embedded/external static HTML |
| — | `SVERUST_STATIC_DIR` | — | none | External prerender manifest directory |
| — | `SVERUST_RUNTIME_THREADS` | `1..=4` | Built-in Tokio worker thread count |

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
