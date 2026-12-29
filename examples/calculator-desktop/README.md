# Sverust Calculator (Offline Zero-Port Desktop Example)

A tiny, 100%-offline **Rust + Svelte 5** desktop calculator running with **zero open network ports** (`wry` + `tao` custom protocol → Axum `POST /api/eval`), dark first-paint background (`.background_color(14, 16, 21)`), and `.single_instance(true)`.

## Run

```sh
cd examples/calculator-desktop
npm install   # or: bun install
cargo sverust dev
```

Or build as a standalone headless HTTP server instead:

```sh
cargo build --release --no-default-features
```
