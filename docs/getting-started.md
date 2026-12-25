# Getting Started

Sverust compiles **Svelte 5** pages and a native **Rust + Axum 0.8 + pure-Rust Boa** server into a single standalone executable. Node.js or Bun is only used at build time to compile `.svelte` files — **production deploys need zero JS runtime**.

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
- [API Reference](api-reference.md)
