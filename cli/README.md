# cargo-sverust

CLI for creating, developing, validating, and building single-binary [Sverust](https://crates.io/crates/sverust) (Rust + Axum 0.8 + Svelte 5 SSR) applications.

## Install

```sh
# Global
cargo install cargo-sverust --locked

# Or project-local (keeps ~/.cargo/bin clean)
cargo install cargo-sverust --locked --root .tools
```

## Quick Start

```sh
cargo sverust new my-app       # Full starter (/ + offline /docs) + interactive PM prompt (Enter = npm)
cd my-app
cargo sverust dev
```

## Commands

| Command | Description |
| --- | --- |
| `cargo sverust new [name] [opts]` | Scaffold full, `--minimal`, or `--desktop` (zero-port offline Rust + Svelte 5 window) app; interactive PM picker (`--pm <npm\|bun\|pnpm\|yarn\|none>`, `--no-install`, `-y`/`--yes`) |
| `cargo sverust dev [options]` | Auto-prompt missing deps, warn on `Cargo.lock` `sverust` mismatch, bundle, run debug server, and auto-restart on edits (`--no-watch`, `--no-install`, `--pm`, `-y`, `--port`/`-p`, `--host`, `--addr`, `--public-url`, `--workers`, `--idle-timeout`, `--runtime-threads`) |
| `cargo sverust build [--target TRIPLE]` | Bundle, generate static HTML on host, and compile release binary (auto-uses `cargo zigbuild` / bundled `rust-lld`) |
| `cargo sverust pack [src] [options]` | Pack a static folder, single self-contained `.html` file, or `http(s)://` URL into a zero-JS HTTP binary, `--desktop` no-port window (icon/tray/state/external-links/`--disable-gpu`), or zero-Gradle `--android` APK (fullscreen default, `--package`, `--cleartext`, `--no-fullscreen`, `--keystore`) |
| `cargo sverust check` | Validate config/routes and run local `svelte-check` / `tsc` |
| `cargo sverust bundle [--release]` | Generate `dist/` bundles and Rust modules without `cargo build` |
| `cargo sverust doctor [--check-updates]` | Validate toolchain, JS runtimes (`node`/`bun`), package managers, Android SDK, `.sverust.config`, deps, routes, and optionally check crates.io for CLI updates |

## Requirements

- Rust toolchain (edition 2024)
- Node.js **or** Bun (used only at build time for `svelte/compiler` and `esbuild`; production runs as a single native executable)

## Documentation

Full guides: https://github.com/Karniverse/sverust/tree/main/docs

## License

MIT — see [repository](https://github.com/Karniverse/sverust).
