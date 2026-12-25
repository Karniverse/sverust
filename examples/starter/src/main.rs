use axum::Json;
use axum::routing::get;
use serde_json::json;
use sverust::{Metadata, RedirectKind};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let app = sverust::app!()
        .layout_metadata(
            "/",
            Metadata::title("Sverust Starter").description("Rust + Axum + Svelte 5 SSR in a single binary"),
        )
        .client_cache(Duration::from_secs(30))
        .redirect("/old/{slug}", "/items/{slug}", RedirectKind::Permanent)
        .api(
            "/api/health",
            get(|| async { Json(json!({ "status": "ok", "engine": "boa", "ui": "svelte-5" })) }),
        );

    app.serve()
}
