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
