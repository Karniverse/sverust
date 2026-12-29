# API Reference

## Macros

- `sverust::app!()` — Discovers routes from `dist/routes.rs`, embeds `dist/assets.rs`, and attaches `dist/static-html.rs`.
- `sverust::app!("fr")` — Same, overriding default locale.
- `sverust::assets!()` — Returns generated `sverust::Assets` for manual `App::new(...)`.
- `sverust::built_html!(app)` — Attaches generated `dist/static-html.rs` to an explicitly constructed `App`.

## `App`

```rust
App::new(default_locale: &str, assets: Assets) -> App
```

### Builder Methods
- `.default_address(addr)` — Fallback bind address before env/flags.
- `.default_public_url(url)` — Fallback canonical public URL before `SVERUST_PUBLIC_URL` / `--public-url`.
- `.supported_locales(iter)` — Allowed `{locale}` tags (default locale is always allowed).
- `.page(route, handler)` — Register `GET` Axum handler for a compiled page route.
- `.file_page(route)` — Register loader-free page route (`{ params }`).
- `.api(route, MethodRouter<Site>)` — Register API route (any HTTP method, supports `{*rest}`).
- `.redirect(source, destination, RedirectKind)` — Register local redirect preserving query strings.
- `.layout_metadata(route, Metadata)` — Segment-inherited metadata defaults (`"/"`, `"/blog"`, ...).
- `.client_cache(Duration)` — Default client router cache TTL (default `Duration::ZERO`).
- `.schema_version(version)` — Mix props schema version into `build_id`.
- `.retain_assets(Assets)` — Keep serving prior release content-addressed assets.
- `.with_boa_workers(count)` — Number of persistent Boa workers (default `1`).
- `.with_boa_idle_timeout(Duration)` — Idle retirement timeout (default `60s`; `Duration::ZERO` disables).
- `.with_runtime_threads(count)` — Built-in Tokio runtime threads (default `1..=4`).
- `.page_concurrency(count)` — Max concurrent dynamic page routes (default: logical cores).
- `.page_queue(capacity, timeout)` — Bounded wait queue; saturated/expired returns `503`.
- `.stream_limit(limit)` — Max concurrent SSE revalidation streams (default `256`).
- `.shutdown_timeout(Duration)` — Bounded graceful drain timeout (default `30s`).
- `.with_static_html(StaticHtmlBundle)` / `.with_static_dir(path)` / `.with_public_assets(&[PublicAsset])` / `.with_client_chunks(&[PublicAsset])` / `.static_html_enabled(bool)` / `.static_paths_config(iter)`.
- `.with_sitemap()` / `.sitemap_paths(iter)` / `.with_robots_txt(content)` / `.robots_allow_all()` — Built-in `/sitemap.xml` (XML-escaped) and `/robots.txt` routes (`Sitemap:` line added automatically when sitemap is enabled).
- `.with_security_headers()` — Baseline `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy`, and `Permissions-Policy` middleware (leaves existing route headers intact).
- `.with_health_check()` — Built-in `GET /healthz` returning `{"ok":true,"build_id":"...","workers":N}` with `Cache-Control: no-store`.
- Feature `compression` (`features = ["compression"]`): opt-in `gzip` + `brotli` response compression via `tower-http` (automatically skips `text/event-stream` SSE).
- `.extension(value)` — Inject typed shared state (`axum::Extension<T>`) across pages, APIs, and 404s.
- `.layer(layer)` — Attach any Tower/Axum middleware layer across pages, APIs, static hits, public files, and 404s.
- `.revalidator() -> Revalidator` — Obtain cloneable SSE invalidation handle.
- `.static_paths() -> Vec<String>` — Concrete loader-free routes (with locale variants) + explicit `static_paths`.

### Entry Points
- `.serve()` / `.serve_at(addr)` — Built-in multi-threaded Tokio server with Ctrl+C shutdown (`SSR_STACK_SIZE = 8 MiB`).
- `.serve_with_shutdown(addr, fut)` — Private Tokio runtime, caller-owned shutdown, no signal handler.
- `.serve_async_with_shutdown(addr, fut).await` — Run inside an existing Tokio runtime.
- `.into_router(url)` / `.try_into_router(url)` — Embed inside a custom Axum host.
- `App::is_static_build()` / `.run_static_build().await` / `.prerender(url, paths, dir).await`.

## `Page` (Axum Extractor)

- `.locale() -> &str` / `.params() -> &BTreeMap<String, String>`
- `.lang(tag)` — Override `<html lang>` and active locale.
- `.meta_name(name, content)` / `.meta_property(property, content)` — Escaped `<meta>` tags.
- `.json_ld(&Value)` — Escaped `<script type="application/ld+json">`.
- `.session_independent()` — Required for client cache reuse and `static_paths` prerendering.
- `.server_only()` — Zero-JS output (`204` on soft-nav JSON).
- `.cache_control(HeaderValue)` / `.client_cache(Duration)`.
- `.render(props, metadata).await -> Response` / `.not_found().await -> Response`.

## `Metadata`

All fields `Option<String>` (plain text, HTML-escaped; `Some` overrides inherited parent fields):
`title`, `description`, `canonical`, `robots`, `og_title`, `og_description`, `og_image`.
Shorthand: `Metadata::title("...")`, `.description("...")`, `.canonical("...")`, `.robots("...")`, `.og_image("...")`.

## `Revalidator`

- `.revalidate_path(path) -> Result<(), InvalidRevalidationPath>`
- `.revalidate_all()`
- `.close_streams()`

## Optional Desktop Window (`features = ["desktop"]`)

Off by default so server builds pull zero GUI/WebView dependencies. Uses OS WebView (`wry` + `tao`: WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux) with **zero open network ports** — requests (`http://sverust.localhost/...` / `sverust://localhost/...`) dispatch directly in memory into the Axum router via `wry`'s async custom protocol (`tower::ServiceExt::oneshot`).

- `app.serve_desktop() -> io::Result<()>` — Open default `1024x720` window (build-time `--sverust-build-html` / `--sverust-prerender` flags still delegate to `App::serve()`).
- `app.serve_desktop_with(DesktopOptions) -> io::Result<()>` — Customize window:
  - `DesktopOptions::new(title)`
  - `.size(width, height)` / `.min_size(width, height)`
  - `.resizable(bool)` / `.maximized(bool)` / `.fullscreen(bool)` / `.always_on_top(bool)` / `.start_hidden(bool)` / `.devtools(bool)` / `.disable_gpu(bool)`
  - `.background_color(r, g, b)` / `.user_agent(ua)`
  - `.remember_window(bool)` (default `true`; preserves maximized state) / `.open_external_links(bool)` (default `true`) / `.single_instance(bool)` (default `false`)
  - `.initial_path("/dashboard")`

Note: custom-protocol responses are buffered in memory (up to `64 MiB` per response), and `/_sverust/revalidation` returns `204 No Content` so `EventSource` does not hang or reconnect.

## `Site` & Helpers

- `Site` accessors: `.assets()`, `.build_id()`, `.public_url()`, `.default_locale()`, `.is_supported_locale()`, `.default_client_cache()`, `.renderer()`, `.revalidator()`.
- `sverust::render(server_js, &SsrRequest) -> Result<SsrOutput, SsrError>` — standalone one-shot Boa render.
- Constants: `SSR_STACK_SIZE` (`8 MiB`), `PAGE_JSON_MEDIA_TYPE` (`"application/vnd.sverust.page+json"`), `REVALIDATION_PATH` (`"/_sverust/revalidation"`), `DEFAULT_IDLE_TIMEOUT` (`60s`).
