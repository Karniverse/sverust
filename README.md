# Sverust

**Single-binary server-rendered Svelte 5 applications on Rust + Axum 0.8 + a pure-Rust Boa worker pool.**

Sverust follows the [RustJX](https://github.com/RustJX/rustjx) architecture — Rust owns routing, data loaders (`page.rs`), redirects, metadata, APIs, static HTML embedding, and SSE cache revalidation — while swapping React 19 for **Svelte 5** and defaulting to **reused-context pure-Rust Boa workers**.

- **Zero Node.js at runtime:** Build-time compilation uses `svelte/compiler` + `esbuild`; production deploys as a single native executable.
- **Pure Rust by default:** Uses `boa_engine 0.22.0` (`default-features = false, features = ["float16", "xsum"]`) — no C compiler, no V8 download, effortless static `musl` / `aarch64` cross-compilation. Opt-in `boa-intl` feature enables `boa_engine/intl_bundled`.
- **Fast pure-Rust SSR:** Reusing one `Context` per worker thread delivered **1.49 ms p50 (~598 req/s single-thread)** in the Day-1 spike ([spikes/boa-svelte5](https://github.com/Karniverse/sverust/tree/main/spikes/boa-svelte5)), **25× faster** than re-parsing per request.
- **Native layout wrapping:** `cargo-sverust` generates real Svelte 5 wrapper components nesting `layout.svelte` → `page.svelte` for single-pass SSR and clean hydration.

## Workspace Layout

- `crates/sverust` — Runtime engine (`App`, `Page`, `Metadata`, `RedirectKind`, `Revalidator`, `SsrWorkerPool`, `app!()` / `assets!()` / `built_html!()`).
- `cli` — `cargo-sverust` CLI (`new`, `dev`, `build`, `bundle`, `doctor`).
- `examples/starter` — End-to-end sample app with static HTML, dynamic `page.rs` loader, interactive Svelte 5 runes, `/api/health`, `308` redirect, soft navigation, and custom 404.
- `spikes/boa-svelte5` — Day-1 proof-of-concept and fresh-vs-reused Boa benchmark.

## Quick Try (from workspace root)

```sh
cd examples/starter
npm install
cargo run --manifest-path ../../cli/Cargo.toml -- doctor
cargo run --manifest-path ../../cli/Cargo.toml -- build
```

Then run the built executable (`../../target/release/sverust-starter`) and open `http://127.0.0.1:3100`.

## Roadmap

- Optional `v8` backend (`default-features = false, features = ["v8"]`)
- Optional `tsc` / `svelte-check` command (`cargo sverust check`)
- File watcher / auto-reload in `cargo sverust dev`
- Code-split client routes for larger multi-page apps
- Linux `musl` / `aarch64` cross-compile binary size & RSS benchmark
- Publish `sverust` and `cargo-sverust` to crates.io once v0.1 API stabilizes (both names verified free as of 2026-12-25)
