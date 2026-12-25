# Rendering, Memory & Caching

## Pure-Rust Boa Worker Pool

Sverust defaults to `boa_engine 0.22.0` (`default-features = false, features = ["float16", "xsum"]`) — zero C compiler, zero V8 archive download, and clean static `musl` / `aarch64` cross-compilation.

Each worker thread holds **one reused `boa_engine::Context`**, avoiding per-request bundle parsing:

- **Lazy startup:** Static-only apps never spawn Boa until the first dynamic request hits.
- **1 worker default:** Each Boa context holds ~4.5 MB of realm/builtins/bytecode state, so Sverust defaults to `1` worker instead of spawning one per CPU core.
- **Immediate GC:** `boa_engine::gc::force_collect()` runs right after evaluating `server.js` and after dropping `Context` on worker exit.
- **Idle retirement:** Workers drop their `Context` and exit after **60 seconds** of inactivity (`DEFAULT_IDLE_TIMEOUT`), transparently respawning on the next dynamic request. Pass `--idle-timeout 0` (or `Duration::ZERO`) to keep workers warm indefinitely.
- **Bounded Tokio runtime:** Built-in `serve()` caps Tokio worker threads to `1..=4` (override via `App::with_runtime_threads()` or `SVERUST_RUNTIME_THREADS`).

### Verified Memory Footprint (`examples/starter`)

| Scenario | Private Memory | Working Set | Threads |
| --- | :---: | :---: | :---: |
| Idle / static-only (release) | `1.09 MB` | `6.18 MB` | `8` |
| Active dynamic SSR (release, 1 Boa) | `6.06 MB` | `14.55 MB` | `9` |
| After idle retirement (release) | `3.14 MB` | `11.70 MB` | `8` |
| Real Orange Pi Zero 2W (`aarch64`) | `3.26 MiB` observed | — | — |

### `Intl` Support

To enable bundled ICU/ECMA-402 `Intl` APIs in Boa:

```toml
[dependencies]
sverust = { version = "0.2", features = ["boa-intl"] }
```

### SSR Gotchas

Avoid accessing browser-only globals (`window`, `document`, `localStorage`) during top-level component evaluation. Guard them with `typeof window !== 'undefined'` or place them inside `onMount` / `$effect`.

## Zero-JS Pages (`server_only()`)

Emit pure HTML + CSS with no hydration payload, client script, or SSE connection:

```rust
page.server_only()
    .render(props, Metadata::title("Static Article"))
    .await
```

Soft-navigation fetches (`Accept: application/vnd.sverust.page+json`) to a `server_only` page return `204 No Content`, causing the client router to perform a clean full document load.

## Client Router Cache & SSE Revalidation

Client-side caching is **disabled by default**. To enable caching for a page, **both** of the following are required:

1. A non-zero TTL via `app.client_cache(Duration::from_secs(60))` or `page.client_cache(...)`.
2. `page.session_independent()`, plus a `Cache-Control` header without `no-store` / `no-cache`.

Invalidate cached entries on demand from Rust via `Revalidator`:

```rust
let revalidator = app.revalidator();
revalidator.revalidate_path("/items/boa-engine")?;
revalidator.revalidate_all();
```

Clients open `/_sverust/revalidation?since=<cursor>` lazily (only when a cached response is stored or a `[data-sverust-prefetch]` link is on the page). Manual browser-side eviction is available at `window.Sverust?.clearPageCache(url?)`.

On graceful shutdown, `Revalidator::close_streams()` immediately broadcasts `Close` to terminate open SSE streams so drain completes within `shutdown_timeout`.

## Backpressure (`page_queue`)

Bound concurrent dynamic page routes (both loader execution and SSR rendering; static HTML hits bypass it):

```rust
app.page_concurrency(4)
   .page_queue(16, Duration::from_secs(10))
```

Requests exceeding capacity or wait timeout receive HTTP `503 Service Unavailable`.

## Standalone Rendering

For build scripts, tests, or custom tooling outside `SsrWorkerPool`, call `sverust::render(server_js, &request)` directly (runs on a dedicated `SSR_STACK_SIZE` thread).
