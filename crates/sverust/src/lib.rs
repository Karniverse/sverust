mod app;
mod assets;
mod config;
#[cfg(feature = "desktop")]
mod desktop;
mod document;
mod macros;
mod metadata;
mod page;
mod redirect;
mod renderer;
mod revalidation;

pub use app::{App, Site};
pub use assets::{Assets, PageAsset, PublicAsset, StaticDirManifest, StaticHtmlBundle, StaticHtmlEntry};
pub use config::{Config, ConfigError, I18nConfig, ServerConfig};
#[cfg(feature = "desktop")]
pub use desktop::DesktopOptions;
pub use metadata::Metadata;
pub use page::Page;
pub use redirect::{InvalidRedirect, RedirectKind};
pub use renderer::{
    DEFAULT_IDLE_TIMEOUT, SsrError, SsrMeta, SsrOutput, SsrRequest, SsrWorkerPool, render,
};
pub use revalidation::{InvalidRevalidationPath, Revalidator};

/// Recommended worker thread stack size (8 MiB) for JS parsing and SSR evaluation.
pub const SSR_STACK_SIZE: usize = 8 * 1024 * 1024;

/// Content-negotiation media type used by soft navigation fetches.
pub const PAGE_JSON_MEDIA_TYPE: &str = "application/vnd.sverust.page+json";

/// Reserved SSE path for on-demand client cache revalidation.
pub const REVALIDATION_PATH: &str = "/_sverust/revalidation";

/// Re-export crates used by generated `app!()` / `assets!()` code so user crates need fewer deps.
pub mod __private {
    pub use axum;
    pub use serde_json;
}
