use axum::body::Body;
use axum::extract::{Query, RawPathParams, State};
use axum::handler::Handler;
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, LOCATION, SET_COOKIE, VARY};
use axum::http::{HeaderValue, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, any, get};
use axum::Router;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tower::ServiceExt;
use url::Url;

use crate::assets::{Assets, StaticHtmlBundle};
use crate::metadata::Metadata;
use crate::page::Page;
use crate::redirect::{RedirectKind, RedirectRule, build_location, validate_redirect};
use crate::renderer::SsrWorkerPool;
use crate::revalidation::Revalidator;
use crate::{PAGE_JSON_MEDIA_TYPE, REVALIDATION_PATH, SSR_STACK_SIZE};

/// Shared runtime state accessible inside Axum handlers.
#[derive(Clone)]
pub struct Site {
    inner: Arc<SiteInner>,
}

struct SiteInner {
    assets: Assets,
    public_url: Url,
    default_locale: String,
    supported_locales: HashSet<String>,
    layout_metadata: BTreeMap<String, Metadata>,
    default_client_cache: Duration,
    renderer: SsrWorkerPool,
    revalidator: Revalidator,
    static_html: StaticHtmlBundle,
    page_semaphore: Arc<Semaphore>,
    page_queue_timeout: Duration,
}

impl Site {
    pub fn assets(&self) -> &Assets {
        &self.inner.assets
    }

    pub fn public_url(&self) -> &Url {
        &self.inner.public_url
    }

    pub fn default_locale(&self) -> &str {
        &self.inner.default_locale
    }

    pub fn is_supported_locale(&self, tag: &str) -> bool {
        tag == self.inner.default_locale || self.inner.supported_locales.contains(tag)
    }

    pub fn default_client_cache(&self) -> Duration {
        self.inner.default_client_cache
    }

    pub fn renderer(&self) -> &SsrWorkerPool {
        &self.inner.renderer
    }

    pub fn revalidator(&self) -> &Revalidator {
        &self.inner.revalidator
    }

    pub(crate) async fn acquire_page_permit(&self) -> Result<OwnedSemaphorePermit, ()> {
        match tokio::time::timeout(
            self.inner.page_queue_timeout,
            self.inner.page_semaphore.clone().acquire_owned(),
        )
        .await
        {
            Ok(Ok(permit)) => Ok(permit),
            _ => Err(()),
        }
    }

    pub(crate) fn merged_metadata(&self, route: &str, page_meta: &Metadata) -> Metadata {
        let mut merged = self
            .inner
            .layout_metadata
            .get("/")
            .cloned()
            .unwrap_or_default();

        // Inherit section metadata segment by segment ("/blog", "/blog/posts", ...).
        let mut prefix = String::new();
        for seg in route.split('/').filter(|s| !s.is_empty()) {
            prefix.push('/');
            prefix.push_str(seg);
            if let Some(m) = self.inner.layout_metadata.get(&prefix) {
                merged = merged.merge(m);
            }
        }
        merged.merge(page_meta)
    }
}

/// Builder for a Sverust server-rendered Svelte 5 application.
pub struct App {
    assets: Assets,
    default_locale: String,
    supported_locales: HashSet<String>,
    pages: Vec<(String, MethodRouter<Site>)>,
    apis: Vec<(String, MethodRouter<Site>)>,
    redirects: Vec<RedirectRule>,
    layout_metadata: BTreeMap<String, Metadata>,
    default_client_cache: Duration,
    boa_workers: usize,
    page_concurrency: usize,
    page_queue_timeout: Duration,
    stream_limit: usize,
    shutdown_timeout: Duration,
    static_html: StaticHtmlBundle,
    static_paths_override: Vec<String>,
    static_html_enabled: bool,
    default_addr: String,
    revalidator: Revalidator,
}

impl App {
    pub fn new(default_locale: &str, assets: Assets) -> Self {
        let boa_workers = SsrWorkerPool::default_worker_count();
        let page_concurrency = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Self {
            assets,
            default_locale: default_locale.to_string(),
            supported_locales: HashSet::new(),
            pages: Vec::new(),
            apis: Vec::new(),
            redirects: Vec::new(),
            layout_metadata: BTreeMap::new(),
            default_client_cache: Duration::ZERO,
            boa_workers,
            page_concurrency,
            page_queue_timeout: Duration::from_secs(15),
            stream_limit: 256,
            shutdown_timeout: Duration::from_secs(30),
            static_html: StaticHtmlBundle::empty(),
            static_paths_override: Vec::new(),
            static_html_enabled: true,
            default_addr: "127.0.0.1:3000".to_string(),
            revalidator: Revalidator::new(256),
        }
    }

    pub fn default_address(mut self, addr: impl Into<String>) -> Self {
        self.default_addr = addr.into();
        self
    }

    pub fn supported_locales<I, S>(mut self, locales: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for loc in locales {
            self.supported_locales.insert(loc.into());
        }
        self
    }

    pub fn static_html_enabled(mut self, enabled: bool) -> Self {
        self.static_html_enabled = enabled;
        self
    }

    pub fn static_paths_config<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.static_paths_override = paths.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_static_html(mut self, bundle: StaticHtmlBundle) -> Self {
        self.static_html = bundle;
        self
    }

    pub fn with_boa_workers(mut self, count: usize) -> Self {
        self.boa_workers = count.max(1);
        self
    }

    pub fn page_concurrency(mut self, count: usize) -> Self {
        self.page_concurrency = count.max(1);
        self
    }

    pub fn stream_limit(mut self, limit: usize) -> Self {
        self.stream_limit = limit.max(1);
        self.revalidator = Revalidator::new(self.stream_limit);
        self
    }

    pub fn shutdown_timeout(mut self, timeout: Duration) -> Self {
        self.shutdown_timeout = timeout;
        self
    }

    pub fn client_cache(mut self, ttl: Duration) -> Self {
        self.default_client_cache = ttl;
        self
    }

    pub fn layout_metadata(mut self, route: &str, metadata: Metadata) -> Self {
        self.layout_metadata.insert(route.to_string(), metadata);
        self
    }

    pub fn revalidator(&self) -> Revalidator {
        self.revalidator.clone()
    }

    /// Register a GET page route backed by a custom Axum handler / loader.
    pub fn page<H, T>(mut self, route: &str, handler: H) -> Self
    where
        H: Handler<T, Site>,
        T: 'static,
    {
        assert!(
            route != REVALIDATION_PATH,
            "route `{route}` is reserved by sverust"
        );
        assert!(
            self.assets.find_page(route).is_some(),
            "route `{route}` has no compiled Svelte page in Assets"
        );
        self.pages.push((route.to_string(), get(handler)));
        self
    }

    /// Register a loader-free file page route (`app/**/page.svelte` with no sibling `page.rs`).
    pub fn file_page(self, route: &str) -> Self {
        self.page(route, |page: Page| async move { page.render_file_page().await })
    }

    /// Register an API route (any HTTP method, including `{*rest}` catch-alls).
    pub fn api(mut self, route: &str, router: MethodRouter<Site>) -> Self {
        assert!(
            !route.starts_with("/assets/sverust-v1-"),
            "API route `{route}` collides with reserved Sverust asset prefix"
        );
        self.apis.push((route.to_string(), router));
        self
    }

    /// Register an HTTP redirect preserving incoming query strings.
    pub fn redirect(mut self, source: &str, destination: &str, kind: RedirectKind) -> Self {
        validate_redirect(source, destination).expect("invalid redirect configuration");
        self.redirects.push(RedirectRule {
            source: source.to_string(),
            destination: destination.to_string(),
            kind,
        });
        self
    }

    /// List concrete loader-free page routes eligible for build-time static HTML.
    pub fn static_paths(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in self.assets.pages {
            if p.has_loader {
                continue;
            }
            if p.route.contains("{locale}") && !p.route.replace("{locale}", "").contains('{') {
                let mut locales = vec![self.default_locale.clone()];
                let mut extra: Vec<_> = self.supported_locales.iter().cloned().collect();
                extra.sort();
                for l in extra {
                    if !locales.contains(&l) {
                        locales.push(l);
                    }
                }
                for loc in locales {
                    out.push(p.route.replace("{locale}", &loc));
                }
            } else if !p.route.contains('{') {
                out.push(p.route.to_string());
            }
        }
        for explicit in &self.static_paths_override {
            if !out.contains(explicit) {
                out.push(explicit.clone());
            }
        }
        out
    }

    pub fn is_static_build() -> bool {
        std::env::args().any(|a| a == "--sverust-build-html")
    }

    pub fn try_into_router(self, public_url: Url) -> io::Result<Router> {
        validate_public_url(&public_url)?;

        let bypass_static = std::env::var("SVERUST_STATIC_HTML").as_deref() == Ok("0");
        let static_active = !bypass_static
            && self.static_html_enabled
            && !self.static_html.entries.is_empty()
            && self.static_html.build_id == self.assets.build_id
            && self.static_html.public_url.trim_end_matches('/')
                == public_url.as_str().trim_end_matches('/');

        let site = Site {
            inner: Arc::new(SiteInner {
                assets: self.assets,
                public_url,
                default_locale: self.default_locale,
                supported_locales: self.supported_locales,
                layout_metadata: self.layout_metadata,
                default_client_cache: self.default_client_cache,
                renderer: SsrWorkerPool::new(self.assets.server_js, self.boa_workers),
                revalidator: self.revalidator,
                static_html: if static_active {
                    self.static_html
                } else {
                    StaticHtmlBundle::empty()
                },
                page_semaphore: Arc::new(Semaphore::new(self.page_concurrency)),
                page_queue_timeout: self.page_queue_timeout,
            }),
        };

        let mut router = Router::new();

        // 1. Immutable content-addressed assets
        let client_path = self.assets.client_js_path;
        let client_bytes = self.assets.client_js;
        let style_path = self.assets.style_css_path;
        let style_bytes = self.assets.style_css;

        router = router.route(
            client_path,
            get(move || async move {
                (
                    [
                        (CONTENT_TYPE, "text/javascript; charset=utf-8"),
                        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
                    ],
                    client_bytes,
                )
            }),
        );
        router = router.route(
            style_path,
            get(move || async move {
                (
                    [
                        (CONTENT_TYPE, "text/css; charset=utf-8"),
                        (CACHE_CONTROL, "public, max-age=31536000, immutable"),
                    ],
                    style_bytes,
                )
            }),
        );

        // 2. SSE revalidation stream
        router = router.route(REVALIDATION_PATH, get(revalidation_handler));

        // 3. Redirects (take priority over pages matching same path)
        let redirect_sources: HashSet<String> =
            self.redirects.iter().map(|r| r.source.clone()).collect();
        for rule in self.redirects {
            let dst = rule.destination;
            let status = rule.kind.status();
            router = router.route(
                &rule.source,
                any(move |raw_params: RawPathParams, req: Request<Body>| {
                    let dst = dst.clone();
                    async move {
                        let params: Vec<(String, String)> = raw_params
                            .iter()
                            .map(|(k, v)| (k.to_string(), v.to_string()))
                            .collect();
                        let location = build_location(&dst, &params, req.uri().query());
                        let mut resp = status.into_response();
                        if let Ok(val) = HeaderValue::from_str(&location) {
                            resp.headers_mut().insert(LOCATION, val);
                        }
                        resp
                    }
                }),
            );
        }

        // 4. Pages
        for (route, handler) in self.pages {
            if !redirect_sources.contains(&route) {
                router = router.route(&route, handler);
            }
        }

        // 5. APIs
        for (route, handler) in self.apis {
            router = router.route(&route, handler);
        }

        // 6. Custom 404 fallback
        router = router.fallback(|page: Page| async move { page.not_found().await });

        // 7. Static HTML fast-path middleware (GET/HEAD, no query, not soft-nav)
        let site_for_mw = site.clone();
        let router = router
            .with_state(site)
            .layer(axum::middleware::from_fn(move |req: Request<Body>, next: axum::middleware::Next| {
                let site = site_for_mw.clone();
                async move {
                    let method = req.method();
                    let is_get_or_head = method == axum::http::Method::GET
                        || method == axum::http::Method::HEAD;
                    let has_query = req.uri().query().is_some();
                    let is_soft_nav = req
                        .headers()
                        .get(ACCEPT)
                        .and_then(|v| v.to_str().ok())
                        .is_some_and(|v| v.contains(PAGE_JSON_MEDIA_TYPE));

                    if is_get_or_head && !has_query && !is_soft_nav {
                        if let Some(html) = site.inner.static_html.lookup(req.uri().path()) {
                            let mut resp = (
                                StatusCode::OK,
                                [
                                    (CONTENT_TYPE, "text/html; charset=utf-8"),
                                    (CACHE_CONTROL, "public, max-age=0, must-revalidate"),
                                    (VARY, "Accept"),
                                ],
                                if method == axum::http::Method::HEAD {
                                    &[][..]
                                } else {
                                    html
                                },
                            )
                                .into_response();
                            resp.headers_mut()
                                .insert("x-sverust-static", HeaderValue::from_static("HIT"));
                            return resp;
                        }
                    }
                    next.run(req).await
                }
            }));

        Ok(router)
    }

    /// Generate build-time static HTML files and write `dist/static-html.rs`.
    pub async fn run_static_build(self) -> io::Result<()> {
        let addr_str =
            std::env::var("SVERUST_ADDR").unwrap_or_else(|_| self.default_addr.clone());
        let public_url_str = std::env::var("SVERUST_PUBLIC_URL")
            .unwrap_or_else(|_| format!("http://{addr_str}"));
        let public_url = Url::parse(&public_url_str)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

        let paths = self.static_paths();
        let build_id = self.assets.build_id;
        let out_dir = PathBuf::from("dist/static");
        let _ = std::fs::remove_dir_all(&out_dir);
        std::fs::create_dir_all(&out_dir)?;

        let explicit: HashSet<String> = self.static_paths_override.iter().cloned().collect();
        let enabled = self.static_html_enabled;
        let router = self.static_html_enabled(false).try_into_router(public_url.clone())?;

        let mut generated = Vec::new();
        if enabled {
            for path in paths {
                let req = Request::builder()
                    .method("GET")
                    .uri(&path)
                    .header(ACCEPT, "text/html")
                    .body(Body::empty())
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
                let resp = router.clone().oneshot(req).await.unwrap();
                let status = resp.status();

                if status.is_redirection() && !explicit.contains(&path) {
                    continue;
                }
                if status != StatusCode::OK {
                    return Err(io::Error::other(format!(
                        "static HTML build failed for `{path}`: expected 200, got {status}"
                    )));
                }
                if resp.headers().contains_key(SET_COOKIE) {
                    return Err(io::Error::other(format!(
                        "static HTML build rejected `{path}`: Set-Cookie header present"
                    )));
                }
                if let Some(cc) = resp.headers().get(CACHE_CONTROL).and_then(|v| v.to_str().ok())
                    && cc.to_ascii_lowercase().contains("no-store")
                {
                    return Err(io::Error::other(format!(
                        "static HTML build rejected `{path}`: Cache-Control contains no-store"
                    )));
                }
                if let Some(vary) = resp.headers().get(VARY).and_then(|v| v.to_str().ok()) {
                    for part in vary.split(',').map(|s| s.trim().to_ascii_lowercase()) {
                        if !part.is_empty() && part != "accept" {
                            return Err(io::Error::other(format!(
                                "static HTML build rejected `{path}`: unsupported Vary header `{part}`"
                            )));
                        }
                    }
                }

                let body_bytes = axum::body::to_bytes(resp.into_body(), 16 * 1024 * 1024)
                    .await
                    .map_err(io::Error::other)?;
                let mut hasher = Sha256::new();
                hasher.update(path.as_bytes());
                let digest = hasher.finalize();
                let hex = digest
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                let file_name = format!("{hex}.html");
                std::fs::write(out_dir.join(&file_name), &body_bytes)?;
                generated.push((path, file_name));
            }
        }

        let mut rs = String::new();
        rs.push_str("// @generated by `sverust --sverust-build-html`\n");
        rs.push_str("pub fn static_html() -> sverust::StaticHtmlBundle {\n");
        rs.push_str("    sverust::StaticHtmlBundle {\n");
        rs.push_str(&format!("        build_id: {build_id:?},\n"));
        rs.push_str(&format!(
            "        public_url: {:?},\n",
            public_url.as_str().trim_end_matches('/')
        ));
        rs.push_str("        entries: &[\n");
        for (path, file_name) in &generated {
            rs.push_str(&format!(
                "            sverust::StaticHtmlEntry {{ path: {path:?}, html: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/dist/static/{file_name}\")) }},\n"
            ));
        }
        rs.push_str("        ],\n");
        rs.push_str("    }\n");
        rs.push_str("}\n");

        std::fs::create_dir_all("dist")?;
        std::fs::write("dist/static-html.rs", rs)?;
        println!(
            "[sverust] Generated {} static HTML document(s) into dist/static/",
            generated.len()
        );
        Ok(())
    }

    /// Start the built-in multi-threaded Tokio server (handles `--sverust-build-html` automatically).
    pub fn serve(self) -> io::Result<()> {
        let default_addr = self.default_addr.clone();
        self.serve_at(&default_addr)
    }

    pub fn serve_at(self, default_address: &str) -> io::Result<()> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_stack_size(SSR_STACK_SIZE)
            .build()?;

        rt.block_on(async move {
            if Self::is_static_build() {
                return self.run_static_build().await;
            }
            let addr_str =
                std::env::var("SVERUST_ADDR").unwrap_or_else(|_| default_address.to_string());
            let addr: SocketAddr = addr_str.parse().map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid bind address `{addr_str}`: {e}"),
                )
            })?;
            let public_url_str = match std::env::var("SVERUST_PUBLIC_URL") {
                Ok(v) => v,
                Err(_) => {
                    if addr.ip().is_unspecified() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "SVERUST_PUBLIC_URL is required when binding to 0.0.0.0 or [::]",
                        ));
                    }
                    format!("http://{addr}")
                }
            };
            let public_url = Url::parse(&public_url_str)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

            let revalidator = self.revalidator();
            let shutdown_timeout = self.shutdown_timeout;
            let static_active = self.static_html_enabled
                && !self.static_html.entries.is_empty()
                && std::env::var("SVERUST_STATIC_HTML").as_deref() != Ok("0");
            let static_count = self.static_html.entries.len();
            let boa_workers = self.boa_workers;

            let router = self.try_into_router(public_url.clone())?;
            let listener = tokio::net::TcpListener::bind(addr).await?;
            println!(
                "[sverust] Listening on http://{addr} (public={public_url}, boa_workers={boa_workers}, static_html={})",
                if static_active { static_count } else { 0 }
            );

            let shutdown = async move {
                let _ = tokio::signal::ctrl_c().await;
                eprintln!("[sverust] Shutting down (timeout {shutdown_timeout:?})...");
                revalidator.close_streams();
            };

            axum::serve(listener, router)
                .with_graceful_shutdown(shutdown)
                .await
        })
    }
}

fn validate_public_url(url: &Url) -> io::Result<()> {
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "public_url must use http:// or https://",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "public_url must not contain credentials",
        ));
    }
    if url.host_str().is_none() || url.host_str() == Some("0.0.0.0") || url.host_str() == Some("[::]") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "public_url must have a concrete non-unspecified host",
        ));
    }
    Ok(())
}

async fn revalidation_handler(
    State(site): State<Site>,
    Query(params): Query<BTreeMap<String, String>>,
) -> Response {
    let since = params
        .get("since")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    site.revalidator().sse_response(since)
}
