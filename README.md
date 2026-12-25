# Sverust

[![sverust on crates.io](https://img.shields.io/crates/v/sverust?label=sverust&style=flat&logo=rust)](https://crates.io/crates/sverust)
[![cargo-sverust on crates.io](https://img.shields.io/crates/v/cargo-sverust?label=cargo-sverust&style=flat&logo=rust)](https://crates.io/crates/cargo-sverust)
[![docs.rs](https://img.shields.io/docsrs/sverust?style=flat&logo=docsdotrs)](https://docs.rs/sverust)
[![crates.io downloads](https://img.shields.io/crates/d/sverust?label=downloads&style=flat)](https://crates.io/crates/sverust)
[![Svelte 5](https://img.shields.io/badge/UI-Svelte%205-FF3E00?style=flat&logo=svelte&logoColor=white)](https://svelte.dev)
[![Rust edition 2024](https://img.shields.io/badge/Rust-edition%202024-DEA584?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![MIT license](https://img.shields.io/github/license/Karniverse/sverust?style=flat)](https://github.com/Karniverse/sverust/blob/main/LICENSE)
[![GitHub last commit](https://img.shields.io/github/last-commit/Karniverse/sverust?style=flat&logo=github)](https://github.com/Karniverse/sverust/commits/main)

**Single-binary server-rendered Svelte 5 applications on Rust + Axum 0.8 + a pure-Rust Boa worker pool.**

Sverust follows the [RustJX](https://github.com/RustJX/rustjx) architecture — Rust owns routing, data loaders (`page.rs`), redirects, metadata, APIs, static HTML embedding, and SSE cache revalidation — while swapping React 19 for **Svelte 5** and defaulting to **reused-context pure-Rust Boa workers**.

- **Zero Node.js at runtime:** Build-time compilation uses `svelte/compiler` + `esbuild`; production deploys as a single native executable.
- **Pure Rust by default:** Uses `boa_engine 0.22.0` (`default-features = false, features = ["float16", "xsum"]`) — no C compiler, no V8 download, effortless static `musl` / `aarch64` cross-compilation. Opt-in `boa-intl` feature enables `boa_engine/intl_bundled`.
- **Ultra-low memory footprint:** Defaults to **1 lazy Boa worker** (GC'd right after `server.js` init and retired after **60s idle**) and a Tokio runtime capped to `1..=4` threads. Measured on `examples/starter` (release): **1.09 MB Private** idle / **6.06 MB Private** active dynamic SSR / **3.14 MB Private** after idle retirement.
- **Fast pure-Rust SSR:** Reusing one `Context` per worker thread delivered **1.49 ms p50 (~598 req/s single-thread)** in the Day-1 spike ([spikes/boa-svelte5](https://github.com/Karniverse/sverust/tree/main/spikes/boa-svelte5)), **25× faster** than re-parsing per request.
- **Native layout wrapping:** `cargo-sverust` generates real Svelte 5 wrapper components nesting `layout.svelte` → `page.svelte` for single-pass SSR and clean hydration.

## Workspace Layout

- `crates/sverust` — Runtime engine (`App`, `Page`, `Metadata`, `RedirectKind`, `Revalidator`, `SsrWorkerPool`, `render()`, `app!()` / `assets!()` / `built_html!()`).
- `cli` — `cargo-sverust` CLI (`new`, `dev`, `build`, `check`, `bundle`, `doctor`).
- `examples/starter` — End-to-end sample app with static HTML, dynamic `page.rs` loader, interactive Svelte 5 runes, `/api/health`, `308` redirect, soft navigation, and custom 404.
- `spikes/boa-svelte5` — Day-1 proof-of-concept and fresh-vs-reused Boa benchmark.

## Quick Start (via crates.io)

```sh
cargo install cargo-sverust --locked
cargo sverust new my-app
cd my-app
npm install
cargo sverust dev
```

For project-local CLI installs without touching `~/.cargo/bin`:

```sh
cargo install cargo-sverust --locked --root .tools
./.tools/bin/cargo-sverust dev
```

## Build & Release Single Binary

```sh
# Optional: bake matching production origin for embedded static HTML
SVERUST_PUBLIC_URL=https://your-domain.com cargo sverust build
```

This bundles Svelte 5 assets, renders static HTML into `dist/static/`, and embeds everything into `target/release/<app-name>` (no Node.js or `dist/` required at runtime).

### Cross-Compiling Static Linux (`x86_64` & `aarch64`)

Add the target once with `rustup`:

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
```

Then cross-compile in one command (runs static HTML generation on the host first and automatically uses bundled `rust-lld` for `*-musl` targets — zero Docker, zero C toolchain):

```sh
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl
```

Verified static release sizes (`examples/starter`, thin LTO + stripped, default `opt-level`):

| Target | Binary Size |
| --- | :---: |
| `x86_64-pc-windows-msvc` | `11.03 MB` |
| `x86_64-unknown-linux-musl` | `9.74 MB` |
| `aarch64-unknown-linux-musl` (e.g., Orange Pi Zero 2W) | `8.18 MB` |

For even smaller binaries, add this to your app's `Cargo.toml`:

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

## Launch Flags & Memory Tuning

Override listen address, port, or worker tuning at launch (precedence: **CLI flags > env vars > `.sverust.config`**):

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
| Listen port | `--port <PORT>`, `-p` | — | `[server] port` | `3000` |
| Public origin | — | `SVERUST_PUBLIC_URL` | — | `http://<addr>` (or loopback for `0.0.0.0`/`[::]`) |
| Boa SSR workers | `--workers <N>` | `SVERUST_WORKERS` | `[server] workers` | `1` |
| Boa idle retire | `--idle-timeout <SECS>` | `SVERUST_IDLE_TIMEOUT` | — | `60` (`0` disables) |
| Tokio threads | — | `SVERUST_RUNTIME_THREADS` | — | `1..=4` |

## Quick Try (from workspace root)

```sh
cd examples/starter
npm install
cargo run --manifest-path ../../cli/Cargo.toml -- doctor
cargo run --manifest-path ../../cli/Cargo.toml -- build
```

Then run `../../target/release/sverust-starter` and open `http://127.0.0.1:3100`.

## Engine Choice (Boa Default, No V8 Needed Yet)

Sverust defaults to pure-Rust `boa_engine` with reused per-thread contexts. Because Svelte 5 compiles to lightweight string-builder functions rather than a Virtual DOM runtime, Boa delivers fast SSR with minimal idle RAM, zero C/C++ toolchains, and straightforward static `musl` / `aarch64` cross-compilation. An optional `v8` backend is deferred until real JS-heavy workloads demand JIT throughput.

## Roadmap

- GitHub Actions CI & multi-platform release workflow (`windows`, `linux-x86_64-musl`, `linux-aarch64-musl`)
- Code-split client routes for larger multi-page apps
- Optional `v8` backend (`default-features = false, features = ["v8"]`) if JS-heavy workloads require it
- Documentation guides (`docs/`) for configuration, redirects, static HTML, and `systemd` deployment
