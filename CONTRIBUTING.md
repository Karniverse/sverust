# Contributing to Sverust

Thanks for contributing to **Sverust**! The project aims to stay **small, pure-Rust by default, low-memory, and zero-dependency at runtime**.

## Design Principles
- **Lowest possible runtime RAM:** Avoid heavy default dependencies; put opt-in features behind Cargo flags (`desktop`, `compression`, `boa-intl`) and avoid emitting code/assets in `pack` when flags aren't used.
- **No required Docker / WSL / Gradle:** Cross-compiles use `rust-lld` / `cargo-zigbuild`; Android packing drives SDK tools directly.
- **Zero warnings:** All tests and `cargo doc` must pass with clean output.

## Local Development & Verification

```sh
# Run runtime & CLI tests (mirrors CI)
cargo test -p sverust --features "desktop,compression"
cargo test -p cargo-sverust

# Check cross-compile target
cargo check -p sverust --target aarch64-unknown-linux-musl

# Verify docs build cleanly
cargo doc -p sverust --no-deps
cargo doc -p sverust --features "desktop,compression" --no-deps

# Rebuild the Cloudflare Pages docs site locally
node site/build.mjs

# Run end-to-end pack regression checks (HTTP, Desktop, Android APK)
powershell -ExecutionPolicy Bypass -File scripts/smoke-pack.ps1
```

## Updating Docs & CLI Help
When adding or changing CLI flags, config keys, or public `App` / `DesktopOptions` APIs, please update:
- `cli/src/main.rs` (`help_for_subcommand`)
- `docs/cli-reference.md`, `docs/api-reference.md`, or `docs/deployment.md`
- `cli/README.md` and `README.md` (when user-facing)
- `CHANGELOG.md`

## Pull Requests
- Keep PRs focused and small.
- Avoid committing `target/`, `node_modules/`, `dist/`, `site/dist/`, or local keystores/secrets.
- Include exact test output and, for `pack --android` / `pack --desktop` changes, note output binary/APK size impact.
