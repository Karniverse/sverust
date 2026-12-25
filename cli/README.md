# cargo-sverust

CLI for creating, developing, validating, and building single-binary [Sverust](https://crates.io/crates/sverust) (Rust + Axum 0.8 + Svelte 5 SSR) applications.

## Install

```sh
cargo install cargo-sverust --locked
```

## Quick Start

```sh
cargo sverust new my-app
cd my-app
npm install
cargo sverust dev
```

## Commands

| Command | Description |
| --- | --- |
| `cargo sverust new [name]` | Scaffold a new Sverust application |
| `cargo sverust dev [options]` | Bundle, run debug server, and auto-restart on edits (`--no-watch`, `--port`/`-p`, `--host`, `--addr`) |
| `cargo sverust build [--target TRIPLE]` | Bundle, generate static HTML on host, and compile release binary (auto-uses bundled `rust-lld` for `*-musl`) |
| `cargo sverust check` | Validate config/routes and run local `svelte-check` / `tsc` |
| `cargo sverust bundle [--release]` | Generate `dist/` bundles and Rust modules without `cargo build` |
| `cargo sverust doctor` | Validate toolchain, `.sverust.config`, dependencies, and routes |

## Requirements

- Rust toolchain (edition 2024)
- Node.js (used at build time for `svelte/compiler` and `esbuild`; production runs as a single native executable)

## License

MIT — see [repository](https://github.com/Karniverse/sverust).
