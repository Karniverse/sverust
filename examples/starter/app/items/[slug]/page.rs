use axum::extract::Path;
use axum::response::Response;
use serde::Serialize;
use serde_json::json;
use sverust::{Metadata, Page};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ItemProps {
    slug: String,
    title: String,
    summary: String,
    highlights: Vec<&'static str>,
    loaded_by: &'static str,
}

pub(super) async fn load(page: Page, Path(slug): Path<String>) -> Response {
    let (title, summary, highlights) = match slug.as_str() {
        "boa-engine" => (
            "Pure-Rust Boa Worker Pool",
            "Reuses one initialized boa_engine::Context per worker thread so dynamic SSR skips reparsing on every hit.",
            vec![
                "Zero C compiler or prebuilt V8 archive required by default",
                "Starts lazily on the first non-static SSR request",
                "Recovers cleanly if a component throws during render",
            ],
        ),
        "svelte-5" => (
            "Svelte 5 SSR + Hydration",
            "Compiles layouts and pages into real wrapper components for a single seamless SSR and hydration pass.",
            vec![
                "Zero createRawSnippet boundary seams between layout and page",
                "Supports runes ($state, $derived, $props), snippets, and scoped CSS",
                "Soft SPA navigation via data-sverust-link + Accept negotiation",
            ],
        ),
        "static-html" => (
            "Build-Time Static HTML",
            "Concrete loader-free routes (and opted-in static_paths) are rendered at build time and embedded via include_bytes!.",
            vec![
                "Bypasses JS rendering completely on GET/HEAD without query strings",
                "Verifies HTTP 200, no Set-Cookie, no no-store, and safe Vary headers",
                "Disable at runtime with SVERUST_STATIC_HTML=0",
            ],
        ),
        other => {
            if other == "missing" {
                return page.not_found().await;
            }
            return page
                .meta_name("x-sverust-dynamic", "true")
                .render(
                    ItemProps {
                        slug: other.to_string(),
                        title: format!("Dynamic item: {other}"),
                        summary: "Rendered on demand by Rust page.rs + Boa Svelte 5 SSR.".into(),
                        highlights: vec!["XSS-safe auto-escaped output", "No Node.js at runtime"],
                        loaded_by: "Rust page.rs loader",
                    },
                    Metadata::title(format!("{other} — Sverust")),
                )
                .await;
        }
    };

    let props = ItemProps {
        slug: slug.clone(),
        title: title.to_string(),
        summary: summary.to_string(),
        highlights,
        loaded_by: "Rust page.rs loader",
    };
    let meta = Metadata::title(format!("{title} — Sverust")).description(summary);
    let ld = json!({
        "@context": "https://schema.org",
        "@type": "TechArticle",
        "headline": title,
    });

    page.session_independent()
        .meta_name("x-sverust-item", slug)
        .json_ld(&ld)
        .render(props, meta)
        .await
}
