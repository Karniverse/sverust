use std::path::Path;

pub fn scaffold(name: &str, minimal: bool, desktop: bool) -> Result<(), String> {
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("directory `{name}` already exists"));
    }
    std::fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir.join("app")).map_err(|e| e.to_string())?;

    let sverust_version = env!("CARGO_PKG_VERSION");
    let cargo_toml = if desktop {
        format!(
            r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[features]
default = ["desktop"]
desktop = ["sverust/desktop"]

[dependencies]
axum = "0.8"
serde_json = "1"
sverust = "{sverust_version}"

# Uncomment for smallest single binaries:
# [profile.release]
# opt-level = "z"
# lto = true
# codegen-units = 1
# panic = "abort"
# strip = true
"#
        )
    } else {
        format!(
            r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
sverust = "{sverust_version}"

# Uncomment for smallest static single binaries:
# [profile.release]
# opt-level = "z"
# lto = true
# codegen-units = 1
# panic = "abort"
# strip = true
"#
        )
    };
    let package_json = format!(
        r#"{{
  "name": "{name}",
  "private": true,
  "type": "module",
  "devDependencies": {{
    "esbuild": "^0.28.2",
    "svelte": "^5.63.0"
  }}
}}
"#
    );
    let config_toml = if desktop {
        r#"static_html = false

[server]
host = "127.0.0.1"
port = 3000
# workers = 1

[i18n]
default_locale = "en"
supported_locales = ["en"]
"#
    } else {
        r#"static_html = true

[server]
host = "127.0.0.1"
port = 3000
# workers = 1

[i18n]
default_locale = "en"
supported_locales = ["en"]
"#
    };
    let main_rs = if desktop {
        format!(
            r#"#![cfg_attr(all(not(debug_assertions), feature = "desktop"), windows_subsystem = "windows")]

use axum::Json;
use axum::routing::get;
use serde_json::json;

async fn system_info() -> Json<serde_json::Value> {{
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "unknown".to_string());
    Json(json!({{
        "app": "{name}",
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "cpus": cpus,
        "cwd": cwd,
        "mode": if cfg!(feature = "desktop") {{ "desktop (zero-port)" }} else {{ "server" }}
    }}))
}}

fn main() -> std::io::Result<()> {{
    let app = sverust::app!()
        .api("/api/system-info", get(system_info));

    #[cfg(feature = "desktop")]
    return app.serve_desktop_with(
        sverust::DesktopOptions::new("{name}").size(1040.0, 720.0),
    );

    #[cfg(not(feature = "desktop"))]
    app.serve()
}}
"#
        )
    } else {
        r#"fn main() -> std::io::Result<()> {
    sverust::app!().serve()
}
"#
        .to_string()
    };
    let gitignore = "/target/\n/dist/\nnode_modules/\n.env\n.env.*\n!.env.example\n";

    std::fs::write(dir.join("Cargo.toml"), cargo_toml).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("package.json"), package_json).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".sverust.config"), config_toml).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("src/main.rs"), main_rs).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".gitignore"), gitignore).map_err(|e| e.to_string())?;

    if desktop {
        write_desktop(dir, name, sverust_version)?;
    } else if minimal {
        write_minimal(dir, name)?;
    } else {
        write_full(dir, name, sverust_version)?;
    }

    Ok(())
}

fn write_desktop(dir: &Path, name: &str, version: &str) -> Result<(), String> {
    let style_css = r#"*, *::before, *::after { box-sizing: border-box; }
:root { color-scheme: light dark; }
body {
  margin: 0;
  font-family: system-ui, -apple-system, sans-serif;
  background: #0f1117;
  color: #e5e7eb;
  line-height: 1.6;
}
main {
  max-width: 780px;
  margin: 0 auto;
  padding: 2.5rem 1.5rem;
}
h1 { margin: 0 0 0.35rem; font-size: 1.9rem; }
.sub { color: #9ca3af; margin: 0 0 1.75rem; }
.card {
  background: #171a23;
  border: 1px solid #262b38;
  border-radius: 0.75rem;
  padding: 1.25rem;
  margin-bottom: 1rem;
}
.row { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; }
button {
  font: inherit;
  padding: 0.5rem 0.95rem;
  border-radius: 0.5rem;
  border: 1px solid #ea580c;
  background: #ea580c;
  color: #fff;
  cursor: pointer;
}
button.secondary {
  background: transparent;
  color: #e5e7eb;
  border-color: #374151;
}
button:hover { opacity: 0.92; }
pre {
  margin: 0.9rem 0 0;
  padding: 0.85rem;
  border-radius: 0.5rem;
  background: #0b0d12;
  border: 1px solid #262b38;
  overflow-x: auto;
  font-size: 0.85rem;
}
code {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.9em;
}
.err { color: #f87171; margin-top: 0.6rem; }
"#;
    let layout_svelte = r#"<script>
  let { children } = $props();
</script>

<main>
  {@render children?.()}
</main>
"#;
    let page_svelte = format!(
        r#"<script>
  import {{ onMount }} from 'svelte';

  let count = $state(0);
  let info = $state(null);
  let error = $state('');
  let loading = $state(false);

  async function loadSystemInfo() {{
    loading = true;
    error = '';
    try {{
      const res = await fetch('/api/system-info');
      if (!res.ok) throw new Error(`HTTP ${{res.status}}`);
      info = await res.json();
    }} catch (err) {{
      error = String(err);
    }} finally {{
      loading = false;
    }}
  }}

  onMount(() => {{
    loadSystemInfo();
  }});
</script>

<svelte:head>
  <title>{name} — Sverust Desktop</title>
</svelte:head>

<h1>{name}</h1>
<p class="sub">Offline Rust + Svelte 5 desktop app (Sverust v{version} — zero open network ports).</p>

<section class="card">
  <h2>Local Rust Backend (<code>/api/system-info</code>)</h2>
  <div class="row">
    <button type="button" onclick={{loadSystemInfo}} disabled={{loading}}>
      {{loading ? 'Loading...' : 'Refresh from Rust'}}
    </button>
    <button type="button" class="secondary" onclick={{() => (count += 1)}}>
      Svelte Counter: {{count}}
    </button>
  </div>
  {{#if error}}
    <p class="err">{{error}}</p>
  {{:else if info}}
    <pre>{{JSON.stringify(info, null, 2)}}</pre>
  {{/if}}
</section>

<section class="card">
  <h2>Next Steps</h2>
  <p>Add offline Rust endpoints (files, SQLite, <code>ffmpeg</code>, serial/USB) in <code>src/main.rs</code> using <code>.api(...)</code> and call them normally with <code>fetch('/api/...')</code> from <code>app/page.svelte</code>.</p>
</section>
"#
    );
    let not_found_svelte = r#"<svelte:head>
  <title>404 — Not Found</title>
</svelte:head>

<h1>404 — Page not found</h1>
<p><a href="/" data-sverust-link>Go home</a></p>
"#;
    let readme = format!(
        r#"# {name}

Offline [Sverust](https://crates.io/crates/sverust) desktop app (Rust + Axum 0.8 + Svelte 5 + OS WebView with **zero open network ports**).

## Commands

```sh
cargo sverust dev                                      # Bundle & launch desktop window
cargo sverust build                                    # Release desktop binary
./target/release/{name} --disable-gpu                  # Optional WebView2 software mode (Windows)
./target/release/{name} --enable-gpu                   # Re-enable GPU rendering

# Build the exact same app as a headless web server (zero GUI/WebView deps):
cargo build --release --no-default-features
```

## Editing

- Rust API routes (local files, SQLite, hardware, subprocesses): `src/main.rs`
- Svelte 5 UI: `app/page.svelte`, `app/style.css`
- Window options (title, size, `disable_gpu`): `sverust::DesktopOptions` in `src/main.rs`

Docs: https://github.com/Karniverse/sverust/tree/main/docs
"#
    );

    std::fs::write(dir.join("app/style.css"), style_css).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/layout.svelte"), layout_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/page.svelte"), page_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/not-found.svelte"), not_found_svelte)
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("README.md"), readme).map_err(|e| e.to_string())?;
    Ok(())
}

fn write_minimal(dir: &Path, name: &str) -> Result<(), String> {
    let style_css = r#"*, *::before, *::after { box-sizing: border-box; }
:root { color-scheme: light dark; }
body {
  margin: 0;
  font-family: system-ui, -apple-system, sans-serif;
  background: #fafafa;
  color: #111827;
  line-height: 1.6;
}
main {
  max-width: 720px;
  margin: 0 auto;
  padding: 2.5rem 1.5rem;
}
button {
  font: inherit;
  padding: 0.5rem 1rem;
  border-radius: 0.5rem;
  border: 1px solid #d1d5db;
  background: #fff;
  cursor: pointer;
}
button:hover { border-color: #ea580c; }
code {
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 0.9em;
  background: #f3f4f6;
  padding: 0.1rem 0.35rem;
  border-radius: 0.3rem;
}
"#;
    let layout_svelte = r#"<script>
  let { children } = $props();
</script>

<main>
  {@render children?.()}
</main>
"#;
    let page_svelte = format!(
        r#"<script>
  let count = $state(0);
</script>

<svelte:head>
  <title>{name} — Sverust</title>
</svelte:head>

<h1>{name}</h1>
<p>Pure-Rust Boa SSR + Svelte 5 hydration in a single executable.</p>
<p><button type="button" onclick={{() => (count += 1)}}>Clicked {{count}} times</button></p>
<p>Edit <code>app/page.svelte</code> to get started.</p>
"#
    );
    let not_found_svelte = r#"<svelte:head>
  <title>404 — Not Found</title>
</svelte:head>

<h1>404 — Page not found</h1>
<p><a href="/" data-sverust-link>Go home</a></p>
"#;
    let readme = format!(
        r#"# {name}

Minimal [Sverust](https://crates.io/crates/sverust) app (Rust + Axum 0.8 + Svelte 5 SSR + pure-Rust Boa).

## Commands

```sh
cargo sverust dev                                      # Dev server with auto-restart
cargo sverust dev --port 8080                          # Custom port
cargo sverust build                                    # Release single binary
cargo sverust build --target aarch64-unknown-linux-musl
cargo sverust doctor                                   # Validate setup
```

Docs: https://github.com/Karniverse/sverust/tree/main/docs
"#
    );

    std::fs::write(dir.join("app/style.css"), style_css).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/layout.svelte"), layout_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/page.svelte"), page_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/not-found.svelte"), not_found_svelte)
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("README.md"), readme).map_err(|e| e.to_string())?;
    Ok(())
}

fn write_full(dir: &Path, name: &str, version: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir.join("app/docs")).map_err(|e| e.to_string())?;

    let style_css = r#"*, *::before, *::after { box-sizing: border-box; }
:root {
  --bg: #f8fafc;
  --surface: #ffffff;
  --ink: #0f172a;
  --muted: #475569;
  --border: #e2e8f0;
  --accent: #ea580c;
  --accent-soft: #fff7ed;
  --code-bg: #0f172a;
  --code-ink: #e2e8f0;
  --radius: 0.75rem;
}
html, body { margin: 0; padding: 0; }
body {
  font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  background: var(--bg);
  color: var(--ink);
  line-height: 1.6;
}
a { color: var(--accent); text-decoration: none; }
a:hover { text-decoration: underline; }
a:focus-visible, button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.topbar {
  position: sticky;
  top: 0;
  z-index: 10;
  background: rgba(255, 255, 255, 0.92);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--border);
}
.topbar-inner {
  max-width: 960px;
  margin: 0 auto;
  padding: 0.85rem 1.25rem;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
}
.brand {
  display: inline-flex;
  align-items: center;
  gap: 0.5rem;
  font-weight: 700;
  color: var(--ink);
  font-size: 1.05rem;
}
.brand:hover { text-decoration: none; }
.dot {
  width: 0.65rem;
  height: 0.65rem;
  border-radius: 999px;
  background: var(--accent);
  display: inline-block;
}
nav { display: flex; gap: 0.35rem; align-items: center; }
nav a {
  padding: 0.35rem 0.75rem;
  border-radius: 0.5rem;
  color: var(--muted);
  font-weight: 500;
  font-size: 0.95rem;
}
nav a:hover { background: var(--bg); color: var(--ink); text-decoration: none; }
nav a.active { background: var(--accent-soft); color: var(--accent); }
.container {
  max-width: 960px;
  margin: 0 auto;
  padding: 2.25rem 1.25rem 3.5rem;
}
.hero {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 2rem;
  margin-bottom: 1.5rem;
}
.pill-row { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 0.9rem; }
.pill {
  font-size: 0.78rem;
  font-weight: 600;
  letter-spacing: 0.02em;
  padding: 0.2rem 0.6rem;
  border-radius: 999px;
  background: var(--bg);
  border: 1px solid var(--border);
  color: var(--muted);
}
.pill.accent { background: var(--accent-soft); border-color: #fed7aa; color: var(--accent); }
h1 { margin: 0 0 0.6rem; font-size: clamp(1.75rem, 3vw, 2.35rem); line-height: 1.2; letter-spacing: -0.02em; }
h2 { margin: 1.75rem 0 0.6rem; font-size: 1.25rem; letter-spacing: -0.01em; }
h3 { margin: 1.1rem 0 0.35rem; font-size: 1rem; }
.lead { margin: 0 0 1.25rem; color: var(--muted); max-width: 66ch; }
.actions { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; }
.btn {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
  padding: 0.55rem 1rem;
  border-radius: 0.5rem;
  font: inherit;
  font-weight: 600;
  font-size: 0.92rem;
  cursor: pointer;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--ink);
}
.btn:hover { border-color: #cbd5e1; text-decoration: none; }
.btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
.btn.primary:hover { background: #c2410c; border-color: #c2410c; }
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
  gap: 1rem;
  margin-top: 1rem;
}
.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1.25rem 1.35rem;
}
.card p { margin: 0.4rem 0 0; color: var(--muted); font-size: 0.94rem; }
code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.88em;
  background: #f1f5f9;
  padding: 0.12rem 0.35rem;
  border-radius: 0.3rem;
}
pre {
  background: var(--code-bg);
  color: var(--code-ink);
  padding: 0.95rem 1.1rem;
  border-radius: 0.6rem;
  overflow-x: auto;
  font-size: 0.86rem;
  line-height: 1.55;
  margin: 0.75rem 0;
}
pre code { background: transparent; padding: 0; color: inherit; font-size: inherit; }
table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.92rem;
  margin: 0.75rem 0;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 0.6rem;
  overflow: hidden;
}
th, td {
  text-align: left;
  padding: 0.6rem 0.85rem;
  border-bottom: 1px solid var(--border);
  vertical-align: top;
}
th { background: var(--bg); font-weight: 600; color: var(--ink); }
tr:last-child td { border-bottom: none; }
footer {
  max-width: 960px;
  margin: 0 auto;
  padding: 1.25rem;
  color: var(--muted);
  font-size: 0.85rem;
  border-top: 1px solid var(--border);
  display: flex;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 0.5rem;
}
.counter-box {
  margin-top: 1rem;
  padding: 1rem 1.2rem;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 0.6rem;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}
.counter-meta { font-size: 0.92rem; color: var(--muted); }
.counter-meta strong { color: var(--ink); }
"#;

    let layout_svelte = format!(
        r#"<script>
  let {{ path = '/', children }} = $props();
</script>

<header class="topbar">
  <div class="topbar-inner">
    <a href="/" class="brand" data-sverust-link data-sverust-prefetch>
      <span class="dot" aria-hidden="true"></span>
      {name}
    </a>
    <nav aria-label="Primary">
      <a href="/" class={{path === '/' ? 'active' : ''}} data-sverust-link data-sverust-prefetch>Home</a>
      <a href="/docs" class={{path.startsWith('/docs') ? 'active' : ''}} data-sverust-link data-sverust-prefetch>Docs</a>
    </nav>
  </div>
</header>

<main class="container">
  {{@render children?.()}}
</main>

<footer>
  <span>Powered by Sverust v{version} (Rust + Axum 0.8 + Svelte 5 + Boa)</span>
  <span>Edit <code>app/page.svelte</code> to customize this page</span>
</footer>
"#
    );

    let page_svelte = format!(
        r#"<script>
  let count = $state(0);
  let doubled = $derived(count * 2);
</script>

<svelte:head>
  <title>{name} — Sverust</title>
</svelte:head>

<section class="hero">
  <div class="pill-row">
    <span class="pill accent">Sverust v{version}</span>
    <span class="pill">Rust + Axum 0.8</span>
    <span class="pill">Svelte 5 Runes</span>
    <span class="pill">Boa Pure-Rust SSR</span>
  </div>
  <h1>Your single-binary Svelte 5 app is live.</h1>
  <p class="lead">
    Pages are server-rendered in-process by a lazy, reused-context Boa worker, hydrated with
    Svelte 5, and compiled into one standalone native executable with zero Node.js or Bun at runtime.
  </p>
  <div class="actions">
    <a class="btn primary" href="/docs" data-sverust-link data-sverust-prefetch>Read Built-in Docs</a>
    <button type="button" class="btn" onclick={{() => (count += 1)}}>Test Hydration (+1)</button>
  </div>

  <div class="counter-box" role="status" aria-live="polite">
    <span class="counter-meta">
      Svelte 5 <code>$state</code> = <strong>{{count}}</strong> &middot;
      <code>$derived</code> doubled = <strong>{{doubled}}</strong>
    </span>
    <button type="button" class="btn" onclick={{() => (count = 0)}}>Reset</button>
  </div>
</section>

<div class="grid">
  <article class="card">
    <h3>File-based routing</h3>
    <p>Add <code>app/about/page.svelte</code> for static HTML, or add a sibling <code>page.rs</code> loader for dynamic Rust data.</p>
  </article>
  <article class="card">
    <h3>Soft SPA navigation</h3>
    <p>Add <code>data-sverust-link</code> (and optional <code>data-sverust-prefetch</code>) to any anchor for instant JSON-backed transitions.</p>
  </article>
  <article class="card">
    <h3>Ultra-low memory</h3>
    <p>1 lazy Boa worker by default, immediate GC after init, 60s idle retirement, and Tokio capped to 1..=4 threads.</p>
  </article>
</div>

<section class="card" style="margin-top: 1rem;">
  <h3>Next commands</h3>
  <pre><code>cargo sverust dev                                        # dev server + auto-restart
cargo sverust build                                      # release single binary
cargo sverust build --target x86_64-unknown-linux-musl   # static Linux x86_64
cargo sverust build --target aarch64-unknown-linux-musl  # static Linux ARM64</code></pre>
</section>
"#
    );

    let docs_svelte = format!(
        r#"<svelte:head>
  <title>Docs — {name}</title>
</svelte:head>

<section class="hero">
  <div class="pill-row">
    <span class="pill accent">Offline Reference</span>
    <span class="pill">Sverust v{version}</span>
  </div>
  <h1>Quick Reference</h1>
  <p class="lead">
    Everything needed to build, configure, tune, and deploy <strong>{name}</strong> as a single binary.
    Delete <code>app/docs/page.svelte</code> whenever you are ready to ship your own routes.
  </p>
</section>

<section class="card">
  <h2>1. Project Layout</h2>
  <pre><code>{name}/
├── Cargo.toml           # Rust dependencies (sverust = "{version}")
├── .sverust.config      # Host, port, static_html, static_paths, workers, i18n
├── package.json         # Build-time devDeps: svelte + esbuild
├── src/main.rs          # sverust::app!().serve()
└── app/
    ├── style.css        # Global styles (bundled with Svelte component CSS)
    ├── layout.svelte    # Shared layout wrapper (nested automatically)
    ├── not-found.svelte # Custom 404 page (robots: noindex)
    ├── page.svelte      # Route: /
    └── docs/page.svelte # Route: /docs</code></pre>

  <h2>2. Dynamic Loaders (<code>page.rs</code>)</h2>
  <p>Place a sibling <code>page.rs</code> next to any <code>page.svelte</code> (for example <code>app/items/[slug]/page.rs</code>):</p>
  <pre><code>use axum::extract::Path;
use axum::response::Response;
use sverust::&#123;Metadata, Page&#125;;

pub(super) async fn load(page: Page, Path(slug): Path&lt;String&gt;) -&gt; Response &#123;
    page.session_independent()
        .render(
            serde_json::json!(&#123; "slug": slug &#125;),
            Metadata::title(format!("Item: &#123;slug&#125;")),
        )
        .await
&#125;</code></pre>

  <h2>3. CLI Commands</h2>
  <table>
    <thead><tr><th>Command</th><th>Purpose</th></tr></thead>
    <tbody>
      <tr><td><code>cargo sverust new [name]</code></td><td>Scaffold app (<code>--minimal</code>, <code>--pm &lt;npm|bun|pnpm|yarn|none&gt;</code>, <code>--no-install</code>, <code>-y</code>)</td></tr>
      <tr><td><code>cargo sverust dev</code></td><td>Bundle, build debug server, and auto-restart on edits (<code>--port</code>, <code>--host</code>, <code>--workers</code>, <code>--no-watch</code>)</td></tr>
      <tr><td><code>cargo sverust build</code></td><td>Release single binary with embedded static HTML (supports <code>--target &lt;TRIPLE&gt;</code>)</td></tr>
      <tr><td><code>cargo sverust check</code></td><td>Validate config/routes and run local <code>svelte-check</code> / <code>tsc</code></td></tr>
      <tr><td><code>cargo sverust doctor</code></td><td>Inspect toolchain, JS runtimes, package managers, config, and discovered routes</td></tr>
    </tbody>
  </table>

  <h2>4. Runtime Launch Flags &amp; Env Vars</h2>
  <table>
    <thead><tr><th>Flag / Env</th><th>Default</th><th>Notes</th></tr></thead>
    <tbody>
      <tr><td><code>--port &lt;PORT&gt;</code> / <code>-p</code></td><td><code>3000</code></td><td>Overrides port from <code>.sverust.config</code> / <code>SVERUST_ADDR</code></td></tr>
      <tr><td><code>--host &lt;HOST&gt;</code></td><td><code>127.0.0.1</code></td><td>Use <code>0.0.0.0</code> for LAN; falls back to loopback canonical URL if <code>SVERUST_PUBLIC_URL</code> is unset</td></tr>
      <tr><td><code>--addr &lt;HOST:PORT&gt;</code></td><td><code>127.0.0.1:3000</code></td><td>Overrides both host and port at once</td></tr>
      <tr><td><code>--workers &lt;N&gt;</code> / <code>SVERUST_WORKERS</code></td><td><code>1</code></td><td>Persistent Boa SSR workers (1 keeps RAM minimal)</td></tr>
      <tr><td><code>--idle-timeout &lt;SECS&gt;</code> / <code>SVERUST_IDLE_TIMEOUT</code></td><td><code>60</code></td><td>Retire idle Boa workers to reclaim RAM (<code>0</code> disables)</td></tr>
      <tr><td><code>SVERUST_PUBLIC_URL</code></td><td><code>http://&lt;addr&gt;</code></td><td>Set identically at build and runtime for embedded static HTML hits</td></tr>
      <tr><td><code>SVERUST_RUNTIME_THREADS</code></td><td><code>1..=4</code></td><td>Built-in Tokio worker thread count</td></tr>
    </tbody>
  </table>

  <h2>5. Static Linux Cross-Compile</h2>
  <pre><code>rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl</code></pre>
  <p>Outputs are self-contained executables under <code>target/&lt;triple&gt;/release/{name}</code> — copy one file to your server and run it.</p>
</section>
"#
    );

    let not_found_svelte = r#"<svelte:head>
  <title>404 — Page not found</title>
</svelte:head>

<section class="hero">
  <div class="pill-row"><span class="pill accent">404</span></div>
  <h1>Page not found</h1>
  <p class="lead">The route you requested does not exist.</p>
  <div class="actions">
    <a class="btn primary" href="/" data-sverust-link>Return home</a>
    <a class="btn" href="/docs" data-sverust-link>Open docs</a>
  </div>
</section>
"#;

    let readme = format!(
        r#"# {name}

Built with [Sverust v{version}](https://crates.io/crates/sverust) — single-binary Rust + Axum 0.8 + Svelte 5 SSR powered by pure-Rust Boa.

## Quick Start

```sh
cargo sverust dev                # dev server + auto-restart
cargo sverust dev --port 8080    # custom port
cargo sverust check              # validate config/routes (+ svelte-check/tsc if installed)
cargo sverust doctor             # inspect toolchain, PMs, runtimes, and routes
```

Dependencies install using `npm` (default) or `bun` / `pnpm` / `yarn`. Pass `--no-install` or `--pm <tool>` to override in `new` or `dev`.

## Production Single Binary

```sh
# Current OS (bake matching origin for embedded static HTML)
SVERUST_PUBLIC_URL=https://example.com cargo sverust build

# Static Linux cross-compiles (auto-uses bundled rust-lld)
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl

# Run anywhere (no Node.js or Bun required at runtime)
./target/release/{name} --host 0.0.0.0 --port 3000
```

## Runtime Flags

- `--port <PORT>` / `-p`, `--host <HOST>`, `--addr <HOST:PORT>`
- `--workers <N>` (default `1`), `--idle-timeout <SECS>` (default `60`, `0` disables)
- `SVERUST_PUBLIC_URL`, `SVERUST_STATIC_HTML=0`, `SVERUST_RUNTIME_THREADS`

Full documentation: https://github.com/Karniverse/sverust/tree/main/docs
"#
    );

    std::fs::write(dir.join("app/style.css"), style_css).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/layout.svelte"), layout_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/page.svelte"), page_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/docs/page.svelte"), docs_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/not-found.svelte"), not_found_svelte)
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("README.md"), readme).map_err(|e| e.to_string())?;
    Ok(())
}
