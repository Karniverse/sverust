# Routing & Loaders

Sverust uses file-based routing under `app/` for pages and programmatic Axum routers for APIs and redirects.

## File Discovery Rules

Every `page.svelte` under `app/` (ignoring dot-prefixed directories) registers a `GET` route:

| File | Route |
| --- | --- |
| `app/page.svelte` | `/` |
| `app/about/page.svelte` | `/about` |
| `app/items/[slug]/page.svelte` | `/items/{slug}` |
| `app/[locale]/docs/page.svelte` | `/{locale}/docs` |

- Dynamic segment names `[name]` must match `^[A-Za-z_][A-Za-z0-9_]*$`.
- Catch-all segments `[...rest]` are rejected in file routing — use `App::api` (e.g., `/files/{*rest}`) for catch-alls.
- `app/style.css` is required and is combined with Svelte scoped component styles into one hashed stylesheet.
- `app/not-found.svelte` is optional; when present, 404 responses render it wrapped in the root `app/layout.svelte` with `robots: noindex`.

## Layouts

Every `layout.svelte` from `app/` down to the page directory is nested automatically outermost → innermost via generated wrapper `.svelte` components (single-pass SSR and clean hydration, no raw-snippet seam).

Each layout receives `path`, `locale`, `params`, and `children`:

```svelte
<script>
  let { path = '/', locale = 'en', children } = $props();
</script>

<nav data-locale={locale}>
  <a href="/" class={path === '/' ? 'active' : ''} data-sverust-link data-sverust-prefetch>Home</a>
</nav>

<main>{@render children?.()}</main>
```

## Props Contract & Sibling `page.rs`

- **Without `page.rs`:** `page.svelte` receives `{ params }` (and the route is automatically eligible for build-time static HTML).
- **With `page.rs`:** `page.svelte` receives whatever JSON value `page.render(props, metadata)` serializes, spread directly as top-level props.

Sibling `page.rs` must expose `pub(super) async fn load(page: Page, ...) -> Response` (any Axum extractor works alongside `page: Page`):

```rust
use axum::extract::Path;
use axum::response::Response;
use sverust::{Metadata, Page};

pub(super) async fn load(page: Page, Path(slug): Path<String>) -> Response {
    page.session_independent()
        .meta_name("author", "sverust")
        .render(
            serde_json::json!({ "slug": slug, "title": format!("Item {slug}") }),
            Metadata::title(format!("Item — {slug}"))
                .description(format!("Details for {slug}")),
        )
        .await
}
```

## Locale Segments (`[locale]`)

A `[locale]` parameter is validated automatically against `default_locale` and `supported_locales` in `.sverust.config` (or `App::supported_locales`). Unsupported tags return `page.not_found()` (`404` + `robots: noindex`).

## APIs & Redirects

Mount custom Axum handlers in `src/main.rs` alongside `sverust::app!()`:

```rust
use axum::{Json, routing::get};
use sverust::{Metadata, RedirectKind};

fn main() -> std::io::Result<()> {
    sverust::app!()
        .layout_metadata("/", Metadata::title("My App"))
        .api(
            "/api/health",
            get(|| async { Json(serde_json::json!({ "status": "ok" })) }),
        )
        .redirect("/old/{slug}", "/items/{slug}", RedirectKind::Permanent)
        .serve()
}
```

- `RedirectKind::Temporary` → `307`, `Permanent` → `308`, `SeeOther` → `303`.
- Incoming query strings are preserved automatically.
- Destinations must be local paths starting with `/` (no `//`, `..`, `?`, `#`, or `\`).

## Reserved Paths & Safety Checks

- Reserved paths: `/_sverust/revalidation` and `/assets/sverust-v1-*`.
- `App::try_into_router()` checks for conflicting capture parameter names across all pages, APIs, and redirects (e.g., `/items/{slug}` vs `/items/{id}`) and returns `InvalidInput` before binding.

## Soft SPA Navigation

Plain `<a href="/about">` triggers a full browser load. Opt into soft navigation per link:

```svelte
<a href="/about" data-sverust-link>About</a>
<a href="/about" data-sverust-link data-sverust-prefetch>About</a>
```
