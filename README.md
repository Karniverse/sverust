# Sverust

**Single-binary server-rendered Svelte 5 applications on Rust + Axum 0.8 + a pure-Rust Boa worker pool.**

Sverust follows the [RustJX](https://github.com/RustJX/rustjx) architecture — Rust owns routing, data loaders (`page.rs`), redirects, metadata, APIs, static HTML embedding, and SSE cache revalidation — while swapping React 19 for **Svelte 5** and defaulting to **reused-context pure-Rust Boa workers**.

- **Zero Node.js at runtime:** Build-time compilation uses `svelte/compiler` + `esbuild`; production deploys as a single native executable.
- **Pure Rust by default:** Uses `boa_engine 0.22.0` (`default-features = false, features = ["float16", "xsum"]`) — no C compiler, no V8 download, effortless static `musl` / `aarch64` cross-compilation. Opt-in `boa-intl` feature enables `boa_engine/intl_bundled`.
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

## Quick Try (from workspace root)

```sh
cd examples/starter
npm install
cargo run --manifest-path ../../cli/Cargo.toml -- doctor
cargo run --manifest-path ../../cli/Cargo.toml -- build
```

Then run the built executable (`../../target/release/sverust-starter`) and open `http://127.0.0.1:3100`.

## Engine Choice (Boa Default, No V8 Needed Yet)

Sverust defaults to pure-Rust `boa_engine` with reused per-thread contexts. Because Svelte 5 compiles to lightweight string-builder functions rather than a Virtual DOM runtime, Boa delivers fast SSR with minimal idle RAM, zero C/C++ toolchains, and straightforward static `musl` / `aarch64` cross-compilation. An optional `v8` backend is deferred until real JS-heavy workloads demand JIT throughput.

## Roadmap

- Code-split client routes for larger multi-page apps
- Optional `v8` backend (`default-features = false, features = ["v8"]`) if JS-heavy workloads require it
- Linux `musl` / `aarch64` CI matrix and RSS benchmark
- Documentation guides (`docs/`) for configuration, redirects, static HTML, and deployment
