use crate::android;
use crate::discovery::mime_type_for;
use crate::icon;
use crate::pm;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct PackOptions {
    pub path: PathBuf,
    pub config: Option<PathBuf>,
    pub dir: Option<PathBuf>,
    pub name: Option<String>,
    pub out: Option<PathBuf>,
    pub target: Option<String>,
    pub no_build: bool,
    pub spa: Option<bool>,
    pub server: bool,
    pub default_host: String,
    pub default_port: u16,
    pub host_set: bool,
    pub port_set: bool,
    pub addr: Option<String>,
    pub desktop: bool,
    pub desktop_fullscreen: bool,
    pub title: Option<String>,
    pub width: f64,
    pub height: f64,
    pub icon: Option<PathBuf>,
    pub no_tray: bool,
    pub disable_gpu: bool,
    pub keep_external_links: bool,
    pub single_instance: bool,
    pub start_hidden: bool,
    pub always_on_top: bool,
    pub bg_color: Option<String>,
    pub user_agent: Option<String>,
    pub pull_to_refresh: bool,
    pub no_adaptive_icon: bool,
    pub inject_js: Option<PathBuf>,
    pub inject_css: Option<PathBuf>,
    pub android: bool,
    pub allow_media: bool,
    pub orientation: Option<String>,
    pub package_id: Option<String>,
    pub version_name: String,
    pub version_code: u32,
    pub fullscreen: bool,
    pub cleartext: bool,
    pub keystore: Option<PathBuf>,
    pub ks_pass: Option<String>,
    pub ks_alias: Option<String>,
}

impl Default for PackOptions {
    fn default() -> Self {
        Self {
            path: PathBuf::from("."),
            config: None,
            dir: None,
            name: None,
            out: None,
            target: None,
            no_build: false,
            spa: None,
            server: false,
            default_host: "127.0.0.1".to_string(),
            default_port: 3100,
            host_set: false,
            port_set: false,
            addr: None,
            desktop: false,
            desktop_fullscreen: false,
            title: None,
            width: 1024.0,
            height: 720.0,
            icon: None,
            no_tray: false,
            disable_gpu: false,
            keep_external_links: false,
            single_instance: false,
            start_hidden: false,
            always_on_top: false,
            bg_color: None,
            user_agent: None,
            pull_to_refresh: false,
            no_adaptive_icon: false,
            inject_js: None,
            inject_css: None,
            android: false,
            allow_media: false,
            orientation: None,
            package_id: None,
            version_name: "1.0.0".to_string(),
            version_code: 1,
            fullscreen: true,
            cleartext: false,
            keystore: None,
            ks_pass: None,
            ks_alias: None,
        }
    }
}

pub fn parse_pack_args(args: &[String]) -> Result<PackOptions, String> {
    parse_pack_args_onto(PackOptions::default(), args, false)
}

fn parse_pack_args_onto(
    mut opts: PackOptions,
    args: &[String],
    skip_first_positional: bool,
) -> Result<PackOptions, String> {
    let mut path_set = false;
    let mut skipped_positional = false;
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--no-build" {
            opts.no_build = true;
            i += 1;
        } else if arg == "--server" {
            opts.server = true;
            i += 1;
        } else if arg == "--desktop" {
            opts.desktop = true;
            i += 1;
        } else if arg == "--no-tray" {
            opts.no_tray = true;
            i += 1;
        } else if arg == "--disable-gpu" {
            opts.disable_gpu = true;
            i += 1;
        } else if arg == "--keep-external-links" {
            opts.keep_external_links = true;
            i += 1;
        } else if arg == "--single-instance" {
            opts.single_instance = true;
            i += 1;
        } else if arg == "--start-hidden" {
            opts.start_hidden = true;
            i += 1;
        } else if arg == "--always-on-top" {
            opts.always_on_top = true;
            i += 1;
        } else if arg == "--pull-to-refresh" {
            opts.pull_to_refresh = true;
            i += 1;
        } else if arg == "--no-adaptive-icon" {
            opts.no_adaptive_icon = true;
            i += 1;
        } else if arg == "--bg-color" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--bg-color`".to_string())?;
            opts.bg_color = Some(normalize_hex_color(val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--bg-color=") {
            opts.bg_color = Some(normalize_hex_color(val)?);
            i += 1;
        } else if arg == "--user-agent" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--user-agent`".to_string())?;
            if val.is_empty() {
                return Err("`--user-agent` cannot be empty".into());
            }
            opts.user_agent = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--user-agent=") {
            if val.is_empty() {
                return Err("`--user-agent` cannot be empty".into());
            }
            opts.user_agent = Some(val.to_string());
            i += 1;
        } else if arg == "--allow-media" {
            opts.allow_media = true;
            i += 1;
        } else if arg == "--orientation" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--orientation`".to_string())?;
            match val.as_str() {
                "portrait" | "landscape" | "sensor" => opts.orientation = Some(val.clone()),
                _ => return Err(format!("invalid `--orientation` value `{val}` (expected portrait, landscape, or sensor)")),
            }
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--orientation=") {
            match val {
                "portrait" | "landscape" | "sensor" => opts.orientation = Some(val.to_string()),
                _ => return Err(format!("invalid `--orientation` value `{val}` (expected portrait, landscape, or sensor)")),
            }
            i += 1;
        } else if arg == "--inject-js" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--inject-js`".to_string())?;
            if val.is_empty() {
                return Err("`--inject-js` cannot be empty".into());
            }
            opts.inject_js = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--inject-js=") {
            if val.is_empty() {
                return Err("`--inject-js` cannot be empty".into());
            }
            opts.inject_js = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--inject-css" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--inject-css`".to_string())?;
            if val.is_empty() {
                return Err("`--inject-css` cannot be empty".into());
            }
            opts.inject_css = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--inject-css=") {
            if val.is_empty() {
                return Err("`--inject-css` cannot be empty".into());
            }
            opts.inject_css = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--android" {
            opts.android = true;
            i += 1;
        } else if arg == "--fullscreen" {
            opts.fullscreen = true;
            opts.desktop_fullscreen = true;
            i += 1;
        } else if arg == "--no-fullscreen" {
            opts.fullscreen = false;
            opts.desktop_fullscreen = false;
            i += 1;
        } else if arg == "--cleartext" {
            opts.cleartext = true;
            i += 1;
        } else if arg == "--package" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--package`".to_string())?;
            opts.package_id = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--package=") {
            if val.is_empty() {
                return Err("`--package` cannot be empty".into());
            }
            opts.package_id = Some(val.to_string());
            i += 1;
        } else if arg == "--version-name" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--version-name`".to_string())?;
            opts.version_name = val.clone();
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--version-name=") {
            if val.is_empty() {
                return Err("`--version-name` cannot be empty".into());
            }
            opts.version_name = val.to_string();
            i += 1;
        } else if arg == "--version-code" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--version-code`".to_string())?;
            opts.version_code = val
                .parse::<u32>()
                .ok()
                .filter(|&v| v >= 1)
                .ok_or_else(|| format!("invalid `--version-code` value `{val}` (expected integer >= 1)"))?;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--version-code=") {
            opts.version_code = val
                .parse::<u32>()
                .ok()
                .filter(|&v| v >= 1)
                .ok_or_else(|| format!("invalid `--version-code` value `{val}` (expected integer >= 1)"))?;
            i += 1;
        } else if arg == "--keystore" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--keystore`".to_string())?;
            opts.keystore = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--keystore=") {
            if val.is_empty() {
                return Err("`--keystore` cannot be empty".into());
            }
            opts.keystore = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--ks-pass" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--ks-pass`".to_string())?;
            opts.ks_pass = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--ks-pass=") {
            opts.ks_pass = Some(val.to_string());
            i += 1;
        } else if arg == "--ks-alias" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--ks-alias`".to_string())?;
            opts.ks_alias = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--ks-alias=") {
            if val.is_empty() {
                return Err("`--ks-alias` cannot be empty".into());
            }
            opts.ks_alias = Some(val.to_string());
            i += 1;
        } else if arg == "--icon" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--icon`".to_string())?;
            opts.icon = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--icon=") {
            if val.is_empty() {
                return Err("`--icon` cannot be empty".into());
            }
            opts.icon = Some(PathBuf::from(val));
            i += 1;
        } else if arg == "--spa" {
            opts.spa = Some(true);
            i += 1;
        } else if arg == "--no-spa" {
            opts.spa = Some(false);
            i += 1;
        } else if arg == "--title" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--title`".to_string())?;
            opts.title = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--title=") {
            opts.title = Some(val.to_string());
            i += 1;
        } else if arg == "--width" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--width`".to_string())?;
            opts.width = val
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| format!("invalid `--width` value `{val}`"))?;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--width=") {
            opts.width = val
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| format!("invalid `--width` value `{val}`"))?;
            i += 1;
        } else if arg == "--height" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--height`".to_string())?;
            opts.height = val
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| format!("invalid `--height` value `{val}`"))?;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--height=") {
            opts.height = val
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
                .ok_or_else(|| format!("invalid `--height` value `{val}`"))?;
            i += 1;
        } else if arg == "--config" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--config`".to_string())?;
            if val.is_empty() {
                return Err("`--config` cannot be empty".into());
            }
            opts.config = Some(PathBuf::from(val));
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--config=") {
            if val.is_empty() {
                return Err("`--config` cannot be empty".into());
            }
            opts.config = Some(PathBuf::from(val));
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
            opts.host_set = true;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--host=") {
            if val.is_empty() {
                return Err("`--host` cannot be empty".into());
            }
            opts.default_host = val.to_string();
            opts.host_set = true;
            i += 1;
        } else if arg == "--port" || arg == "-p" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for `{arg}`"))?;
            opts.default_port = val
                .parse::<u16>()
                .map_err(|_| format!("invalid `{arg}` value `{val}` (expected integer 0..=65535)"))?;
            opts.port_set = true;
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--port=") {
            opts.default_port = val
                .parse::<u16>()
                .map_err(|_| format!("invalid `--port` value `{val}` (expected integer 0..=65535)"))?;
            opts.port_set = true;
            i += 1;
        } else if arg == "--addr" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--addr`".to_string())?;
            val.parse::<std::net::SocketAddr>().map_err(|_| {
                format!("invalid `--addr` value `{val}` (expected `<HOST:PORT>`, e.g. `0.0.0.0:8080` or `[::1]:8080`)")
            })?;
            opts.addr = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--addr=") {
            val.parse::<std::net::SocketAddr>().map_err(|_| {
                format!("invalid `--addr` value `{val}` (expected `<HOST:PORT>`, e.g. `0.0.0.0:8080` or `[::1]:8080`)")
            })?;
            opts.addr = Some(val.to_string());
            i += 1;
        } else if arg.starts_with('-') {
            return Err(format!(
                "unknown flag `{arg}` for `cargo sverust pack` (supported: <input|preset.toml> <--server|--desktop|--android>, --config, --dir, --name, --out, --target, --no-build, --spa/--no-spa, --host, --port/-p, --addr, --title, --width, --height, --icon, --no-tray, --disable-gpu, --keep-external-links, --single-instance, --start-hidden, --always-on-top, --bg-color, --user-agent, --inject-js, --inject-css, --allow-media, --orientation, --pull-to-refresh, --no-adaptive-icon, --package, --version-name, --version-code, --fullscreen/--no-fullscreen, --cleartext, --keystore, --ks-pass, --ks-alias)"
            ));
        } else if !path_set {
            if skip_first_positional && !skipped_positional {
                skipped_positional = true;
            } else {
                opts.path = PathBuf::from(arg);
                path_set = true;
            }
            i += 1;
        } else {
            return Err(format!("unexpected extra argument `{arg}` for `cargo sverust pack`"));
        }
    }

    if let Some(ref raw_addr) = opts.addr {
        let sa = raw_addr
            .parse::<std::net::SocketAddr>()
            .map_err(|_| format!("invalid `--addr` value `{raw_addr}`"))?;
        opts.default_host = sa.ip().to_string();
        opts.default_port = sa.port();
    }

    Ok(opts)
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackPresetFile {
    input: Option<String>,
    mode: Option<String>,
    dir: Option<String>,
    name: Option<String>,
    out: Option<String>,
    target: Option<String>,
    no_build: Option<bool>,
    spa: Option<bool>,
    host: Option<String>,
    port: Option<u16>,
    addr: Option<String>,
    title: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    icon: Option<String>,
    no_tray: Option<bool>,
    disable_gpu: Option<bool>,
    keep_external_links: Option<bool>,
    single_instance: Option<bool>,
    start_hidden: Option<bool>,
    always_on_top: Option<bool>,
    bg_color: Option<String>,
    user_agent: Option<String>,
    pull_to_refresh: Option<bool>,
    no_adaptive_icon: Option<bool>,
    inject_js: Option<String>,
    inject_css: Option<String>,
    allow_media: Option<bool>,
    orientation: Option<String>,
    package: Option<String>,
    version_name: Option<String>,
    version_code: Option<u32>,
    fullscreen: Option<bool>,
    cleartext: Option<bool>,
    keystore: Option<String>,
    ks_pass: Option<String>,
    ks_alias: Option<String>,
}

fn resolve_preset_path(base_dir: &Path, raw: &str, field: &str) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err(format!("`{field}` in pack config cannot be empty"));
    }
    let p = PathBuf::from(raw);
    Ok(if p.is_absolute() { p } else { base_dir.join(p) })
}

fn load_pack_preset(config_path: &Path) -> Result<PackOptions, String> {
    let raw = std::fs::read_to_string(config_path)
        .map_err(|e| format!("failed to read pack config `{}`: {e}", config_path.display()))?;
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let preset: PackPresetFile = toml::from_str(trimmed)
        .map_err(|e| format!("failed to parse pack config `{}`: {e}", config_path.display()))?;
    let base_dir = config_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let mut opts = PackOptions::default();
    opts.config = Some(config_path.to_path_buf());
    opts.path = if let Some(ref input) = preset.input {
        if is_remote_url(input) {
            PathBuf::from(input)
        } else {
            resolve_preset_path(base_dir, input, "input")?
        }
    } else {
        base_dir.to_path_buf()
    };

    if let Some(ref mode) = preset.mode {
        match mode.trim().to_ascii_lowercase().as_str() {
            "server" => opts.server = true,
            "desktop" => opts.desktop = true,
            "android" => opts.android = true,
            _ => {
                return Err(format!(
                    "invalid `mode` value `{mode}` in `{}` (expected \"server\", \"desktop\", or \"android\")",
                    config_path.display()
                ));
            }
        }
    }
    if let Some(ref dir) = preset.dir {
        opts.dir = Some(resolve_preset_path(base_dir, dir, "dir")?);
    }
    if let Some(ref name) = preset.name {
        if name.trim().is_empty() {
            return Err("`name` in pack config cannot be empty".into());
        }
        opts.name = Some(name.clone());
    }
    if let Some(ref out) = preset.out {
        opts.out = Some(resolve_preset_path(base_dir, out, "out")?);
    }
    if let Some(ref target) = preset.target {
        if target.trim().is_empty() {
            return Err("`target` in pack config cannot be empty".into());
        }
        opts.target = Some(target.clone());
    }
    if let Some(v) = preset.no_build {
        opts.no_build = v;
    }
    if let Some(v) = preset.spa {
        opts.spa = Some(v);
    }
    if let Some(ref host) = preset.host {
        if host.trim().is_empty() {
            return Err("`host` in pack config cannot be empty".into());
        }
        opts.default_host = host.clone();
        opts.host_set = true;
    }
    if let Some(port) = preset.port {
        opts.default_port = port;
        opts.port_set = true;
    }
    if let Some(ref addr) = preset.addr {
        let sa = addr.parse::<std::net::SocketAddr>().map_err(|_| {
            format!(
                "invalid `addr` value `{addr}` in `{}` (expected `<HOST:PORT>`, e.g. `0.0.0.0:8080` or `[::1]:8080`)",
                config_path.display()
            )
        })?;
        opts.addr = Some(addr.clone());
        opts.default_host = sa.ip().to_string();
        opts.default_port = sa.port();
    }
    if let Some(title) = preset.title {
        opts.title = Some(title);
    }
    if let Some(w) = preset.width {
        if !w.is_finite() || w <= 0.0 {
            return Err(format!("invalid `width` value `{w}` in pack config"));
        }
        opts.width = w;
    }
    if let Some(h) = preset.height {
        if !h.is_finite() || h <= 0.0 {
            return Err(format!("invalid `height` value `{h}` in pack config"));
        }
        opts.height = h;
    }
    if let Some(ref icon) = preset.icon {
        opts.icon = Some(resolve_preset_path(base_dir, icon, "icon")?);
    }
    if let Some(v) = preset.no_tray {
        opts.no_tray = v;
    }
    if let Some(v) = preset.disable_gpu {
        opts.disable_gpu = v;
    }
    if let Some(v) = preset.keep_external_links {
        opts.keep_external_links = v;
    }
    if let Some(v) = preset.single_instance {
        opts.single_instance = v;
    }
    if let Some(v) = preset.start_hidden {
        opts.start_hidden = v;
    }
    if let Some(v) = preset.always_on_top {
        opts.always_on_top = v;
    }
    if let Some(ref bg) = preset.bg_color {
        opts.bg_color = Some(normalize_hex_color(bg)?);
    }
    if let Some(ref ua) = preset.user_agent {
        if ua.is_empty() {
            return Err("`user_agent` in pack config cannot be empty".into());
        }
        opts.user_agent = Some(ua.clone());
    }
    if let Some(v) = preset.pull_to_refresh {
        opts.pull_to_refresh = v;
    }
    if let Some(v) = preset.no_adaptive_icon {
        opts.no_adaptive_icon = v;
    }
    if let Some(ref js) = preset.inject_js {
        opts.inject_js = Some(resolve_preset_path(base_dir, js, "inject_js")?);
    }
    if let Some(ref css) = preset.inject_css {
        opts.inject_css = Some(resolve_preset_path(base_dir, css, "inject_css")?);
    }
    if let Some(v) = preset.allow_media {
        opts.allow_media = v;
    }
    if let Some(ref orientation) = preset.orientation {
        match orientation.as_str() {
            "portrait" | "landscape" | "sensor" => opts.orientation = Some(orientation.clone()),
            _ => {
                return Err(format!(
                    "invalid `orientation` value `{orientation}` in pack config (expected portrait, landscape, or sensor)"
                ));
            }
        }
    }
    if let Some(ref pkg) = preset.package {
        if pkg.trim().is_empty() {
            return Err("`package` in pack config cannot be empty".into());
        }
        opts.package_id = Some(pkg.clone());
    }
    if let Some(ref vn) = preset.version_name {
        if vn.trim().is_empty() {
            return Err("`version_name` in pack config cannot be empty".into());
        }
        opts.version_name = vn.clone();
    }
    if let Some(vc) = preset.version_code {
        if vc < 1 {
            return Err(format!("invalid `version_code` value `{vc}` in pack config (expected >= 1)"));
        }
        opts.version_code = vc;
    }
    if let Some(v) = preset.fullscreen {
        if opts.desktop {
            opts.desktop_fullscreen = v;
        } else if opts.android {
            opts.fullscreen = v;
        } else {
            opts.fullscreen = v;
            opts.desktop_fullscreen = v;
        }
    }
    if let Some(v) = preset.cleartext {
        opts.cleartext = v;
    }
    if let Some(ref ks) = preset.keystore {
        opts.keystore = Some(resolve_preset_path(base_dir, ks, "keystore")?);
    }
    if let Some(pass) = preset.ks_pass {
        opts.ks_pass = Some(pass);
    }
    if let Some(ref alias) = preset.ks_alias {
        if alias.trim().is_empty() {
            return Err("`ks_alias` in pack config cannot be empty".into());
        }
        opts.ks_alias = Some(alias.clone());
    }

    Ok(opts)
}

fn is_toml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
}

pub fn resolve_pack_options(cwd: &Path, args: &[String]) -> Result<PackOptions, String> {
    let cli_opts = parse_pack_args(args)?;
    let (config_path, used_positional_toml) = if let Some(ref explicit) = cli_opts.config {
        let p = if explicit.is_absolute() {
            explicit.clone()
        } else {
            cwd.join(explicit)
        };
        if !p.is_file() {
            return Err(format!("pack config `{}` does not exist", p.display()));
        }
        (Some(p), false)
    } else if !is_remote_url(&cli_opts.path.to_string_lossy()) {
        let resolved_input = if cli_opts.path.is_absolute() {
            cli_opts.path.clone()
        } else {
            cwd.join(&cli_opts.path)
        };
        if is_toml_path(&resolved_input) {
            if !resolved_input.is_file() {
                return Err(format!("pack config `{}` does not exist", resolved_input.display()));
            }
            (Some(resolved_input), true)
        } else if resolved_input.is_dir() && resolved_input.join("sverust-pack.toml").is_file() {
            (Some(resolved_input.join("sverust-pack.toml")), false)
        } else {
            (None, false)
        }
    } else {
        (None, false)
    };

    let Some(cfg_path) = config_path else {
        return Ok(cli_opts);
    };

    println!("[sverust] Using pack config: {}", cfg_path.display());
    let mut base = load_pack_preset(&cfg_path)?;

    // Allow CLI mode / host+port flags to cleanly replace preset values.
    if cli_opts.server || cli_opts.desktop || cli_opts.android {
        base.server = false;
        base.desktop = false;
        base.android = false;
    }
    if (cli_opts.host_set || cli_opts.port_set) && cli_opts.addr.is_none() {
        base.addr = None;
    }

    parse_pack_args_onto(base, args, used_positional_toml)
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

pub fn sanitize_output_stem(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            out.push(ch);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let clean = out.trim_matches(|c| c == '-' || c == '.');
    if clean.is_empty() {
        "sverust-app".to_string()
    } else {
        clean.to_string()
    }
}

pub fn render_wrapper_cargo_toml(bin_name: &str, with_icon: bool) -> String {
    let build_dep = if with_icon {
        "\n[target.'cfg(windows)'.build-dependencies]\nwinresource = \"0.1\"\n"
    } else {
        ""
    };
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
{build_dep}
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
    custom_icon: Option<&Path>,
) -> Result<(), String> {
    // Ensure sorted by url_path so binary_search_by_key works.
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.url_path.cmp(&b.url_path));

    let src_dir = crate_dir.join("src");
    std::fs::create_dir_all(&src_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", src_dir.display()))?;
    let with_icon = custom_icon.is_some();
    if let Some(icon_path) = custom_icon {
        icon::write_desktop_icon_assets(crate_dir, Some(icon_path))?;
        std::fs::write(crate_dir.join("build.rs"), render_desktop_build_rs())
            .map_err(|e| format!("failed to write wrapper build.rs: {e}"))?;
    } else {
        let old_build = crate_dir.join("build.rs");
        if old_build.is_file() {
            let _ = std::fs::remove_file(old_build);
        }
    }
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        render_wrapper_cargo_toml(bin_name, with_icon),
    )
    .map_err(|e| format!("failed to write wrapper Cargo.toml: {e}"))?;
    std::fs::write(
        src_dir.join("main.rs"),
        render_wrapper_main_rs(bin_name, &sorted, spa_fallback, default_host, default_port),
    )
    .map_err(|e| format!("failed to write wrapper src/main.rs: {e}"))?;
    Ok(())
}

pub fn collect_single_html(file_path: &Path) -> Result<Vec<PackedFile>, String> {
    let is_html = file_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
    if !is_html {
        return Err(format!(
            "`{}` is not an `.html`/`.htm` file (pass a folder or a single self-contained `.html` file)",
            file_path.display()
        ));
    }
    let bytes = std::fs::read(file_path)
        .map_err(|e| format!("failed to read `{}`: {e}", file_path.display()))?;
    let digest = Sha256::digest(&bytes);
    let mut hex = String::with_capacity(16);
    for b in &digest[..8] {
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(vec![PackedFile {
        url_path: "/index.html".to_string(),
        abs_path: to_clean_abs_string(file_path),
        content_type: "text/html; charset=utf-8",
        cache_control: "public, max-age=0, must-revalidate",
        etag: format!("\"{hex}\""),
        size: bytes.len() as u64,
    }])
}

fn is_remote_url(raw: &str) -> bool {
    raw.starts_with("http://") || raw.starts_with("https://")
}

fn name_from_url(raw: &str) -> Result<String, String> {
    let without_scheme = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .ok_or_else(|| format!("URL `{raw}` must start with `http://` or `https://`"))?;
    let authority = without_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return Err(format!("invalid URL `{raw}` (missing host)"));
    }
    Ok(sanitize_crate_name(host))
}

pub fn render_desktop_cargo_toml(bin_name: &str, with_tray: bool) -> String {
    let tray_dep = if with_tray {
        "tray-icon = \"0.29\"\n"
    } else {
        ""
    };
    format!(
        r#"[workspace]

[package]
name = {bin_name:?}
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
tao = "0.38"
wry = "0.58"
{tray_dep}
[target.'cfg(windows)'.dependencies]
webview2-com = "0.39"
windows-core = "0.62"

[target.'cfg(windows)'.build-dependencies]
winresource = "0.1"

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = true
"#
    )
}

fn render_desktop_build_rs() -> &'static str {
    r#"fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("failed to embed Windows icon resource");
    }
}
"#
}

pub fn render_desktop_main_rs(
    bin_name: &str,
    title: &str,
    files: &[PackedFile],
    remote_url: Option<&str>,
    spa_fallback: bool,
    width: f64,
    height: f64,
    with_tray: bool,
    disable_gpu: bool,
    open_external_links: bool,
    single_instance: bool,
    start_hidden: bool,
    desktop_fullscreen: bool,
    always_on_top: bool,
    bg_color: Option<(u8, u8, u8)>,
    user_agent: Option<&str>,
    has_inject_script: bool,
) -> String {
    let icon_sz = icon::RUNTIME_ICON_SIZE;
    let mut entries = String::new();
    for f in files {
        let _ = writeln!(
            entries,
            "    StaticAsset {{ path: {:?}, bytes: include_bytes!({:?}), content_type: {:?}, cache_control: {:?} }},",
            f.url_path, f.abs_path, f.content_type, f.cache_control
        );
    }

    let protocol_section = if remote_url.is_some() {
        String::new()
    } else {
        format!(
            r#"struct StaticAsset {{
    path: &'static str,
    bytes: &'static [u8],
    content_type: &'static str,
    cache_control: &'static str,
}}

const SPA_FALLBACK: bool = {spa_fallback};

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

fn has_file_extension(path: &str) -> bool {{
    path.rsplit('/').next().is_some_and(|seg| seg.contains('.'))
}}

fn asset_response(asset: &'static StaticAsset, status: StatusCode) -> Response<Cow<'static, [u8]>> {{
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, asset.content_type)
        .header(header::CACHE_CONTROL, asset.cache_control)
        .header("x-content-type-options", "nosniff")
        .body(Cow::Borrowed(asset.bytes))
        .unwrap()
}}

fn serve_local(raw_path: &str) -> Response<Cow<'static, [u8]>> {{
    let decoded = percent_decode(raw_path);
    let path = if decoded.is_empty() {{ "/" }} else {{ decoded.as_str() }};

    if let Some(asset) = find_exact(path) {{
        return asset_response(asset, StatusCode::OK);
    }}
    if path == "/" {{
        if let Some(asset) = find_exact("/index.html") {{
            return asset_response(asset, StatusCode::OK);
        }}
    }} else if path.ends_with('/') {{
        let candidate = format!("{{path}}index.html");
        if let Some(asset) = find_exact(&candidate) {{
            return asset_response(asset, StatusCode::OK);
        }}
    }} else {{
        let nested = format!("{{path}}/index.html");
        if let Some(asset) = find_exact(&nested) {{
            return asset_response(asset, StatusCode::OK);
        }}
        let html = format!("{{path}}.html");
        if let Some(asset) = find_exact(&html) {{
            return asset_response(asset, StatusCode::OK);
        }}
    }}
    if SPA_FALLBACK && !has_file_extension(path) {{
        if let Some(asset) = find_exact("/index.html") {{
            return asset_response(asset, StatusCode::OK);
        }}
    }}
    if let Some(asset) = find_exact("/404.html").or_else(|| find_exact("/404/index.html")) {{
        return asset_response(asset, StatusCode::NOT_FOUND);
    }}
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Borrowed(&b"Not Found"[..]))
        .unwrap()
}}

fn desktop_origin() -> &'static str {{
    if cfg!(any(target_os = "windows", target_os = "android")) {{
        "http://sverust.localhost"
    }} else {{
        "sverust://localhost"
    }}
}}
"#
        )
    };

    let imports = if remote_url.is_some() {
        String::new()
    } else {
        "use std::borrow::Cow;\nuse wry::http::{Response, StatusCode, header};\n".to_string()
    };

    let build_wv_body = if let Some(url) = remote_url {
        format!(
            r#"    let mut wv_builder = WebViewBuilder::new()
        .with_url({url:?});"#
        )
    } else {
        r#"    let start_url = format!("{}/", desktop_origin());
    let mut wv_builder = WebViewBuilder::new()
        .with_custom_protocol("sverust".to_string(), |_id, request| {
            serve_local(request.uri().path())
        })
        .with_url(&start_url);"#
            .to_string()
    };

    let allowed_host = match remote_url {
        Some(url) => {
            let rest = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))
                .unwrap_or(url);
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            if authority.starts_with('[') {
                authority
                    .split(']')
                    .next()
                    .unwrap_or("")
                    .trim_start_matches('[')
                    .to_string()
            } else {
                authority.split(':').next().unwrap_or("").to_string()
            }
        }
        None => "sverust.localhost".to_string(),
    };

    let bg_snippet = match bg_color {
        Some((r, g, b)) => format!("    wv_builder = wv_builder.with_background_color(({r}, {g}, {b}, 255));\n"),
        None => String::new(),
    };
    let ua_snippet = match user_agent {
        Some(ua) => format!("    wv_builder = wv_builder.with_user_agent({ua:?});\n"),
        None => String::new(),
    };
    let win_extra = format!(
        "{}{}{}",
        if start_hidden { "        wb = wb.with_visible(false);\n" } else { "" },
        if desktop_fullscreen { "        wb = wb.with_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));\n" } else { "" },
        if always_on_top { "        wb = wb.with_always_on_top(true);\n" } else { "" },
    );
    let inject_snippet = if has_inject_script {
        "    wv_builder = wv_builder.with_initialization_script(include_str!(\"../assets/sverust-inject.js\"));\n"
    } else {
        ""
    };

    let single_instance_guard = if single_instance {
        "    let _instance_lock = match acquire_single_instance(wv_proxy.clone()) {\n        Some(g) => g,\n        None => return Ok(()),\n    };\n"
    } else {
        ""
    };
    let single_instance_keep = if single_instance {
        "                let _ = &_instance_lock;\n"
    } else {
        ""
    };
    let init_visible = if start_hidden { "false" } else { "true" };
    let single_instance_fn = if single_instance {
        r#"struct SingleInstanceGuard {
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

fn acquire_single_instance(proxy: EventLoopProxy<UserEvent>) -> Option<SingleInstanceGuard> {
    let path = window_state_path()?.with_file_name("instance.lock");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .ok()?;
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
        return None;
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
                        if proxy.send_event(UserEvent::Show).is_err() {
                            break;
                        }
                    }
                    let _ = CloseHandle(h);
                });
        }
        Some(SingleInstanceGuard { _lock: file })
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
                            if proxy.send_event(UserEvent::Show).is_err() {
                                break;
                            }
                        }
                    });
                Some(sock_path)
            }
            Err(_) => None,
        };
        Some(SingleInstanceGuard {
            _lock: file,
            sock_path: bound,
        })
    }

    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = proxy;
        Some(SingleInstanceGuard { _lock: file })
    }
}
"#
    } else {
        ""
    };

    let nav_snippet = if open_external_links {
        format!(
            r#"    wv_builder = wv_builder
        .with_new_window_req_handler(|url, _features| {{
            open_external_url(&url);
            wry::NewWindowResponse::Deny
        }})
        .with_navigation_handler(|url| {{
            if is_allowed_in_app(&url, {allowed_host:?}) {{
                true
            }} else {{
                open_external_url(&url);
                false
            }}
        }});"#
        )
    } else {
        String::new()
    };

    let shared_helpers = format!(
        r#"const APP_ID: &str = {bin_name:?};
const DEFAULT_DISABLE_GPU: bool = {disable_gpu};
#[cfg(target_os = "windows")]
const PROCESS_FAILED_BROWSER_EXITED: i32 = 0;
#[cfg(target_os = "windows")]
const PROCESS_FAILED_GPU_EXITED: i32 = 6;

#[derive(Clone, Copy)]
struct WindowState {{
    width: f64,
    height: f64,
    x: Option<i32>,
    y: Option<i32>,
    maximized: bool,
}}

fn window_state_path() -> Option<std::path::PathBuf> {{
    let base = if cfg!(windows) {{
        std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
    }} else {{
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    }}?;
    Some(base.join("sverust-desktop").join(APP_ID).join("window-state.json"))
}}

{single_instance_fn}
fn load_window_state() -> Option<WindowState> {{
    let path = window_state_path()?;
    let raw = std::fs::read_to_string(path).ok()?;
    let mut width = None;
    let mut height = None;
    let mut x = None;
    let mut y = None;
    let mut maximized = false;
    for part in raw.trim().trim_matches(|c| c == '{{' || c == '}}').split(',') {{
        let mut kv = part.splitn(2, ':');
        let k = kv.next()?.trim().trim_matches('"');
        let v = kv.next()?.trim();
        match k {{
            "width" => width = v.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 200.0 && *n <= 10000.0),
            "height" => height = v.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 150.0 && *n <= 10000.0),
            "x" => x = v.parse::<i32>().ok().filter(|n| *n >= -10000 && *n <= 10000),
            "y" => y = v.parse::<i32>().ok().filter(|n| *n >= -10000 && *n <= 10000),
            "maximized" => maximized = v == "true",
            _ => {{}}
        }}
    }}
    Some(WindowState {{
        width: width?,
        height: height?,
        x,
        y,
        maximized,
    }})
}}

fn save_window_state(window: &Window) {{
    if window.is_minimized() {{
        return;
    }}
    let Some(path) = window_state_path() else {{ return; }};
    if let Some(parent) = path.parent() {{
        let _ = std::fs::create_dir_all(parent);
    }}
    let max = window.is_maximized();
    if max {{
        let prev = load_window_state();
        let (w, h, px, py) = match prev {{
            Some(s) => (s.width, s.height, s.x, s.y),
            None => (WINDOW_WIDTH, WINDOW_HEIGHT, None, None),
        }};
        let json = match (px, py) {{
            (Some(x), Some(y)) => format!(
                "{{{{\"width\":{{:.0}},\"height\":{{:.0}},\"x\":{{}},\"y\":{{}},\"maximized\":true}}}}",
                w, h, x, y
            ),
            _ => format!("{{{{\"width\":{{:.0}},\"height\":{{:.0}},\"maximized\":true}}}}", w, h),
        }};
        let _ = std::fs::write(path, json);
        return;
    }}
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<f64>(scale);
    if size.width < 200.0 || size.height < 150.0 {{
        return;
    }}
    let pos = window.outer_position().ok();
    let json = match pos {{
        Some(p) => format!(
            "{{{{\"width\":{{:.0}},\"height\":{{:.0}},\"x\":{{}},\"y\":{{}},\"maximized\":false}}}}",
            size.width, size.height, p.x, p.y
        ),
        None => format!("{{{{\"width\":{{:.0}},\"height\":{{:.0}},\"maximized\":false}}}}", size.width, size.height),
    }};
    let _ = std::fs::write(path, json);
}}

fn extract_url_host(url: &str) -> Option<&str> {{
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.starts_with('[') {{
        authority.split(']').next().map(|s| s.trim_start_matches('['))
    }} else {{
        authority.split(':').next()
    }}
}}

#[allow(dead_code)]
fn is_allowed_in_app(url: &str, allowed_host: &str) -> bool {{
    if url.starts_with("about:") || url.starts_with("data:") || url.starts_with("blob:") || url.starts_with("sverust://") {{
        return true;
    }}
    if let Some(host) = extract_url_host(url) {{
        return host.eq_ignore_ascii_case(allowed_host)
            || (allowed_host == "sverust.localhost" && host.eq_ignore_ascii_case("localhost"));
    }}
    false
}}

#[allow(dead_code)]
fn open_external_url(url: &str) {{
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")) {{
        return;
    }}
    #[cfg(target_os = "windows")]
    {{
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }}
    #[cfg(target_os = "macos")]
    {{
        let _ = std::process::Command::new("open").arg(url).spawn();
    }}
    #[cfg(all(unix, not(target_os = "macos")))]
    {{
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }}
}}

fn should_disable_gpu(default_disable: bool) -> bool {{
    let mut disable = default_disable;
    for arg in std::env::args().skip(1) {{
        if arg == "--disable-gpu" {{
            disable = true;
        }} else if arg == "--enable-gpu" {{
            disable = false;
        }}
    }}
    disable
}}

struct CrashRecovery {{
    window_start: std::time::Instant,
    attempts: u8,
}}

impl CrashRecovery {{
    fn new() -> Self {{
        Self {{
            window_start: std::time::Instant::now(),
            attempts: 0,
        }}
    }}

    fn allow_retry(&mut self) -> bool {{
        if self.window_start.elapsed() > std::time::Duration::from_secs(30) {{
            self.window_start = std::time::Instant::now();
            self.attempts = 0;
        }}
        if self.attempts < 3 {{
            self.attempts += 1;
            true
        }} else {{
            false
        }}
    }}
}}

#[cfg(target_os = "windows")]
fn attach_process_failed_handler(webview: &WebView, proxy: EventLoopProxy<UserEvent>) {{
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
    use webview2_com::ProcessFailedEventHandler;
    use wry::WebViewExtWindows;

    unsafe {{
        if let Ok(core) = webview.controller().CoreWebView2() {{
            let mut token = 0i64;
            let handler = ProcessFailedEventHandler::create(Box::new(move |_sender, args| {{
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
                if let Some(a) = args {{
                    let _ = a.ProcessFailedKind(&mut kind);
                }}
                let _ = proxy.send_event(UserEvent::ProcessFailed(kind.0));
                Ok(())
            }}));
            let _ = core.add_ProcessFailed(&handler, &mut token);
        }}
    }}
}}

#[cfg(not(target_os = "windows"))]
fn attach_process_failed_handler(_webview: &WebView, _proxy: EventLoopProxy<UserEvent>) {{}}

#[cfg(target_os = "windows")]
fn set_memory_level(webview: &WebView, low: bool) {{
    use webview2_com::Microsoft::Web::WebView2::Win32::{{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    }};
    use windows_core::Interface;
    use wry::WebViewExtWindows;

    unsafe {{
        if let Ok(core) = webview.controller().CoreWebView2() {{
            if let Ok(v19) = core.cast::<ICoreWebView2_19>() {{
                let level = if low {{
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                }} else {{
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                }};
                let _ = v19.SetMemoryUsageTargetLevel(level);
            }}
        }}
    }}
}}

#[cfg(not(target_os = "windows"))]
fn set_memory_level(_webview: &WebView, _low: bool) {{}}

fn build_webview(
    window: &Window,
    disable_gpu: bool,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView, Box<dyn std::error::Error>> {{
{build_wv_body}
    #[cfg(target_os = "windows")]
    if disable_gpu {{
        use wry::WebViewBuilderExtWindows;
        let mut args = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-gpu".to_string();
        if let Ok(extra) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {{
            let trimmed = extra.trim();
            if !trimmed.is_empty() {{
                args.push(' ');
                args.push_str(trimmed);
            }}
        }}
        wv_builder = wv_builder.with_additional_browser_args(args);
    }}
{bg_snippet}{ua_snippet}{inject_snippet}{nav_snippet}
    wv_builder = wv_builder.with_download_started_handler(|_url, dest| {{
        if let Some(dir) = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        {{
            let _ = std::fs::create_dir_all(&dir);
            let name = dest
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_else(|| std::ffi::OsString::from("download"));
            *dest = dir.join(name);
        }}
        true
    }});
    let wv = wv_builder.build(window)?;
    attach_process_failed_handler(&wv, proxy);
    Ok(wv)
}}
"#
    );

    if with_tray {
        format!(
            r#"// @generated by cargo-sverust pack --desktop
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

{imports}use tao::dpi::LogicalSize;
use tao::event::{{Event, WindowEvent}};
use tao::event_loop::{{ControlFlow, EventLoopBuilder, EventLoopProxy}};
use tao::window::{{Icon as WindowIcon, Window, WindowBuilder}};
use tray_icon::menu::{{Menu, MenuEvent, MenuItem}};
use tray_icon::{{Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}};
use wry::{{WebView, WebViewBuilder}};

const WINDOW_TITLE: &str = {title:?};
const WINDOW_WIDTH: f64 = {width:?};
const WINDOW_HEIGHT: f64 = {height:?};
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon.rgba");
const ICON_SIZE: u32 = {icon_sz};

#[derive(Debug)]
enum UserEvent {{
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    #[allow(dead_code)]
    Show,
    #[allow(dead_code)]
    ProcessFailed(i32),
}}

{protocol_section}
{shared_helpers}
fn main() -> Result<(), Box<dyn std::error::Error>> {{
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let wv_proxy = event_loop.create_proxy();
{single_instance_guard}

    let tray_proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {{
        let _ = tray_proxy.send_event(UserEvent::Tray(event));
    }}));
    let menu_proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {{
        let _ = menu_proxy.send_event(UserEvent::Menu(event));
    }})));

    let saved = load_window_state();
    let init_w = saved.map(|s| s.width).unwrap_or(WINDOW_WIDTH);
    let init_h = saved.map(|s| s.height).unwrap_or(WINDOW_HEIGHT);
    let win_icon = WindowIcon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?;
    let mut wb = WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(init_w, init_h))
        .with_window_icon(Some(win_icon));
    if let Some(s) = saved {{
        if let (Some(x), Some(y)) = (s.x, s.y) {{
            wb = wb.with_position(tao::dpi::PhysicalPosition::new(x, y));
        }}
        if s.maximized {{
            wb = wb.with_maximized(true);
        }}
    }}
{win_extra}
    let window = wb.build(&event_loop)?;

    let tray_menu = Menu::new();
    let toggle_item = MenuItem::new("Show / Hide", true, None);
    let quit_item = MenuItem::new("Quit", true, None);
    tray_menu.append(&toggle_item)?;
    tray_menu.append(&quit_item)?;
    let tray_icon_img = TrayIconImg::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?;
    let _tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip(WINDOW_TITLE)
        .with_icon(tray_icon_img)
        .build()?;

    let mut disable_gpu = should_disable_gpu(DEFAULT_DISABLE_GPU);
    let mut webview = Some(build_webview(&window, disable_gpu, wv_proxy.clone())?);
    let mut recovery = CrashRecovery::new();
    let mut visible = {init_visible};
    let mut last_minimized = window.is_minimized();

    event_loop.run(move |event, _, control_flow| {{
        *control_flow = ControlFlow::Wait;
        match event {{
            Event::WindowEvent {{
                event: WindowEvent::CloseRequested,
                ..
            }} => {{
                save_window_state(&window);
                *control_flow = ControlFlow::Exit;
            }}
            Event::WindowEvent {{
                event: WindowEvent::Resized(_),
                ..
            }} => {{
                let is_min = window.is_minimized();
                if is_min != last_minimized {{
                    last_minimized = is_min;
                    if let Some(wv) = webview.as_ref() {{
                        set_memory_level(wv, !visible || is_min);
                    }}
                }}
            }}
            Event::UserEvent(UserEvent::Show) => {{
                visible = true;
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
                if let Some(wv) = webview.as_ref() {{
                    set_memory_level(wv, false);
                }}
            }}
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {{
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }})) => {{
                visible = !visible;
                window.set_visible(visible);
                if visible {{
                    window.set_minimized(false);
                    window.set_focus();
                }}
                if let Some(wv) = webview.as_ref() {{
                    set_memory_level(wv, !visible || window.is_minimized());
                }}
            }}
            Event::UserEvent(UserEvent::Menu(menu_event)) => {{
                if menu_event.id == quit_item.id() {{
                    save_window_state(&window);
                    *control_flow = ControlFlow::Exit;
                }} else if menu_event.id == toggle_item.id() {{
                    visible = !visible;
                    window.set_visible(visible);
                    if visible {{
                        window.set_minimized(false);
                        window.set_focus();
                    }}
                    if let Some(wv) = webview.as_ref() {{
                        set_memory_level(wv, !visible || window.is_minimized());
                    }}
                }}
            }}
            #[cfg(target_os = "windows")]
            Event::UserEvent(UserEvent::ProcessFailed(kind)) => {{
                if !recovery.allow_retry() {{
                    return;
                }}
                if kind == PROCESS_FAILED_GPU_EXITED {{
                    disable_gpu = true;
                }}
                let must_recreate =
                    kind == PROCESS_FAILED_BROWSER_EXITED || kind == PROCESS_FAILED_GPU_EXITED;
                let reloaded = if must_recreate {{
                    false
                }} else if let Some(wv) = webview.as_ref() {{
                    use wry::WebViewExtWindows;
                    unsafe {{ wv.controller().CoreWebView2().and_then(|c| c.Reload()).is_ok() }}
                }} else {{
                    false
                }};
                if !reloaded {{
                    webview = None;
                    if let Ok(wv) = build_webview(&window, disable_gpu, wv_proxy.clone()) {{
                        if !visible || window.is_minimized() {{
                            set_memory_level(&wv, true);
                        }}
                        webview = Some(wv);
                    }}
                }}
            }}
            #[cfg(not(target_os = "windows"))]
            Event::UserEvent(UserEvent::ProcessFailed(_)) => {{
                let _ = (&mut recovery, &mut disable_gpu);
            }}
            _ => {{
                let _ = (&window, &webview, &_tray_icon);
{single_instance_keep}            }}
        }}
    }});
}}
"#
        )
    } else {
        format!(
            r#"// @generated by cargo-sverust pack --desktop --no-tray
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

{imports}use tao::dpi::LogicalSize;
use tao::event::{{Event, WindowEvent}};
use tao::event_loop::{{ControlFlow, EventLoopBuilder, EventLoopProxy}};
use tao::window::{{Icon as WindowIcon, Window, WindowBuilder}};
use wry::{{WebView, WebViewBuilder}};

const WINDOW_TITLE: &str = {title:?};
const WINDOW_WIDTH: f64 = {width:?};
const WINDOW_HEIGHT: f64 = {height:?};
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon.rgba");
const ICON_SIZE: u32 = {icon_sz};

#[derive(Debug)]
enum UserEvent {{
    #[allow(dead_code)]
    Show,
    #[allow(dead_code)]
    ProcessFailed(i32),
}}

{protocol_section}
{shared_helpers}
fn main() -> Result<(), Box<dyn std::error::Error>> {{
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let wv_proxy = event_loop.create_proxy();
{single_instance_guard}
    let saved = load_window_state();
    let init_w = saved.map(|s| s.width).unwrap_or(WINDOW_WIDTH);
    let init_h = saved.map(|s| s.height).unwrap_or(WINDOW_HEIGHT);
    let win_icon = WindowIcon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?;
    let mut wb = WindowBuilder::new()
        .with_title(WINDOW_TITLE)
        .with_inner_size(LogicalSize::new(init_w, init_h))
        .with_window_icon(Some(win_icon));
    if let Some(s) = saved {{
        if let (Some(x), Some(y)) = (s.x, s.y) {{
            wb = wb.with_position(tao::dpi::PhysicalPosition::new(x, y));
        }}
        if s.maximized {{
            wb = wb.with_maximized(true);
        }}
    }}
{win_extra}
    let window = wb.build(&event_loop)?;

    let mut disable_gpu = should_disable_gpu(DEFAULT_DISABLE_GPU);
    let mut webview = Some(build_webview(&window, disable_gpu, wv_proxy.clone())?);
    let mut recovery = CrashRecovery::new();
    let mut last_minimized = window.is_minimized();

    event_loop.run(move |event, _, control_flow| {{
        *control_flow = ControlFlow::Wait;
        match event {{
            Event::WindowEvent {{
                event: WindowEvent::CloseRequested,
                ..
            }} => {{
                save_window_state(&window);
                *control_flow = ControlFlow::Exit;
            }}
            Event::WindowEvent {{
                event: WindowEvent::Resized(_),
                ..
            }} => {{
                let is_min = window.is_minimized();
                if is_min != last_minimized {{
                    last_minimized = is_min;
                    if let Some(wv) = webview.as_ref() {{
                        set_memory_level(wv, is_min);
                    }}
                }}
            }}
            Event::UserEvent(UserEvent::Show) => {{
                window.set_visible(true);
                window.set_minimized(false);
                window.set_focus();
                if let Some(wv) = webview.as_ref() {{
                    set_memory_level(wv, false);
                }}
            }}
            #[cfg(target_os = "windows")]
            Event::UserEvent(UserEvent::ProcessFailed(kind)) => {{
                if !recovery.allow_retry() {{
                    return;
                }}
                if kind == PROCESS_FAILED_GPU_EXITED {{
                    disable_gpu = true;
                }}
                let must_recreate =
                    kind == PROCESS_FAILED_BROWSER_EXITED || kind == PROCESS_FAILED_GPU_EXITED;
                let reloaded = if must_recreate {{
                    false
                }} else if let Some(wv) = webview.as_ref() {{
                    use wry::WebViewExtWindows;
                    unsafe {{ wv.controller().CoreWebView2().and_then(|c| c.Reload()).is_ok() }}
                }} else {{
                    false
                }};
                if !reloaded {{
                    webview = None;
                    if let Ok(wv) = build_webview(&window, disable_gpu, wv_proxy.clone()) {{
                        if window.is_minimized() {{
                            set_memory_level(&wv, true);
                        }}
                        webview = Some(wv);
                    }}
                }}
            }}
            #[cfg(not(target_os = "windows"))]
            Event::UserEvent(UserEvent::ProcessFailed(_)) => {{
                let _ = (&mut recovery, &mut disable_gpu);
            }}
            _ => {{
                let _ = (&window, &webview);
{single_instance_keep}            }}
        }}
    }});
}}
"#
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub fn write_desktop_wrapper_crate(
    crate_dir: &Path,
    bin_name: &str,
    title: &str,
    files: &[PackedFile],
    remote_url: Option<&str>,
    spa_fallback: bool,
    width: f64,
    height: f64,
    custom_icon: Option<&Path>,
    with_tray: bool,
    disable_gpu: bool,
    open_external_links: bool,
    single_instance: bool,
    start_hidden: bool,
    desktop_fullscreen: bool,
    always_on_top: bool,
    bg_color: Option<(u8, u8, u8)>,
    user_agent: Option<&str>,
    inject_script: Option<&str>,
) -> Result<(), String> {
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.url_path.cmp(&b.url_path));

    let src_dir = crate_dir.join("src");
    std::fs::create_dir_all(&src_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", src_dir.display()))?;
    icon::write_desktop_icon_assets(crate_dir, custom_icon)?;
    if let Some(script) = inject_script {
        let assets_dir = crate_dir.join("assets");
        std::fs::create_dir_all(&assets_dir)
            .map_err(|e| format!("failed to create `{}`: {e}", assets_dir.display()))?;
        std::fs::write(assets_dir.join("sverust-inject.js"), script)
            .map_err(|e| format!("failed to write desktop assets/sverust-inject.js: {e}"))?;
    }
    std::fs::write(crate_dir.join("build.rs"), render_desktop_build_rs())
        .map_err(|e| format!("failed to write desktop wrapper build.rs: {e}"))?;
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        render_desktop_cargo_toml(bin_name, with_tray),
    )
    .map_err(|e| format!("failed to write desktop wrapper Cargo.toml: {e}"))?;
    std::fs::write(
        src_dir.join("main.rs"),
        render_desktop_main_rs(
            bin_name,
            title,
            &sorted,
            remote_url,
            spa_fallback,
            width,
            height,
            with_tray,
            disable_gpu,
            open_external_links,
            single_instance,
            start_hidden,
            desktop_fullscreen,
            always_on_top,
            bg_color,
            user_agent,
            inject_script.is_some(),
        ),
    )
    .map_err(|e| format!("failed to write desktop wrapper src/main.rs: {e}"))?;
    Ok(())
}

fn build_injection_script(inject_css: Option<&str>, inject_js: Option<&str>) -> Result<Option<String>, String> {
    if inject_css.is_none() && inject_js.is_none() {
        return Ok(None);
    }
    let mut out = String::new();
    if let Some(css) = inject_css {
        let css_json = serde_json::to_string(css)
            .map_err(|e| format!("failed to escape CSS for injection: {e}"))?;
        let _ = writeln!(
            out,
            "(function(){{var c={css_json};function a(){{var r=document.head||document.documentElement;if(!r)return;var s=document.getElementById('sverust-inject-css')||document.createElement('style');s.id='sverust-inject-css';s.textContent=c;r.appendChild(s);}}if(document.head)a();else document.addEventListener('DOMContentLoaded',a,{{once:true}});}})();"
        );
    }
    if let Some(js) = inject_js {
        out.push_str(js);
        if !js.ends_with('\n') {
            out.push('\n');
        }
    }
    Ok(Some(out))
}

fn normalize_hex_color(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(format!("#{}", trimmed.to_ascii_uppercase()))
    } else {
        Err(format!(
            "invalid `--bg-color` value `{raw}` (expected `#RRGGBB`, e.g. `#0e1015`)"
        ))
    }
}

fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(255);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(255);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(255);
    (r, g, b)
}

fn read_optional_utf8(cwd: &Path, path: Option<&Path>, flag: &str) -> Result<Option<String>, String> {
    let Some(p) = path else { return Ok(None); };
    let resolved = if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) };
    if !resolved.is_file() {
        return Err(format!("{flag} file `{}` does not exist", resolved.display()));
    }
    let raw = std::fs::read_to_string(&resolved)
        .map_err(|e| format!("failed to read {flag} file `{}`: {e}", resolved.display()))?;
    Ok(Some(raw.trim_start_matches('\u{feff}').to_string()))
}

fn validate_pack_mode(opts: &PackOptions, is_url: bool) -> Result<(), String> {
    let mode_count =
        usize::from(opts.server) + usize::from(opts.desktop) + usize::from(opts.android);
    if mode_count == 0 {
        return Err(
            "choose one pack mode: `--server`, `--desktop`, or `--android` (e.g. `cargo sverust pack my-app --server`). Run `cargo sverust pack --help` for details."
                .into(),
        );
    }
    if mode_count > 1 {
        return Err(
            "choose exactly one pack mode (`--server`, `--desktop`, or `--android`), not multiple"
                .into(),
        );
    }
    if opts.android && opts.target.is_some() {
        return Err(
            "`--target` does not apply to `--android` (Android APKs are universal bytecode). Remove `--target`."
                .into(),
        );
    }
    if !opts.server && (opts.host_set || opts.port_set || opts.addr.is_some()) {
        let mode_flag = if opts.desktop { "--desktop" } else { "--android" };
        return Err(format!(
            "`--host`, `--port`/`-p`, and `--addr` apply only to `--server`, not `{mode_flag}`"
        ));
    }
    if opts.server && (opts.inject_js.is_some() || opts.inject_css.is_some()) {
        return Err("`--inject-js` and `--inject-css` require `--desktop` or `--android`".into());
    }
    if opts.desktop && opts.start_hidden && opts.no_tray {
        return Err("`--start-hidden` requires the system tray (remove `--no-tray`)".into());
    }
    if opts.android && opts.start_hidden {
        return Err("`--start-hidden` applies only to `--desktop`".into());
    }
    if opts.desktop
        && let Some(target_triple) = opts.target.as_deref()
        && target_triple.contains("musl")
    {
        return Err(format!(
            "`--desktop` cannot cross-compile to `{target_triple}` (desktop OS WebViews require native GUI libraries such as WebView2 on Windows, WebKitGTK on Linux, or WKWebView on macOS)"
        ));
    }
    if is_url && opts.server {
        return Err(
            "packing a remote `http://` or `https://` website requires `--desktop` or `--android`, not `--server`"
                .into(),
        );
    }
    Ok(())
}

fn target_os_from_triple(triple: &str) -> Option<&'static str> {
    if triple.contains("windows") {
        Some("windows")
    } else if triple.contains("linux") {
        Some("linux")
    } else if triple.contains("apple-darwin") {
        Some("macos")
    } else {
        None
    }
}

fn host_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        std::env::consts::OS
    }
}

fn desktop_cross_os_warning(target_triple: &str, host: &str, with_tray: bool) -> Option<String> {
    if target_triple.contains("musl") {
        return None;
    }
    let target_os = target_os_from_triple(target_triple)?;
    if target_os == host {
        return None;
    }
    let deps = match target_os {
        "linux" if with_tray => {
            "GTK 3, WebKitGTK 4.1, and AppIndicator dev libraries/sysroot (Debian/Ubuntu: libgtk-3-dev, libwebkit2gtk-4.1-dev, libayatana-appindicator3-dev; Arch: gtk3, webkit2gtk-4.1, libayatana-appindicator) plus a Linux cross-linker/pkg-config setup"
        }
        "linux" => {
            "GTK 3 and WebKitGTK 4.1 dev libraries/sysroot (Debian/Ubuntu: libgtk-3-dev, libwebkit2gtk-4.1-dev; Arch: gtk3, webkit2gtk-4.1) plus a Linux cross-linker/pkg-config setup"
        }
        "windows" => {
            "MSVC Build Tools / Windows SDK (e.g. xwin + clang/lld) and WebView2 targeting libraries"
        }
        "macos" => {
            "macOS SDK / Xcode Command Line Tools (WKWebView) and an Apple-target linker toolchain"
        }
        _ => return None,
    };
    Some(format!(
        "[sverust] WARNING: cross-compiling `--desktop` from `{host}` to `{target_triple}` ({target_os}) requires: {deps}.\n          If this machine does not have those target dependencies configured, the build will fail with a compiler/linker error.\n          (Tip: building natively on {target_os} or in GitHub Actions is usually easiest.)"
    ))
}

fn confirm_cross_os_desktop(target_triple: &str, with_tray: bool) -> Result<(), String> {
    use std::io::{IsTerminal, Write};

    let Some(warning) = desktop_cross_os_warning(target_triple, host_os(), with_tray) else {
        return Ok(());
    };
    eprintln!("{warning}");
    if !std::io::stdin().is_terminal() {
        return Err(
            "cross-OS `--desktop` pack requires interactive confirmation (`[y/N]`). Re-run interactively if this machine has the required target dependencies, or build natively per OS / in CI."
                .into(),
        );
    }
    eprint!("[sverust] Continue anyway? [y/N]: ");
    let _ = std::io::stderr().flush();
    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .map_err(|e| format!("failed to read confirmation input: {e}"))?;
    if matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("aborted cross-OS `--desktop` pack.".into())
    }
}

pub fn cmd_pack(cwd: &Path, opts: &PackOptions) -> Result<(), String> {
    let raw_target = opts.path.to_string_lossy().into_owned();
    let is_url = is_remote_url(&raw_target);

    validate_pack_mode(opts, is_url)?;
    if opts.desktop
        && let Some(target_triple) = opts.target.as_deref()
    {
        confirm_cross_os_desktop(target_triple, !opts.no_tray)?;
    }

    let (files, remote_url, source_label, spa_fallback, bin_name) = if is_url {
        if opts.dir.is_some() {
            return Err("`--dir` cannot be used when packing a remote URL".into());
        }
        let derived = name_from_url(&raw_target)?;
        let name = opts
            .name
            .as_deref()
            .map(sanitize_crate_name)
            .unwrap_or(derived);
        (Vec::new(), Some(raw_target.clone()), raw_target, false, name)
    } else {
        let input_path = if opts.path.is_absolute() {
            opts.path.clone()
        } else {
            cwd.join(&opts.path)
        };
        if !input_path.exists() {
            return Err(format!("path `{}` does not exist", input_path.display()));
        }

        if input_path.is_file() {
            if opts.dir.is_some() {
                return Err("`--dir` cannot be used when packing a single `.html` file directly".into());
            }
            println!(
                "[sverust] Single-file mode: embedding ONLY `{}` at `/` (must be self-contained; pass a folder if it references local files or redirects).",
                input_path.display()
            );
            let files = collect_single_html(&input_path)?;
            let stem = input_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("packed-app");
            let name = opts
                .name
                .as_deref()
                .map(sanitize_crate_name)
                .unwrap_or_else(|| sanitize_crate_name(stem));
            (files, None, input_path.display().to_string(), opts.spa.unwrap_or(false), name)
        } else {
            let project_dir = input_path;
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
            let spa_fallback = infer_spa_mode(&files, opts.spa);
            let bin_name = resolve_bin_name(&project_dir, pkg_json.as_ref(), opts.name.as_deref());
            (files, None, static_dir.display().to_string(), spa_fallback, bin_name)
        }
    };

    let custom_icon_resolved = if let Some(ref p) = opts.icon {
        let resolved = if p.is_absolute() { p.clone() } else { cwd.join(p) };
        if !resolved.is_file() {
            return Err(format!("icon file `{}` does not exist", resolved.display()));
        }
        Some(resolved)
    } else {
        None
    };

    let inject_css_raw = read_optional_utf8(cwd, opts.inject_css.as_deref(), "--inject-css")?;
    let inject_js_raw = read_optional_utf8(cwd, opts.inject_js.as_deref(), "--inject-js")?;
    let inject_script = build_injection_script(inject_css_raw.as_deref(), inject_js_raw.as_deref())?;

    if opts.android {
        let title = opts.title.as_deref().unwrap_or(&bin_name);
        let package_id = opts
            .package_id
            .clone()
            .unwrap_or_else(|| android::default_package_id(&bin_name));
        let cleartext = opts.cleartext
            || remote_url
                .as_deref()
                .is_some_and(|u| u.starts_with("http://"));
        let out_dir = opts.out.as_deref().map(|d| {
            if d.is_absolute() {
                d.to_path_buf()
            } else {
                cwd.join(d)
            }
        });
        println!(
            "[sverust] Packing Android APK `{bin_name}` (package=`{package_id}`, fullscreen={}, cleartext={cleartext})",
            opts.fullscreen
        );
        let apk_cfg = android::AndroidPackConfig {
            bin_name: &bin_name,
            title,
            package_id: &package_id,
            version_name: &opts.version_name,
            version_code: opts.version_code,
            files: &files,
            remote_url: remote_url.as_deref(),
            spa_fallback,
            fullscreen: opts.fullscreen,
            cleartext,
            open_external_links: !opts.keep_external_links,
            allow_media: opts.allow_media,
            orientation: opts.orientation.as_deref(),
            bg_color: opts.bg_color.as_deref(),
            user_agent: opts.user_agent.as_deref(),
            pull_to_refresh: opts.pull_to_refresh,
            inject_script: inject_script.as_deref(),
            custom_icon: custom_icon_resolved.as_deref(),
            adaptive_icon: !opts.no_adaptive_icon,
            keystore: opts.keystore.as_deref(),
            ks_pass: opts.ks_pass.as_deref(),
            ks_alias: opts.ks_alias.as_deref(),
        };
        let final_apk = android::build_apk(&apk_cfg, out_dir.as_deref())?;
        let final_apk = if let (Some(dir), Some(raw_name)) = (out_dir.as_deref(), opts.name.as_deref()) {
            let desired = dir.join(format!("{}.apk", sanitize_output_stem(raw_name)));
            if desired != final_apk {
                let _ = std::fs::rename(&final_apk, &desired);
                desired
            } else {
                final_apk
            }
        } else {
            final_apk
        };
        println!("[sverust] Pack complete for `{bin_name}` (zero-Gradle Android APK, no modifications made to source).");
        crate::print_final_binary(&final_apk);
        return Ok(());
    }

    let total_bytes: u64 = files.iter().map(|f| f.size).sum();
    let mode_label = if opts.desktop {
        if remote_url.is_some() {
            "desktop website wrapper"
        } else {
            "desktop (no network port)"
        }
    } else {
        "zero-JS HTTP server"
    };

    if remote_url.is_some() {
        println!("[sverust] Packing website `{source_label}` (mode={mode_label}, name=`{bin_name}`)");
    } else {
        println!(
            "[sverust] Packing {} file(s) ({:.1} KB raw) from `{source_label}` (mode={mode_label}, spa={spa_fallback}, name=`{bin_name}`)",
            files.len(),
            (total_bytes as f64) / 1024.0,
        );
    }

    let crate_dir_name = if opts.desktop {
        format!("{bin_name}-desktop")
    } else {
        bin_name.clone()
    };
    let crate_dir = std::env::temp_dir().join("sverust-pack").join(&crate_dir_name);
    if opts.desktop {
        let title = opts.title.as_deref().unwrap_or(&bin_name);
        let with_tray = !opts.no_tray;
        write_desktop_wrapper_crate(
            &crate_dir,
            &bin_name,
            title,
            &files,
            remote_url.as_deref(),
            spa_fallback,
            opts.width,
            opts.height,
            custom_icon_resolved.as_deref(),
            with_tray,
            opts.disable_gpu,
            !opts.keep_external_links,
            opts.single_instance,
            opts.start_hidden,
            opts.desktop_fullscreen,
            opts.always_on_top,
            opts.bg_color.as_deref().map(parse_hex_rgb),
            opts.user_agent.as_deref(),
            inject_script.as_deref(),
        )?;
    } else {
        write_wrapper_crate(
            &crate_dir,
            &bin_name,
            &files,
            spa_fallback,
            &opts.default_host,
            opts.default_port,
            custom_icon_resolved.as_deref(),
        )?;
    }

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
        let file_name = if let Some(raw_name) = opts.name.as_deref() {
            let stem = sanitize_output_stem(raw_name);
            match built_bin.extension().and_then(|e| e.to_str()) {
                Some(ext) if !ext.is_empty() => format!("{stem}.{ext}"),
                _ => stem,
            }
        } else {
            built_bin.file_name().unwrap().to_string_lossy().into_owned()
        };
        let dest = resolved_out.join(file_name);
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

    println!("[sverust] Pack complete for `{bin_name}` ({mode_label}, no modifications made to source).");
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
            "./my-app",
            "--server",
            "--dir",
            "build",
            "--name=my-app",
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
        assert_eq!(opts.path, PathBuf::from("./my-app"));
        assert!(opts.server);
        assert_eq!(opts.dir, Some(PathBuf::from("build")));
        assert_eq!(opts.name.as_deref(), Some("my-app"));
        assert_eq!(opts.out, Some(PathBuf::from("./out")));
        assert_eq!(opts.target.as_deref(), Some("aarch64-unknown-linux-musl"));
        assert!(opts.no_build);
        assert_eq!(opts.spa, Some(true));
        assert_eq!(opts.default_host, "0.0.0.0");
        assert_eq!(opts.default_port, 8080);
        assert!(opts.host_set);
        assert!(opts.port_set);
        validate_pack_mode(&opts, false).unwrap();

        // --addr overrides --host and --port (IPv4 and IPv6)
        let v4 = parse_pack_args(&args(&[
            "./my-app", "--server", "--addr", "0.0.0.0:9090", "--host", "127.0.0.1", "-p", "3100",
        ]))
        .unwrap();
        assert_eq!(v4.default_host, "0.0.0.0");
        assert_eq!(v4.default_port, 9090);

        let v6 = parse_pack_args(&args(&["./my-app", "--server", "--addr=[::1]:8123"])).unwrap();
        assert_eq!(v6.default_host, "::1");
        assert_eq!(v6.default_port, 8123);

        // Mode & cross-flag validation errors
        let no_mode = parse_pack_args(&args(&["./my-app"])).unwrap();
        assert!(validate_pack_mode(&no_mode, false).unwrap_err().contains("--server"));

        let multi = parse_pack_args(&args(&["./my-app", "--server", "--desktop"])).unwrap();
        assert!(validate_pack_mode(&multi, false).is_err());

        let multi2 = parse_pack_args(&args(&["./my-app", "--desktop", "--android"])).unwrap();
        assert!(validate_pack_mode(&multi2, false).is_err());

        let android_target =
            parse_pack_args(&args(&["./my-app", "--android", "--target", "aarch64-unknown-linux-musl"])).unwrap();
        assert!(validate_pack_mode(&android_target, false).unwrap_err().contains("--target"));

        for mode in ["--desktop", "--android"] {
            for net_args in [
                vec!["./my-app", mode, "--host", "0.0.0.0"],
                vec!["./my-app", mode, "-p", "8080"],
                vec!["./my-app", mode, "--port=8080"],
                vec!["./my-app", mode, "--addr", "127.0.0.1:8080"],
            ] {
                let parsed = parse_pack_args(&args(&net_args)).unwrap();
                assert!(validate_pack_mode(&parsed, false).unwrap_err().contains("--server"));
            }
        }

        let server_url = parse_pack_args(&args(&["https://example.com", "--server"])).unwrap();
        assert!(validate_pack_mode(&server_url, true).is_err());

        let server_inject =
            parse_pack_args(&args(&["./my-app", "--server", "--inject-js", "patch.js"])).unwrap();
        assert!(validate_pack_mode(&server_inject, false).is_err());

        let desk_musl =
            parse_pack_args(&args(&["./my-app", "--desktop", "--target", "x86_64-unknown-linux-musl"])).unwrap();
        assert!(validate_pack_mode(&desk_musl, false).is_err());

        assert!(parse_pack_args(&args(&["--port", "nope"])).is_err());
        assert!(parse_pack_args(&args(&["--addr", "not-an-addr"])).is_err());
        assert!(parse_pack_args(&args(&["--addr", "8080"])).is_err());
        assert!(parse_pack_args(&args(&["--target"])).is_err());
        assert!(parse_pack_args(&args(&["a", "b"])).is_err());
        assert!(parse_pack_args(&args(&["--bogus"])).is_err());
    }

    #[test]
    fn warns_for_cross_os_desktop_targets() {
        assert_eq!(target_os_from_triple("x86_64-unknown-linux-gnu"), Some("linux"));
        assert_eq!(target_os_from_triple("aarch64-pc-windows-msvc"), Some("windows"));
        assert_eq!(target_os_from_triple("aarch64-apple-darwin"), Some("macos"));
        assert_eq!(target_os_from_triple("wasm32-unknown-unknown"), None);

        // Same OS (including cross-arch) and musl (already hard-blocked) return None.
        assert!(desktop_cross_os_warning("aarch64-pc-windows-msvc", "windows", true).is_none());
        assert!(desktop_cross_os_warning("aarch64-apple-darwin", "macos", true).is_none());
        assert!(desktop_cross_os_warning("x86_64-unknown-linux-musl", "windows", true).is_none());

        let lin_tray = desktop_cross_os_warning("x86_64-unknown-linux-gnu", "windows", true).unwrap();
        assert!(lin_tray.contains("libwebkit2gtk-4.1-dev"));
        assert!(lin_tray.contains("libayatana-appindicator3-dev"));

        let lin_no_tray = desktop_cross_os_warning("x86_64-unknown-linux-gnu", "windows", false).unwrap();
        assert!(lin_no_tray.contains("libwebkit2gtk-4.1-dev"));
        assert!(!lin_no_tray.contains("appindicator"));

        let win = desktop_cross_os_warning("x86_64-pc-windows-msvc", "linux", true).unwrap();
        assert!(win.contains("WebView2"));

        let mac = desktop_cross_os_warning("aarch64-apple-darwin", "windows", true).unwrap();
        assert!(mac.contains("WKWebView"));
    }

    #[test]
    fn loads_pack_preset_and_lets_cli_override() {
        let dir = temp_dir("preset");
        let cfg_path = dir.join("sverust-pack.toml");
        std::fs::write(
            &cfg_path,
            r##"
input = "./dist"
mode = "android"
name = "MyApp"
out = "./out"
icon = "./logo.png"
package = "com.example.myapp"
bg_color = "#0e1015"
inject_css = "./hide.css"
inject_js = "./patch.js"
fullscreen = false
cleartext = true
keep_external_links = true
orientation = "portrait"
version_name = "2.1.0"
version_code = 4
"##,
        )
        .unwrap();

        // Auto-discovery inside folder
        let auto = resolve_pack_options(&dir, &args(&[])).unwrap();
        assert!(auto.android);
        assert_eq!(auto.path, dir.join("./dist"));
        assert_eq!(auto.name.as_deref(), Some("MyApp"));
        assert_eq!(auto.out, Some(dir.join("./out")));
        assert_eq!(auto.icon, Some(dir.join("./logo.png")));
        assert_eq!(auto.package_id.as_deref(), Some("com.example.myapp"));
        assert_eq!(auto.bg_color.as_deref(), Some("#0E1015"));
        assert_eq!(auto.inject_css, Some(dir.join("./hide.css")));
        assert_eq!(auto.inject_js, Some(dir.join("./patch.js")));
        assert!(!auto.fullscreen);
        assert!(auto.cleartext);
        assert!(auto.keep_external_links);
        assert_eq!(auto.orientation.as_deref(), Some("portrait"));
        assert_eq!(auto.version_name, "2.1.0");
        assert_eq!(auto.version_code, 4);

        // Passing the .toml file directly + CLI overrides winning
        let overridden = resolve_pack_options(
            &dir.parent().unwrap(),
            &args(&[
                cfg_path.to_str().unwrap(),
                "--name",
                "OverrideApp",
                "--fullscreen",
                "--out",
                "./custom-out",
            ]),
        )
        .unwrap();
        assert!(overridden.android);
        assert_eq!(overridden.path, dir.join("./dist"));
        assert_eq!(overridden.name.as_deref(), Some("OverrideApp"));
        assert!(overridden.fullscreen);
        assert_eq!(overridden.out, Some(PathBuf::from("./custom-out")));

        // Server preset with CLI --port overriding TOML addr
        let srv_cfg = dir.join("srv.toml");
        std::fs::write(
            &srv_cfg,
            "mode = \"server\"\naddr = \"0.0.0.0:8080\"\n",
        )
        .unwrap();
        let srv = resolve_pack_options(
            &dir,
            &args(&["--config", srv_cfg.to_str().unwrap(), "-p", "9090"]),
        )
        .unwrap();
        assert!(srv.server);
        assert_eq!(srv.default_host, "0.0.0.0");
        assert_eq!(srv.default_port, 9090);
        assert_eq!(srv.addr, None);

        // Unknown field rejected
        let bad_cfg = dir.join("bad.toml");
        std::fs::write(&bad_cfg, "mode = \"android\"\npackge = \"com.x.y\"\n").unwrap();
        assert!(load_pack_preset(&bad_cfg).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitizes_package_names() {
        assert_eq!(sanitize_crate_name("@acme/My_Cool Site!"), "my-cool-site");
        assert_eq!(sanitize_crate_name("123app"), "app-123app");
        assert_eq!(sanitize_crate_name("___"), "packed-app");
        assert_eq!(sanitize_output_stem("AiKart"), "AiKart");
        assert_eq!(sanitize_output_stem("My App/1"), "My-App-1");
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

    #[test]
    fn packs_single_self_contained_html_at_root() {
        let dir = temp_dir("single-html");
        let html = dir.join("AriaNg.html");
        std::fs::write(&html, "<!doctype html><title>AriaNg</title>").unwrap();
        let files = collect_single_html(&html).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].url_path, "/index.html");
        assert_eq!(files[0].content_type, "text/html; charset=utf-8");

        let txt = dir.join("note.txt");
        std::fs::write(&txt, "hi").unwrap();
        assert!(collect_single_html(&txt).is_err());

        let opts = parse_pack_args(&args(&[
            "AriaNg.html",
            "--desktop",
            "--title",
            "AriaNg",
            "--width",
            "1280",
            "--height=800",
        ]))
        .unwrap();
        assert!(opts.desktop);
        assert_eq!(opts.title.as_deref(), Some("AriaNg"));
        assert_eq!((opts.width, opts.height), (1280.0, 800.0));
        assert!(parse_pack_args(&args(&["--width", "0"])).is_err());

        let url_opts = parse_pack_args(&args(&[
            "https://github.com",
            "--desktop",
            "--icon",
            "logo.png",
            "--no-tray",
        ]))
        .unwrap();
        assert_eq!(url_opts.icon, Some(PathBuf::from("logo.png")));
        assert!(url_opts.no_tray);
        assert!(!url_opts.disable_gpu);
        let gpu_opts = parse_pack_args(&args(&["https://example.com", "--desktop", "--disable-gpu"])).unwrap();
        assert!(gpu_opts.disable_gpu);
        assert_eq!(name_from_url("http://192.168.1.50:3140/app").unwrap(), "app-192-168-1-50");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
