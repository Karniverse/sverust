//! Single-binary server-rendered **Svelte 5** applications on **Rust + Axum 0.8**
//! with a reused-context pure-Rust **Boa** worker pool (and optional zero-port
//! desktop window mode via `wry` + `tao`).
//!
//! # Cargo Features
//!
//! - `boa` *(default)* — pure-Rust `boa_engine 0.22.0` SSR worker pool (no C compiler or V8 download).
//! - `boa-intl` — enables bundled ECMA-402 `Intl` data inside Boa.
//! - `desktop` — off-by-default native WebView window mode (`DesktopOptions`,
//!   `App::serve_desktop`, `App::serve_desktop_with`) with **zero open network ports**.
//! - `compression` — opt-in `gzip` + `brotli` HTTP response compression via `tower-http`
//!   (automatically skips `text/event-stream` SSE responses).
//!
//! # Prerequisites by Target / OS
//!
//! - **CLI & Server app:** Rust toolchain (edition 2024) + Node.js or Bun at build time only;
//!   production deploys as a single native executable with zero JS runtime.
//! - **Windows desktop (`features = ["desktop"]` / `pack --desktop`):** MSVC Build Tools
//!   (*Desktop development with C++* / Windows SDK) + Microsoft Edge WebView2 Runtime
//!   (preinstalled on Windows 11 & most Windows 10). Runs unsigned locally; optional
//!   `signtool` + trusted certificate to suppress SmartScreen for public distribution.
//! - **Linux desktop:** `libgtk-3-dev` + `libwebkit2gtk-4.1-dev` (plus
//!   `libayatana-appindicator3-dev` or `libappindicator3-dev` for `pack --desktop` tray);
//!   Arch: `gtk3 webkit2gtk-4.1 libayatana-appindicator`.
//! - **macOS desktop:** Xcode Command Line Tools (`xcode-select --install`); uses built-in WKWebView.
//! - **Static Linux cross-compile (`*-musl`):** `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`
//!   (bundled `rust-lld` works for pure Rust; add `zig` + `cargo-zigbuild` for C crates like `ring`/SQLite).
//! - **Android APK (`cargo sverust pack --android`):** JDK 17+ (`javac`, `jar`, `keytool`,
//!   `JAVA_HOME`) + Android SDK (`build-tools` w/ `aapt2`/`d8`/`zipalign`/`apksigner` and
//!   `platforms/android-*/android.jar`, `ANDROID_HOME`) — no Gradle, NDK, or Android Studio required.
//!   Auto-signed (v2 + v3) via a persistent debug keystore unless `--keystore` is supplied.
//! - **Note on `cargo sverust pack`:** `--no-build`, single self-contained `.html` files, and
//!   `http(s)://` URLs require **no** Node.js or Bun.
//!
//! Full documentation: <https://github.com/Karniverse/sverust/tree/main/docs>.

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
