use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, StatusCode, header};
use std::borrow::Cow;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use tower::ServiceExt;
use url::Url;
use wry::{NewWindowResponse, WebView, WebViewBuilder};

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

#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowState {
    width: f64,
    height: f64,
    x: Option<i32>,
    y: Option<i32>,
    maximized: bool,
}

fn sanitize_state_id(title: &str) -> String {
    let mut out = String::new();
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let clean = out.trim_matches('-');
    if clean.is_empty() {
        "sverust-app".to_string()
    } else {
        clean.to_string()
    }
}

fn window_state_path(title: &str) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(
        base.join("sverust-desktop")
            .join(sanitize_state_id(title))
            .join("window-state.json"),
    )
}

fn parse_window_state(raw: &str) -> Option<WindowState> {
    let mut width = None;
    let mut height = None;
    let mut x = None;
    let mut y = None;
    let mut maximized = false;
    for part in raw.trim().trim_matches(|c| c == '{' || c == '}').split(',') {
        let mut kv = part.splitn(2, ':');
        let k = kv.next()?.trim().trim_matches('"');
        let v = kv.next()?.trim();
        match k {
            "width" => {
                width = v
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 200.0 && *n <= 10000.0);
            }
            "height" => {
                height = v
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 150.0 && *n <= 10000.0);
            }
            "x" => x = v.parse::<i32>().ok().filter(|n| *n >= -10000 && *n <= 10000),
            "y" => y = v.parse::<i32>().ok().filter(|n| *n >= -10000 && *n <= 10000),
            "maximized" => maximized = v == "true",
            _ => {}
        }
    }
    Some(WindowState {
        width: width?,
        height: height?,
        x,
        y,
        maximized,
    })
}

fn load_window_state(title: &str) -> Option<WindowState> {
    let raw = std::fs::read_to_string(window_state_path(title)?).ok()?;
    parse_window_state(&raw)
}

fn save_window_state(title: &str, window: &Window) {
    if window.is_minimized() {
        return;
    }
    let Some(path) = window_state_path(title) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let max = window.is_maximized();
    if max {
        let prev = load_window_state(title);
        let (w, h, px, py) = match prev {
            Some(s) => (s.width, s.height, s.x, s.y),
            None => (1024.0, 720.0, None, None),
        };
        let json = match (px, py) {
            (Some(x), Some(y)) => format!(
                "{{\"width\":{:.0},\"height\":{:.0},\"x\":{},\"y\":{},\"maximized\":true}}",
                w, h, x, y
            ),
            _ => format!("{{\"width\":{:.0},\"height\":{:.0},\"maximized\":true}}", w, h),
        };
        let _ = std::fs::write(path, json);
        return;
    }
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(scale);
    if size.width < 200.0 || size.height < 150.0 {
        return;
    }
    let pos = window.outer_position().ok();
    let json = match pos {
        Some(p) => format!(
            "{{\"width\":{:.0},\"height\":{:.0},\"x\":{},\"y\":{},\"maximized\":false}}",
            size.width, size.height, p.x, p.y
        ),
        None => format!(
            "{{\"width\":{:.0},\"height\":{:.0},\"maximized\":false}}",
            size.width, size.height
        ),
    };
    let _ = std::fs::write(path, json);
}

fn is_allowed_in_app(url: &str) -> bool {
    if url.starts_with("about:")
        || url.starts_with("data:")
        || url.starts_with("blob:")
        || url.starts_with("sverust://")
    {
        return true;
    }
    if let Ok(parsed) = Url::parse(url)
        && let Some(host) = parsed.host_str()
    {
        return host.eq_ignore_ascii_case("sverust.localhost")
            || host.eq_ignore_ascii_case("localhost");
    }
    false
}

fn open_external_url(url: &str) {
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[derive(Debug)]
enum DesktopEvent {
    #[cfg_attr(not(any(target_os = "windows", unix)), allow(dead_code))]
    Show,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    ProcessFailed(i32),
}

struct SingleInstanceGuard {
    _lock: std::fs::File,
    #[cfg(unix)]
    sock_path: Option<std::path::PathBuf>,
}

#[cfg(unix)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Some(ref p) = self.sock_path {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn instance_hash(path: &std::path::Path) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(target_os = "windows")]
fn win_focus_event_name(lock_path: &std::path::Path) -> Vec<u16> {
    format!("Local\\sverust-focus-{:016x}\0", instance_hash(lock_path))
        .encode_utf16()
        .collect()
}

#[cfg(target_os = "windows")]
unsafe extern "system" {
    fn CreateEventW(
        lp_event_attributes: *const std::ffi::c_void,
        b_manual_reset: i32,
        b_initial_state: i32,
        lp_name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn OpenEventW(
        dw_desired_access: u32,
        b_inherit_handle: i32,
        lp_name: *const u16,
    ) -> *mut std::ffi::c_void;
    fn SetEvent(h_event: *mut std::ffi::c_void) -> i32;
    fn WaitForSingleObject(h_handle: *mut std::ffi::c_void, dw_milliseconds: u32) -> u32;
    fn CloseHandle(h_object: *mut std::ffi::c_void) -> i32;
    fn AllowSetForegroundWindow(dw_process_id: u32) -> i32;
}

fn acquire_single_instance(
    title: &str,
    proxy: EventLoopProxy<DesktopEvent>,
) -> io::Result<Option<SingleInstanceGuard>> {
    let Some(path) = window_state_path(title).map(|p| p.with_file_name("instance.lock")) else {
        return Ok(None);
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    if file.try_lock().is_err() {
        #[cfg(target_os = "windows")]
        unsafe {
            let _ = AllowSetForegroundWindow(u32::MAX);
            let name = win_focus_event_name(&path);
            let h = OpenEventW(0x0002, 0, name.as_ptr());
            if !h.is_null() {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
        }
        #[cfg(unix)]
        {
            use std::io::Write;
            let sock = path.with_file_name("instance.sock");
            if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(&sock) {
                let _ = stream.write_all(b"show");
            }
        }
        return Ok(None);
    }

    #[cfg(target_os = "windows")]
    {
        let name = win_focus_event_name(&path);
        let raw = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) } as usize;
        if raw != 0 {
            let _ = std::thread::Builder::new()
                .name("sverust-focus".into())
                .spawn(move || unsafe {
                    let h = raw as *mut std::ffi::c_void;
                    while WaitForSingleObject(h, u32::MAX) == 0 {
                        if proxy.send_event(DesktopEvent::Show).is_err() {
                            break;
                        }
                    }
                    let _ = CloseHandle(h);
                });
        }
        Ok(Some(SingleInstanceGuard { _lock: file }))
    }

    #[cfg(unix)]
    {
        let sock_path = path.with_file_name("instance.sock");
        let _ = std::fs::remove_file(&sock_path);
        let bound = match std::os::unix::net::UnixListener::bind(&sock_path) {
            Ok(listener) => {
                let _ = std::thread::Builder::new()
                    .name("sverust-focus".into())
                    .spawn(move || {
                        for stream in listener.incoming().flatten() {
                            drop(stream);
                            if proxy.send_event(DesktopEvent::Show).is_err() {
                                break;
                            }
                        }
                    });
                Some(sock_path)
            }
            Err(_) => None,
        };
        Ok(Some(SingleInstanceGuard {
            _lock: file,
            sock_path: bound,
        }))
    }

    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = proxy;
        Ok(Some(SingleInstanceGuard { _lock: file }))
    }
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
    pub remember_window: bool,
    pub open_external_links: bool,
    pub single_instance: bool,
    pub start_hidden: bool,
    pub fullscreen: bool,
    pub always_on_top: bool,
    pub background_color: Option<(u8, u8, u8)>,
    pub user_agent: Option<String>,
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
            remember_window: true,
            open_external_links: true,
            single_instance: false,
            start_hidden: false,
            fullscreen: false,
            always_on_top: false,
            background_color: None,
            user_agent: None,
            initial_path: "/".to_string(),
        }
    }

    pub fn start_hidden(mut self, hidden: bool) -> Self {
        self.start_hidden = hidden;
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    pub fn always_on_top(mut self, on_top: bool) -> Self {
        self.always_on_top = on_top;
        self
    }

    pub fn background_color(mut self, r: u8, g: u8, b: u8) -> Self {
        self.background_color = Some((r, g, b));
        self
    }

    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = Some(ua.into());
        self
    }

    /// Prevent multiple copies of this desktop app from running at once (zero open ports).
    pub fn single_instance(mut self, enabled: bool) -> Self {
        self.single_instance = enabled;
        self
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

    pub fn remember_window(mut self, enabled: bool) -> Self {
        self.remember_window = enabled;
        self
    }

    pub fn open_external_links(mut self, enabled: bool) -> Self {
        self.open_external_links = enabled;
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

#[allow(clippy::too_many_arguments)]
fn build_desktop_webview(
    window: &Window,
    router: Router,
    handle: tokio::runtime::Handle,
    start_url: &str,
    devtools: bool,
    disable_gpu: bool,
    open_external_links: bool,
    background_color: Option<(u8, u8, u8)>,
    user_agent: Option<&str>,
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
    if let Some((r, g, b)) = background_color {
        wv_builder = wv_builder.with_background_color((r, g, b, 255));
    }
    if let Some(ua) = user_agent {
        wv_builder = wv_builder.with_user_agent(ua);
    }
    if open_external_links {
        wv_builder = wv_builder
            .with_new_window_req_handler(|url, _features| {
                open_external_url(&url);
                NewWindowResponse::Deny
            })
            .with_navigation_handler(|url| {
                if is_allowed_in_app(&url) {
                    true
                } else {
                    open_external_url(&url);
                    false
                }
            });
    }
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
        .with_download_started_handler(|_url, dest| {
            if let Some(dir) = std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join("Downloads"))
            {
                let _ = std::fs::create_dir_all(&dir);
                let name = dest
                    .file_name()
                    .map(|n| n.to_os_string())
                    .unwrap_or_else(|| std::ffi::OsString::from("download"));
                *dest = dir.join(name);
            }
            true
        })
        .build(window)
        .map_err(|e| io::Error::other(format!("failed to initialize OS webview: {e}")))?;
    attach_process_failed_handler(&webview, proxy);
    Ok(webview)
}

impl App {
    /// Start the app as a native desktop window with **zero open network ports**.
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
        let _instance_lock = if options.single_instance {
            match acquire_single_instance(&options.title, proxy.clone())? {
                Some(guard) => Some(guard),
                None => return Ok(()),
            }
        } else {
            None
        };

        let saved = if options.remember_window {
            load_window_state(&options.title)
        } else {
            None
        };
        let init_w = saved.map(|s| s.width).unwrap_or(options.width);
        let init_h = saved.map(|s| s.height).unwrap_or(options.height);
        let mut window_builder = WindowBuilder::new()
            .with_title(&options.title)
            .with_inner_size(LogicalSize::new(init_w, init_h))
            .with_resizable(options.resizable)
            .with_maximized(options.maximized || saved.is_some_and(|s| s.maximized))
            .with_visible(!options.start_hidden)
            .with_always_on_top(options.always_on_top);
        if options.fullscreen {
            window_builder =
                window_builder.with_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
        }
        if let Some(s) = saved
            && let (Some(x), Some(y)) = (s.x, s.y)
        {
            window_builder = window_builder.with_position(PhysicalPosition::new(x, y));
        }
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
            options.open_external_links,
            options.background_color,
            options.user_agent.as_deref(),
            proxy.clone(),
        )?);
        let mut recovery = CrashRecovery::new();
        let mut last_minimized = window.is_minimized();
        let title_for_state = options.title.clone();
        let remember_window = options.remember_window;
        let mut rt = Some(rt);

        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    if remember_window {
                        save_window_state(&title_for_state, &window);
                    }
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
                Event::UserEvent(DesktopEvent::Show) => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                    if let Some(wv) = webview.as_ref() {
                        set_memory_level(wv, false);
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
                            options.open_external_links,
                            options.background_color,
                            options.user_agent.as_deref(),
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
                    let _ = &_instance_lock;
                    let _ = (&window, &webview);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CrashRecovery, DesktopOptions, dispatch_protocol_request, is_allowed_in_app,
        parse_window_state,
    };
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
            .remember_window(false)
            .open_external_links(false)
            .initial_path("dashboard");
        assert_eq!(opts.title, "My Tool");
        assert_eq!((opts.width, opts.height), (1280.0, 800.0));
        assert_eq!((opts.min_width, opts.min_height), (Some(800.0), Some(600.0)));
        assert!(!opts.resizable);
        assert!(opts.maximized);
        assert!(opts.devtools);
        assert!(opts.disable_gpu);
        assert!(!opts.remember_window);
        assert!(!opts.open_external_links);
        assert_eq!(opts.initial_path, "/dashboard");
    }

    #[test]
    fn parses_window_state_and_external_links() {
        let st = parse_window_state(r#"{"width":1100,"height":750,"x":120,"y":60}"#).unwrap();
        assert_eq!((st.width, st.height, st.x, st.y), (1100.0, 750.0, Some(120), Some(60)));
        assert!(parse_window_state(r#"{"width":50,"height":50}"#).is_none());

        assert!(is_allowed_in_app("http://sverust.localhost/items"));
        assert!(is_allowed_in_app("sverust://localhost/"));
        assert!(!is_allowed_in_app("https://github.com/Karniverse/sverust"));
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
