use crate::discovery::mime_type_for;
use crate::pm;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackOptions {
    pub path: PathBuf,
    pub dir: Option<PathBuf>,
    pub name: Option<String>,
    pub out: Option<PathBuf>,
    pub target: Option<String>,
    pub no_build: bool,
    pub spa: Option<bool>,
    pub default_host: String,
    pub default_port: u16,
}

impl Default for PackOptions {
    fn default() -> Self {
        Self {
            path: PathBuf::from("."),
            dir: None,
            name: None,
            out: None,
            target: None,
            no_build: false,
            spa: None,
            default_host: "127.0.0.1".to_string(),
            default_port: 3100,
        }
    }
}

pub fn parse_pack_args(args: &[String]) -> Result<PackOptions, String> {
    let mut opts = PackOptions::default();
    let mut path_set = false;
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--no-build" {
            opts.no_build = true;
            i += 1;
        } else if arg == "--spa" {
            opts.spa = Some(true);
            i += 1;
        } else if arg == "--no-spa" {
            opts.spa = Some(false);
            i += 1;
        } else if arg == "--dir" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--dir`".to_string())?;
            opts.dir = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--dir=") {
            if val.is_empty() {
                return Err("`--dir` cannot be empty".into());
            }
            opts.dir = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--name" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--name`".to_string())?;
            opts.name = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--name=") {
            if val.is_empty() {
                return Err("`--name` cannot be empty".into());
            }
            opts.name = Some(val.to_string());
            i += 1;
        } else if arg == "--out" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--out`".to_string())?;
            opts.out = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--out=") {
            if val.is_empty() {
                return Err("`--out` cannot be empty".into());
            }
            opts.out = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--target" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--target`".to_string())?;
            if val.is_empty() {
                return Err("`--target` cannot be empty".into());
            }
            opts.target = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--target=") {
            if val.is_empty() {
                return Err("`--target` cannot be empty".into());
            }
            opts.target = Some(val.to_string());
            i += 1;
        } else if arg == "--host" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--host`".to_string())?;
            if val.is_empty() {
                return Err("`--host` cannot be empty".into());
            }
            opts.default_host = val.clone();
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--host=") {
            if val.is_empty() {
                return Err("`--host` cannot be empty".into());
            }
            opts.default_host = val.to_string();
            i += 1;
        } else if arg == "--port" || arg == "-p" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for `{arg}`"))?;
            opts.default_port = val
                .parse::<u16>()
                .map_err(|_| format!("invalid `{arg}` value `{val}` (expected integer 0..=65535)"))?;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--port=") {
            opts.default_port = val
                .parse::<u16>()
                .map_err(|_| format!("invalid `--port` value `{val}` (expected integer 0..=65535)"))?;
            i += 1;
        } else if arg.starts_with('-') {
            return Err(format!(
                "unknown flag `{arg}` for `cargo sverust pack` (supported: [path], --dir <DIR>, --name <NAME>, --out <DIR>, --target <TRIPLE>, --no-build, --spa, --no-spa, --host <HOST>, --port/-p <PORT>)"
            ));
        } else if !path_set {
            opts.path = PathBuf::from(arg);
            path_set = true;
            i += 1;
        } else {
            return Err(format!("unexpected extra argument `{arg}` for `cargo sverust pack`"));
        }
    }

    Ok(opts)
}

#[derive(Debug, Clone)]
pub struct PackedFile {
    pub url_path: String,
    pub abs_path: String,
    pub content_type: &'static str,
    pub cache_control: &'static str,
    pub etag: String,
    pub size: u64,
}

pub fn sanitize_crate_name(raw: &str) -> String {
    let unscoped = raw
        .trim()
        .rsplit('/')
        .next()
        .unwrap_or(raw)
        .trim_start_matches('@');
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in unscoped.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "packed-app".to_string()
    } else if trimmed.as_bytes()[0].is_ascii_digit() {
        format!("app-{trimmed}")
    } else {
        trimmed
    }
}

fn read_package_json(project_dir: &Path) -> Result<Option<serde_json::Value>, String> {
    let path = project_dir.join("package.json");
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let parsed: serde_json::Value = serde_json::from_str(trimmed)
        .map_err(|e| format!("failed to parse `{}`: {e}", path.display()))?;
    Ok(Some(parsed))
}

fn resolve_bin_name(project_dir: &Path, pkg_json: Option<&serde_json::Value>, explicit: Option<&str>) -> String {
    if let Some(name) = explicit {
        return sanitize_crate_name(name);
    }
    if let Some(name) = pkg_json
        .and_then(|v| v.get("name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        return sanitize_crate_name(name);
    }
    let dir_name = project_dir
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .or_else(|| project_dir.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "packed-app".to_string());
    sanitize_crate_name(&dir_name)
}

fn to_clean_abs_string(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = abs.to_string_lossy();
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.replace('\\', "/")
}

fn has_html_file(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s == "node_modules" || name_s == ".git" {
            continue;
        }
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("html"))
        {
            return true;
        }
        if p.is_dir() && has_html_file(&p) {
            return true;
        }
    }
    false
}

pub fn detect_static_dir(project_dir: &Path, explicit_dir: Option<&Path>, has_pkg_json: bool) -> Result<PathBuf, String> {
    if let Some(dir) = explicit_dir {
        let resolved = if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            project_dir.join(dir)
        };
        if !resolved.is_dir() {
            return Err(format!("static directory `{}` does not exist", resolved.display()));
        }
        return Ok(resolved);
    }

    if !has_pkg_json {
        if !project_dir.is_dir() {
            return Err(format!("directory `{}` does not exist", project_dir.display()));
        }
        return Ok(project_dir.to_path_buf());
    }

    for candidate in ["build", "dist", "public"] {
        let p = project_dir.join(candidate);
        if p.is_dir() {
            return Ok(p);
        }
    }

    Err(format!(
        "could not find built static output (`build/`, `dist/`, or `public/`) in `{}`. Run your build first or pass `--dir <DIR>`.",
        project_dir.display()
    ))
}

fn cache_control_for(url_path: &str) -> &'static str {
    if url_path.starts_with("/_app/immutable/") {
        return "public, max-age=31536000, immutable";
    }
    let lower = url_path.to_ascii_lowercase();
    if url_path.starts_with("/assets/")
        && (lower.ends_with(".js")
            || lower.ends_with(".mjs")
            || lower.ends_with(".css")
            || lower.ends_with(".woff2")
            || lower.ends_with(".woff"))
    {
        return "public, max-age=31536000, immutable";
    }
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        return "public, max-age=0, must-revalidate";
    }
    "public, max-age=3600"
}

fn walk_static_files(base: &Path, dir: &Path, out: &mut Vec<PackedFile>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read `{}`: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    entries.sort();

    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == ".git" || name == "node_modules" || name == ".DS_Store" || name == "Thumbs.db" {
            continue;
        }
        if name.starts_with('.') && name != ".well-known" {
            continue;
        }
        if path.is_dir() {
            walk_static_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("failed to compute relative path: {e}"))?
                .to_string_lossy()
                .replace('\\', "/");
            let url_path = format!("/{rel}");
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
            let digest = Sha256::digest(&bytes);
            let mut hex = String::with_capacity(16);
            for b in &digest[..8] {
                let _ = write!(&mut hex, "{b:02x}");
            }
            out.push(PackedFile {
                content_type: mime_type_for(&path),
                cache_control: cache_control_for(&url_path),
                etag: format!("\"{hex}\""),
                abs_path: to_clean_abs_string(&path),
                size: bytes.len() as u64,
                url_path,
            });
        }
    }
    Ok(())
}

pub fn collect_packed_files(static_dir: &Path) -> Result<Vec<PackedFile>, String> {
    if !has_html_file(static_dir) {
        let looks_like_sveltekit_node = static_dir.join("index.js").is_file()
            || static_dir.join("handler.js").is_file()
            || static_dir.join("server").join("index.js").is_file();
        if looks_like_sveltekit_node {
            return Err(format!(
                "detected a dynamic SvelteKit server build in `{}` (no `.html` files found). `cargo sverust pack` packs static builds — switch to `@sveltejs/adapter-static` (with `prerender = true` or SPA `fallback: 'index.html'`), or use a full Sverust app.",
                static_dir.display()
            ));
        }
        return Err(format!(
            "no `.html` files found in `{}`; pass the built static output folder with `--dir <DIR>`",
            static_dir.display()
        ));
    }

    let mut files = Vec::new();
    walk_static_files(static_dir, static_dir, &mut files)?;
    if files.is_empty() {
        return Err(format!("static directory `{}` is empty", static_dir.display()));
    }
    Ok(files)
}

pub fn infer_spa_mode(files: &[PackedFile], explicit: Option<bool>) -> bool {
    if let Some(flag) = explicit {
        return flag;
    }
    let has_index = files.iter().any(|f| f.url_path == "/index.html");
    let has_404 = files
        .iter()
        .any(|f| f.url_path == "/404.html" || f.url_path == "/404/index.html");
    has_index && !has_404
}

pub fn render_wrapper_cargo_toml(bin_name: &str) -> String {
    format!(
        r#"[workspace]

[package]
name = {bin_name:?}
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
axum = "0.8"
tokio = {{ version = "1", features = ["rt-multi-thread", "net", "signal"] }}

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
"#
    )
}

pub fn render_wrapper_main_rs(
    bin_name: &str,
    files: &[PackedFile],
    spa_fallback: bool,
    default_host: &str,
    default_port: u16,
) -> String {
    let mut entries = String::new();
    for f in files {
        let _ = writeln!(
            entries,
            "    StaticAsset {{ path: {:?}, bytes: include_bytes!({:?}), content_type: {:?}, cache_control: {:?}, etag: {:?} }},",
            f.url_path, f.abs_path, f.content_type, f.cache_control, f.etag
        );
    }

    format!(
        r#"// @generated by cargo-sverust pack
use axum::body::Body;
use axum::http::{{HeaderMap, HeaderValue, Method, Request, Response, StatusCode, header}};
use axum::Router;
use std::net::SocketAddr;
use std::str::FromStr;

struct StaticAsset {{
    path: &'static str,
    bytes: &'static [u8],
    content_type: &'static str,
    cache_control: &'static str,
    etag: &'static str,
}}

const SPA_FALLBACK: bool = {spa_fallback};
const DEFAULT_HOST: &str = {default_host:?};
const DEFAULT_PORT: u16 = {default_port};
const APP_NAME: &str = {bin_name:?};

const ASSETS: &[StaticAsset] = &[
{entries}];

fn find_exact(path: &str) -> Option<&'static StaticAsset> {{
    ASSETS.binary_search_by_key(&path, |a| a.path).ok().map(|i| &ASSETS[i])
}}

fn percent_decode(input: &str) -> String {{
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {{
        if bytes[i] == b'%' && i + 2 < bytes.len() {{
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {{
                out.push((h << 4) | l);
                i += 3;
                continue;
            }}
        }}
        out.push(bytes[i]);
        i += 1;
    }}
    String::from_utf8_lossy(&out).into_owned()
}}

fn hex_val(b: u8) -> Option<u8> {{
    match b {{
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }}
}}

fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {{
    let Some(raw) = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) else {{
        return false;
    }};
    raw.split(',').any(|cand| {{
        let c = cand.trim();
        let c = c.strip_prefix("W/").unwrap_or(c);
        c == "*" || c == etag
    }})
}}

fn build_asset_response(asset: &'static StaticAsset, status: StatusCode, head_only: bool, req_headers: &HeaderMap) -> Response<Body> {{
    if status == StatusCode::OK && etag_matches(req_headers, asset.etag) {{
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, asset.etag)
            .header(header::CACHE_CONTROL, asset.cache_control)
            .body(Body::empty())
            .unwrap();
    }}

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, asset.content_type)
        .header(header::CACHE_CONTROL, asset.cache_control)
        .header(header::ETAG, asset.etag)
        .header("x-content-type-options", "nosniff");
    if let Ok(len) = HeaderValue::from_str(&asset.bytes.len().to_string()) {{
        builder = builder.header(header::CONTENT_LENGTH, len);
    }}
    let body = if head_only {{
        Body::empty()
    }} else {{
        Body::from(asset.bytes)
    }};
    builder.body(body).unwrap()
}}

fn has_file_extension(path: &str) -> bool {{
    path.rsplit('/').next().is_some_and(|seg| seg.contains('.'))
}}

async fn serve_static(req: Request<Body>) -> Response<Body> {{
    let method = req.method().clone();
    if method != Method::GET && method != Method::HEAD {{
        return Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .header(header::ALLOW, "GET, HEAD")
            .body(Body::empty())
            .unwrap();
    }}
    let head_only = method == Method::HEAD;
    let decoded = percent_decode(req.uri().path());
    let path = if decoded.is_empty() {{ "/" }} else {{ decoded.as_str() }};

    if let Some(asset) = find_exact(path) {{
        return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
    }}

    if path == "/" {{
        if let Some(asset) = find_exact("/index.html") {{
            return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
        }}
    }} else if path.ends_with('/') {{
        let candidate = format!("{{path}}index.html");
        if let Some(asset) = find_exact(&candidate) {{
            return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
        }}
    }} else {{
        let nested = format!("{{path}}/index.html");
        if let Some(asset) = find_exact(&nested) {{
            return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
        }}
        let html = format!("{{path}}.html");
        if let Some(asset) = find_exact(&html) {{
            return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
        }}
    }}

    if SPA_FALLBACK && !has_file_extension(path) {{
        if let Some(asset) = find_exact("/index.html") {{
            return build_asset_response(asset, StatusCode::OK, head_only, req.headers());
        }}
    }}

    if let Some(asset) = find_exact("/404.html").or_else(|| find_exact("/404/index.html")) {{
        return build_asset_response(asset, StatusCode::NOT_FOUND, head_only, req.headers());
    }}

    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(if head_only {{ Body::empty() }} else {{ Body::from("Not Found") }})
        .unwrap()
}}

fn resolve_bind_addr() -> Result<SocketAddr, String> {{
    let mut host = DEFAULT_HOST.to_string();
    let mut port = DEFAULT_PORT;
    let mut explicit_addr: Option<String> = std::env::var("SVERUST_ADDR").ok().filter(|s| !s.trim().is_empty());

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {{
        let arg = args[i].as_str();
        if arg == "-h" || arg == "--help" {{
            println!("{{APP_NAME}} — packed static single binary (generated by cargo-sverust)");
            println!("Usage: {{APP_NAME}} [-p/--port <PORT>] [--host <HOST>] [--addr <HOST:PORT>]");
            std::process::exit(0);
        }} else if arg == "-p" || arg == "--port" {{
            let val = args.get(i + 1).ok_or_else(|| format!("missing value for `{{arg}}`"))?;
            port = val.parse::<u16>().map_err(|_| format!("invalid port `{{val}}`"))?;
            explicit_addr = None;
            i += 2;
        }} else if let Some(val) = arg.strip_prefix("--port=") {{
            port = val.parse::<u16>().map_err(|_| format!("invalid port `{{val}}`"))?;
            explicit_addr = None;
            i += 1;
        }} else if arg == "--host" {{
            let val = args.get(i + 1).ok_or_else(|| "missing value for `--host`".to_string())?;
            host = val.clone();
            explicit_addr = None;
            i += 2;
        }} else if let Some(val) = arg.strip_prefix("--host=") {{
            host = val.to_string();
            explicit_addr = None;
            i += 1;
        }} else if arg == "--addr" {{
            let val = args.get(i + 1).ok_or_else(|| "missing value for `--addr`".to_string())?;
            explicit_addr = Some(val.clone());
            i += 2;
        }} else if let Some(val) = arg.strip_prefix("--addr=") {{
            explicit_addr = Some(val.to_string());
            i += 1;
        }} else {{
            return Err(format!("unknown argument `{{arg}}` (try --help)"));
        }}
    }}

    let addr_str = explicit_addr.unwrap_or_else(|| {{
        if host.contains(':') && !host.starts_with('[') {{
            format!("[{{host}}]:{{port}}")
        }} else {{
            format!("{{host}}:{{port}}")
        }}
    }});
    SocketAddr::from_str(&addr_str).map_err(|e| format!("invalid bind address `{{addr_str}}`: {{e}}"))
}}

async fn shutdown_signal() {{
    let ctrl_c = async {{
        let _ = tokio::signal::ctrl_c().await;
    }};
    #[cfg(unix)]
    let terminate = async {{
        if let Ok(mut sig) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {{
            sig.recv().await;
        }}
    }};
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {{
        _ = ctrl_c => {{}},
        _ = terminate => {{}},
    }}
}}

fn main() -> Result<(), Box<dyn std::error::Error>> {{
    let addr = resolve_bind_addr()?;
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 2))
        .unwrap_or(1);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()?;

    rt.block_on(async move {{
        let app = Router::new().fallback(serve_static);
        let listener = tokio::net::TcpListener::bind(addr).await?;
        let local = listener.local_addr()?;
        println!("[sverust-pack] Serving {{}} file(s) on http://{{local}} (spa={{SPA_FALLBACK}})", ASSETS.len());
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        Ok::<(), Box<dyn std::error::Error>>(())
    }})
}}
"#
    )
}

pub fn write_wrapper_crate(
    crate_dir: &Path,
    bin_name: &str,
    files: &[PackedFile],
    spa_fallback: bool,
    default_host: &str,
    default_port: u16,
) -> Result<(), String> {
    // Ensure sorted by url_path so binary_search_by_key works.
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.url_path.cmp(&b.url_path));

    let src_dir = crate_dir.join("src");
    std::fs::create_dir_all(&src_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", src_dir.display()))?;
    std::fs::write(crate_dir.join("Cargo.toml"), render_wrapper_cargo_toml(bin_name))
        .map_err(|e| format!("failed to write wrapper Cargo.toml: {e}"))?;
    std::fs::write(
        src_dir.join("main.rs"),
        render_wrapper_main_rs(bin_name, &sorted, spa_fallback, default_host, default_port),
    )
    .map_err(|e| format!("failed to write wrapper src/main.rs: {e}"))?;
    Ok(())
}

pub fn cmd_pack(cwd: &Path, opts: &PackOptions) -> Result<(), String> {
    let project_dir = if opts.path.is_absolute() {
        opts.path.clone()
    } else {
        cwd.join(&opts.path)
    };
    if !project_dir.is_dir() {
        return Err(format!("path `{}` is not a directory", project_dir.display()));
    }

    let pkg_json = read_package_json(&project_dir)?;
    let has_build_script = pkg_json
        .as_ref()
        .and_then(|v| v.get("scripts"))
        .and_then(|s| s.get("build"))
        .and_then(|b| b.as_str())
        .is_some();

    if !opts.no_build && has_build_script && opts.dir.is_none() {
        let preferred = pm::detect_project_pm(&project_dir);
        let available = pm::detect_installed_pms();
        let chosen = match pm::default_choice(&available, preferred) {
            pm::PmChoice::Use(tool) => tool,
            pm::PmChoice::Skip => {
                return Err("no JS package manager found on PATH to run `build` (pass --no-build with an already-built directory)".into());
            }
        };
        pm::run_build_script(&project_dir, chosen)?;
    }

    let static_dir = detect_static_dir(&project_dir, opts.dir.as_deref(), pkg_json.is_some())?;
    let files = collect_packed_files(&static_dir)?;
    let total_bytes: u64 = files.iter().map(|f| f.size).sum();
    let spa_fallback = infer_spa_mode(&files, opts.spa);
    let bin_name = resolve_bin_name(&project_dir, pkg_json.as_ref(), opts.name.as_deref());

    println!(
        "[sverust] Packing {} file(s) ({:.1} KB raw) from `{}` (spa={spa_fallback}, name=`{bin_name}`)",
        files.len(),
        (total_bytes as f64) / 1024.0,
        static_dir.display()
    );

    let crate_dir = std::env::temp_dir().join("sverust-pack").join(&bin_name);
    write_wrapper_crate(
        &crate_dir,
        &bin_name,
        &files,
        spa_fallback,
        &opts.default_host,
        opts.default_port,
    )?;

    let mut cmd = Command::new("cargo");
    let use_zigbuild = opts
        .target
        .as_deref()
        .is_some_and(crate::should_use_zigbuild);
    if let Some(target_triple) = opts.target.as_deref() {
        if use_zigbuild {
            println!("[sverust] Using `cargo zigbuild` for `{target_triple}`");
            cmd.args(["zigbuild", "--release", "--target", target_triple]);
        } else {
            cmd.args(["build", "--release", "--target", target_triple]);
            if target_triple.ends_with("-musl") {
                let env_key = format!(
                    "CARGO_TARGET_{}_LINKER",
                    target_triple.to_ascii_uppercase().replace('-', "_")
                );
                if std::env::var_os(&env_key).is_none()
                    && let Some(lld) = crate::find_bundled_rust_lld()
                {
                    println!("[sverust] Using bundled rust-lld for `{target_triple}`");
                    cmd.env(env_key, lld);
                }
            }
        }
    } else {
        cmd.args(["build", "--release"]);
    }
    cmd.current_dir(&crate_dir);

    let status = cmd
        .status()
        .map_err(|e| format!("failed to run cargo build for packed binary: {e}"))?;
    if !status.success() {
        let sub = if use_zigbuild { "zigbuild" } else { "build" };
        return Err(format!("packed `cargo {sub} --release` exited with {status}"));
    }

    let built_bin =
        crate::find_built_binary_for_target(&crate_dir, &bin_name, "release", opts.target.as_deref())?;

    let final_bin = if let Some(out_dir) = opts.out.as_deref() {
        let resolved_out = if out_dir.is_absolute() {
            out_dir.to_path_buf()
        } else {
            cwd.join(out_dir)
        };
        std::fs::create_dir_all(&resolved_out)
            .map_err(|e| format!("failed to create `--out` directory `{}`: {e}", resolved_out.display()))?;
        let dest = resolved_out.join(built_bin.file_name().unwrap());
        std::fs::copy(&built_bin, &dest).map_err(|e| {
            format!(
                "failed to copy binary from `{}` to `{}`: {e}",
                built_bin.display(),
                dest.display()
            )
        })?;
        dest
    } else {
        built_bin
    };

    println!("[sverust] Pack complete for `{bin_name}` (zero-JS static binary, no modifications made to source project).");
    crate::print_final_binary(&final_bin);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("sverust-pack-test-{tag}-{nanos}"));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn parses_pack_args_and_rejects_bad_input() {
        let opts = parse_pack_args(&args(&[
            "../my-site",
            "--dir",
            "build",
            "--name=site-bin",
            "--out",
            "./out",
            "--target",
            "aarch64-unknown-linux-musl",
            "--no-build",
            "--spa",
            "--host",
            "0.0.0.0",
            "-p",
            "8080",
        ]))
        .unwrap();
        assert_eq!(opts.path, PathBuf::from("../my-site"));
        assert_eq!(opts.dir, Some(PathBuf::from("build")));
        assert_eq!(opts.name.as_deref(), Some("site-bin"));
        assert_eq!(opts.out, Some(PathBuf::from("./out")));
        assert_eq!(opts.target.as_deref(), Some("aarch64-unknown-linux-musl"));
        assert!(opts.no_build);
        assert_eq!(opts.spa, Some(true));
        assert_eq!(opts.default_host, "0.0.0.0");
        assert_eq!(opts.default_port, 8080);

        assert!(parse_pack_args(&args(&["--port", "nope"])).is_err());
        assert!(parse_pack_args(&args(&["--target"])).is_err());
        assert!(parse_pack_args(&args(&["a", "b"])).is_err());
        assert!(parse_pack_args(&args(&["--bogus"])).is_err());
    }

    #[test]
    fn sanitizes_package_names() {
        assert_eq!(sanitize_crate_name("@acme/My_Cool Site!"), "my-cool-site");
        assert_eq!(sanitize_crate_name("123app"), "app-123app");
        assert_eq!(sanitize_crate_name("___"), "packed-app");
    }

    #[test]
    fn collects_static_files_and_infers_spa_mode() {
        let dir = temp_dir("spa");
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::create_dir_all(dir.join("_app/immutable")).unwrap();
        std::fs::write(dir.join("index.html"), "<h1>Hi</h1>").unwrap();
        std::fs::write(dir.join("assets/app-123.js"), "console.log(1)").unwrap();
        std::fs::write(dir.join("_app/immutable/chunk.js"), "export {}").unwrap();
        std::fs::write(dir.join("assets/logo.png"), b"\x89PNG").unwrap();

        let files = collect_packed_files(&dir).unwrap();
        assert_eq!(files.len(), 4);
        assert!(infer_spa_mode(&files, None));
        assert!(!infer_spa_mode(&files, Some(false)));

        let by_url = |u: &str| files.iter().find(|f| f.url_path == u).unwrap();
        assert_eq!(by_url("/index.html").cache_control, "public, max-age=0, must-revalidate");
        assert_eq!(by_url("/assets/app-123.js").cache_control, "public, max-age=31536000, immutable");
        assert_eq!(by_url("/_app/immutable/chunk.js").cache_control, "public, max-age=31536000, immutable");
        assert_eq!(by_url("/assets/logo.png").cache_control, "public, max-age=3600");

        std::fs::write(dir.join("404.html"), "<h1>404</h1>").unwrap();
        let files2 = collect_packed_files(&dir).unwrap();
        assert!(!infer_spa_mode(&files2, None));
        assert!(infer_spa_mode(&files2, Some(true)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_dynamic_sveltekit_node_build() {
        let dir = temp_dir("kit-node");
        std::fs::write(dir.join("index.js"), "export const handler = () => {}").unwrap();
        let err = collect_packed_files(&dir).unwrap_err();
        assert!(err.contains("adapter-static"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_package_json_with_utf8_bom() {
        let dir = temp_dir("bom");
        std::fs::write(dir.join("package.json"), "\u{feff}{\"name\":\"@demo/bom-site\"}").unwrap();
        let pkg = read_package_json(&dir).unwrap().unwrap();
        assert_eq!(pkg["name"].as_str(), Some("@demo/bom-site"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
