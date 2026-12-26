use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, StatusCode, header};
use std::borrow::Cow;
use std::io;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use tower::ServiceExt;
use url::Url;
use wry::{WebView, WebViewBuilder};

use crate::{App, REVALIDATION_PATH, SSR_STACK_SIZE};

const DESKTOP_SCHEME: &str = "sverust";
const DESKTOP_PUBLIC_URL: &str = "http://sverust.localhost/";
const MAX_DESKTOP_RESPONSE_BYTES: usize = 64 * 1024 * 1024;
#[cfg(target_os = "windows")]
const PROCESS_FAILED_BROWSER_EXITED: i32 = 0;
#[cfg(target_os = "windows")]
const PROCESS_FAILED_GPU_EXITED: i32 = 6;

fn desktop_origin() -> &'static str {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        "http://sverust.localhost"
    } else {
        "sverust://localhost"
    }
}

#[derive(Debug)]
enum DesktopEvent {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ProcessFailed(i32),
}

struct CrashRecovery {
    window_start: Instant,
    attempts: u8,
}

impl CrashRecovery {
    fn new() -> Self {
        Self {
            window_start: Instant::now(),
            attempts: 0,
        }
    }

    fn allow_retry(&mut self) -> bool {
        if self.window_start.elapsed() > Duration::from_secs(30) {
            self.window_start = Instant::now();
            self.attempts = 0;
        }
        if self.attempts < 3 {
            self.attempts += 1;
            true
        } else {
            false
        }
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

#[cfg(target_os = "windows")]
fn attach_process_failed_handler(webview: &WebView, proxy: EventLoopProxy<DesktopEvent>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
    use webview2_com::ProcessFailedEventHandler;
    use wry::WebViewExtWindows;

    unsafe {
        if let Ok(core) = webview.controller().CoreWebView2() {
            let mut token = 0i64;
            let handler = ProcessFailedEventHandler::create(Box::new(move |_sender, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
                if let Some(a) = args {
                    let _ = a.ProcessFailedKind(&mut kind);
                }
                let _ = proxy.send_event(DesktopEvent::ProcessFailed(kind.0));
                Ok(())
            }));
            let _ = core.add_ProcessFailed(&handler, &mut token);
        }
    }
}

#[cfg(target_os = "windows")]
fn set_memory_level(webview: &WebView, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    unsafe {
        if let Ok(core) = webview.controller().CoreWebView2()
            && let Ok(v19) = core.cast::<ICoreWebView2_19>()
        {
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            let _ = v19.SetMemoryUsageTargetLevel(level);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn attach_process_failed_handler(_webview: &WebView, _proxy: EventLoopProxy<DesktopEvent>) {}

#[cfg(not(target_os = "windows"))]
fn set_memory_level(_webview: &WebView, _low: bool) {}

fn build_desktop_webview(
    window: &Window,
    router: Router,
    handle: tokio::runtime::Handle,
    start_url: &str,
    devtools: bool,
    disable_gpu: bool,
    proxy: EventLoopProxy<DesktopEvent>,
) -> io::Result<WebView> {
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
        .with_url(start_url)
        .with_devtools(devtools);
    #[cfg(target_os = "windows")]
    if disable_gpu {
        use wry::WebViewBuilderExtWindows;
        let mut args =
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu"
                .to_string();
        if let Ok(extra) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
            && !extra.trim().is_empty()
        {
            args.push(' ');
            args.push_str(extra.trim());
        }
        wv_builder = wv_builder.with_additional_browser_args(args);
    }
    let webview = wv_builder
        .build(window)
        .map_err(|e| io::Error::other(format!("failed to initialize OS webview: {e}")))?;
    attach_process_failed_handler(&webview, proxy);
    Ok(webview)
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

        let mut disable_gpu = options.disable_gpu;
        for arg in std::env::args().skip(1) {
            if arg == "--disable-gpu" {
                disable_gpu = true;
            } else if arg == "--enable-gpu" {
                disable_gpu = false;
            }
        }

        let event_loop = EventLoopBuilder::<DesktopEvent>::with_user_event().build();
        let proxy = event_loop.create_proxy();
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

        let mut webview = Some(build_desktop_webview(
            &window,
            router.clone(),
            handle.clone(),
            &start_url,
            options.devtools,
            disable_gpu,
            proxy.clone(),
        )?);
        let mut recovery = CrashRecovery::new();
        let mut last_minimized = window.is_minimized();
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
                Event::WindowEvent {
                    event: WindowEvent::Resized(_),
                    ..
                } => {
                    let is_min = window.is_minimized();
                    if is_min != last_minimized {
                        last_minimized = is_min;
                        if let Some(wv) = webview.as_ref() {
                            set_memory_level(wv, is_min);
                        }
                    }
                }
                #[cfg(target_os = "windows")]
                Event::UserEvent(DesktopEvent::ProcessFailed(kind)) => {
                    if !recovery.allow_retry() {
                        eprintln!("[sverust] WebView2 process failed repeatedly (kind={kind}); stopping automatic recovery.");
                        return;
                    }
                    if kind == PROCESS_FAILED_GPU_EXITED {
                        disable_gpu = true;
                    }
                    let must_recreate =
                        kind == PROCESS_FAILED_BROWSER_EXITED || kind == PROCESS_FAILED_GPU_EXITED;
                    let reloaded = if must_recreate {
                        false
                    } else if let Some(wv) = webview.as_ref() {
                        use wry::WebViewExtWindows;
                        unsafe { wv.controller().CoreWebView2().and_then(|c| c.Reload()).is_ok() }
                    } else {
                        false
                    };
                    if !reloaded {
                        eprintln!("[sverust] Recovering WebView2 after process failure (kind={kind}, disable_gpu={disable_gpu})...");
                        webview = None;
                        match build_desktop_webview(
                            &window,
                            router.clone(),
                            handle.clone(),
                            &start_url,
                            options.devtools,
                            disable_gpu,
                            proxy.clone(),
                        ) {
                            Ok(wv) => webview = Some(wv),
                            Err(err) => eprintln!("[sverust] WebView2 recovery failed: {err}"),
                        }
                    }
                }
                #[cfg(not(target_os = "windows"))]
                Event::UserEvent(DesktopEvent::ProcessFailed(_)) => {
                    let _ = (&mut recovery, &mut disable_gpu);
                }
                Event::LoopDestroyed => {
                    revalidator.close_streams();
                    webview = None;
                    if let Some(runtime) = rt.take() {
                        runtime.shutdown_timeout(shutdown_timeout);
                    }
                }
                _ => {
                    let _ = (&window, &webview);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{CrashRecovery, DesktopOptions, dispatch_protocol_request};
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
            .disable_gpu(true)
            .initial_path("dashboard");
        assert_eq!(opts.title, "My Tool");
        assert_eq!((opts.width, opts.height), (1280.0, 800.0));
        assert_eq!((opts.min_width, opts.min_height), (Some(800.0), Some(600.0)));
        assert!(!opts.resizable);
        assert!(opts.maximized);
        assert!(opts.devtools);
        assert!(opts.disable_gpu);
        assert_eq!(opts.initial_path, "/dashboard");
    }

    #[test]
    fn crash_recovery_caps_retries_per_window() {
        let mut r = CrashRecovery::new();
        assert!(r.allow_retry());
        assert!(r.allow_retry());
        assert!(r.allow_retry());
        assert!(!r.allow_retry());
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
