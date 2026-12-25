use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Npm,
    Bun,
    Pnpm,
    Yarn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmChoice {
    Use(PackageManager),
    Skip,
}

impl PackageManager {
    pub fn name(self) -> &'static str {
        match self {
            PackageManager::Npm => "npm",
            PackageManager::Bun => "bun",
            PackageManager::Pnpm => "pnpm",
            PackageManager::Yarn => "yarn",
        }
    }

    pub fn from_name(raw: &str) -> Option<PmChoice> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "npm" => Some(PmChoice::Use(PackageManager::Npm)),
            "bun" => Some(PmChoice::Use(PackageManager::Bun)),
            "pnpm" => Some(PmChoice::Use(PackageManager::Pnpm)),
            "yarn" => Some(PmChoice::Use(PackageManager::Yarn)),
            "none" | "skip" | "no" | "no-install" => Some(PmChoice::Skip),
            _ => None,
        }
    }

    fn candidate_bins(self) -> &'static [&'static str] {
        if cfg!(windows) {
            match self {
                PackageManager::Npm => &["npm.cmd", "npm.exe", "npm"],
                PackageManager::Bun => &["bun.exe", "bun"],
                PackageManager::Pnpm => &["pnpm.cmd", "pnpm.exe", "pnpm"],
                PackageManager::Yarn => &["yarn.cmd", "yarn.exe", "yarn"],
            }
        } else {
            match self {
                PackageManager::Npm => &["npm"],
                PackageManager::Bun => &["bun"],
                PackageManager::Pnpm => &["pnpm"],
                PackageManager::Yarn => &["yarn"],
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsRuntime {
    Node,
    Bun,
}

impl JsRuntime {
    pub fn name(self) -> &'static str {
        match self {
            JsRuntime::Node => "node",
            JsRuntime::Bun => "bun",
        }
    }

    fn executable(self) -> &'static str {
        if cfg!(windows) {
            match self {
                JsRuntime::Node => "node.exe",
                JsRuntime::Bun => "bun.exe",
            }
        } else {
            self.name()
        }
    }
}

fn find_on_path(candidates: &[&str]) -> Option<std::path::PathBuf> {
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

pub fn detect_installed_pms() -> Vec<PackageManager> {
    let mut out = Vec::new();
    for pm in [
        PackageManager::Npm,
        PackageManager::Bun,
        PackageManager::Pnpm,
        PackageManager::Yarn,
    ] {
        if find_on_path(pm.candidate_bins()).is_some() {
            out.push(pm);
        }
    }
    out
}

pub fn detect_installed_runtimes() -> Vec<JsRuntime> {
    let mut out = Vec::new();
    if find_on_path(if cfg!(windows) { &["node.exe", "node"] } else { &["node"] }).is_some() {
        out.push(JsRuntime::Node);
    }
    if find_on_path(if cfg!(windows) { &["bun.exe", "bun"] } else { &["bun"] }).is_some() {
        out.push(JsRuntime::Bun);
    }
    out
}

/// Choose the JS runtime used to run `dist/build.mjs` (`svelte/compiler` + `esbuild`).
/// Prefers `node` when available (or `bun` when a Bun lockfile exists and `node` is absent).
pub fn select_js_runtime(root: &Path) -> Result<JsRuntime, String> {
    let has_node = find_on_path(if cfg!(windows) { &["node.exe", "node"] } else { &["node"] }).is_some();
    let has_bun = find_on_path(if cfg!(windows) { &["bun.exe", "bun"] } else { &["bun"] }).is_some();
    let prefers_bun = root.join("bun.lock").is_file() || root.join("bun.lockb").is_file();

    if prefers_bun && has_bun {
        return Ok(JsRuntime::Bun);
    }
    if has_node {
        return Ok(JsRuntime::Node);
    }
    if has_bun {
        return Ok(JsRuntime::Bun);
    }
    Err("no JS build runtime found on PATH (install Node.js or Bun to compile Svelte 5 assets)".into())
}

pub fn detect_project_pm(root: &Path) -> Option<PackageManager> {
    if root.join("bun.lock").is_file() || root.join("bun.lockb").is_file() {
        return Some(PackageManager::Bun);
    }
    if root.join("pnpm-lock.yaml").is_file() {
        return Some(PackageManager::Pnpm);
    }
    if root.join("yarn.lock").is_file() {
        return Some(PackageManager::Yarn);
    }
    if root.join("package-lock.json").is_file() {
        return Some(PackageManager::Npm);
    }
    if let Ok(raw) = std::fs::read_to_string(root.join("package.json"))
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
        && let Some(pm_field) = val.get("packageManager").and_then(|v| v.as_str())
    {
        let name = pm_field.split('@').next().unwrap_or(pm_field);
        if let Some(PmChoice::Use(pm)) = PackageManager::from_name(name) {
            return Some(pm);
        }
    }
    None
}

pub fn default_choice(available: &[PackageManager], preferred: Option<PackageManager>) -> PmChoice {
    if let Some(pref) = preferred
        && available.contains(&pref)
    {
        return PmChoice::Use(pref);
    }
    // Always default to npm on Enter when npm is installed.
    if available.contains(&PackageManager::Npm) {
        return PmChoice::Use(PackageManager::Npm);
    }
    available
        .first()
        .copied()
        .map(PmChoice::Use)
        .unwrap_or(PmChoice::Skip)
}

pub fn parse_pm_selection(
    input: &str,
    available: &[PackageManager],
    default: PmChoice,
) -> Result<PmChoice, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(default);
    }
    if let Ok(idx) = trimmed.parse::<usize>() {
        if idx >= 1 && idx <= available.len() {
            return Ok(PmChoice::Use(available[idx - 1]));
        }
        if idx == available.len() + 1 {
            return Ok(PmChoice::Skip);
        }
        return Err(format!("invalid selection `{trimmed}`"));
    }
    if let Some(choice) = PackageManager::from_name(trimmed) {
        if let PmChoice::Use(pm) = choice
            && !available.contains(&pm)
        {
            return Err(format!(
                "`{}` was not found on PATH (detected: {})",
                pm.name(),
                if available.is_empty() {
                    "none".to_string()
                } else {
                    available
                        .iter()
                        .map(|p| p.name())
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            ));
        }
        return Ok(choice);
    }
    Err(format!(
        "invalid selection `{trimmed}` (enter a number, npm, bun, pnpm, yarn, or skip)"
    ))
}

pub fn choose_package_manager(
    root: &Path,
    explicit: Option<PmChoice>,
    no_install: bool,
    assume_yes: bool,
    prefer_lockfile: bool,
    context_label: &str,
) -> Result<PmChoice, String> {
    if no_install {
        return Ok(PmChoice::Skip);
    }
    if let Some(choice) = explicit {
        return Ok(choice);
    }

    let available = detect_installed_pms();
    if available.is_empty() {
        println!("[sverust] No JS package manager (npm/bun/pnpm/yarn) found on PATH; skipping install.");
        return Ok(PmChoice::Skip);
    }

    let preferred = if prefer_lockfile {
        detect_project_pm(root)
    } else {
        None
    };
    let default = default_choice(&available, preferred);

    if assume_yes || !io::stdin().is_terminal() {
        return Ok(default);
    }

    println!();
    println!("{context_label}");
    let mut default_idx = available.len() + 1;
    for (i, pm) in available.iter().enumerate() {
        let is_default = default == PmChoice::Use(*pm);
        if is_default {
            default_idx = i + 1;
        }
        let tag = if is_default { " (default)" } else { "" };
        println!("  [{}] {:<5} [detected]{tag}", i + 1, pm.name());
    }
    let skip_tag = if default == PmChoice::Skip {
        " (default)"
    } else {
        ""
    };
    println!(
        "  [{}] skip  (install later — or pass --no-install){skip_tag}",
        available.len() + 1
    );
    println!("  Tip: pass --pm <npm|bun|pnpm|yarn|none>, --no-install, or -y to skip this prompt.");

    loop {
        print!("Select [{default_idx}]: ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|e| format!("failed to read input: {e}"))?;
        match parse_pm_selection(&line, &available, default) {
            Ok(choice) => return Ok(choice),
            Err(msg) => eprintln!("  {msg}"),
        }
    }
}

pub fn run_install(root: &Path, pm: PackageManager) -> Result<(), String> {
    let bin = find_on_path(pm.candidate_bins()).unwrap_or_else(|| {
        std::path::PathBuf::from(pm.candidate_bins()[0])
    });
    println!("[sverust] Running `{} install`...", pm.name());
    let status = Command::new(&bin)
        .arg("install")
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to run `{} install`: {e}", pm.name()))?;
    if !status.success() {
        return Err(format!("`{} install` exited with {status}", pm.name()));
    }
    Ok(())
}

pub fn run_build_script(root: &Path, pm: PackageManager) -> Result<(), String> {
    let bin = find_on_path(pm.candidate_bins()).unwrap_or_else(|| {
        std::path::PathBuf::from(pm.candidate_bins()[0])
    });
    println!("[sverust] Running `{} run build`...", pm.name());
    let status = Command::new(&bin)
        .args(["run", "build"])
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to run `{} run build`: {e}", pm.name()))?;
    if !status.success() {
        return Err(format!("`{} run build` exited with {status}", pm.name()));
    }
    Ok(())
}

pub fn runtime_command(runtime: JsRuntime) -> Command {
    let bin = find_on_path(&[runtime.executable(), runtime.name()])
        .unwrap_or_else(|| std::path::PathBuf::from(runtime.name()));
    Command::new(bin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_npm_when_available() {
        let avail = vec![PackageManager::Bun, PackageManager::Npm, PackageManager::Pnpm];
        assert_eq!(default_choice(&avail, None), PmChoice::Use(PackageManager::Npm));
        assert_eq!(
            default_choice(&avail, Some(PackageManager::Bun)),
            PmChoice::Use(PackageManager::Bun)
        );
        assert_eq!(
            default_choice(&[PackageManager::Bun], None),
            PmChoice::Use(PackageManager::Bun)
        );
        assert_eq!(default_choice(&[], None), PmChoice::Skip);
    }

    #[test]
    fn parses_numeric_named_and_skip_selections() {
        let avail = vec![PackageManager::Npm, PackageManager::Bun];
        let def = PmChoice::Use(PackageManager::Npm);
        assert_eq!(parse_pm_selection("", &avail, def).unwrap(), def);
        assert_eq!(
            parse_pm_selection("2", &avail, def).unwrap(),
            PmChoice::Use(PackageManager::Bun)
        );
        assert_eq!(parse_pm_selection("3", &avail, def).unwrap(), PmChoice::Skip);
        assert_eq!(
            parse_pm_selection("bun", &avail, def).unwrap(),
            PmChoice::Use(PackageManager::Bun)
        );
        assert_eq!(parse_pm_selection("skip", &avail, def).unwrap(), PmChoice::Skip);
        assert!(parse_pm_selection("yarn", &avail, def).is_err());
        assert!(parse_pm_selection("99", &avail, def).is_err());
    }
}
