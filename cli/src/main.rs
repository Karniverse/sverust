mod android;
mod bundler;
mod config;
mod discovery;
mod icon;
mod pack;
mod pm;
mod template;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::time::{Duration, SystemTime};

#[derive(Deserialize)]
struct CargoManifest {
    package: CargoPackage,
}

#[derive(Deserialize)]
struct CargoPackage {
    name: String,
}

#[derive(Deserialize)]
struct CargoLock {
    #[serde(default)]
    package: Vec<CargoLockPackage>,
}

#[derive(Deserialize)]
struct CargoLockPackage {
    name: String,
    version: String,
}

fn find_locked_sverust_version(root: &Path) -> Option<(PathBuf, String)> {
    let mut dir = Some(root);
    while let Some(cur) = dir {
        let lock_path = cur.join("Cargo.lock");
        if lock_path.is_file() {
            let raw = std::fs::read_to_string(&lock_path).ok()?;
            let parsed: CargoLock = toml::from_str(&raw).ok()?;
            if let Some(pkg) = parsed.package.into_iter().find(|p| p.name == "sverust") {
                return Some((lock_path, pkg.version));
            }
            return None;
        }
        dir = cur.parent();
    }
    None
}

fn version_mismatch_warning(cli_ver: &str, locked_ver: &str) -> Option<String> {
    if cli_ver == locked_ver {
        return None;
    }
    fn parse_mm(v: &str) -> (&str, &str) {
        let mut parts = v.split('.');
        let major = parts.next().unwrap_or("0");
        let minor = parts.next().unwrap_or("0");
        (major, minor)
    }
    let (cm, cn) = parse_mm(cli_ver);
    let (lm, ln) = parse_mm(locked_ver);
    if (cm, cn) != (lm, ln) {
        Some(format!(
            "cargo-sverust v{cli_ver} does not match locked `sverust` v{locked_ver} in Cargo.lock. Update `sverust = \"{cli_ver}\"` in Cargo.toml and run `cargo update -p sverust` (or install matching cargo-sverust)."
        ))
    } else {
        Some(format!(
            "cargo-sverust v{cli_ver} differs from locked `sverust` v{locked_ver} in Cargo.lock. Run `cargo update -p sverust` if generated code uses newer library APIs."
        ))
    }
}

fn warn_if_sverust_version_mismatch(root: &Path) {
    let Some((_lock, locked_ver)) = find_locked_sverust_version(root) else {
        return;
    };
    if let Some(msg) = version_mismatch_warning(env!("CARGO_PKG_VERSION"), &locked_ver) {
        eprintln!("[sverust] WARNING: {msg}");
    }
}

fn read_bin_name(root: &Path) -> Result<String, String> {
    let raw = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("failed to read Cargo.toml: {e}"))?;
    let parsed: CargoManifest =
        toml::from_str(&raw).map_err(|e| format!("failed to parse Cargo.toml: {e}"))?;
    Ok(parsed.package.name)
}

fn find_built_binary(root: &Path, bin_name: &str, profile: &str) -> Result<PathBuf, String> {
    find_built_binary_for_target(root, bin_name, profile, None)
}

pub(crate) fn find_built_binary_for_target(
    root: &Path,
    bin_name: &str,
    profile: &str,
    target: Option<&str>,
) -> Result<PathBuf, String> {
    let is_windows = match target {
        Some(t) => t.contains("windows"),
        None => cfg!(windows),
    };
    let exe_name = if is_windows {
        format!("{bin_name}.exe")
    } else {
        bin_name.to_string()
    };

    let rel_tail = match target {
        Some(t) => PathBuf::from(t).join(profile).join(&exe_name),
        None => PathBuf::from(profile).join(&exe_name),
    };

    // Support both standalone crates and Cargo workspaces via `cargo metadata`
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("failed to run cargo metadata: {e}"))?;
    if output.status.success()
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout)
        && let Some(target_dir) = val.get("target_directory").and_then(|v| v.as_str())
    {
        let p = PathBuf::from(target_dir).join(&rel_tail);
        if p.is_file() {
            return Ok(p);
        }
    }

    let fallback = root.join("target").join(&rel_tail);
    if fallback.is_file() {
        return Ok(fallback);
    }
    Err(format!("could not locate built {profile} binary `{exe_name}`"))
}

fn format_binary_size(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let bytes = meta.len();
            if bytes >= 1024 * 1024 {
                format!("{:.2} MB", (bytes as f64) / (1024.0 * 1024.0))
            } else {
                format!("{:.1} KB", (bytes as f64) / 1024.0)
            }
        }
        Err(_) => "unknown size".to_string(),
    }
}

pub(crate) fn print_final_binary(path: &Path) {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let display = abs
        .to_str()
        .map(|s| s.strip_prefix(r"\\?\").unwrap_or(s).to_string())
        .unwrap_or_else(|| abs.display().to_string());
    println!("[sverust] Final binary: {display} ({})", format_binary_size(path));
}

fn local_bin(root: &Path, name: &str) -> Option<PathBuf> {
    let bin_dir = root.join("node_modules").join(".bin");
    let candidates = if cfg!(windows) {
        vec![bin_dir.join(format!("{name}.cmd")), bin_dir.join(name)]
    } else {
        vec![bin_dir.join(name)]
    };
    candidates.into_iter().find(|p| p.is_file())
}

fn check_tool(name: &str, arg: &str) -> Result<String, String> {
    let out = Command::new(name)
        .arg(arg)
        .output()
        .map_err(|e| format!("`{name}` not found: {e}"))?;
    if !out.status.success() {
        return Err(format!("`{name} {arg}` exited with {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn check_crates_io_update(current: &str) {
    let out = Command::new("curl")
        .args([
            "-sf",
            "--max-time",
            "5",
            "-A",
            "cargo-sverust-update-check",
            "https://crates.io/api/v1/crates/cargo-sverust",
        ])
        .output();
    let Ok(out) = out else {
        println!("  [--] update check skipped (`curl` not found)");
        return;
    };
    if !out.status.success() {
        println!("  [--] update check unavailable (offline or crates.io unreachable)");
        return;
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        println!("  [--] update check failed (invalid response from crates.io)");
        return;
    };
    if let Some(latest) = val
        .get("crate")
        .and_then(|c| c.get("max_version"))
        .and_then(|v| v.as_str())
    {
        if latest == current {
            println!("  [OK] cargo-sverust v{current} is up to date on crates.io");
        } else {
            println!(
                "  [WARN] newer cargo-sverust v{latest} available (installed: v{current}). Run: cargo install cargo-sverust --locked --force"
            );
        }
    }
}

fn cmd_doctor(root: &Path, check_updates: bool) -> Result<(), String> {
    println!("Sverust doctor v{} ({})", env!("CARGO_PKG_VERSION"), root.display());
    let rustc = check_tool("rustc", "--version")?;
    let cargo = check_tool("cargo", "--version")?;
    println!("  [OK] {rustc}");
    println!("  [OK] {cargo}");

    let runtimes = pm::detect_installed_runtimes();
    if runtimes.is_empty() {
        return Err("no JS runtime found on PATH (install Node.js or Bun)".into());
    }
    let rt_names: Vec<&str> = runtimes.iter().map(|r| r.name()).collect();
    let selected_rt = pm::select_js_runtime(root)?;
    println!(
        "  [OK] JS build runtimes detected: {} (selected: {})",
        rt_names.join(", "),
        selected_rt.name()
    );

    let pms = pm::detect_installed_pms();
    let pm_names: Vec<&str> = pms.iter().map(|p| p.name()).collect();
    println!(
        "  [{}] package managers detected: {}",
        if pms.is_empty() { "--" } else { "OK" },
        if pms.is_empty() {
            "none".to_string()
        } else {
            pm_names.join(", ")
        }
    );

    let pkg = read_bin_name(root)?;
    println!("  [OK] Cargo.toml package `{pkg}`");
    if let Some((_lock, locked_ver)) = find_locked_sverust_version(root) {
        if let Some(msg) = version_mismatch_warning(env!("CARGO_PKG_VERSION"), &locked_ver) {
            println!("  [WARN] {msg}");
        } else {
            println!("  [OK] Cargo.lock `sverust` v{locked_ver} matches CLI");
        }
    }

    let cfg = config::Config::load(root)?;
    println!(
        "  [OK] .sverust.config (bind={}, static_html={}, default_locale={})",
        cfg.bind_addr(),
        cfg.static_html,
        cfg.i18n.default_locale
    );

    if !root.join("node_modules/svelte/package.json").is_file() {
        return Err("missing `node_modules/svelte`; run `npm install` or `bun install`".into());
    }
    if !root.join("node_modules/esbuild/package.json").is_file() {
        return Err("missing `node_modules/esbuild`; run `npm install` or `bun install`".into());
    }
    println!("  [OK] node_modules/svelte and node_modules/esbuild present");

    let has_zig = find_tool_on_path(if cfg!(windows) { &["zig.exe", "zig"] } else { &["zig"] }).is_some();
    let has_zigbuild = find_tool_on_path(if cfg!(windows) {
        &["cargo-zigbuild.exe", "cargo-zigbuild"]
    } else {
        &["cargo-zigbuild"]
    })
    .is_some();
    println!(
        "  [{}] optional cross-compile (cargo-zigbuild={has_zigbuild}, zig={has_zig})",
        if has_zig && has_zigbuild { "OK" } else { "--" }
    );

    let (android_ok, android_msg) = android::doctor_summary();
    println!("  [{}] {android_msg}", if android_ok { "OK" } else { "--" });

    if check_updates {
        check_crates_io_update(env!("CARGO_PKG_VERSION"));
    }

    let svelte_check = local_bin(root, "svelte-check").is_some();
    let tsc = local_bin(root, "tsc").is_some();
    println!(
        "  [{}] optional type checks (svelte-check={}, tsc={})",
        if svelte_check || tsc { "OK" } else { "--" },
        svelte_check,
        tsc
    );

    let manifest = discovery::discover(root)?;
    println!(
        "  [OK] Discovered {} route(s), {} public file(s), not-found={}",
        manifest.pages.len(),
        manifest.public_files.len(),
        manifest.not_found_rel.is_some()
    );
    for p in &manifest.pages {
        println!(
            "       - {} (id={}, loader={}, layouts={})",
            p.route,
            p.id,
            p.loader_rel.is_some(),
            p.layouts_rel.len()
        );
    }
    Ok(())
}

fn cmd_check(root: &Path) -> Result<(), String> {
    let _cfg = config::Config::load(root)?;
    let _manifest = discovery::discover(root)?;
    let has_tsconfig = root.join("tsconfig.json").is_file();

    let svelte_check = local_bin(root, "svelte-check");
    let tsc = local_bin(root, "tsc");
    if svelte_check.is_none() && tsc.is_none() {
        return Err(
            "no JS/Svelte checker installed; install `svelte-check` and/or `typescript` as devDependencies (`npm install -D svelte-check typescript`)"
                .into(),
        );
    }

    let mut ran_any = false;
    if let Some(bin) = svelte_check {
        ran_any = true;
        let mut cmd = Command::new(&bin);
        cmd.current_dir(root);
        if has_tsconfig {
            cmd.args(["--tsconfig", "./tsconfig.json"]);
        }
        println!("[sverust] Running svelte-check...");
        let status = cmd
            .status()
            .map_err(|e| format!("failed to run `{}`: {e}", bin.display()))?;
        if !status.success() {
            return Err(format!("`svelte-check` exited with {status}"));
        }
    }

    if let Some(bin) = tsc {
        if has_tsconfig {
            ran_any = true;
            println!("[sverust] Running tsc --noEmit...");
            let status = Command::new(&bin)
                .args(["--noEmit", "--pretty", "false", "-p", "tsconfig.json"])
                .current_dir(root)
                .status()
                .map_err(|e| format!("failed to run `{}`: {e}", bin.display()))?;
            if !status.success() {
                return Err(format!("`tsc` exited with {status}"));
            }
        } else {
            println!("[sverust] Skipping `tsc` (no `tsconfig.json` found).");
        }
    }

    if !ran_any {
        return Err("nothing to run: add `tsconfig.json` or install `svelte-check`".into());
    }
    println!("[sverust] Check passed.");
    Ok(())
}

type WatchSnapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

fn walk_snapshot(dir: &Path, out: &mut WatchSnapshot) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || name_str == "target" || name_str == "dist" || name_str == "node_modules" {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                walk_snapshot(&path, out);
            } else if meta.is_file() {
                out.insert(path, (meta.len(), meta.modified().ok()));
            }
        }
    }
}

fn take_snapshot(root: &Path) -> WatchSnapshot {
    let mut snap = WatchSnapshot::new();
    for dir_name in ["app", "src", "public"] {
        walk_snapshot(&root.join(dir_name), &mut snap);
    }
    for file_name in ["Cargo.toml", ".sverust.config", "package.json"] {
        let p = root.join(file_name);
        if let Ok(meta) = std::fs::metadata(&p)
            && meta.is_file()
        {
            snap.insert(p, (meta.len(), meta.modified().ok()));
        }
    }
    snap
}

fn stop_child(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

#[derive(Debug, PartialEq, Eq)]
struct NewOptions {
    name: String,
    minimal: bool,
    desktop: bool,
    pm: Option<pm::PmChoice>,
    no_install: bool,
    assume_yes: bool,
}

fn parse_pm_flag_value(flag: &str, val: &str) -> Result<pm::PmChoice, String> {
    pm::PackageManager::from_name(val).ok_or_else(|| {
        format!("invalid `{flag}` value `{val}` (expected npm, bun, pnpm, yarn, or none)")
    })
}

fn parse_new_args(args: &[String]) -> Result<NewOptions, String> {
    let mut name: Option<String> = None;
    let mut minimal = false;
    let mut desktop = false;
    let mut explicit_pm = None;
    let mut no_install = false;
    let mut assume_yes = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--minimal" {
            minimal = true;
            i += 1;
        } else if arg == "--desktop" {
            desktop = true;
            i += 1;
        } else if arg == "--no-install" {
            no_install = true;
            i += 1;
        } else if arg == "-y" || arg == "--yes" {
            assume_yes = true;
            i += 1;
        } else if arg == "--pm" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--pm`".to_string())?;
            explicit_pm = Some(parse_pm_flag_value("--pm", val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--pm=") {
            explicit_pm = Some(parse_pm_flag_value("--pm", val)?);
            i += 1;
        } else if arg.starts_with('-') {
            return Err(format!(
                "unknown flag `{arg}` for `cargo sverust new` (supported: --desktop, --minimal, --pm <npm|bun|pnpm|yarn|none>, --no-install, -y/--yes)"
            ));
        } else if name.is_none() {
            name = Some(arg.to_string());
            i += 1;
        } else {
            return Err(format!("unexpected extra argument `{arg}` for `cargo sverust new`"));
        }
    }

    Ok(NewOptions {
        name: name.unwrap_or_else(|| "my-app".to_string()),
        minimal,
        desktop,
        pm: explicit_pm,
        no_install,
        assume_yes,
    })
}

fn cmd_new(opts: &NewOptions) -> Result<(), String> {
    template::scaffold(&opts.name, opts.minimal, opts.desktop)?;
    let app_dir = Path::new(&opts.name);
    let kind = if opts.desktop {
        "desktop (zero-port OS WebView)"
    } else if opts.minimal {
        "minimal"
    } else {
        "full (with /docs)"
    };
    println!("Created Sverust {kind} app `{}`.", opts.name);

    let choice = pm::choose_package_manager(
        app_dir,
        opts.pm,
        opts.no_install,
        opts.assume_yes,
        false,
        "Install Svelte 5 & esbuild build dependencies now?",
    )?;

    match choice {
        pm::PmChoice::Use(tool) => {
            pm::run_install(app_dir, tool)?;
            println!();
            println!("Ready! Next:");
            println!("  cd {}", opts.name);
            println!("  cargo sverust dev");
        }
        pm::PmChoice::Skip => {
            println!();
            println!("Next:");
            println!("  cd {}", opts.name);
            println!("  npm install      # or: bun install");
            println!("  cargo sverust dev");
        }
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct DevOptions {
    watch: bool,
    pm: Option<pm::PmChoice>,
    no_install: bool,
    assume_yes: bool,
    server_args: Vec<String>,
}

fn parse_dev_args(args: &[String]) -> Result<DevOptions, String> {
    let mut opts = DevOptions {
        watch: true,
        pm: None,
        no_install: false,
        assume_yes: false,
        server_args: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--no-watch" {
            opts.watch = false;
            i += 1;
        } else if arg == "--no-install" {
            opts.no_install = true;
            i += 1;
        } else if arg == "-y" || arg == "--yes" {
            opts.assume_yes = true;
            i += 1;
        } else if arg == "--pm" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--pm`".to_string())?;
            opts.pm = Some(parse_pm_flag_value("--pm", val)?);
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--pm=") {
            opts.pm = Some(parse_pm_flag_value("--pm", val)?);
            i += 1;
        } else if arg == "--port" || arg == "-p" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for `{arg}`"))?;
            val.parse::<u16>()
                .map_err(|_| format!("invalid `{arg}` value `{val}` (expected integer 0..=65535)"))?;
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--port=") {
            val.parse::<u16>()
                .map_err(|_| format!("invalid `--port` value `{val}` (expected integer 0..=65535)"))?;
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--host" || arg == "--addr" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("missing value for `{arg}`"))?;
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if arg.starts_with("--host=") || arg.starts_with("--addr=") {
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--workers" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--workers`".to_string())?;
            let n: usize = val
                .parse()
                .map_err(|_| format!("invalid `--workers` value `{val}` (expected integer >= 1)"))?;
            if n == 0 {
                return Err("invalid `--workers` value `0` (expected integer >= 1)".into());
            }
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--workers=") {
            let n: usize = val
                .parse()
                .map_err(|_| format!("invalid `--workers` value `{val}` (expected integer >= 1)"))?;
            if n == 0 {
                return Err("invalid `--workers` value `0` (expected integer >= 1)".into());
            }
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--idle-timeout" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--idle-timeout`".to_string())?;
            val.parse::<u64>()
                .map_err(|_| format!("invalid `--idle-timeout` value `{val}` (expected integer seconds >= 0)"))?;
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--idle-timeout=") {
            val.parse::<u64>()
                .map_err(|_| format!("invalid `--idle-timeout` value `{val}` (expected integer seconds >= 0)"))?;
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--public-url" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--public-url`".to_string())?;
            if val.trim().is_empty() {
                return Err("`--public-url` cannot be empty".into());
            }
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--public-url=") {
            if val.trim().is_empty() {
                return Err("`--public-url` cannot be empty".into());
            }
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--runtime-threads" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--runtime-threads`".to_string())?;
            let n: usize = val
                .parse()
                .map_err(|_| format!("invalid `--runtime-threads` value `{val}` (expected integer >= 1)"))?;
            if n == 0 {
                return Err("invalid `--runtime-threads` value `0` (expected integer >= 1)".into());
            }
            opts.server_args.push(arg.to_string());
            opts.server_args.push(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--runtime-threads=") {
            let n: usize = val
                .parse()
                .map_err(|_| format!("invalid `--runtime-threads` value `{val}` (expected integer >= 1)"))?;
            if n == 0 {
                return Err("invalid `--runtime-threads` value `0` (expected integer >= 1)".into());
            }
            opts.server_args.push(arg.to_string());
            i += 1;
        } else if arg == "--" {
            opts.server_args.extend(args[i + 1..].iter().cloned());
            break;
        } else {
            return Err(format!(
                "unknown flag `{arg}` for `cargo sverust dev` (supported: --no-watch, --no-install, --pm, -y/--yes, --port/-p, --host, --addr, --public-url, --workers, --idle-timeout, --runtime-threads)"
            ));
        }
    }
    Ok(opts)
}

fn ensure_deps_installed(root: &Path, opts: &DevOptions) -> Result<(), String> {
    let has_svelte = root.join("node_modules/svelte/package.json").is_file();
    let has_esbuild = root.join("node_modules/esbuild/package.json").is_file();
    if has_svelte && has_esbuild {
        return Ok(());
    }
    println!("[sverust] Missing node_modules (svelte/esbuild).");
    let choice = pm::choose_package_manager(
        root,
        opts.pm,
        opts.no_install,
        opts.assume_yes,
        true,
        "Install missing build dependencies now?",
    )?;
    match choice {
        pm::PmChoice::Use(tool) => pm::run_install(root, tool),
        pm::PmChoice::Skip => Err(
            "missing `node_modules/svelte` or `node_modules/esbuild`; run `npm install` or `bun install` first"
                .into(),
        ),
    }
}

fn build_and_spawn_dev(
    root: &Path,
    bin_name: &str,
    server_args: &[String],
    rebundle: bool,
) -> Result<Child, String> {
    if rebundle || !root.join("dist/routes.rs").is_file() {
        let cfg = config::Config::load(root)?;
        let manifest = discovery::discover(root)?;
        bundler::write_empty_static_html_rs(root)?;
        let build_id = bundler::build_bundles(root, &manifest, &cfg, false)?;
        println!("[sverust] dev bundle ready (build_id={build_id})");
    } else {
        println!("[sverust] Rust-only change detected — skipping JS/CSS rebundle");
    }

    let status = Command::new("cargo")
        .arg("build")
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to run `cargo build`: {e}"))?;
    if !status.success() {
        return Err(format!("`cargo build` exited with {status}"));
    }

    let bin_path = find_built_binary(root, bin_name, "debug")?;
    Command::new(&bin_path)
        .args(server_args)
        .current_dir(root)
        .spawn()
        .map_err(|e| format!("failed to start `{}`: {e}", bin_path.display()))
}

fn cmd_dev(root: &Path, opts: &DevOptions) -> Result<(), String> {
    ensure_deps_installed(root, opts)?;
    let bin_name = read_bin_name(root)?;
    warn_if_sverust_version_mismatch(root);

    if !opts.watch {
        let mut child = build_and_spawn_dev(root, &bin_name, &opts.server_args, true)?;
        let status = child
            .wait()
            .map_err(|e| format!("failed waiting for dev server: {e}"))?;
        if !status.success() {
            return Err(format!("dev server exited with {status}"));
        }
        return Ok(());
    }

    let mut snap = take_snapshot(root);
    let mut child: Option<Child> = match build_and_spawn_dev(root, &bin_name, &opts.server_args, true) {
        Ok(c) => Some(c),
        Err(err) => {
            eprintln!("[sverust] Initial build failed: {err}");
            eprintln!("[sverust] Watching for changes to retry...");
            None
        }
    };

    let mut announced_exit = false;
    println!("[sverust] Watching app/, src/, Cargo.toml, .sverust.config, package.json (Ctrl+C to stop)...");

    loop {
        std::thread::sleep(Duration::from_millis(350));

        if let Some(c) = child.as_mut() {
            match c.try_wait() {
                Ok(Some(status)) => {
                    if !announced_exit {
                        eprintln!("[sverust] Dev server exited ({status}). Waiting for file changes...");
                        announced_exit = true;
                    }
                    child = None;
                }
                Ok(None) => {}
                Err(e) => {
                    eprintln!("[sverust] Failed to poll dev server: {e}");
                    child = None;
                }
            }
        }

        let next = take_snapshot(root);
        if next != snap {
            // Short debounce so editor multi-file writes settle before rebuilding.
            std::thread::sleep(Duration::from_millis(200));
            let settled = take_snapshot(root);
            let app_dir = root.join("app");
            let pub_dir = root.join("public");
            let cfg_file = root.join(".sverust.config");
            let pkg_file = root.join("package.json");
            let needs_bundle = |p: &Path| {
                p.starts_with(&app_dir)
                    || p.starts_with(&pub_dir)
                    || p == cfg_file
                    || p == pkg_file
            };
            let rebundle = snap.iter().any(|(k, v)| needs_bundle(k) && settled.get(k) != Some(v))
                || settled.iter().any(|(k, v)| needs_bundle(k) && snap.get(k) != Some(v));
            snap = settled;
            println!("[sverust] Change detected — rebuilding and restarting...");
            stop_child(&mut child);
            announced_exit = false;
            match build_and_spawn_dev(root, &bin_name, &opts.server_args, rebundle) {
                Ok(c) => child = Some(c),
                Err(err) => {
                    eprintln!("[sverust] Rebuild failed: {err}");
                    eprintln!("[sverust] Watching for next change...");
                }
            }
        }
    }
}

fn parse_build_target(args: &[String]) -> Result<Option<String>, String> {
    let mut target = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--target" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "missing value for `--target`".to_string())?;
            if val.is_empty() {
                return Err("`--target` cannot be empty".into());
            }
            target = Some(val.clone());
            i += 2;
        } else if let Some(val) = arg.strip_prefix("--target=") {
            if val.is_empty() {
                return Err("`--target` cannot be empty".into());
            }
            target = Some(val.to_string());
            i += 1;
        } else {
            return Err(format!(
                "unknown flag `{arg}` for `cargo sverust build` (supported: --target <TRIPLE>)"
            ));
        }
    }
    Ok(target)
}

fn find_tool_on_path(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub(crate) fn should_use_zigbuild(target_triple: &str) -> bool {
    // Only auto-switch to zigbuild for Linux/non-host targets when both tools exist.
    let has_zig =
        find_tool_on_path(if cfg!(windows) { &["zig.exe", "zig"] } else { &["zig"] }).is_some();
    let has_zigbuild = find_tool_on_path(if cfg!(windows) {
        &["cargo-zigbuild.exe", "cargo-zigbuild"]
    } else {
        &["cargo-zigbuild"]
    })
    .is_some();
    has_zig && has_zigbuild && target_triple.contains("linux")
}

pub(crate) fn find_bundled_rust_lld() -> Option<PathBuf> {
    let sysroot_out = Command::new("rustc").args(["--print", "sysroot"]).output().ok()?;
    if !sysroot_out.status.success() {
        return None;
    }
    let sysroot = PathBuf::from(String::from_utf8_lossy(&sysroot_out.stdout).trim());
    let host_out = Command::new("rustc").args(["-vV"]).output().ok()?;
    if !host_out.status.success() {
        return None;
    }
    let host_triple = String::from_utf8_lossy(&host_out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::trim))?
        .to_string();
    let exe = if cfg!(windows) { "rust-lld.exe" } else { "rust-lld" };
    let candidate = sysroot
        .join("lib")
        .join("rustlib")
        .join(host_triple)
        .join("bin")
        .join(exe);
    candidate.is_file().then_some(candidate)
}

fn cmd_build(root: &Path, target: Option<&str>) -> Result<(), String> {
    let cfg = config::Config::load(root)?;
    let manifest = discovery::discover(root)?;
    let bin_name = read_bin_name(root)?;
    warn_if_sverust_version_mismatch(root);

    bundler::write_empty_static_html_rs(root)?;
    let build_id = bundler::build_bundles(root, &manifest, &cfg, true)?;
    println!("[sverust] release bundle ready (build_id={build_id})");

    if let Some(target_triple) = target {
        if cfg.static_html {
            // Host Phase 1 + Phase 2 so cross-compiled targets embed pre-rendered static HTML.
            let status = Command::new("cargo")
                .args(["build", "--release"])
                .current_dir(root)
                .status()
                .map_err(|e| format!("host phase 1 cargo build failed: {e}"))?;
            if !status.success() {
                return Err(format!("host phase 1 `cargo build --release` exited with {status}"));
            }
            let host_bin = find_built_binary(root, &bin_name, "release")?;
            let status = Command::new(&host_bin)
                .arg("--sverust-build-html")
                .current_dir(root)
                .status()
                .map_err(|e| format!("static HTML generation failed: {e}"))?;
            if !status.success() {
                return Err(format!(
                    "`{} --sverust-build-html` exited with {status}",
                    host_bin.display()
                ));
            }
        }

        let use_zigbuild = should_use_zigbuild(target_triple);
        let mut cmd = Command::new("cargo");
        if use_zigbuild {
            println!("[sverust] Using `cargo zigbuild` for `{target_triple}`");
            cmd.args(["zigbuild", "--release", "--target", target_triple]);
        } else {
            cmd.args(["build", "--release", "--target", target_triple]);
            // Automatically use bundled rust-lld for *-musl when user has no linker env override.
            if target_triple.ends_with("-musl") {
                let env_key = format!(
                    "CARGO_TARGET_{}_LINKER",
                    target_triple.to_ascii_uppercase().replace('-', "_")
                );
                if std::env::var_os(&env_key).is_none()
                    && let Some(lld) = find_bundled_rust_lld()
                {
                    println!("[sverust] Using bundled rust-lld for `{target_triple}`");
                    cmd.env(env_key, lld);
                }
            }
        }
        cmd.current_dir(root);

        let status = cmd
            .status()
            .map_err(|e| format!("cross-compile cargo build failed: {e}"))?;
        if !status.success() {
            let sub = if use_zigbuild { "zigbuild" } else { "build" };
            return Err(format!(
                "`cargo {sub} --release --target {target_triple}` exited with {status}"
            ));
        }
        let final_bin = find_built_binary_for_target(root, &bin_name, "release", Some(target_triple))?;
        println!(
            "[sverust] Cross-compile build complete for `{bin_name}` ({target_triple}, build_id={build_id})."
        );
        print_final_binary(&final_bin);
        return Ok(());
    }

    // Phase 1: compile release binary with stub static-html.rs
    let status = Command::new("cargo")
        .args(["build", "--release"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("phase 1 cargo build failed: {e}"))?;
    if !status.success() {
        return Err(format!("phase 1 `cargo build --release` exited with {status}"));
    }

    if cfg.static_html {
        // Phase 2: execute binary to render static HTML into dist/static/ + dist/static-html.rs
        let bin_path = find_built_binary(root, &bin_name, "release")?;
        let status = Command::new(&bin_path)
            .arg("--sverust-build-html")
            .current_dir(root)
            .status()
            .map_err(|e| format!("static HTML generation failed: {e}"))?;
        if !status.success() {
            return Err(format!(
                "`{} --sverust-build-html` exited with {status}",
                bin_path.display()
            ));
        }

        // Phase 3: recompile release binary so generated static HTML is embedded via include_bytes!
        let status = Command::new("cargo")
            .args(["build", "--release"])
            .current_dir(root)
            .status()
            .map_err(|e| format!("phase 2 cargo build failed: {e}"))?;
        if !status.success() {
            return Err(format!("phase 2 `cargo build --release` exited with {status}"));
        }
    }

    let final_bin = find_built_binary_for_target(root, &bin_name, "release", None)?;
    println!("[sverust] Release build complete for `{bin_name}` (build_id={build_id}).");
    print_final_binary(&final_bin);
    Ok(())
}

fn cmd_bundle_only(root: &Path, release: bool) -> Result<(), String> {
    let cfg = config::Config::load(root)?;
    let manifest = discovery::discover(root)?;
    let build_id = bundler::build_bundles(root, &manifest, &cfg, release)?;
    println!("[sverust] Bundled `{}` (build_id={build_id})", root.display());
    Ok(())
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("sverust") {
        args.remove(0);
    }

    let root = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot read cwd: {e}");
            return ExitCode::FAILURE;
        }
    };

    fn wants_help(args: &[String]) -> bool {
        args.iter()
            .take_while(|a| a.as_str() != "--")
            .any(|a| a == "--help" || a == "-h")
    }

    fn print_top_help() {
        println!(
            "cargo sverust v{} — build single-binary Rust + Axum + Svelte 5 SSR apps",
            env!("CARGO_PKG_VERSION")
        );
        println!();
        println!("Usage:");
        println!("  cargo sverust <command> [options]");
        println!("  cargo sverust <command> --help");
        println!("  cargo sverust help <command>");
        println!();
        println!("Commands:");
        println!("  new [name] [opts]        Scaffold a new Sverust app (full, --minimal, or --desktop)");
        println!("  dev [options]            Bundle, run debug server, and auto-restart on edits");
        println!("  build [--target TRIPLE]  Bundle, generate static HTML, and compile release binary");
        println!("  pack <input> <mode>      Pack a static folder, single .html file, or http(s) URL");
        println!("                           Mode (required): --server | --desktop | --android");
        println!("  check                    Validate config/routes and run local svelte-check / tsc");
        println!("  bundle [--release]       Generate dist/ bundles and Rust modules without cargo build");
        println!("  doctor [--check-updates] Inspect toolchain, runtimes, PMs, Android SDK, routes");
        println!("  version (-V, --version)  Print cargo-sverust version");
        println!("  help [command]           Show top-level or per-command help");
        println!();
        println!("Quick tip:");
        println!("  Run `cargo sverust pack --help` to see every HTTP, desktop, and Android flag.");
    }

    fn help_for_subcommand(cmd: &str) -> Option<&'static str> {
        match cmd {
            "new" => Some(
r#"cargo sverust new [name] [options]

Scaffold a new Sverust project (defaults to `my-app` when [name] is omitted).

Options:
  --desktop              Offline zero-port Rust + Svelte 5 desktop window app
  --minimal              Bare-bones single-page starter with minimal README
  --pm <TOOL>            Package manager: npm, bun, pnpm, yarn, or none
  --no-install           Skip installing svelte & esbuild dependencies
  -y, --yes              Non-interactive; accept default package manager (npm)
  -h, --help             Show this help

Examples:
  cargo sverust new my-app
  cargo sverust new my-tool --desktop --pm bun
  cargo sverust new bare --minimal --no-install"#,
            ),
            "dev" => Some(
r#"cargo sverust dev [options] [-- <server-args>]

Install missing deps (with prompt), bundle, build debug binary, run, and
auto-restart when app/, src/, public/, Cargo.toml, .sverust.config, or
package.json changes.

Dev Options:
  --no-watch             Run once without file watcher
  --pm <TOOL>            Package manager if deps missing (npm|bun|pnpm|yarn|none)
  --no-install           Do not prompt to install missing node_modules
  -y, --yes              Non-interactive; accept default package manager

Server Options (forwarded to the app binary):
  -p, --port <PORT>      Listen port 0..=65535 (default: config or 3000)
  --host <HOST>          Bind host (default: config or 127.0.0.1)
  --addr <HOST:PORT>     Full bind address (overrides host + port)
  --public-url <URL>     Canonical origin URL
  --workers <N>          Persistent Boa SSR worker count (default: 1)
  --idle-timeout <SECS>  Boa idle retirement seconds; 0 disables (default: 60)
  --runtime-threads <N>  Tokio worker thread count (default: 1..=4)
  -h, --help             Show this help

Examples:
  cargo sverust dev
  cargo sverust dev --port 8080 --no-watch"#,
            ),
            "build" => Some(
r#"cargo sverust build [--target <TRIPLE>]

Bundle frontend/SSR code, run host static HTML generation (when enabled),
and compile a stripped release binary. Prints the exact final binary path.

Cross-compilation:
  Auto-uses `cargo zigbuild` for Linux targets when `zig` + `cargo-zigbuild`
  are installed (handles C crates like `ring`/SQLite), or falls back to
  bundled `rust-lld` for pure-Rust `*-musl` targets.

Options:
  --target <TRIPLE>      Rust target triple (e.g. aarch64-unknown-linux-musl)
  -h, --help             Show this help

Examples:
  cargo sverust build
  cargo sverust build --target x86_64-unknown-linux-musl
  cargo sverust build --target aarch64-unknown-linux-musl"#,
            ),
            "pack" => Some(
r#"cargo sverust pack <input> <--server|--desktop|--android> [options]

Pack a static Svelte/Vite/SvelteKit folder, a single self-contained .html
file (mapped to /), or an http(s):// URL (--desktop or --android only)
into a standalone app with NO Boa JS engine and NO SSR.

Note: Use `cargo sverust build` for full-stack Svelte 5 SSR apps.
      Use `cargo sverust pack` for static outputs, .html files, or URLs.

Modes (required — choose exactly one):
  --server               Zero-JS static HTTP server binary
  --desktop              Standalone OS WebView window (no open network port)
  --android              Signed zero-Gradle Android APK (API 24+ / Android 7.0+)

Common Options:
  <input>                Project folder, static dir, single .html, URL, or .toml preset (default: .)
  --config <FILE>        Load preset from a TOML file (auto-loads sverust-pack.toml in input dir)
  --name <NAME>          Output binary / APK base name (preserves casing)
  --out <DIR>            Copy final binary or APK into <DIR>
  --icon <IMG>           Custom icon (png/jpg/ico/webp/bmp/gif)
  --dir <DIR>            Override detected static subfolder (e.g. build, dist)
  --no-build             Skip running npm/bun/pnpm/yarn build script
  --spa / --no-spa       Force or disable SPA fallback to /index.html
  -h, --help             Show this help

Server Options (--server only; baked defaults, overridable at runtime):
  --host <HOST>          Default bind host (default: 127.0.0.1)
  -p, --port <PORT>      Default bind port (default: 3100)
  --addr <HOST:PORT>     Full bind address (overrides --host + --port)
  --target <TRIPLE>      Cross-compile target (omit to build for host OS)

Desktop Options (--desktop; build natively per OS):
  Common:
    --title <TEXT>       Window title
    --width <PX>         Initial window width in logical pixels (default: 1024)
    --height <PX>        Initial window height in logical pixels (default: 720)
    --bg-color <HEX>     Initial background color (e.g. #0e1015)
    --keep-external-links Keep external / target="_blank" links inside the app
  Advanced:
    --no-tray            Disable system tray icon & minimize-to-tray
    --start-hidden       Start minimized to tray (requires tray)
    --fullscreen         Start in borderless fullscreen
    --always-on-top      Keep window above other windows
    --disable-gpu        Launch WebView2 with GPU acceleration disabled
    --single-instance    Focus existing window on second launch (zero ports)
    --user-agent <UA>    Override WebView User-Agent string
    --inject-js <FILE>   Inject custom JS into pages
    --inject-css <FILE>  Inject custom CSS <style> into pages
    --target <TRIPLE>    Native target (cross-OS warns & asks [y/N]; musl rejected)

Android Options (--android; --target is NOT allowed):
  Common:
    --title <TEXT>       Launcher app name
    --package <ID>       Android application ID (default: com.sverust.<name>)
    --cleartext          Allow plain http:// & ws:// traffic (auto-ON for http:// URLs)
    --no-fullscreen      Show status & navigation bars (fullscreen is ON by default)
    --keep-external-links Keep off-origin links inside the app WebView
    --bg-color <HEX>     Initial background / bar color (e.g. #0e1015)
  Advanced:
    --version-name <VER> Manifest versionName (default: 1.0.0)
    --version-code <N>   Manifest versionCode integer >= 1 (default: 1)
    --orientation <MODE> portrait, landscape, or sensor (default: sensor)
    --allow-media        Opt-in mic/camera permissions & WebRTC prompts
    --pull-to-refresh    Opt-in swipe-down reload gesture (pure Java)
    --no-adaptive-icon   Legacy icons only (~57 KB APK instead of ~121 KB)
    --user-agent <UA>    Override WebView User-Agent string
    --inject-js <FILE>   Inject custom JS into pages
    --inject-css <FILE>  Inject custom CSS <style> into pages
    --keystore <PATH>    Custom signing keystore (default: debug keystore)
    --ks-pass <PASS>     Keystore password (or set SVERUST_KS_PASS env var)
    --ks-alias <ALIAS>   Key alias in keystore (default: key0)

Examples:
  cargo sverust pack ./my-app --server --out ./out
  cargo sverust pack ./my-app --server --addr 0.0.0.0:8080 --target aarch64-unknown-linux-musl --out ./out
  cargo sverust pack ./my-app.html --desktop --icon ./logo.png --out ./out
  cargo sverust pack https://example.com --android --keep-external-links --out ./out
  cargo sverust pack ./sverust-pack.toml          # or just `cargo sverust pack` in that folder"#,
            ),
            "check" => Some(
r#"cargo sverust check

Validate .sverust.config and route discovery, then run local
node_modules/.bin/svelte-check and tsc when installed.

Options:
  -h, --help             Show this help"#,
            ),
            "bundle" => Some(
r#"cargo sverust bundle [--release]

Generate dist/ JS/CSS bundles and Rust route/asset modules without running
`cargo build`.

Options:
  --release              Build minified release bundles instead of debug
  -h, --help             Show this help"#,
            ),
            "doctor" => Some(
r#"cargo sverust doctor [--check-updates]

Inspect rustc, cargo, JS build runtimes (node/bun), package managers,
Cargo.lock sverust version match, optional cargo-zigbuild/zig, Android
SDK/JDK readiness, .sverust.config, dependencies, type checkers, and routes.

Options:
  --check-updates        Query crates.io (5s timeout) for newer cargo-sverust
  -h, --help             Show this help"#,
            ),
            "version" | "-V" | "--version" => Some(
r#"cargo sverust version (-V, --version)

Print the installed cargo-sverust CLI version."#,
            ),
            _ => None,
        }
    }

    let res = match args.first().map(String::as_str) {
        Some("new") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("new").unwrap());
            Ok(())
        }
        Some("new") => parse_new_args(&args[1..]).and_then(|opts| cmd_new(&opts)),
        Some("dev") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("dev").unwrap());
            Ok(())
        }
        Some("dev") => parse_dev_args(&args[1..]).and_then(|opts| cmd_dev(&root, &opts)),
        Some("build") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("build").unwrap());
            Ok(())
        }
        Some("build") => parse_build_target(&args[1..]).and_then(|t| cmd_build(&root, t.as_deref())),
        Some("pack") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("pack").unwrap());
            Ok(())
        }
        Some("pack") => pack::resolve_pack_options(&root, &args[1..]).and_then(|opts| pack::cmd_pack(&root, &opts)),
        Some("check") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("check").unwrap());
            Ok(())
        }
        Some("check") => cmd_check(&root),
        Some("doctor") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("doctor").unwrap());
            Ok(())
        }
        Some("doctor") => cmd_doctor(&root, args[1..].iter().any(|a| a == "--check-updates")),
        Some("bundle") if wants_help(&args[1..]) => {
            println!("{}", help_for_subcommand("bundle").unwrap());
            Ok(())
        }
        Some("bundle") => cmd_bundle_only(&root, args.iter().any(|a| a == "--release")),
        Some("version") | Some("-V") | Some("--version") => {
            println!("cargo-sverust {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("help") => match args.get(1).map(String::as_str) {
            Some(sub) => match help_for_subcommand(sub) {
                Some(text) => {
                    println!("{text}");
                    Ok(())
                }
                None => Err(format!("unknown subcommand `{sub}` (try `cargo sverust help`)")),
            },
            None => {
                print_top_help();
                Ok(())
            }
        },
        Some("-h") | Some("--help") | None => {
            print_top_help();
            Ok(())
        }
        Some(other) => Err(format!("unknown subcommand `{other}` (try `cargo sverust help`)")),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DevOptions, parse_dev_args};

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_dev_flags_and_rejects_bad_input() {
        let opts = parse_dev_args(&args(&["--no-watch", "--no-install", "--pm", "bun", "-y", "-p", "8080", "--host", "0.0.0.0", "--workers", "2", "--idle-timeout", "30"])).unwrap();
        assert_eq!(
            opts,
            DevOptions {
                watch: false,
                pm: Some(crate::pm::PmChoice::Use(crate::pm::PackageManager::Bun)),
                no_install: true,
                assume_yes: true,
                server_args: args(&["-p", "8080", "--host", "0.0.0.0", "--workers", "2", "--idle-timeout", "30"]),
            }
        );

        let eq = parse_dev_args(&args(&["--port=4567", "--addr=127.0.0.1:4567", "--public-url=https://example.com", "--workers=3", "--idle-timeout=0", "--runtime-threads=2"])).unwrap();
        assert!(eq.watch);
        assert_eq!(eq.server_args, args(&["--port=4567", "--addr=127.0.0.1:4567", "--public-url=https://example.com", "--workers=3", "--idle-timeout=0", "--runtime-threads=2"]));

        assert!(parse_dev_args(&args(&["--port"])).is_err());
        assert!(parse_dev_args(&args(&["--port", "nope"])).is_err());
        assert!(parse_dev_args(&args(&["--public-url="])).is_err());
        assert!(parse_dev_args(&args(&["--workers", "0"])).is_err());
        assert!(parse_dev_args(&args(&["--idle-timeout", "abc"])).is_err());
        assert!(parse_dev_args(&args(&["--runtime-threads", "0"])).is_err());
        assert!(parse_dev_args(&args(&["--pm", "deno"])).is_err());
        assert!(parse_dev_args(&args(&["--wat"])).is_err());
    }

    #[test]
    fn parses_new_flags_in_any_order() {
        use super::{NewOptions, parse_new_args};
        use crate::pm::{PackageManager, PmChoice};

        assert_eq!(
            parse_new_args(&args(&["--minimal", "demo", "--pm=bun", "-y"])).unwrap(),
            NewOptions {
                name: "demo".into(),
                minimal: true,
                desktop: false,
                pm: Some(PmChoice::Use(PackageManager::Bun)),
                no_install: false,
                assume_yes: true,
            }
        );
        let desk = parse_new_args(&args(&["my-tool", "--desktop", "--no-install"])).unwrap();
        assert!(desk.desktop);
        assert_eq!(desk.name, "my-tool");
        assert!(desk.no_install);
        assert_eq!(
            parse_new_args(&args(&["--no-install"])).unwrap().name,
            "my-app"
        );
        assert!(parse_new_args(&args(&["a", "b"])).is_err());
        assert!(parse_new_args(&args(&["--unknown"])).is_err());
    }

    #[test]
    fn parses_build_target_flag() {
        use super::parse_build_target;
        assert_eq!(parse_build_target(&args(&[])).unwrap(), None);
        assert_eq!(
            parse_build_target(&args(&["--target", "aarch64-unknown-linux-musl"])).unwrap(),
            Some("aarch64-unknown-linux-musl".to_string())
        );
        assert_eq!(
            parse_build_target(&args(&["--target=x86_64-unknown-linux-musl"])).unwrap(),
            Some("x86_64-unknown-linux-musl".to_string())
        );
        assert!(parse_build_target(&args(&["--target"])).is_err());
        assert!(parse_build_target(&args(&["--bogus"])).is_err());
    }

    #[test]
    fn detects_cli_vs_lock_version_mismatch() {
        use super::version_mismatch_warning;
        assert!(version_mismatch_warning("0.3.10", "0.3.10").is_none());
        let patch = version_mismatch_warning("0.3.10", "0.3.6").unwrap();
        assert!(patch.contains("cargo update -p sverust"));
        let minor = version_mismatch_warning("0.4.0", "0.3.10").unwrap();
        assert!(minor.contains("Cargo.toml"));
    }
}
