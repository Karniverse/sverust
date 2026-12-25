use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Metadata for a single discovered Svelte 5 page route.
#[derive(Debug, Clone, Copy)]
pub struct PageAsset {
    /// Axum route template (e.g. `"/"`, `"/about"`, `"/items/{slug}"`).
    pub route: &'static str,
    /// Stable component key in the generated server and client bundles.
    pub id: &'static str,
    /// Whether a sibling `page.rs` loader module is registered for this route.
    pub has_loader: bool,
}

/// Embedded JavaScript, CSS, and route metadata produced by `cargo-sverust`.
#[derive(Debug, Clone, Copy)]
pub struct Assets {
    /// Short content hash identifying this build across SSR and soft navigation.
    pub build_id: &'static str,
    /// Bundled Svelte 5 SSR script defining `globalThis.sverustRender`.
    pub server_js: &'static str,
    /// Bundled Svelte 5 client hydration + soft-navigation ESM script bytes.
    pub client_js: &'static [u8],
    /// Content-addressed public path for `client_js`.
    pub client_js_path: &'static str,
    /// Combined CSS bytes (`app/style.css` + extracted component styles).
    pub style_css: &'static [u8],
    /// Content-addressed public path for `style_css`.
    pub style_css_path: &'static str,
    /// Registered page components.
    pub pages: &'static [PageAsset],
    /// True when `app/not-found.svelte` was compiled into the bundle.
    pub has_not_found: bool,
}

impl Assets {
    pub fn find_page(&self, route: &str) -> Option<&'static PageAsset> {
        self.pages.iter().find(|p| p.route == route)
    }
}

/// A single static file from `public/` embedded inside the executable.
#[derive(Debug, Clone, Copy)]
pub struct PublicAsset {
    /// Public URL path (e.g. `"/favicon.ico"`, `"/images/logo.png"`).
    pub path: &'static str,
    /// Raw file contents embedded via `include_bytes!`.
    pub bytes: &'static [u8],
    /// HTTP `Content-Type` header value.
    pub content_type: &'static str,
}

/// A single prerendered static HTML document embedded inside the executable.
#[derive(Debug, Clone, Copy)]
pub struct StaticHtmlEntry {
    pub path: &'static str,
    pub html: &'static [u8],
}

/// Collection of build-time prerendered documents bound to a build ID and origin.
#[derive(Debug, Clone, Copy)]
pub struct StaticHtmlBundle {
    pub build_id: &'static str,
    pub public_url: &'static str,
    pub entries: &'static [StaticHtmlEntry],
}

impl StaticHtmlBundle {
    pub const fn empty() -> Self {
        Self {
            build_id: "",
            public_url: "",
            entries: &[],
        }
    }

    pub fn lookup(&self, path: &str) -> Option<&'static [u8]> {
        self.entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.html)
    }
}

/// JSON manifest written alongside external prerendered HTML files by `App::prerender`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaticDirManifest {
    pub build_id: String,
    pub public_url: String,
    pub files: BTreeMap<String, String>,
}

/// Runtime loader for an external prerendered directory (`manifest.json` + `<sha256>.html`).
#[derive(Debug, Clone)]
pub(crate) struct StaticDir {
    dir: PathBuf,
    files: BTreeMap<String, String>,
}

fn is_safe_static_filename(name: &str) -> bool {
    let Some(hex) = name.strip_suffix(".html") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

impl StaticDir {
    pub(crate) fn load(dir: &Path, expected_build_id: &str, expected_public_url: &str) -> Option<Self> {
        let raw = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
        let manifest: StaticDirManifest = serde_json::from_str(&raw).ok()?;
        if manifest.build_id != expected_build_id {
            return None;
        }
        if manifest.public_url.trim_end_matches('/') != expected_public_url.trim_end_matches('/') {
            return None;
        }
        let files: BTreeMap<String, String> = manifest
            .files
            .into_iter()
            .filter(|(route, file)| route.starts_with('/') && is_safe_static_filename(file))
            .collect();
        if files.is_empty() {
            return None;
        }
        Some(Self {
            dir: dir.to_path_buf(),
            files,
        })
    }

    pub(crate) fn count(&self) -> usize {
        self.files.len()
    }

    pub(crate) async fn read(&self, path: &str) -> Option<Vec<u8>> {
        let file = self.files.get(path)?;
        tokio::fs::read(self.dir.join(file)).await.ok()
    }
}
