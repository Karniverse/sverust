# Sverust Brand Guide

Official mark: **Crate S-Core** — two forged 30° isometric hex brackets clamping an ember **`S`** core, representing **Svelte 5 compiled inside a single Rust binary**.

## Color Palette

| Token | HEX | RGB | Use |
| --- | --- | --- | --- |
| **Graphite** | `#181A20` | `24, 26, 32` | Brackets & wordmark on light backgrounds; app-icon / avatar tile |
| **Ember** | `#E84D1C` | `232, 77, 28` | `S` core on light backgrounds; accent / mono-ember mark |
| **Chalk** | `#F4F5F7` | `244, 245, 247` | Brackets & wordmark on dark backgrounds |
| **Ember (Dark BG)** | `#F05A28` | `240, 90, 40` | Slightly lifted `S` core for dark themes (`#0D1117` / `#181A20`) |

## Files

- **Symbols:** `sverust-symbol.svg` (light bg), `sverust-symbol-dark.svg` (dark bg), `sverust-symbol-black.svg`, `sverust-symbol-white.svg`, `sverust-symbol-mono-ember.svg`
- **Icons & avatars:** `sverust-symbol-app-icon.svg` (rounded dark badge), `sverust-avatar-square.svg` (full-bleed square for circle-crop avatars), `github-avatar-512.png` (ready to upload to GitHub / crates.io)
- **Horizontal lockups:** `sverust-lockup-light.svg`, `sverust-lockup-dark.svg`, `sverust-lockup-black.svg`, `sverust-lockup-white.svg`
- **Stacked lockups:** `sverust-stacked-light.svg`, `sverust-stacked-dark.svg`
- **Wordmark only:** `sverust-wordmark-light.svg`, `sverust-wordmark-dark.svg`
- **Web / PWA icons (`web/`):** `favicon.svg`, `favicon.ico` (16/32/48), `favicon-16.png`, `favicon-32.png`, `favicon-48.png`, `apple-touch-icon.png` (180), `icon-192.png`, `icon-512.png`, `maskable-512.png`, `site.webmanifest`, `head-snippet.html`

## Clear Space & Minimum Sizes

- **Clear space:** Maintain at least `0.25×` symbol height around all sides of the mark or lockup.
- **Minimum symbol size:** `16 px` digital (use `web/favicon.svg` or `web/favicon.ico` on dark/light tabs).
- **Minimum horizontal lockup width:** `120 px` digital.
- **Built-in fallback:** `cargo-sverust`'s `pack --desktop` / `pack --android` default icon (`cli/src/icon.rs`) renders this same mark on `#181A20`.

## Usage Rules

- Always use `*-dark.svg` on dark backgrounds (`#0D1117`, `#181A20`, etc.) so brackets stay crisp.
- Do **not** stretch, rotate, add drop shadows/gradients, change bracket-to-core angles, or retype `sverust` in an unrelated font.
- For one-color printing/badges, use `sverust-symbol-black.svg` or `sverust-symbol-white.svg`.
