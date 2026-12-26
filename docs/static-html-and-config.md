# Static HTML & Configuration

## `.sverust.config`

Optional TOML file at the app root. Unknown keys fail the build cleanly instead of being silently ignored. Top-level keys must appear before `[server]` and `[i18n]`.

```toml
static_html = true
static_paths = ["/items/boa-engine"]

[server]
host = "127.0.0.1"
port = 3000
public_url = "https://example.com" # Optional; overridden by SVERUST_PUBLIC_URL / --public-url
workers = 1                        # Optional; defaults to 1
idle_timeout = 60                  # Optional seconds; 0 disables idle retirement
runtime_threads = 2                # Optional Tokio worker threads (default 1..=4)

[i18n]
default_locale = "en"
supported_locales = ["en", "pt-BR"]
```

| Key | Type | Default | Purpose |
| --- | --- | --- | --- |
| `static_html` | bool | `true` | Generate and embed static HTML during `cargo sverust build` |
| `static_paths` | `string[]` | `[]` | Additional concrete paths (with loaders or params) to prerender |
| `server.host` | string | `"127.0.0.1"` | Bind IP/hostname without port (IPv6 allowed, e.g. `"[::1]"`) |
| `server.port` | `u16` | `3000` | Listen port (`0..=65535`) |
| `server.public_url` | string? | `http://<addr>` | Default canonical public origin (`http://` or `https://`) |
| `server.workers` | `usize?` | `1` | Persistent Boa worker threads |
| `server.idle_timeout` | `u64?` | `60` | Seconds before idle Boa workers exit (`0` disables) |
| `server.runtime_threads` | `usize?` | `1..=4` | Built-in Tokio worker threads |
| `i18n.default_locale` | string | `"en"` | Default BCP-47 locale (hyphens only; underscores rejected) |
| `i18n.supported_locales` | `string[]` | `[]` | Allowed tags for `{locale}` segments |

## Embedded Static HTML

During `cargo sverust build`:

1. Concrete loader-free file routes are discovered automatically (including `{locale}` expansions).
2. Explicit `static_paths` entries are rendered via the production handler; they must return `200 OK`, no `Set-Cookie`, no `Cache-Control: no-store`, and no `Vary` header other than `Accept`.
3. Generated HTML files are saved under `dist/static/<sha256>.html` and embedded into the release executable via `include_bytes!`.

At runtime, static hits (`GET`/`HEAD`, no query string, not soft-nav JSON) return `x-sverust-static: HIT` and completely bypass page loaders and Boa.

### Origin & Build-ID Matching

Set the same `SVERUST_PUBLIC_URL` at build time and runtime for production domains:

```sh
SVERUST_PUBLIC_URL=https://example.com cargo sverust build
SVERUST_PUBLIC_URL=https://example.com ./target/release/my-app --host 0.0.0.0 --port 3000
```

If `SVERUST_PUBLIC_URL` or `build_id` differs at runtime, Sverust safely falls back to dynamic SSR. You can also disable embedded static HTML without rebuilding using `SVERUST_STATIC_HTML=0`.

## External Prerender Directories

For custom deployment pipelines or very large static sets:

- Invoke `app.prerender(public_url, paths, "./static-out").await?` (or run the binary with `--sverust-prerender ./static-out`).
- Files are written atomically alongside `manifest.json` (`build_id`, `public_url`, `files`).
- Serve them at runtime with `app.with_static_dir("./static-out")` or `SVERUST_STATIC_DIR=./static-out`.
- Manifest filenames are validated strictly as `<64-hex>.html` to prevent path traversal.

## `schema_version()` & `retain_assets()`

- **`app.schema_version("props-v2")`** — mixes a Rust props contract version into `build_id` so stale static HTML and soft-nav caches invalidate even when JS/CSS bytes did not change.
- **`app.retain_assets(prev_assets)`** — continues serving prior release content-addressed assets with immutable headers during zero-downtime rollouts.
