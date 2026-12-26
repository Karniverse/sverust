use sha2::{Digest, Sha256};
use std::path::Path;

use crate::config::Config;
use crate::discovery::AppManifest;
use crate::pm;

const BUILD_SCRIPT: &str = include_str!("build.mjs");

fn short_hash(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let d = h.finalize();
    d[..6].iter().map(|b| format!("{b:02x}")).collect()
}

fn generate_wrapper_svelte(layouts_rel: &[String], page_rel: &str) -> String {
    let mut script = String::from("<script>\n");
    for (idx, rel) in layouts_rel.iter().enumerate() {
        script.push_str(&format!("  import L{idx} from '../../{rel}';\n"));
    }
    script.push_str(&format!("  import Page from '../../{page_rel}';\n"));
    script.push_str("  let { __props = {}, __meta = {} } = $props();\n");
    script.push_str("</script>\n\n");

    let mut body = String::new();
    for idx in 0..layouts_rel.len() {
        body.push_str(&format!(
            "<L{idx} path={{__meta.path}} locale={{__meta.locale}} params={{__meta.params}}>\n"
        ));
    }
    body.push_str("  <Page {...__props} />\n");
    for idx in (0..layouts_rel.len()).rev() {
        body.push_str(&format!("</L{idx}>\n"));
    }
    format!("{script}{body}")
}

fn generate_server_entry(manifest: &AppManifest) -> String {
    let mut out = String::new();
    out.push_str("import { render } from 'svelte/server';\n");
    for page in &manifest.pages {
        out.push_str(&format!(
            "import W_{} from './wrappers/{}.svelte';\n",
            page.id, page.id
        ));
    }
    if manifest.not_found_rel.is_some() {
        out.push_str("import W_not_found from './wrappers/__not_found.svelte';\n");
    }
    out.push_str("\nconst VIEWS = {\n");
    for page in &manifest.pages {
        out.push_str(&format!("  {:?}: W_{},\n", page.id, page.id));
    }
    if manifest.not_found_rel.is_some() {
        out.push_str("  \"__not_found\": W_not_found,\n");
    }
    out.push_str("};\n\n");
    out.push_str(
        r#"globalThis.sverustRender = function sverustRender(raw) {
  const input = typeof raw === 'string' ? JSON.parse(raw) : raw;
  const View = VIEWS[input.id];
  if (!View) {
    throw new Error(`Unknown Sverust route view: ${input.id}`);
  }
  const res = render(View, {
    props: {
      __props: input.props ?? {},
      __meta: input.meta ?? {},
    },
  });
  return JSON.stringify({
    head: res.head ?? '',
    body: res.body ?? '',
  });
};
"#,
    );
    out
}

fn generate_client_entry(manifest: &AppManifest) -> String {
    let mut out = String::new();
    out.push_str("import { hydrate, mount, unmount } from 'svelte';\n\n");
    out.push_str("const VIEW_LOADERS = {\n");
    for page in &manifest.pages {
        out.push_str(&format!(
            "  {:?}: () => import('./wrappers/{}.svelte'),\n",
            page.id, page.id
        ));
    }
    if manifest.not_found_rel.is_some() {
        out.push_str("  \"__not_found\": () => import('./wrappers/__not_found.svelte'),\n");
    }
    out.push_str("};\n\n");
    out.push_str(
        r#"const PAGE_ACCEPT = 'application/vnd.sverust.page+json';
const cache = new Map();
const viewCache = new Map();
let activeApp = null;
let currentBuildId = '';
let revalidationUrl = '/_sverust/revalidation';
let sseStarted = false;
let sseCursor = 0;
let navToken = 0;

function loadView(id) {
  if (viewCache.has(id)) return viewCache.get(id);
  const loader = VIEW_LOADERS[id];
  if (!loader) return Promise.resolve(null);
  const p = loader().then((m) => m.default || null).catch((err) => {
    viewCache.delete(id);
    throw err;
  });
  viewCache.set(id, p);
  return p;
}

function clearPageCache(url) {
  if (!url) {
    cache.clear();
    return;
  }
  const key = new URL(url, location.href).pathname + new URL(url, location.href).search;
  cache.delete(key);
}

window.Sverust = { clearPageCache };

function ensureRevalidationStream() {
  if (sseStarted || typeof EventSource === 'undefined') return;
  sseStarted = true;
  const es = new EventSource(`${revalidationUrl}?since=${sseCursor}`);
  es.addEventListener('revalidate', (ev) => {
    if (ev.lastEventId) sseCursor = Number(ev.lastEventId) || sseCursor;
    const p = ev.data;
    if (p) {
      for (const k of cache.keys()) {
        if (k === p || k.startsWith(p + '?')) cache.delete(k);
      }
    }
  });
  es.addEventListener('reset', (ev) => {
    if (ev.lastEventId) sseCursor = Number(ev.lastEventId) || sseCursor;
    cache.clear();
  });
  es.onerror = () => {
    // Allow browser EventSource retry
  };
}

function getCached(key) {
  const entry = cache.get(key);
  if (!entry) return null;
  if (Date.now() > entry.expiresAt) {
    cache.delete(key);
    return null;
  }
  return entry.data;
}

function storeCache(key, data) {
  if (data && data.cacheSeconds > 0) {
    ensureRevalidationStream();
    cache.set(key, {
      data,
      expiresAt: Date.now() + data.cacheSeconds * 1000,
    });
  }
}

async function fetchPageData(url) {
  const key = url.pathname + url.search;
  const hit = getCached(key);
  if (hit) return hit;

  const res = await fetch(key, {
    headers: { Accept: PAGE_ACCEPT },
  });
  if (res.status === 204) {
    return null;
  }
  if (!res.headers.get('content-type')?.includes(PAGE_ACCEPT)) {
    return null;
  }
  const data = await res.json();
  if (currentBuildId && data.buildId && data.buildId !== currentBuildId) {
    return null;
  }
  storeCache(key, data);
  return data;
}

function syncHead(data) {
  if (data.lang) {
    document.documentElement.lang = data.lang;
  }
  document.querySelectorAll('[data-sverust-head]').forEach((el) => el.remove());

  for (const tag of data.metaTags || []) {
    const meta = document.createElement('meta');
    meta.setAttribute('data-sverust-head', '');
    meta.setAttribute(tag.kind, tag.key);
    meta.setAttribute('content', tag.content);
    document.head.appendChild(meta);
  }
  for (const ld of data.jsonLd || []) {
    const script = document.createElement('script');
    script.setAttribute('data-sverust-head', '');
    script.type = 'application/ld+json';
    script.textContent = JSON.stringify(ld);
    document.head.appendChild(script);
  }
  if (typeof data.title === 'string' && data.title.length > 0) {
    document.title = data.title;
  }
}

async function renderClientView(target, data, isHydrate, token) {
  let View;
  try {
    View = await loadView(data.id);
  } catch {
    location.href = data.path;
    return false;
  }
  if (token !== undefined && token !== navToken) {
    return false;
  }
  if (!View) {
    location.href = data.path;
    return false;
  }
  const props = {
    __props: data.props ?? {},
    __meta: {
      path: data.path,
      locale: data.lang,
      params: data.params ?? {},
    },
  };
  if (isHydrate) {
    activeApp = hydrate(View, { target, props });
  } else {
    if (activeApp) {
      unmount(activeApp);
      activeApp = null;
    }
    target.innerHTML = '';
    syncHead(data);
    activeApp = mount(View, { target, props });
  }
  return true;
}

async function navigate(href, pushHistory) {
  const token = ++navToken;
  const url = new URL(href, location.href);
  if (url.origin !== location.origin) {
    location.href = url.href;
    return;
  }
  let data;
  try {
    data = await fetchPageData(url);
  } catch {
    location.href = url.href;
    return;
  }
  if (token !== navToken) return;
  if (!data) {
    location.href = url.href;
    return;
  }
  const target = document.getElementById('__sverust_app');
  if (!target) {
    location.href = url.href;
    return;
  }
  if (await renderClientView(target, data, false, token)) {
    if (pushHistory) {
      history.pushState({}, '', url.pathname + url.search + url.hash);
    }
    if (url.hash) {
      const el = document.getElementById(url.hash.slice(1));
      if (el) el.scrollIntoView();
    } else {
      window.scrollTo(0, 0);
    }
  }
}

function eligibleLink(ev) {
  if (ev.defaultPrevented || ev.button !== 0) return null;
  if (ev.metaKey || ev.ctrlKey || ev.shiftKey || ev.altKey) return null;
  const link = ev.target?.closest?.('a[data-sverust-link]');
  if (!link) return null;
  if (link.hasAttribute('download')) return null;
  const t = link.getAttribute('target');
  if (t && t !== '_self') return null;
  const href = link.getAttribute('href');
  if (!href) return null;
  const url = new URL(href, location.href);
  if (url.origin !== location.origin) return null;
  return { link, url };
}

const bootEl = document.getElementById('__sverust_data');
const appEl = document.getElementById('__sverust_app');
if (bootEl && appEl) {
  const boot = JSON.parse(bootEl.textContent || '{}');
  currentBuildId = boot.buildId || '';
  revalidationUrl = boot.revalidationUrl || revalidationUrl;
  renderClientView(appEl, boot, true);
  if (boot.cacheSeconds > 0 || document.querySelector('a[data-sverust-prefetch]')) {
    ensureRevalidationStream();
  }

  document.addEventListener('click', (ev) => {
    const found = eligibleLink(ev);
    if (!found) return;
    ev.preventDefault();
    navigate(found.url.href, true);
  });

  const prefetchHandler = (ev) => {
    const link = ev.target?.closest?.('a[data-sverust-link][data-sverust-prefetch]');
    if (!link) return;
    const href = link.getAttribute('href');
    if (!href) return;
    const url = new URL(href, location.href);
    if (url.origin !== location.origin) return;
    ensureRevalidationStream();
    fetchPageData(url)
      .then((data) => {
        if (data?.id) loadView(data.id).catch(() => {});
      })
      .catch(() => {});
  };
  document.addEventListener('mouseenter', prefetchHandler, true);
  document.addEventListener('focusin', prefetchHandler, true);

  window.addEventListener('popstate', () => {
    navigate(location.href, false);
  });
}
"#,
    );
    out
}

fn generate_assets_rs(
    build_id: &str,
    client_file: &str,
    client_path: &str,
    style_path: &str,
    manifest: &AppManifest,
) -> String {
    let mut rs = String::new();
    rs.push_str("// @generated by cargo-sverust\n");
    rs.push_str("pub fn assets() -> sverust::Assets {\n");
    rs.push_str("    sverust::Assets {\n");
    rs.push_str(&format!("        build_id: {build_id:?},\n"));
    rs.push_str(
        "        server_js: include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/dist/server.js\")),\n",
    );
    rs.push_str(&format!(
        "        client_js: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/dist/public/assets/{client_file}\")),\n"
    ));
    rs.push_str(&format!("        client_js_path: {client_path:?},\n"));
    rs.push_str(
        "        style_css: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/dist/public/assets/style.css\")),\n",
    );
    rs.push_str(&format!("        style_css_path: {style_path:?},\n"));
    rs.push_str("        pages: &[\n");
    for page in &manifest.pages {
        rs.push_str(&format!(
            "            sverust::PageAsset {{ route: {:?}, id: {:?}, has_loader: {} }},\n",
            page.route,
            page.id,
            page.loader_rel.is_some()
        ));
    }
    rs.push_str("        ],\n");
    rs.push_str(&format!(
        "        has_not_found: {},\n",
        manifest.not_found_rel.is_some()
    ));
    rs.push_str("    }\n");
    rs.push_str("}\n");
    rs
}

fn generate_routes_rs(manifest: &AppManifest, cfg: &Config, client_chunks: &[String]) -> String {
    let mut rs = String::new();
    rs.push_str("// @generated by cargo-sverust\n");
    for page in &manifest.pages {
        if let Some(loader_rel) = &page.loader_rel {
            rs.push_str(&format!(
                "#[allow(non_snake_case)]\n#[path = \"../{loader_rel}\"]\nmod loader_{};\n",
                page.id
            ));
        }
    }
    rs.push('\n');
    rs.push_str("pub fn build_app(locale_override: Option<&str>) -> sverust::App {\n");
    rs.push_str(&format!(
        "    let default_locale = locale_override.unwrap_or({:?});\n",
        cfg.i18n.default_locale
    ));
    rs.push_str("    let mut app = sverust::App::new(default_locale, sverust::assets!());\n");
    rs.push_str(&format!(
        "    app = app.default_address({:?});\n",
        cfg.bind_addr()
    ));
    rs.push_str(&format!(
        "    app = app.static_html_enabled({});\n",
        cfg.static_html
    ));
    if let Some(ref url) = cfg.server.public_url {
        rs.push_str(&format!("    app = app.default_public_url({url:?});\n"));
    }
    if let Some(workers) = cfg.server.workers {
        rs.push_str(&format!(
            "    app = app.with_boa_workers({});\n",
            workers.max(1)
        ));
    }
    if let Some(idle_secs) = cfg.server.idle_timeout {
        rs.push_str(&format!(
            "    app = app.with_boa_idle_timeout(std::time::Duration::from_secs({idle_secs}));\n"
        ));
    }
    if let Some(rt_threads) = cfg.server.runtime_threads {
        rs.push_str(&format!(
            "    app = app.with_runtime_threads({});\n",
            rt_threads.max(1)
        ));
    }
    if !cfg.i18n.supported_locales.is_empty() {
        let items: Vec<String> = cfg
            .i18n
            .supported_locales
            .iter()
            .map(|l| format!("{l:?}"))
            .collect();
        rs.push_str(&format!(
            "    app = app.supported_locales([{}]);\n",
            items.join(", ")
        ));
    }
    if !cfg.static_paths.is_empty() {
        let items: Vec<String> = cfg.static_paths.iter().map(|p| format!("{p:?}")).collect();
        rs.push_str(&format!(
            "    app = app.static_paths_config([{}]);\n",
            items.join(", ")
        ));
    }
    if !client_chunks.is_empty() {
        rs.push_str("    app = app.with_client_chunks(&[\n");
        for chunk in client_chunks {
            let url_path = format!("/assets/{chunk}");
            rs.push_str(&format!(
                "        sverust::PublicAsset {{ path: {:?}, bytes: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/dist/public/assets/{chunk}\")), content_type: \"text/javascript; charset=utf-8\" }},\n",
                url_path
            ));
        }
        rs.push_str("    ]);\n");
    }
    if !manifest.public_files.is_empty() {
        rs.push_str("    app = app.with_public_assets(&[\n");
        for pf in &manifest.public_files {
            rs.push_str(&format!(
                "        sverust::PublicAsset {{ path: {:?}, bytes: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{}\")), content_type: {:?} }},\n",
                pf.url_path, pf.rel_path, pf.content_type
            ));
        }
        rs.push_str("    ]);\n");
    }
    for page in &manifest.pages {
        if page.loader_rel.is_some() {
            rs.push_str(&format!(
                "    app = app.page({:?}, loader_{}::load);\n",
                page.route, page.id
            ));
        } else {
            rs.push_str(&format!("    app = app.file_page({:?});\n", page.route));
        }
    }
    rs.push_str("    app\n");
    rs.push_str("}\n");
    rs
}

pub fn write_empty_static_html_rs(root: &Path) -> Result<(), String> {
    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).map_err(|e| e.to_string())?;
    let content = "// @generated by cargo-sverust (stub)\n\
pub fn static_html() -> sverust::StaticHtmlBundle {\n\
    sverust::StaticHtmlBundle::empty()\n\
}\n";
    std::fs::write(dist.join("static-html.rs"), content).map_err(|e| e.to_string())
}

pub fn build_bundles(
    root: &Path,
    manifest: &AppManifest,
    cfg: &Config,
    release: bool,
) -> Result<String, String> {
    let dist = root.join("dist");
    let wrappers_dir = dist.join("wrappers");
    let public_assets = dist.join("public").join("assets");
    std::fs::create_dir_all(&wrappers_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&public_assets).map_err(|e| e.to_string())?;

    // Clean stale wrappers
    if let Ok(entries) = std::fs::read_dir(&wrappers_dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }

    // 1. Write wrapper Svelte 5 components (layout -> page native nesting, zero createRawSnippet seam)
    for page in &manifest.pages {
        let code = generate_wrapper_svelte(&page.layouts_rel, &page.page_rel);
        std::fs::write(wrappers_dir.join(format!("{}.svelte", page.id)), code)
            .map_err(|e| e.to_string())?;
    }
    if let Some(nf_rel) = &manifest.not_found_rel {
        let code = generate_wrapper_svelte(&manifest.not_found_layouts_rel, nf_rel);
        std::fs::write(wrappers_dir.join("__not_found.svelte"), code)
            .map_err(|e| e.to_string())?;
    }

    // 2. Write server/client entrypoints and embedded bundler script
    std::fs::write(dist.join("server-entry.js"), generate_server_entry(manifest))
        .map_err(|e| e.to_string())?;
    std::fs::write(dist.join("client-entry.js"), generate_client_entry(manifest))
        .map_err(|e| e.to_string())?;
    let script_path = dist.join("build.mjs");
    std::fs::write(&script_path, BUILD_SCRIPT).map_err(|e| e.to_string())?;

    // 3. Run Node or Bun + svelte/compiler + esbuild
    let runtime = pm::select_js_runtime(root)?;
    let status = pm::runtime_command(runtime)
        .arg(&script_path)
        .arg(if release { "release" } else { "dev" })
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to run `{}` for Svelte 5 compilation: {e}", runtime.name()))?;
    if !status.success() {
        return Err(format!("Svelte 5 bundle build failed (runtime: {})", runtime.name()));
    }

    // 4. Read code-split client manifest & compute content hashes for build_id and immutable CSS URL
    let client_manifest_raw = std::fs::read_to_string(dist.join("client-manifest.json"))
        .map_err(|e| format!("failed to read dist/client-manifest.json: {e}"))?;
    let client_manifest: serde_json::Value = serde_json::from_str(&client_manifest_raw)
        .map_err(|e| format!("invalid dist/client-manifest.json: {e}"))?;
    let client_file = client_manifest
        .get("entry")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "dist/client-manifest.json missing `entry`".to_string())?
        .to_string();
    let client_chunks: Vec<String> = client_manifest
        .get("chunks")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let server_bytes = std::fs::read(dist.join("server.js")).map_err(|e| e.to_string())?;
    let client_bytes = std::fs::read(public_assets.join(&client_file)).map_err(|e| e.to_string())?;
    let style_bytes = std::fs::read(public_assets.join("style.css")).map_err(|e| e.to_string())?;

    let mut build_hasher = Sha256::new();
    build_hasher.update(&server_bytes);
    build_hasher.update(&client_bytes);
    for chunk in &client_chunks {
        let bytes = std::fs::read(public_assets.join(chunk)).map_err(|e| e.to_string())?;
        build_hasher.update(chunk.as_bytes());
        build_hasher.update(&bytes);
    }
    build_hasher.update(&style_bytes);
    let digest = build_hasher.finalize();
    let build_id: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();

    let client_path = format!("/assets/{client_file}");
    let style_path = format!("/assets/sverust-v1-style-{}.css", short_hash(&style_bytes));

    std::fs::write(
        dist.join("assets.rs"),
        generate_assets_rs(&build_id, &client_file, &client_path, &style_path, manifest),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dist.join("routes.rs"),
        generate_routes_rs(manifest, cfg, &client_chunks),
    )
    .map_err(|e| e.to_string())?;

    if !dist.join("static-html.rs").exists() {
        write_empty_static_html_rs(root)?;
    }

    Ok(build_id)
}
