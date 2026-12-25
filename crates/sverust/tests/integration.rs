use axum::body::Body;
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::routing::get;
use std::collections::BTreeMap;
use std::time::Duration;
use sverust::{
    App, Assets, Metadata, PAGE_JSON_MEDIA_TYPE, Page, PageAsset, PublicAsset, REVALIDATION_PATH,
    RedirectKind, SsrMeta, SsrRequest, StaticHtmlBundle, StaticHtmlEntry, render,
};
use std::io::{Read, Write};
use std::net::TcpStream;
use tokio::sync::oneshot;
use tower::ServiceExt;
use url::Url;

const STUB_SERVER_JS: &str = r#"
function esc(s) {
  return String(s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}
globalThis.sverustRender = function sverustRender(raw) {
  const input = JSON.parse(raw);
  const title = input.props && input.props.title ? esc(input.props.title) : esc(input.id);
  return JSON.stringify({
    head: '<title>Svelte ' + title + '</title><meta name="svelte-tag" content="1">',
    body: '<main data-view="' + esc(input.id) + '" data-locale="' + esc(input.meta.locale) + '">' + title + '</main>'
  });
};
"#;

const PAGES: &[PageAsset] = &[
    PageAsset {
        route: "/",
        id: "home",
        has_loader: false,
    },
    PageAsset {
        route: "/blog/{slug}",
        id: "blog__p_slug",
        has_loader: true,
    },
    PageAsset {
        route: "/{locale}/about",
        id: "p_locale__about",
        has_loader: false,
    },
    PageAsset {
        route: "/server-only",
        id: "server_only",
        has_loader: true,
    },
    PageAsset {
        route: "/cached",
        id: "cached",
        has_loader: true,
    },
    PageAsset {
        route: "/cookie-page",
        id: "cookie_page",
        has_loader: true,
    },
    PageAsset {
        route: "/no-store",
        id: "no_store",
        has_loader: true,
    },
    PageAsset {
        route: "/slow",
        id: "slow",
        has_loader: true,
    },
];

const ASSETS: Assets = Assets {
    build_id: "build-v2",
    server_js: STUB_SERVER_JS,
    client_js: b"console.log('v2');",
    client_js_path: "/assets/sverust-v1-client-v2.js",
    style_css: b"body{margin:0}",
    style_css_path: "/assets/sverust-v1-style-v2.css",
    pages: PAGES,
    has_not_found: true,
};

const OLD_ASSETS: Assets = Assets {
    build_id: "build-v1",
    server_js: STUB_SERVER_JS,
    client_js: b"console.log('v1');",
    client_js_path: "/assets/sverust-v1-client-v1.js",
    style_css: b"body{color:red}",
    style_css_path: "/assets/sverust-v1-style-v1.css",
    pages: PAGES,
    has_not_found: true,
};

fn base_url() -> Url {
    Url::parse("https://example.test").unwrap()
}

fn base_app() -> App {
    App::new("en", ASSETS)
        .supported_locales(["en", "pt-BR"])
        .layout_metadata(
            "/",
            Metadata::title("Site Root").description("Root description"),
        )
        .layout_metadata("/blog", Metadata::title("Blog Section"))
        .file_page("/")
        .file_page("/{locale}/about")
        .page("/blog/{slug}", |page: Page| async move {
            let slug = page.params().get("slug").cloned().unwrap_or_default();
            page.meta_name("author", "sverust")
                .json_ld(&serde_json::json!({ "danger": "</script><script>x()</script>" }))
                .render(
                    serde_json::json!({ "title": slug }),
                    Metadata {
                        description: Some(format!("Post {slug}")),
                        canonical: Some(format!("/blog/{slug}")),
                        ..Metadata::default()
                    },
                )
                .await
        })
        .page("/server-only", |page: Page| async move {
            page.server_only()
                .render(
                    serde_json::json!({ "title": "StaticZeroJs" }),
                    Metadata::title("Zero JS"),
                )
                .await
        })
        .page("/cached", |page: Page| async move {
            page.session_independent()
                .client_cache(Duration::from_secs(60))
                .cache_control(HeaderValue::from_static("public, max-age=60"))
                .render(serde_json::json!({ "title": "Cached" }), Metadata::default())
                .await
        })
        .page("/cookie-page", |page: Page| async move {
            let mut resp = page
                .session_independent()
                .render(serde_json::json!({ "title": "Cookie" }), Metadata::default())
                .await;
            resp.headers_mut()
                .insert(header::SET_COOKIE, HeaderValue::from_static("sid=1"));
            resp
        })
        .page("/no-store", |page: Page| async move {
            page.session_independent()
                .cache_control(HeaderValue::from_static("no-store"))
                .render(serde_json::json!({ "title": "NoStore" }), Metadata::default())
                .await
        })
        .page("/slow", |page: Page| async move {
            tokio::time::sleep(Duration::from_millis(250)).await;
            page.render(serde_json::json!({ "title": "Slow" }), Metadata::default())
                .await
        })
        .api(
            "/api/items/{slug}",
            get(|| async { axum::Json(serde_json::json!({ "ok": true })) }),
        )
        .redirect("/old/{slug}", "/blog/{slug}", RedirectKind::Permanent)
        .redirect("/temp", "/", RedirectKind::Temporary)
        .redirect("/after-post", "/", RedirectKind::SeeOther)
}

async fn body_string(resp: axum::response::Response) -> String {
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn standalone_render_executes_boa_directly() {
    let req = SsrRequest {
        id: "home".into(),
        props: serde_json::json!({ "title": "OneShot" }),
        meta: SsrMeta {
            path: "/".into(),
            locale: "en".into(),
            params: BTreeMap::new(),
        },
    };
    let out = render(STUB_SERVER_JS, &req).unwrap();
    assert!(out.body.contains("OneShot"));
    assert!(out.head.contains("<title>Svelte OneShot</title>"));
}

#[tokio::test]
async fn metadata_inheritance_xss_escaping_and_soft_nav() {
    let router = base_app().try_into_router(base_url()).unwrap();

    // Dynamic page inherits /blog title & root description overridden by page description
    let resp = router
        .clone()
        .oneshot(
            Request::get("/blog/hello%3C%2Fscript%3E")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("<title>Blog Section</title>"));
    assert!(!html.contains("<title>Svelte"));
    assert!(html.contains(r#"rel="canonical" href="https://example.test/blog/hello%3C/script%3E""#)
        || html.contains(r#"rel="canonical" href="https://example.test/blog/hello&lt;/script&gt;""#));
    assert!(!html.contains("</script><script>x()</script>"));
    assert!(html.contains(r#"\u003c/script>"#));

    // Soft-nav JSON returns matching schema
    let resp = router
        .oneshot(
            Request::get("/blog/post-1")
                .header(header::ACCEPT, PAGE_JSON_MEDIA_TYPE)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(
        resp.headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap()
            .contains(PAGE_JSON_MEDIA_TYPE)
    );
    let json: serde_json::Value = serde_json::from_str(&body_string(resp).await).unwrap();
    assert_eq!(json["buildId"], "build-v2");
    assert_eq!(json["title"], "Blog Section");
    assert_eq!(json["props"]["title"], "post-1");
}

#[tokio::test]
async fn locale_validation_and_custom_404() {
    let router = base_app().try_into_router(base_url()).unwrap();

    let ok = router
        .clone()
        .oneshot(Request::get("/pt-BR/about").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let ok_html = body_string(ok).await;
    assert!(ok_html.contains(r#"lang="pt-BR""#));

    let bad = router
        .clone()
        .oneshot(Request::get("/xx-ZZ/about").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::NOT_FOUND);
    let bad_html = body_string(bad).await;
    assert!(bad_html.contains("noindex"));
    assert!(bad_html.contains(r#"data-view="__not_found""#));
}

#[tokio::test]
async fn server_only_and_client_cache_rules() {
    let router = base_app().try_into_router(base_url()).unwrap();

    let html = body_string(
        router
            .clone()
            .oneshot(Request::get("/server-only").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    assert!(!html.contains("__sverust_data"));
    assert!(!html.contains(ASSETS.client_js_path));

    let soft = router
        .clone()
        .oneshot(
            Request::get("/server-only")
                .header(header::ACCEPT, PAGE_JSON_MEDIA_TYPE)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(soft.status(), StatusCode::NO_CONTENT);

    let cached_json: serde_json::Value = serde_json::from_str(
        &body_string(
            router
                .clone()
                .oneshot(
                    Request::get("/cached")
                        .header(header::ACCEPT, PAGE_JSON_MEDIA_TYPE)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(cached_json["cacheSeconds"], 60);

    // no-store disables client cache reuse even with session_independent()
    let no_store_json: serde_json::Value = serde_json::from_str(
        &body_string(
            router
                .oneshot(
                    Request::get("/no-store")
                        .header(header::ACCEPT, PAGE_JSON_MEDIA_TYPE)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(no_store_json["cacheSeconds"], 0);
}

#[tokio::test]
async fn redirects_preserve_status_and_query_string() {
    let router = base_app().try_into_router(base_url()).unwrap();

    let p = router
        .clone()
        .oneshot(
            Request::get("/old/rust-ssr?ref=home")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(p.headers().get(header::LOCATION).unwrap(), "/blog/rust-ssr?ref=home");

    let t = router
        .clone()
        .oneshot(Request::get("/temp?a=1").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(t.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(t.headers().get(header::LOCATION).unwrap(), "/?a=1");

    let s = router
        .oneshot(Request::get("/after-post").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(s.status(), StatusCode::SEE_OTHER);
    assert_eq!(s.headers().get(header::LOCATION).unwrap(), "/");
}

#[tokio::test]
async fn static_html_embedding_schema_version_and_retained_assets() {
    const ENTRIES: &[StaticHtmlEntry] = &[StaticHtmlEntry {
        path: "/",
        html: b"<!doctype html><h1>STATIC_EMBEDDED</h1>",
    }];
    const BUNDLE: StaticHtmlBundle = StaticHtmlBundle {
        build_id: "build-v2",
        public_url: "https://example.test",
        entries: ENTRIES,
    };

    let router = base_app()
        .with_static_html(BUNDLE)
        .retain_assets(OLD_ASSETS)
        .try_into_router(base_url())
        .unwrap();

    // GET / hits static HTML
    let hit = router
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(hit.headers().get("x-sverust-static").unwrap(), "HIT");
    assert!(body_string(hit).await.contains("STATIC_EMBEDDED"));

    // HEAD / hits static HTML with empty body
    let head = router
        .clone()
        .oneshot(Request::head("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(head.headers().get("x-sverust-static").unwrap(), "HIT");
    assert!(body_string(head).await.is_empty());

    // Query string bypasses static HTML
    let qs = router
        .clone()
        .oneshot(Request::get("/?x=1").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(qs.headers().get("x-sverust-static").is_none());

    // Retained old assets remain served with immutable cache headers
    let old_js = router
        .clone()
        .oneshot(Request::get(OLD_ASSETS.client_js_path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(old_js.status(), StatusCode::OK);
    assert!(
        old_js
            .headers()
            .get(header::CACHE_CONTROL)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    assert_eq!(body_string(old_js).await, "console.log('v1');");

    // schema_version changes build_id and disables stale static HTML bundle
    let versioned = base_app()
        .schema_version("props-v2")
        .with_static_html(BUNDLE)
        .try_into_router(base_url())
        .unwrap();
    let miss = versioned
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(miss.headers().get("x-sverust-static").is_none());

    let nav: serde_json::Value = serde_json::from_str(
        &body_string(
            versioned
                .oneshot(
                    Request::get("/")
                        .header(header::ACCEPT, PAGE_JSON_MEDIA_TYPE)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap(),
        )
        .await,
    )
    .unwrap();
    assert!(nav["buildId"].as_str().unwrap().starts_with("build-v2-"));
}

#[tokio::test]
async fn prerender_and_with_static_dir_validate_and_serve() {
    let dir = std::env::temp_dir().join(format!(
        "sverust-prerender-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    // Rejects Set-Cookie and no-store responses
    assert!(
        base_app()
            .prerender(base_url(), vec!["/cookie-page".into()], &dir)
            .await
            .is_err()
    );
    assert!(
        base_app()
            .prerender(base_url(), vec!["/no-store".into()], &dir)
            .await
            .is_err()
    );

    // Succeeds for clean public routes and writes manifest.json
    base_app()
        .schema_version("dir-v1")
        .prerender(base_url(), vec!["/".into(), "/pt-BR/about".into()], &dir)
        .await
        .unwrap();
    assert!(dir.join("manifest.json").is_file());

    // Matching build_id & public_url serves from disk
    let router = base_app()
        .schema_version("dir-v1")
        .with_static_dir(&dir)
        .try_into_router(base_url())
        .unwrap();
    let hit = router
        .oneshot(Request::get("/pt-BR/about").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(hit.headers().get("x-sverust-static").unwrap(), "HIT");
    assert!(body_string(hit).await.contains(r#"lang="pt-BR""#));

    // Mismatched schema_version ignores external manifest
    let miss_router = base_app()
        .schema_version("dir-v2")
        .with_static_dir(&dir)
        .try_into_router(base_url())
        .unwrap();
    let miss = miss_router
        .oneshot(Request::get("/pt-BR/about").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(miss.headers().get("x-sverust-static").is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detects_conflicting_param_names() {
    let err = App::new("en", ASSETS)
        .page("/blog/{slug}", |page: Page| async move {
            page.render(serde_json::json!({}), Metadata::default()).await
        })
        .api("/blog/{id}", get(|| async { "ok" }))
        .try_into_router(base_url())
        .unwrap_err();
    assert!(err.to_string().contains("conflicting route parameter names"));
}

#[tokio::test]
async fn page_queue_returns_503_when_saturated() {
    let router = base_app()
        .page_concurrency(1)
        .page_queue(0, Duration::from_secs(2))
        .try_into_router(base_url())
        .unwrap();

    let r1 = router.clone();
    let r2 = router;
    let h1 = tokio::spawn(async move {
        r1.oneshot(Request::get("/slow").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    });
    tokio::time::sleep(Duration::from_millis(40)).await;
    let s2 = r2
        .oneshot(Request::get("/slow").body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status();
    let s1 = h1.await.unwrap();
    assert_eq!(s1, StatusCode::OK);
    assert_eq!(s2, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn revalidator_sse_events_and_graceful_shutdown() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);

    let app = base_app().shutdown_timeout(Duration::from_secs(2));
    let revalidator = app.revalidator();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

    let server_task = tokio::spawn(async move {
        app.serve_async_with_shutdown(&addr.to_string(), async move {
            let _ = shutdown_rx.await;
        })
        .await
    });

    // Wait for server socket and read SSE headers before broadcasting invalidation.
    let (headers_tx, headers_rx) = oneshot::channel::<()>();
    let sse_future = tokio::task::spawn_blocking(move || {
        let mut stream = None;
        for _ in 0..80 {
            if let Ok(s) = TcpStream::connect(addr) {
                stream = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let mut stream = stream.expect("server should accept TCP connections");
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let req = format!(
            "GET {REVALIDATION_PATH} HTTP/1.1\r\nHost: {addr}\r\nAccept: text/event-stream\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).unwrap();

        let mut acc = String::new();
        let mut buf = [0u8; 4096];
        let mut headers_tx = Some(headers_tx);
        let deadline = std::time::Instant::now() + Duration::from_secs(4);
        while std::time::Instant::now() < deadline && !acc.contains("/blog/hello") {
            let n = stream.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            acc.push_str(&String::from_utf8_lossy(&buf[..n]));
            if acc.contains("\r\n\r\n")
                && let Some(tx) = headers_tx.take()
            {
                let _ = tx.send(());
            }
        }
        (stream, acc)
    });

    tokio::time::timeout(Duration::from_secs(3), headers_rx)
        .await
        .expect("SSE headers should arrive promptly")
        .unwrap();
    revalidator.revalidate_path("/blog/hello").unwrap();
    assert!(revalidator.revalidate_path("//evil.example").is_err());

    let (_stream, sse_text) = tokio::time::timeout(Duration::from_secs(4), sse_future)
        .await
        .unwrap()
        .unwrap();
    assert!(sse_text.contains("text/event-stream"));
    assert!(sse_text.contains("event: revalidate"));
    assert!(sse_text.contains("/blog/hello"));

    // Trigger shutdown; active SSE stream must terminate promptly without hanging.
    let _ = shutdown_tx.send(());
    let server_res = tokio::time::timeout(Duration::from_secs(3), server_task)
        .await
        .expect("server must shut down promptly despite active SSE stream")
        .unwrap();
    assert!(server_res.is_ok());
}

#[tokio::test]
async fn public_assets_etag_and_extension_layer() {
    use axum::Extension;
    use std::sync::Arc;

    const PUB: &[PublicAsset] = &[PublicAsset {
        path: "/favicon.ico",
        bytes: b"ICO_BYTES",
        content_type: "image/x-icon",
    }];

    #[derive(Clone)]
    struct SharedConfig {
        label: &'static str,
    }

    let router = App::new("en", ASSETS)
        .with_public_assets(PUB)
        .extension(Arc::new(SharedConfig { label: "from-ext" }))
        .layer(axum::middleware::from_fn(
            |req: Request<Body>, next: axum::middleware::Next| async move {
                let mut resp = next.run(req).await;
                resp.headers_mut()
                    .insert("x-custom-layer", HeaderValue::from_static("applied"));
                resp
            },
        ))
        .page("/blog/{slug}", |page: Page, Extension(cfg): Extension<Arc<SharedConfig>>| async move {
            page.render(serde_json::json!({ "title": cfg.label }), Metadata::default())
                .await
        })
        .api(
            "/api/ext",
            get(|Extension(cfg): Extension<Arc<SharedConfig>>| async move { cfg.label }),
        )
        .try_into_router(base_url())
        .unwrap();

    // Public file served with content type, ETag, and custom layer header
    let pub_resp = router
        .clone()
        .oneshot(Request::get("/favicon.ico").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);
    assert_eq!(pub_resp.headers().get(header::CONTENT_TYPE).unwrap(), "image/x-icon");
    assert_eq!(pub_resp.headers().get("x-custom-layer").unwrap(), "applied");
    let etag = pub_resp.headers().get(header::ETAG).unwrap().clone();
    assert_eq!(body_string(pub_resp).await, "ICO_BYTES");

    // Matching If-None-Match returns 304 Not Modified
    let not_mod = router
        .clone()
        .oneshot(
            Request::get("/favicon.ico")
                .header(header::IF_NONE_MATCH, etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

    // Extension available in page.rs loader and API route
    let page_resp = router
        .clone()
        .oneshot(Request::get("/blog/test").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(page_resp.headers().get("x-custom-layer").unwrap(), "applied");
    assert!(body_string(page_resp).await.contains("from-ext"));

    let api_resp = router
        .oneshot(Request::get("/api/ext").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(body_string(api_resp).await, "from-ext");
}

#[test]
fn rejects_reserved_public_asset_path() {
    const BAD_PUB: &[PublicAsset] = &[PublicAsset {
        path: "/assets/sverust-v1-collision.js",
        bytes: b"bad",
        content_type: "text/javascript",
    }];
    let err = App::new("en", ASSETS)
        .with_public_assets(BAD_PUB)
        .try_into_router(base_url())
        .unwrap_err();
    assert!(err.to_string().contains("reserved"));
}

#[tokio::test]
async fn client_chunks_served_with_immutable_headers() {
    const CHUNKS: &[PublicAsset] = &[PublicAsset {
        path: "/assets/sverust-v1-chunk-abc123.js",
        bytes: b"export const ok = true;",
        content_type: "text/javascript; charset=utf-8",
    }];
    let router = App::new("en", ASSETS)
        .with_client_chunks(CHUNKS)
        .try_into_router(base_url())
        .unwrap();

    let resp = router
        .oneshot(
            Request::get("/assets/sverust-v1-chunk-abc123.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/javascript; charset=utf-8"
    );
    assert!(
        resp.headers()
            .get(header::CACHE_CONTROL)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    assert_eq!(body_string(resp).await, "export const ok = true;");
}
