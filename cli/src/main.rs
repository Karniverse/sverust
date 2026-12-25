mod bundler;
mod config;
mod discovery;
mod template;

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Deserialize)]
struct CargoManifest {
    package: CargoPackage,
}

#[derive(Deserialize)]
struct CargoPackage {
    name: String,
}

fn read_bin_name(root: &Path) -> Result<String, String> {
    let raw = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("failed to read Cargo.toml: {e}"))?;
    let parsed: CargoManifest =
        toml::from_str(&raw).map_err(|e| format!("failed to parse Cargo.toml: {e}"))?;
    Ok(parsed.package.name)
}

fn find_built_binary(root: &Path, bin_name: &str) -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) {
        format!("{bin_name}.exe")
    } else {
        bin_name.to_string()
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
        let p = PathBuf::from(target_dir).join("release").join(&exe_name);
        if p.is_file() {
            return Ok(p);
        }
    }

    let fallback = root.join("target").join("release").join(&exe_name);
    if fallback.is_file() {
        return Ok(fallback);
    }
    Err(format!("could not locate built release binary `{exe_name}`"))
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

fn cmd_doctor(root: &Path) -> Result<(), String> {
    println!("Sverust doctor ({})", root.display());
    let rustc = check_tool("rustc", "--version")?;
    let cargo = check_tool("cargo", "--version")?;
    let node = check_tool("node", "--version")?;
    println!("  [OK] {rustc}");
    println!("  [OK] {cargo}");
    println!("  [OK] node {node}");

    let pkg = read_bin_name(root)?;
    println!("  [OK] Cargo.toml package `{pkg}`");

    let cfg = config::Config::load(root)?;
    println!(
        "  [OK] .sverust.config (bind={}, static_html={}, default_locale={})",
        cfg.bind_addr(),
        cfg.static_html,
        cfg.i18n.default_locale
    );

    if !root.join("node_modules/svelte/package.json").is_file() {
        return Err("missing `node_modules/svelte`; run `npm install`".into());
    }
    if !root.join("node_modules/esbuild/package.json").is_file() {
        return Err("missing `node_modules/esbuild`; run `npm install`".into());
    }
    println!("  [OK] node_modules/svelte and node_modules/esbuild present");

    let manifest = discovery::discover(root)?;
    println!(
        "  [OK] Discovered {} route(s), not-found={}",
        manifest.pages.len(),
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

fn cmd_dev(root: &Path) -> Result<(), String> {
    let cfg = config::Config::load(root)?;
    let manifest = discovery::discover(root)?;
    bundler::write_empty_static_html_rs(root)?;
    let build_id = bundler::build_bundles(root, &manifest, &cfg, false)?;
    println!("[sverust] dev bundle ready (build_id={build_id})");

    let status = Command::new("cargo")
        .arg("run")
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to run `cargo run`: {e}"))?;
    if !status.success() {
        return Err(format!("`cargo run` exited with {status}"));
    }
    Ok(())
}

fn cmd_build(root: &Path) -> Result<(), String> {
    let cfg = config::Config::load(root)?;
    let manifest = discovery::discover(root)?;
    let bin_name = read_bin_name(root)?;

    bundler::write_empty_static_html_rs(root)?;
    let build_id = bundler::build_bundles(root, &manifest, &cfg, true)?;
    println!("[sverust] release bundle ready (build_id={build_id})");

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
        let bin_path = find_built_binary(root, &bin_name)?;
        let status = Command::new(&bin_path)
            .arg("--sverust-build-html")
            .current_dir(root)
            .status()
            .map_err(|e| format!("static HTML generation failed: {e}"))?;
        if !status.success() {
            return Err(format!("`{} --sverust-build-html` exited with {status}", bin_path.display()));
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

    println!("[sverust] Release build complete for `{bin_name}` (build_id={build_id}).");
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

    let res = match args.first().map(String::as_str) {
        Some("new") => {
            let name = args.get(1).map(String::as_str).unwrap_or("my-app");
            template::scaffold(name)
        }
        Some("dev") => cmd_dev(&root),
        Some("build") => cmd_build(&root),
        Some("doctor") => cmd_doctor(&root),
        Some("bundle") => cmd_bundle_only(&root, args.iter().any(|a| a == "--release")),
        Some("help") | Some("-h") | Some("--help") | None => {
            println!("cargo sverust — build single-binary Rust + Axum + Svelte 5 SSR apps");
            println!();
            println!("Commands:");
            println!("  new [name]         Scaffold a new Sverust application");
            println!("  dev                Bundle Svelte 5 assets and run `cargo run`");
            println!("  build              Bundle, generate static HTML, and compile release binary");
            println!("  bundle [--release] Generate dist/ bundles and Rust modules without cargo build");
            println!("  doctor             Validate toolchain, config, dependencies, and routes");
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
