use axum::Router;
use axum::body::Body;
use axum::extract::{Query, RawPathParams, State};
use axum::handler::Handler;
use axum::http::header::{
    ACCEPT, CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_NONE_MATCH, LOCATION, SET_COOKIE, VARY,
};
use axum::http::{HeaderValue, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, any, get};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tower::ServiceExt;
use url::Url;

use crate::assets::{Assets, PublicAsset, StaticDir, StaticDirManifest, StaticHtmlBundle};
use crate::metadata::Metadata;
use crate::page::Page;
use crate::redirect::{RedirectKind, RedirectRule, build_location, validate_redirect};
use crate::renderer::{DEFAULT_IDLE_TIMEOUT, SsrWorkerPool};
use crate::revalidation::Revalidator;
use crate::{PAGE_JSON_MEDIA_TYPE, REVALIDATION_PATH, SSR_STACK_SIZE};

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Shared runtime state accessible inside Axum handlers.
#[derive(Clone)]
pub struct Site {
    inner: Arc<SiteInner>,
}

struct SiteInner {
    assets: Assets,
    build_id: String,
    public_url: Url,
    default_locale: String,
    supported_locales: HashSet<String>,
    layout_metadata: BTreeMap<String, Metadata>,
    default_client_cache: Duration,
    renderer: SsrWorkerPool,
    revalidator: Revalidator,
    static_html: StaticHtmlBundle,
    static_dir: Option<StaticDir>,
    page_semaphore: Arc<Semaphore>,
    page_concurrency: usize,
    page_queue_capacity: Option<usize>,
    page_in_flight: Arc<AtomicUsize>,
    page_queue_timeout: Duration,
}

pub(crate) struct PagePermit {
    _permit: OwnedSemaphorePermit,
    in_flight: Arc<AtomicUsize>,
}

impl Drop for PagePermit {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, Ordering::AcqRel);
    }
}

struct QueueWaitGuard(Arc<AtomicUsize>);

impl Drop for QueueWaitGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Site {
    pub fn assets(&self) -> &Assets {
        &self.inner.assets
    }

    pub fn build_id(&self) -> &str {
        &self.inner.build_id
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

    pub(crate) async fn acquire_page_permit(&self) -> Result<PagePermit, ()> {
        let current = self.inner.page_in_flight.fetch_add(1, Ordering::AcqRel);
        let wait_guard = QueueWaitGuard(Arc::clone(&self.inner.page_in_flight));

        if let Some(cap) = self.inner.page_queue_capacity {
            let max_total = self.inner.page_concurrency.saturating_add(cap);
            if current >= max_total {
                return Err(());
            }
        }

        match tokio::time::timeout(
            self.inner.page_queue_timeout,
            self.inner.page_semaphore.clone().acquire_owned(),
        )
        .await
        {
            Ok(Ok(permit)) => {
                // Transfer ownership of the in_flight count to PagePermit.
                std::mem::forget(wait_guard);
                Ok(PagePermit {
                    _permit: permit,
                    in_flight: Arc::clone(&self.inner.page_in_flight),
                })
            }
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
    retained_assets: Vec<Assets>,
    schema_version: Option<String>,
    default_locale: String,
    supported_locales: HashSet<String>,
    pages: Vec<(String, MethodRouter<Site>)>,
    apis: Vec<(String, MethodRouter<Site>)>,
    redirects: Vec<RedirectRule>,
    layout_metadata: BTreeMap<String, Metadata>,
    default_client_cache: Duration,
    boa_workers: usize,
    boa_idle_timeout: Duration,
    pub(crate) runtime_threads: usize,
    page_concurrency: usize,
    page_queue_capacity: Option<usize>,
    page_queue_timeout: Duration,
    stream_limit: usize,
    pub(crate) shutdown_timeout: Duration,
    static_html: StaticHtmlBundle,
    static_dir: Option<PathBuf>,
    public_assets: &'static [PublicAsset],
    client_chunks: &'static [PublicAsset],
    router_layers: Vec<Box<dyn FnOnce(Router) -> Router + Send>>,
    static_paths_override: Vec<String>,
    static_html_enabled: bool,
    default_addr: String,
    default_public_url: Option<String>,
    sitemap_enabled: bool,
    extra_sitemap_paths: Vec<String>,
    robots_txt: Option<String>,
    robots_allow_all: bool,
    security_headers: bool,
    health_check: bool,
    revalidator: Revalidator,
}

impl App {
    pub fn new(default_locale: &str, assets: Assets) -> Self {
        let boa_workers = SsrWorkerPool::default_worker_count();
        let runtime_threads = default_runtime_threads();
        let page_concurrency = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        Self {
            assets,
            retained_assets: Vec::new(),
            schema_version: None,
            default_locale: default_locale.to_string(),
            supported_locales: HashSet::new(),
            pages: Vec::new(),
            apis: Vec::new(),
            redirects: Vec::new(),
            layout_metadata: BTreeMap::new(),
            default_client_cache: Duration::ZERO,
            boa_workers,
            boa_idle_timeout: DEFAULT_IDLE_TIMEOUT,
            runtime_threads,
            page_concurrency,
            page_queue_capacity: None,
            page_queue_timeout: Duration::from_secs(15),
            stream_limit: 256,
            shutdown_timeout: Duration::from_secs(30),
            static_html: StaticHtmlBundle::empty(),
            static_dir: None,
            public_assets: &[],
            client_chunks: &[],
            router_layers: Vec::new(),
            static_paths_override: Vec::new(),
            static_html_enabled: true,
            default_addr: "127.0.0.1:3000".to_string(),
            default_public_url: None,
            sitemap_enabled: false,
            extra_sitemap_paths: Vec::new(),
            robots_txt: None,
            robots_allow_all: false,
            security_headers: false,
            health_check: false,
            revalidator: Revalidator::new(256),
        }
    }

    /// Serve an automatically generated `/sitemap.xml` built from static routes and any
    /// paths added via [`App::sitemap_paths`].
    pub fn with_sitemap(mut self) -> Self {
        self.sitemap_enabled = true;
        self
    }

    /// Add extra concrete paths (e.g. `["/posts/hello"]`) to `/sitemap.xml` and enable it.
    pub fn sitemap_paths<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.sitemap_enabled = true;
        self.extra_sitemap_paths
            .extend(paths.into_iter().map(Into::into));
        self
    }

    /// Serve a custom `/robots.txt` response (`text/plain; charset=utf-8`).
    pub fn with_robots_txt(mut self, content: impl Into<String>) -> Self {
        self.robots_txt = Some(content.into());
        self.robots_allow_all = false;
        self
    }

    /// Serve `/robots.txt` allowing all crawlers (appends `Sitemap:` when sitemap is enabled).
    pub fn robots_allow_all(mut self) -> Self {
        self.robots_allow_all = true;
        self.robots_txt = None;
        self
    }

    /// Add baseline security response headers (`nosniff`, `X-Frame-Options`, `Referrer-Policy`,
    /// `Permissions-Policy`) without overriding headers already set by a route.
    pub fn with_security_headers(mut self) -> Self {
        self.security_headers = true;
        self
    }

    /// Serve `GET /healthz` returning `{"ok":true,"build_id":"...","workers":N}` with `no-store`.
    pub fn with_health_check(mut self) -> Self {
        self.health_check = true;
        self
    }

    pub fn default_address(mut self, addr: impl Into<String>) -> Self {
        self.default_addr = addr.into();
        self
    }

    /// Default canonical public URL (overridden by `SVERUST_PUBLIC_URL` or `--public-url`).
    pub fn default_public_url(mut self, url: impl Into<String>) -> Self {
        self.default_public_url = Some(url.into());
        self
    }

    /// Mix a Rust props contract version into `build_id` so caches invalidate even when JS assets are unchanged.
    pub fn schema_version(mut self, version: impl Into<String>) -> Self {
        self.schema_version = Some(version.into());
        self
    }

    /// Continue serving content-addressed JS/CSS assets from a prior release during rollouts.
    pub fn retain_assets(mut self, assets: Assets) -> Self {
        self.retained_assets.push(assets);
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

    /// Serve prerendered static HTML files from an external directory containing `manifest.json` and `<sha256>.html`.
    pub fn with_static_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.static_dir = Some(directory.into());
        self
    }

    /// Serve embedded static files from `public/` (e.g., `/favicon.ico`, `/images/*`).
    pub fn with_public_assets(mut self, assets: &'static [PublicAsset]) -> Self {
        self.public_assets = assets;
        self
    }

    /// Serve embedded content-addressed route/shared JS chunks generated by code splitting.
    pub fn with_client_chunks(mut self, chunks: &'static [PublicAsset]) -> Self {
        self.client_chunks = chunks;
        self
    }

    /// Share typed application state (DB pool, HTTP client, config) with `page.rs` loaders and APIs via `axum::Extension<T>`.
    pub fn extension<T>(self, value: T) -> Self
    where
        T: Clone + Send + Sync + 'static,
    {
        self.layer(axum::Extension(value))
    }

    /// Attach any Tower/Axum middleware layer across all pages, APIs, static hits, public files, and 404s.
    pub fn layer<L>(mut self, layer: L) -> Self
    where
        L: tower::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower::Service<Request<Body>> + Clone + Send + Sync + 'static,
        <L::Service as tower::Service<Request<Body>>>::Response: IntoResponse + 'static,
        <L::Service as tower::Service<Request<Body>>>::Error: Into<std::convert::Infallible> + 'static,
        <L::Service as tower::Service<Request<Body>>>::Future: Send + 'static,
    {
        self.router_layers
            .push(Box::new(move |router: Router| router.layer(layer)));
        self
    }

    pub fn with_boa_workers(mut self, count: usize) -> Self {
        self.boa_workers = count.max(1);
        self
    }

    /// Retire idle Boa SSR workers after `timeout` to reclaim memory (`Duration::ZERO` disables).
    pub fn with_boa_idle_timeout(mut self, timeout: Duration) -> Self {
        self.boa_idle_timeout = timeout;
        self
    }

    /// Set the worker thread count for Sverust's built-in Tokio runtime (defaults to `1..=4`).
    pub fn with_runtime_threads(mut self, count: usize) -> Self {
        self.runtime_threads = count.max(1);
        self
    }

    pub fn page_concurrency(mut self, count: usize) -> Self {
        self.page_concurrency = count.max(1);
        self
    }

    /// Cap queued dynamic page renders and wait timeout; excess or expired requests return HTTP 503.
    pub fn page_queue(mut self, capacity: usize, timeout: Duration) -> Self {
        self.page_queue_capacity = Some(capacity);
        self.page_queue_timeout = timeout;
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
            route != REVALIDATION_PATH && !route.starts_with("/assets/sverust-v1-"),
            "route `{route}` is reserved by sverust"
        );
        assert!(
            self.assets.find_page(route).is_some(),
            "route `{route}` has no compiled Svelte page in Assets"
        );
        let handler = get(handler).layer(axum::middleware::from_fn(
            move |req: Request<Body>, next: axum::middleware::Next| async move {
                let site = req.extensions().get::<Site>().cloned();
                if let Some(site) = site {
                    match site.acquire_page_permit().await {
                        Ok(_permit) => return next.run(req).await,
                        Err(()) => {
                            return (StatusCode::SERVICE_UNAVAILABLE, "Server busy")
                                .into_response();
                        }
                    }
                }
                next.run(req).await
            },
        ));
        self.pages.push((route.to_string(), handler));
        self
    }

    /// Register a loader-free file page route (`app/**/page.svelte` with no sibling `page.rs`).
    pub fn file_page(self, route: &str) -> Self {
        self.page(route, |page: Page| async move {
            page.render_file_page().await
        })
    }

    /// Register an API route (any HTTP method, including `{*rest}` catch-alls).
    pub fn api(mut self, route: &str, router: MethodRouter<Site>) -> Self {
        assert!(
            route != REVALIDATION_PATH && !route.starts_with("/assets/sverust-v1-"),
            "API route `{route}` collides with reserved Sverust path"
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
        prerender_arg().is_some() || std::env::args().any(|a| a == "--sverust-build-html")
    }

    fn effective_build_id(&self) -> String {
        compute_build_id(self.assets.build_id, self.schema_version.as_deref())
    }

    /// Convert this app into an Axum `Router`, panicking if configuration is invalid.
    pub fn into_router(self, public_url: Url) -> Router {
        self.try_into_router(public_url)
            .expect("invalid Sverust router configuration")
    }

    pub fn try_into_router(self, public_url: Url) -> io::Result<Router> {
        validate_public_url(&public_url)?;
        check_param_name_collisions(&self.pages, &self.apis, &self.redirects)?;

        let build_id = self.effective_build_id();
        let bypass_static = std::env::var("SVERUST_STATIC_HTML").as_deref() == Ok("0");
        let static_active = !bypass_static
            && self.static_html_enabled
            && !self.static_html.entries.is_empty()
            && self.static_html.build_id == build_id
            && self.static_html.public_url.trim_end_matches('/')
                == public_url.as_str().trim_end_matches('/');

        let sitemap_enabled = self.sitemap_enabled;
        let extra_sitemap_paths = self.extra_sitemap_paths.clone();
        let robots_txt = self.robots_txt.clone();
        let robots_allow_all = self.robots_allow_all;
        let sitemap_base_paths = if sitemap_enabled {
            self.static_paths()
        } else {
            Vec::new()
        };
        let sitemap_origin = public_url.as_str().trim_end_matches('/').to_string();

        let static_dir_path = self
            .static_dir
            .or_else(|| std::env::var_os("SVERUST_STATIC_DIR").map(PathBuf::from));
        let static_dir = if !bypass_static && self.static_html_enabled {
            static_dir_path
                .as_deref()
                .and_then(|dir| StaticDir::load(dir, &build_id, public_url.as_str()))
        } else {
            None
        };

        let site = Site {
            inner: Arc::new(SiteInner {
                assets: self.assets,
                build_id: build_id.clone(),
                public_url,
                default_locale: self.default_locale,
                supported_locales: self.supported_locales,
                layout_metadata: self.layout_metadata,
                default_client_cache: self.default_client_cache,
                renderer: SsrWorkerPool::with_idle_timeout(
                    self.assets.server_js,
                    self.boa_workers,
                    self.boa_idle_timeout,
                ),
                revalidator: self.revalidator,
                static_html: if static_active {
                    self.static_html
                } else {
                    StaticHtmlBundle::empty()
                },
                static_dir,
                page_semaphore: Arc::new(Semaphore::new(self.page_concurrency)),
                page_concurrency: self.page_concurrency,
                page_queue_capacity: self.page_queue_capacity,
                page_in_flight: Arc::new(AtomicUsize::new(0)),
                page_queue_timeout: self.page_queue_timeout,
            }),
        };

        let mut router = Router::new();
        let mut mounted_assets = HashSet::new();

        // 1. Immutable content-addressed assets (current + retained prior releases)
        for asset_set in std::iter::once(&self.assets).chain(self.retained_assets.iter()) {
            if mounted_assets.insert(asset_set.client_js_path) {
                let bytes = asset_set.client_js;
                router = router.route(
                    asset_set.client_js_path,
                    get(move || async move {
                        (
                            [
                                (CONTENT_TYPE, "text/javascript; charset=utf-8"),
                                (CACHE_CONTROL, "public, max-age=31536000, immutable"),
                            ],
                            bytes,
                        )
                    }),
                );
            }
            if mounted_assets.insert(asset_set.style_css_path) {
                let bytes = asset_set.style_css;
                router = router.route(
                    asset_set.style_css_path,
                    get(move || async move {
                        (
                            [
                                (CONTENT_TYPE, "text/css; charset=utf-8"),
                                (CACHE_CONTROL, "public, max-age=31536000, immutable"),
                            ],
                            bytes,
                        )
                    }),
                );
            }
        }

        // 1b. Code-split client route and shared JS chunks (immutable content-addressed)
        for chunk in self.client_chunks {
            if mounted_assets.insert(chunk.path) {
                let bytes = chunk.bytes;
                let content_type = chunk.content_type;
                router = router.route(
                    chunk.path,
                    get(move || async move {
                        (
                            [
                                (CONTENT_TYPE, content_type),
                                (CACHE_CONTROL, "public, max-age=31536000, immutable"),
                            ],
                            bytes,
                        )
                    }),
                );
            }
        }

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
        let mut claimed_routes: HashSet<String> = redirect_sources.clone();
        for (route, handler) in self.pages {
            if !redirect_sources.contains(&route) {
                claimed_routes.insert(route.clone());
                router = router.route(&route, handler);
            }
        }

        // 5. APIs
        for (route, handler) in self.apis {
            claimed_routes.insert(route.clone());
            router = router.route(&route, handler);
        }

        // 6. Embedded `public/` static files (skipping paths explicitly overridden by a page/API/redirect)
        for asset in self.public_assets {
            if asset.path == REVALIDATION_PATH || asset.path.starts_with("/assets/sverust-v1-") {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("public asset `{}` collides with reserved Sverust path", asset.path),
                ));
            }
            if claimed_routes.contains(asset.path) || !mounted_assets.insert(asset.path) {
                continue;
            }
            let bytes = asset.bytes;
            let content_type = asset.content_type;
            let etag = format!("\"{}\"", &sha256_hex(bytes)[..16]);
            router = router.route(
                asset.path,
                get(move |headers: axum::http::HeaderMap| {
                    let etag = etag.clone();
                    async move {
                        if headers
                            .get(IF_NONE_MATCH)
                            .and_then(|v| v.to_str().ok())
                            .is_some_and(|v| v.trim() == etag || v.split(',').any(|p| p.trim() == etag))
                        {
                            return (
                                StatusCode::NOT_MODIFIED,
                                [
                                    (CACHE_CONTROL, "public, max-age=3600".to_string()),
                                    (ETAG, etag),
                                ],
                            )
                                .into_response();
                        }
                        (
                            StatusCode::OK,
                            [
                                (CONTENT_TYPE, content_type.to_string()),
                                (CACHE_CONTROL, "public, max-age=3600".to_string()),
                                (ETAG, etag),
                            ],
                            bytes,
                        )
                            .into_response()
                    }
                }),
            );
        }

        // 6b. Optional built-in SEO routes (`/sitemap.xml` and `/robots.txt`)
        if sitemap_enabled && !claimed_routes.contains("/sitemap.xml") {
            let mut all_paths: Vec<String> = sitemap_base_paths;
            all_paths.extend(extra_sitemap_paths);
            all_paths.sort();
            all_paths.dedup();
            let xml = render_sitemap_xml(&sitemap_origin, &all_paths);
            router = router.route(
                "/sitemap.xml",
                get(move || {
                    let xml = xml.clone();
                    async move {
                        (
                            StatusCode::OK,
                            [
                                (CONTENT_TYPE, "application/xml; charset=utf-8"),
                                (CACHE_CONTROL, "public, max-age=3600"),
                            ],
                            xml,
                        )
                    }
                }),
            );
        }
        if (robots_allow_all || robots_txt.is_some()) && !claimed_routes.contains("/robots.txt") {
            let body = if let Some(custom) = robots_txt {
                custom
            } else {
                render_robots_txt_allow_all(&sitemap_origin, sitemap_enabled)
            };
            router = router.route(
                "/robots.txt",
                get(move || {
                    let body = body.clone();
                    async move {
                        (
                            StatusCode::OK,
                            [
                                (CONTENT_TYPE, "text/plain; charset=utf-8"),
                                (CACHE_CONTROL, "public, max-age=3600"),
                            ],
                            body,
                        )
                    }
                }),
            );
        }

        // 7. Custom 404 fallback
        router = router.fallback(|page: Page| async move { page.not_found().await });

        // 8. Static HTML fast-path middleware (GET/HEAD, no query, not soft-nav)
        let site_for_mw = site.clone();
        let mut router = router.with_state(site).layer(axum::middleware::from_fn(
            move |mut req: Request<Body>, next: axum::middleware::Next| {
                let site = site_for_mw.clone();
                async move {
                    req.extensions_mut().insert(site.clone());
                    let method = req.method();
                    let is_get_or_head =
                        method == axum::http::Method::GET || method == axum::http::Method::HEAD;
                    let has_query = req.uri().query().is_some();
                    let is_soft_nav = req
                        .headers()
                        .get(ACCEPT)
                        .and_then(|v| v.to_str().ok())
                        .is_some_and(|v| v.contains(PAGE_JSON_MEDIA_TYPE));

                    if is_get_or_head && !has_query && !is_soft_nav {
                        let path = req.uri().path();
                        if let Some(html) = site.inner.static_html.lookup(path) {
                            return static_hit_response(method, html.to_vec());
                        }
                        if let Some(dir) = &site.inner.static_dir
                            && let Some(html) = dir.read(path).await
                        {
                            return static_hit_response(method, html);
                        }
                    }
                    next.run(req).await
                }
            },
        ));

        // 9. User extensions and middleware layers (apply to pages, APIs, static hits, public files, and 404s)
        if self.health_check {
            let health_json = format!(
                "{{\"ok\":true,\"build_id\":{},\"workers\":{}}}",
                serde_json::to_string(&build_id).unwrap_or_else(|_| "\"\"".to_string()),
                self.boa_workers
            );
            router = router.route(
                "/healthz",
                axum::routing::get(move || {
                    let body = health_json.clone();
                    async move {
                        Response::builder()
                            .status(StatusCode::OK)
                            .header(CONTENT_TYPE, "application/json; charset=utf-8")
                            .header(CACHE_CONTROL, "no-store")
                            .body(Body::from(body))
                            .unwrap()
                    }
                }),
            );
        }

        for apply in self.router_layers {
            router = apply(router);
        }

        if self.security_headers {
            router = router.layer(axum::middleware::from_fn(
                |req: axum::extract::Request, next: axum::middleware::Next| async move {
                    let mut resp = next.run(req).await;
                    let headers = resp.headers_mut();
                    headers
                        .entry(axum::http::header::X_CONTENT_TYPE_OPTIONS)
                        .or_insert_with(|| HeaderValue::from_static("nosniff"));
                    headers
                        .entry(axum::http::header::X_FRAME_OPTIONS)
                        .or_insert_with(|| HeaderValue::from_static("DENY"));
                    headers
                        .entry(axum::http::header::REFERRER_POLICY)
                        .or_insert_with(|| HeaderValue::from_static("strict-origin-when-cross-origin"));
                    headers
                        .entry(axum::http::header::HeaderName::from_static("permissions-policy"))
                        .or_insert_with(|| {
                            HeaderValue::from_static("camera=(), microphone=(), geolocation=()")
                        });
                    resp
                },
            ));
        }

        // 10. Optional response compression (`features = ["compression"]`), keeping SSE uncompressed.
        #[cfg(feature = "compression")]
        let router = {
            use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
            use tower_http::compression::CompressionLayer;
            let predicate = DefaultPredicate::new().and(NotForContentType::const_new("text/event-stream"));
            router.layer(CompressionLayer::new().compress_when(predicate))
        };

        Ok(router)
    }

    async fn render_static_entries(
        self,
        public_url: &Url,
        paths: &[String],
        out_dir: &Path,
        explicit: &HashSet<String>,
    ) -> io::Result<(String, Vec<(String, String)>)> {
        validate_public_url(public_url)?;
        let build_id = self.effective_build_id();
        std::fs::create_dir_all(out_dir)?;

        let router = self
            .static_html_enabled(false)
            .try_into_router(public_url.clone())?;

        let mut generated = Vec::new();
        for path in paths {
            let req = Request::builder()
                .method("GET")
                .uri(path)
                .header(ACCEPT, "text/html")
                .body(Body::empty())
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
            let resp = router.clone().oneshot(req).await.unwrap();
            let status = resp.status();

            if status.is_redirection() && !explicit.contains(path) {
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
            let hex = sha256_hex(path.as_bytes());
            let file_name = format!("{hex}.html");
            write_atomic(out_dir.join(&file_name), &body_bytes)?;
            generated.push((path.clone(), file_name));
        }

        Ok((build_id, generated))
    }

    /// Generate build-time static HTML files and write `dist/static-html.rs`.
    pub async fn run_static_build(self) -> io::Result<()> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let addr_base = apply_port_env(
            &std::env::var("SVERUST_ADDR").unwrap_or_else(|_| self.default_addr.clone()),
        )?;
        let addr_str = apply_addr_flags(&addr_base, &args)?;
        let public_url = resolve_public_url(
            &addr_str,
            parse_public_url_flag(&args)?.as_deref(),
            self.default_public_url.as_deref(),
        )?;

        let out_dir = PathBuf::from("dist/static");
        let _ = std::fs::remove_dir_all(&out_dir);
        std::fs::create_dir_all(&out_dir)?;

        let paths = self.static_paths();
        let explicit: HashSet<String> = self.static_paths_override.iter().cloned().collect();
        let enabled = self.static_html_enabled;

        let (build_id, generated) = if enabled {
            self.render_static_entries(&public_url, &paths, &out_dir, &explicit)
                .await?
        } else {
            (self.effective_build_id(), Vec::new())
        };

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
        write_atomic(PathBuf::from("dist/static-html.rs"), rs.as_bytes())?;
        println!(
            "[sverust] Generated {} static HTML document(s) into dist/static/",
            generated.len()
        );
        Ok(())
    }

    /// Render the given concrete paths into an external directory with an atomic `manifest.json`.
    ///
    /// Pass the same directory to `App::with_static_dir` (or `SVERUST_STATIC_DIR`) at runtime.
    pub async fn prerender(
        self,
        public_url: Url,
        paths: Vec<String>,
        directory: impl Into<PathBuf>,
    ) -> io::Result<()> {
        let dir = directory.into();
        let explicit: HashSet<String> = paths.iter().cloned().collect();
        let (build_id, generated) = self
            .render_static_entries(&public_url, &paths, &dir, &explicit)
            .await?;

        let files: BTreeMap<String, String> = generated.into_iter().collect();
        let manifest = StaticDirManifest {
            build_id,
            public_url: public_url.as_str().trim_end_matches('/').to_string(),
            files,
        };
        let manifest_json = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| io::Error::other(format!("failed to serialize manifest.json: {e}")))?;
        write_atomic(dir.join("manifest.json"), &manifest_json)?;
        Ok(())
    }

    /// Start the built-in multi-threaded Tokio server (handles `--sverust-build-html` / `--sverust-prerender`).
    pub fn serve(self) -> io::Result<()> {
        let default_addr = self.default_addr.clone();
        self.serve_at(&default_addr)
    }

    pub fn serve_at(self, default_address: &str) -> io::Result<()> {
        let shutdown = async move {
            let _ = tokio::signal::ctrl_c().await;
        };
        self.serve_with_shutdown(default_address, shutdown)
    }

    /// Run on a private multi-threaded Tokio runtime (`SSR_STACK_SIZE`) with caller-owned shutdown.
    /// Does not register process signal handlers.
    pub fn serve_with_shutdown<F>(self, default_address: &str, shutdown: F) -> io::Result<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut rt_threads = self.runtime_threads;
        if let Ok(raw) = std::env::var("SVERUST_RUNTIME_THREADS") {
            rt_threads = parse_positive_usize("SVERUST_RUNTIME_THREADS", &raw)?;
        }
        if let Some(n) = parse_runtime_threads_flag(&args)? {
            rt_threads = n;
        }
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(rt_threads)
            .enable_all()
            .thread_stack_size(SSR_STACK_SIZE)
            .build()?;
        let base_addr = apply_port_env(
            &std::env::var("SVERUST_ADDR").unwrap_or_else(|_| default_address.to_string()),
        )?;
        rt.block_on(self.serve_async_with_shutdown(&base_addr, shutdown))
    }

    /// Serve inside an existing Tokio runtime (including `current_thread`) with graceful drain.
    ///
    /// When embedding inside a custom Tokio runtime, configure worker threads with
    /// `.thread_stack_size(sverust::SSR_STACK_SIZE)`.
    pub async fn serve_async_with_shutdown<F>(mut self, address: &str, shutdown: F) -> io::Result<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let base_addr = apply_port_env(address)?;
        let resolved_address = apply_addr_flags(&base_addr, &args)?;
        let address = resolved_address.as_str();
        let public_url_flag = parse_public_url_flag(&args)?;

        if let Ok(raw) = std::env::var("SVERUST_WORKERS") {
            self.boa_workers = parse_positive_usize("SVERUST_WORKERS", &raw)?;
        }
        if let Ok(raw) = std::env::var("SVERUST_IDLE_TIMEOUT") {
            self.boa_idle_timeout = Duration::from_secs(parse_u64("SVERUST_IDLE_TIMEOUT", &raw)?);
        }
        let (workers_flag, idle_flag) = parse_worker_flags(&args)?;
        if let Some(w) = workers_flag {
            self.boa_workers = w;
        }
        if let Some(secs) = idle_flag {
            self.boa_idle_timeout = Duration::from_secs(secs);
        }

        if let Some(dir) = prerender_arg() {
            let public_url = resolve_public_url(
                address,
                public_url_flag.as_deref(),
                self.default_public_url.as_deref(),
            )?;
            let paths = self.static_paths();
            return self.prerender(public_url, paths, dir).await;
        }
        if std::env::args().any(|a| a == "--sverust-build-html") {
            return self.run_static_build().await;
        }

        let addr: SocketAddr = address.parse().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid bind address `{address}`: {e}"),
            )
        })?;
        let public_url = resolve_public_url(
            &addr.to_string(),
            public_url_flag.as_deref(),
            self.default_public_url.as_deref(),
        )?;

        let revalidator = self.revalidator();
        let shutdown_timeout = self.shutdown_timeout;
        let boa_workers = self.boa_workers;
        let boa_idle_timeout = self.boa_idle_timeout;
        let build_id = self.effective_build_id();
        let bypass_static = std::env::var("SVERUST_STATIC_HTML").as_deref() == Ok("0");
        let embedded_count = if !bypass_static
            && self.static_html_enabled
            && self.static_html.build_id == build_id
            && self.static_html.public_url.trim_end_matches('/')
                == public_url.as_str().trim_end_matches('/')
        {
            self.static_html.entries.len()
        } else {
            0
        };
        let dir_count = if !bypass_static && self.static_html_enabled {
            self.static_dir
                .as_deref()
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("SVERUST_STATIC_DIR").map(PathBuf::from))
                .and_then(|d| StaticDir::load(&d, &build_id, public_url.as_str()))
                .map(|sd| sd.count())
                .unwrap_or(0)
        } else {
            0
        };

        let public_count = self.public_assets.len();
        let router = self.try_into_router(public_url.clone())?;
        let listener = tokio::net::TcpListener::bind(addr).await?;
        let bound_addr = listener.local_addr()?;
        println!(
            "[sverust] Listening on http://{bound_addr} (public={public_url}, boa_workers={boa_workers}, idle_timeout={}s, static_html={}, public_files={public_count})",
            boa_idle_timeout.as_secs(),
            embedded_count + dir_count
        );

        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let graceful = async move {
            shutdown.await;
            eprintln!("[sverust] Shutting down (timeout {shutdown_timeout:?})...");
            revalidator.close_streams();
            let _ = done_tx.send(());
        };

        let server = std::future::IntoFuture::into_future(
            axum::serve(listener, router).with_graceful_shutdown(graceful),
        );
        tokio::pin!(server);

        tokio::select! {
            res = &mut server => res,
            _ = done_rx => {
                match tokio::time::timeout(shutdown_timeout, &mut server).await {
                    Ok(res) => res,
                    Err(_) => {
                        eprintln!("[sverust] Shutdown timeout ({shutdown_timeout:?}) expired.");
                        Ok(())
                    }
                }
            }
        }
    }
}

fn static_hit_response(method: &axum::http::Method, html: Vec<u8>) -> Response {
    let body = if method == axum::http::Method::HEAD {
        Vec::new()
    } else {
        html
    };
    let mut resp = (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "text/html; charset=utf-8"),
            (CACHE_CONTROL, "public, max-age=0, must-revalidate"),
            (VARY, "Accept"),
        ],
        body,
    )
        .into_response();
    resp.headers_mut()
        .insert("x-sverust-static", HeaderValue::from_static("HIT"));
    resp
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn compute_build_id(asset_build_id: &str, schema_version: Option<&str>) -> String {
    match schema_version {
        Some(v) if !v.is_empty() => {
            let suffix = &sha256_hex(v.as_bytes())[..8];
            format!("{asset_build_id}-{suffix}")
        }
        _ => asset_build_id.to_string(),
    }
}

fn write_atomic(path: PathBuf, bytes: &[u8]) -> io::Result<()> {
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("out");
    let tmp = path.with_file_name(format!(".{file_name}.tmp-{pid}-{seq}"));
    let write_res = (|| -> io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        use std::io::Write;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

fn prerender_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--sverust-prerender" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = arg.strip_prefix("--sverust-prerender=") {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

fn default_runtime_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(1)
}

fn parse_positive_usize(label: &str, raw: &str) -> io::Result<usize> {
    let n = raw.parse::<usize>().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid `{label}` value `{raw}` (expected integer >= 1)"),
        )
    })?;
    if n == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid `{label}` value `0` (expected integer >= 1)"),
        ));
    }
    Ok(n)
}

fn parse_u64(label: &str, raw: &str) -> io::Result<u64> {
    raw.parse::<u64>().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid `{label}` value `{raw}` (expected integer >= 0)"),
        )
    })
}

fn parse_runtime_threads_flag(args: &[String]) -> io::Result<Option<usize>> {
    let mut threads = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "--runtime-threads" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "missing value for `--runtime-threads`",
                )
            })?;
            threads = Some(parse_positive_usize("--runtime-threads", val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--runtime-threads=") {
            threads = Some(parse_positive_usize("--runtime-threads", val)?);
            i += 1;
        } else {
            i += 1;
        }
    }
    Ok(threads)
}

fn parse_public_url_flag(args: &[String]) -> io::Result<Option<String>> {
    let mut url = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "--public-url" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing value for `--public-url`")
            })?;
            if val.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--public-url cannot be empty",
                ));
            }
            url = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--public-url=") {
            if val.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--public-url cannot be empty",
                ));
            }
            url = Some(val.to_string());
            i += 1;
        } else {
            i += 1;
        }
    }
    Ok(url)
}

fn apply_port_env(base_addr: &str) -> io::Result<String> {
    let Ok(raw) = std::env::var("SVERUST_PORT") else {
        return Ok(base_addr.to_string());
    };
    let port = parse_port(&raw).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid SVERUST_PORT: {e}"),
        )
    })?;
    let (host, _) = split_host_port(base_addr);
    Ok(format_host_port(&host, port))
}

fn parse_worker_flags(args: &[String]) -> io::Result<(Option<usize>, Option<u64>)> {
    let mut workers = None;
    let mut idle = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "--workers" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing value for `--workers`")
            })?;
            workers = Some(parse_positive_usize("--workers", val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--workers=") {
            workers = Some(parse_positive_usize("--workers", val)?);
            i += 1;
        } else if arg == "--idle-timeout" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing value for `--idle-timeout`")
            })?;
            idle = Some(parse_u64("--idle-timeout", val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--idle-timeout=") {
            idle = Some(parse_u64("--idle-timeout", val)?);
            i += 1;
        } else {
            i += 1;
        }
    }
    Ok((workers, idle))
}

fn parse_port(raw: &str) -> io::Result<u16> {
    raw.parse::<u16>().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid --port value `{raw}` (expected integer 0..=65535)"),
        )
    })
}

fn split_host_port(addr: &str) -> (String, u16) {
    if let Ok(sock) = addr.parse::<SocketAddr>() {
        let host = match sock.ip() {
            std::net::IpAddr::V4(v4) => v4.to_string(),
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
        };
        return (host, sock.port());
    }
    if let Some((h, p)) = addr.rsplit_once(':')
        && let Ok(port) = p.parse::<u16>()
    {
        return (h.to_string(), port);
    }
    ("127.0.0.1".to_string(), 3000)
}

fn format_host_port(host: &str, port: u16) -> String {
    let formatted_host = if host.contains(':') && !(host.starts_with('[') && host.ends_with(']')) {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    format!("{formatted_host}:{port}")
}

/// Apply optional `--addr`, `--host`, and `--port` / `-p` launch flags on top of `base_addr`.
/// Unrelated application flags are ignored.
fn apply_addr_flags(base_addr: &str, args: &[String]) -> io::Result<String> {
    let mut addr_override: Option<String> = None;
    let mut host_override: Option<String> = None;
    let mut port_override: Option<u16> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "--port" || arg == "-p" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, format!("missing value for `{arg}`"))
            })?;
            port_override = Some(parse_port(val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--port=") {
            port_override = Some(parse_port(val)?);
            i += 1;
        } else if arg == "--host" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing value for `--host`")
            })?;
            if val.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "--host cannot be empty"));
            }
            host_override = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--host=") {
            if val.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "--host cannot be empty"));
            }
            host_override = Some(val.to_string());
            i += 1;
        } else if arg == "--addr" {
            let val = args.get(i + 1).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "missing value for `--addr`")
            })?;
            addr_override = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--addr=") {
            addr_override = Some(val.to_string());
            i += 1;
        } else {
            i += 1;
        }
    }

    if addr_override.is_none() && host_override.is_none() && port_override.is_none() {
        return Ok(base_addr.to_string());
    }

    let seed = addr_override.as_deref().unwrap_or(base_addr);
    let (mut host, mut port) = split_host_port(seed);
    if addr_override.is_some() {
        let sock: SocketAddr = seed.parse().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid --addr value `{seed}`: {e}"),
            )
        })?;
        host = match sock.ip() {
            std::net::IpAddr::V4(v4) => v4.to_string(),
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
        };
        port = sock.port();
    }
    if let Some(h) = host_override {
        if h.contains(':') && h.parse::<std::net::Ipv6Addr>().is_err() && !(h.starts_with('[') && h.ends_with(']')) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid --host value `{h}` (do not include a port; use --port or --addr)"),
            ));
        }
        host = h;
    }
    if let Some(p) = port_override {
        port = p;
    }
    Ok(format_host_port(&host, port))
}

fn default_public_url_for_addr(address: &str) -> (String, bool) {
    if let Ok(sock) = address.parse::<SocketAddr>()
        && sock.ip().is_unspecified()
    {
        let fallback = if sock.is_ipv6() {
            format!("http://[::1]:{}", sock.port())
        } else {
            format!("http://127.0.0.1:{}", sock.port())
        };
        return (fallback, true);
    }
    (format!("http://{address}"), false)
}

fn resolve_public_url(
    address: &str,
    cli_flag: Option<&str>,
    config_default: Option<&str>,
) -> io::Result<Url> {
    let raw = if let Some(v) = cli_flag {
        v.to_string()
    } else if let Ok(v) = std::env::var("SVERUST_PUBLIC_URL") {
        v
    } else if let Some(v) = config_default {
        v.to_string()
    } else {
        let (fallback, used_unspecified_fallback) = default_public_url_for_addr(address);
        if used_unspecified_fallback {
            eprintln!(
                "[sverust] note: SVERUST_PUBLIC_URL not set for {address}; using {fallback} for canonical URLs"
            );
        }
        fallback
    };
    let url = Url::parse(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    validate_public_url(&url)?;
    Ok(url)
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

fn route_shape_and_params(route: &str) -> (String, Vec<String>) {
    let mut shape_parts = Vec::new();
    let mut params = Vec::new();
    for seg in route.split('/').filter(|s| !s.is_empty()) {
        if let Some(inner) = seg.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if let Some(rest) = inner.strip_prefix('*') {
                shape_parts.push("{*}".to_string());
                params.push(rest.to_string());
            } else {
                shape_parts.push("{}".to_string());
                params.push(inner.to_string());
            }
        } else {
            shape_parts.push(seg.to_string());
        }
    }
    (format!("/{}", shape_parts.join("/")), params)
}

fn check_param_name_collisions(
    pages: &[(String, MethodRouter<Site>)],
    apis: &[(String, MethodRouter<Site>)],
    redirects: &[RedirectRule],
) -> io::Result<()> {
    let mut seen: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    let all_routes = pages
        .iter()
        .map(|(r, _)| r.as_str())
        .chain(apis.iter().map(|(r, _)| r.as_str()))
        .chain(redirects.iter().map(|r| r.source.as_str()));

    for route in all_routes {
        let (shape, params) = route_shape_and_params(route);
        if params.is_empty() {
            continue;
        }
        if let Some((prev_route, prev_params)) = seen.get(&shape) {
            if prev_params != &params {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "conflicting route parameter names between `{prev_route}` and `{route}`"
                    ),
                ));
            }
        } else {
            seen.insert(shape, (route.to_string(), params));
        }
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

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn render_sitemap_xml(origin: &str, paths: &[String]) -> String {
    let base = origin.trim_end_matches('/');
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for p in paths {
        let loc = if p.starts_with('/') {
            format!("{base}{p}")
        } else {
            format!("{base}/{p}")
        };
        out.push_str("  <url><loc>");
        out.push_str(&xml_escape(&loc));
        out.push_str("</loc></url>\n");
    }
    out.push_str("</urlset>\n");
    out
}

fn render_robots_txt_allow_all(origin: &str, include_sitemap: bool) -> String {
    let mut out = String::from("User-agent: *\nAllow: /\n");
    if include_sitemap {
        out.push_str(&format!("Sitemap: {}/sitemap.xml\n", origin.trim_end_matches('/')));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{apply_addr_flags, default_public_url_for_addr, parse_worker_flags};

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn falls_back_public_url_for_unspecified_bind_addrs() {
        assert_eq!(
            default_public_url_for_addr("0.0.0.0:3140"),
            ("http://127.0.0.1:3140".to_string(), true)
        );
        assert_eq!(
            default_public_url_for_addr("[::]:3140"),
            ("http://[::1]:3140".to_string(), true)
        );
        assert_eq!(
            default_public_url_for_addr("127.0.0.1:3140"),
            ("http://127.0.0.1:3140".to_string(), false)
        );
    }

    #[test]
    fn applies_worker_and_idle_flags() {
        assert_eq!(parse_worker_flags(&args(&[])).unwrap(), (None, None));
        assert_eq!(
            parse_worker_flags(&args(&["--workers", "2", "--idle-timeout", "30"])).unwrap(),
            (Some(2), Some(30))
        );
        assert_eq!(
            parse_worker_flags(&args(&["--workers=4", "--idle-timeout=0"])).unwrap(),
            (Some(4), Some(0))
        );
        assert_eq!(
            parse_worker_flags(&args(&["--", "--workers", "9"])).unwrap(),
            (None, None)
        );
        assert!(parse_worker_flags(&args(&["--workers", "0"])).is_err());
        assert!(parse_worker_flags(&args(&["--idle-timeout", "bad"])).is_err());
    }

    #[test]
    fn applies_port_host_and_addr_flags() {
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&[])).unwrap(), "127.0.0.1:3000");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--port", "8080"])).unwrap(), "127.0.0.1:8080");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["-p", "9090"])).unwrap(), "127.0.0.1:9090");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--port=4321"])).unwrap(), "127.0.0.1:4321");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--host", "0.0.0.0", "-p", "8000"])).unwrap(), "0.0.0.0:8000");
        assert_eq!(apply_addr_flags("[::1]:3000", &args(&["--port", "8081"])).unwrap(), "[::1]:8081");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--host", "::1", "--port", "8082"])).unwrap(), "[::1]:8082");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--addr", "0.0.0.0:5000"])).unwrap(), "0.0.0.0:5000");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--custom-flag", "foo", "--port", "7777"])).unwrap(), "127.0.0.1:7777");
        assert_eq!(apply_addr_flags("127.0.0.1:3000", &args(&["--", "--port", "7777"])).unwrap(), "127.0.0.1:3000");
    }

    #[test]
    fn rejects_invalid_addr_flags() {
        assert!(apply_addr_flags("127.0.0.1:3000", &args(&["--port"])).is_err());
        assert!(apply_addr_flags("127.0.0.1:3000", &args(&["--port", "abc"])).is_err());
        assert!(apply_addr_flags("127.0.0.1:3000", &args(&["--port", "70000"])).is_err());
        assert!(apply_addr_flags("127.0.0.1:3000", &args(&["--host", "127.0.0.1:8080"])).is_err());
        assert!(apply_addr_flags("127.0.0.1:3000", &args(&["--addr", "not-an-addr"])).is_err());
    }

    #[test]
    fn parses_public_url_and_runtime_threads_flags() {
        use super::{parse_public_url_flag, parse_runtime_threads_flag};
        assert_eq!(parse_public_url_flag(&args(&[])).unwrap(), None);
        assert_eq!(
            parse_public_url_flag(&args(&["--public-url", "https://example.com"])).unwrap(),
            Some("https://example.com".to_string())
        );
        assert_eq!(
            parse_public_url_flag(&args(&["--public-url=https://a.test"])).unwrap(),
            Some("https://a.test".to_string())
        );
        assert_eq!(
            parse_public_url_flag(&args(&["--", "--public-url", "https://ignored.test"])).unwrap(),
            None
        );
        assert!(parse_public_url_flag(&args(&["--public-url="])).is_err());

        assert_eq!(parse_runtime_threads_flag(&args(&[])).unwrap(), None);
        assert_eq!(
            parse_runtime_threads_flag(&args(&["--runtime-threads", "2"])).unwrap(),
            Some(2)
        );
        assert_eq!(
            parse_runtime_threads_flag(&args(&["--runtime-threads=4"])).unwrap(),
            Some(4)
        );
        assert!(parse_runtime_threads_flag(&args(&["--runtime-threads", "0"])).is_err());
    }

    #[test]
    fn renders_sitemap_and_robots_txt() {
        let xml = super::render_sitemap_xml(
            "https://example.com/",
            &["/".to_string(), "/docs?a=1&b=2".to_string()],
        );
        assert!(xml.contains("<loc>https://example.com/</loc>"));
        assert!(xml.contains("<loc>https://example.com/docs?a=1&amp;b=2</loc>"));
        let robots = super::render_robots_txt_allow_all("https://example.com/", true);
        assert_eq!(
            robots,
            "User-agent: *\nAllow: /\nSitemap: https://example.com/sitemap.xml\n"
        );
    }
}
