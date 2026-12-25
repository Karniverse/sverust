use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, StatusCode, header};
use std::borrow::Cow;
use std::io;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use tower::ServiceExt;
use url::Url;
use wry::WebViewBuilder;

use crate::{App, REVALIDATION_PATH, SSR_STACK_SIZE};

const DESKTOP_SCHEME: &str = "sverust";
const DESKTOP_PUBLIC_URL: &str = "http://sverust.localhost/";
const MAX_DESKTOP_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

fn desktop_origin() -> &'static str {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        "http://sverust.localhost"
    } else {
        "sverust://localhost"
    }
}

/// Window configuration for [`App::serve_desktop_with`].
#[derive(Debug, Clone, PartialEq)]
pub struct DesktopOptions {
    pub title: String,
    pub width: f64,
    pub height: f64,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    pub resizable: bool,
    pub maximized: bool,
    pub devtools: bool,
    pub disable_gpu: bool,
    pub initial_path: String,
}

impl Default for DesktopOptions {
    fn default() -> Self {
        Self::new("Sverust App")
    }
}

impl DesktopOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 1024.0,
            height: 720.0,
            min_width: None,
            min_height: None,
            resizable: true,
            maximized: false,
            devtools: cfg!(debug_assertions),
            disable_gpu: false,
            initial_path: "/".to_string(),
        }
    }

    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn min_size(mut self, width: f64, height: f64) -> Self {
        self.min_width = Some(width);
        self.min_height = Some(height);
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn devtools(mut self, enabled: bool) -> Self {
        self.devtools = enabled;
        self
    }

    pub fn disable_gpu(mut self, disabled: bool) -> Self {
        self.disable_gpu = disabled;
        self
    }

    pub fn initial_path(mut self, path: impl Into<String>) -> Self {
        let p = path.into();
        self.initial_path = if p.starts_with('/') {
            p
        } else {
            format!("/{p}")
        };
        self
    }
}

fn error_response(status: StatusCode, msg: &str) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Owned(msg.as_bytes().to_vec()))
        .unwrap()
}

pub(crate) async fn dispatch_protocol_request(
    router: Router,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let (parts, body_bytes) = request.into_parts();
    let path = parts.uri.path();

    // Custom protocol responses are buffered in memory (no infinite SSE streams);
    // return 204 so EventSource stops reconnecting cleanly.
    if path == REVALIDATION_PATH {
        return Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header(header::CONTENT_TYPE, "text/event-stream")
            .body(Cow::Borrowed(&[][..]))
            .unwrap();
    }

    let path_and_query = parts
        .uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");

    let mut builder = Request::builder().method(parts.method).uri(path_and_query);
    if let Some(headers) = builder.headers_mut() {
        *headers = parts.headers;
    }
    let axum_req = match builder.body(Body::from(body_bytes)) {
        Ok(r) => r,
        Err(e) => return error_response(StatusCode::BAD_REQUEST, &format!("invalid request: {e}")),
    };

    let resp = match router.oneshot(axum_req).await {
        Ok(r) => r,
        Err(never) => match never {},
    };
    let (resp_parts, resp_body) = resp.into_parts();
    let bytes = match to_bytes(resp_body, MAX_DESKTOP_RESPONSE_BYTES).await {
        Ok(b) => b,
        Err(e) => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("desktop response exceeded limit or failed: {e}"),
            );
        }
    };

    let mut out = Response::builder().status(resp_parts.status);
    if let Some(headers) = out.headers_mut() {
        *headers = resp_parts.headers;
    }
    out.body(Cow::Owned(bytes.to_vec()))
        .unwrap_or_else(|e| error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))
}

impl App {
    /// Start the app as a native desktop window with **zero open network ports**.
    ///
    /// WebView requests (`sverust://localhost/...` / `http://sverust.localhost/...`)
    /// are dispatched directly in memory into the Axum router via `wry`'s async custom
    /// protocol handler (`tower::ServiceExt::oneshot`).
    ///
    /// Build-time flags (`--sverust-build-html`, `--sverust-prerender`) bypass the window
    /// and delegate straight to [`App::serve`].
    pub fn serve_desktop(self) -> io::Result<()> {
        self.serve_desktop_with(DesktopOptions::default())
    }

    /// Like [`App::serve_desktop`], with explicit window title, dimensions, and initial route.
    pub fn serve_desktop_with(self, options: DesktopOptions) -> io::Result<()> {
        if std::env::args().any(|a| {
            a == "--sverust-build-html"
                || a == "--sverust-prerender"
                || a.starts_with("--sverust-prerender=")
        }) {
            return self.serve();
        }

        let rt_threads = std::env::var("SVERUST_RUNTIME_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&n| n >= 1)
            .unwrap_or(self.runtime_threads);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(rt_threads)
            .enable_all()
            .thread_stack_size(SSR_STACK_SIZE)
            .build()?;

        let public_url = Url::parse(DESKTOP_PUBLIC_URL)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let revalidator = self.revalidator();
        let shutdown_timeout = self.shutdown_timeout;
        let router = self.try_into_router(public_url)?;
        let handle = rt.handle().clone();

        let start_url = format!("{}{}", desktop_origin(), options.initial_path);

        let event_loop = EventLoop::new();
        let mut window_builder = WindowBuilder::new()
            .with_title(&options.title)
            .with_inner_size(LogicalSize::new(options.width, options.height))
            .with_resizable(options.resizable)
            .with_maximized(options.maximized);
        if let (Some(mw), Some(mh)) = (options.min_width, options.min_height) {
            window_builder = window_builder.with_min_inner_size(LogicalSize::new(mw, mh));
        }
        let window = window_builder
            .build(&event_loop)
            .map_err(|e| io::Error::other(format!("failed to create desktop window: {e}")))?;

        let mut wv_builder = WebViewBuilder::new()
            .with_asynchronous_custom_protocol(
                DESKTOP_SCHEME.to_string(),
                move |_id, request, responder| {
                    let router = router.clone();
                    handle.spawn(async move {
                        let resp = dispatch_protocol_request(router, request).await;
                        responder.respond(resp);
                    });
                },
            )
            .with_url(&start_url)
            .with_devtools(options.devtools);
        #[cfg(target_os = "windows")]
        {
            let mut disable_gpu = options.disable_gpu;
            for arg in std::env::args().skip(1) {
                if arg == "--disable-gpu" {
                    disable_gpu = true;
                } else if arg == "--enable-gpu" {
                    disable_gpu = false;
                }
            }
            if disable_gpu {
                use wry::WebViewBuilderExtWindows;
                let mut args = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu".to_string();
                if let Ok(extra) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
                    && !extra.trim().is_empty()
                {
                    args.push(' ');
                    args.push_str(extra.trim());
                }
                wv_builder = wv_builder.with_additional_browser_args(args);
            }
        }
        let _webview = wv_builder
            .build(&window)
            .map_err(|e| io::Error::other(format!("failed to initialize OS webview: {e}")))?;

        let mut rt = Some(rt);
        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    revalidator.close_streams();
                    *control_flow = ControlFlow::Exit;
                }
                Event::LoopDestroyed => {
                    revalidator.close_streams();
                    if let Some(runtime) = rt.take() {
                        runtime.shutdown_timeout(shutdown_timeout);
                    }
                }
                _ => {
                    let _ = (&window, &_webview);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{DesktopOptions, dispatch_protocol_request};
    use axum::Router;
    use axum::extract::Query;
    use axum::http::{Method, Request, StatusCode};
    use axum::routing::post;
    use std::collections::HashMap;

    #[test]
    fn builds_desktop_options_with_normalized_path() {
        let opts = DesktopOptions::new("My Tool")
            .size(1280.0, 800.0)
            .min_size(800.0, 600.0)
            .resizable(false)
            .maximized(true)
            .devtools(true)
            .initial_path("dashboard");
        assert_eq!(opts.title, "My Tool");
        assert_eq!((opts.width, opts.height), (1280.0, 800.0));
        assert_eq!((opts.min_width, opts.min_height), (Some(800.0), Some(600.0)));
        assert!(!opts.resizable);
        assert!(opts.maximized);
        assert!(opts.devtools);
        assert_eq!(opts.initial_path, "/dashboard");
    }

    #[tokio::test]
    async fn dispatches_custom_protocol_in_memory_without_port() {
        let router = Router::new().route(
            "/api/echo",
            post(|Query(q): Query<HashMap<String, String>>, body: String| async move {
                format!("{}:{body}", q.get("mode").map(String::as_str).unwrap_or(""))
            }),
        );

        let req = Request::builder()
            .method(Method::POST)
            .uri("http://sverust.localhost/api/echo?mode=offline")
            .body(b"hello".to_vec())
            .unwrap();
        let resp = dispatch_protocol_request(router.clone(), req).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.body().as_ref(), b"offline:hello");

        let sse_req = Request::builder()
            .method(Method::GET)
            .uri("http://sverust.localhost/_sverust/revalidation?since=0")
            .body(Vec::new())
            .unwrap();
        let sse_resp = dispatch_protocol_request(router, sse_req).await;
        assert_eq!(sse_resp.status(), StatusCode::NO_CONTENT);
    }
}
