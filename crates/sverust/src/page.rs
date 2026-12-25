use axum::extract::{FromRequestParts, MatchedPath, RawPathParams};
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, VARY};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::time::Duration;

use crate::app::Site;
use crate::document::{DocumentInput, render_html_document, render_soft_nav_json};
use crate::metadata::{HeadTag, Metadata};
use crate::renderer::SsrRequest;
use crate::PAGE_JSON_MEDIA_TYPE;

/// Axum extractor representing the active Svelte 5 page response being built.
pub struct Page {
    site: Site,
    route: String,
    path: String,
    locale: String,
    params: BTreeMap<String, String>,
    is_soft_nav: bool,
    extra_meta: Vec<HeadTag>,
    json_ld: Vec<serde_json::Value>,
    session_independent: bool,
    server_only: bool,
    cache_control: Option<HeaderValue>,
    client_cache: Option<Duration>,
}

impl FromRequestParts<Site> for Page {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, site: &Site) -> Result<Self, Self::Rejection> {
        let route = parts
            .extensions
            .get::<MatchedPath>()
            .map(|p| p.as_str().to_string())
            .unwrap_or_else(|| parts.uri.path().to_string());
        let path = parts.uri.path().to_string();

        let mut params = BTreeMap::new();
        if let Ok(raw) = RawPathParams::from_request_parts(parts, site).await {
            for (k, v) in raw.iter() {
                let decoded = percent_encoding::percent_decode_str(v)
                    .decode_utf8_lossy()
                    .into_owned();
                params.insert(k.to_string(), decoded);
            }
        }

        let locale = params
            .get("locale")
            .cloned()
            .unwrap_or_else(|| site.default_locale().to_string());

        let is_soft_nav = parts
            .headers
            .get(ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains(PAGE_JSON_MEDIA_TYPE));

        Ok(Self {
            site: site.clone(),
            route,
            path,
            locale,
            params,
            is_soft_nav,
            extra_meta: Vec::new(),
            json_ld: Vec::new(),
            session_independent: false,
            server_only: false,
            cache_control: None,
            client_cache: None,
        })
    }
}

impl Page {
    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn params(&self) -> &BTreeMap<String, String> {
        &self.params
    }

    pub fn lang(mut self, tag: &str) -> Self {
        self.locale = tag.to_string();
        self
    }

    pub fn meta_name(mut self, name: impl Into<String>, content: impl Into<String>) -> Self {
        self.extra_meta.push(HeadTag {
            kind: "name",
            key: name.into(),
            content: content.into(),
        });
        self
    }

    pub fn meta_property(mut self, property: impl Into<String>, content: impl Into<String>) -> Self {
        self.extra_meta.push(HeadTag {
            kind: "property",
            key: property.into(),
            content: content.into(),
        });
        self
    }

    pub fn json_ld(mut self, value: &serde_json::Value) -> Self {
        self.json_ld.push(value.clone());
        self
    }

    /// Mark the rendered response identical across sessions (required for client cache and `static_paths`).
    pub fn session_independent(mut self) -> Self {
        self.session_independent = true;
        self
    }

    /// Emit zero JavaScript for this page (no hydration payload, client bundle, or SSE).
    pub fn server_only(mut self) -> Self {
        self.server_only = true;
        self
    }

    pub fn cache_control(mut self, value: HeaderValue) -> Self {
        self.cache_control = Some(value);
        self
    }

    pub fn client_cache(mut self, duration: Duration) -> Self {
        self.client_cache = Some(duration);
        self
    }

    pub fn is_valid_locale(&self) -> bool {
        if let Some(loc) = self.params.get("locale") {
            self.site.is_supported_locale(loc)
        } else {
            true
        }
    }

    pub async fn render<T: Serialize>(self, props: T, metadata: Metadata) -> Response {
        if !self.is_valid_locale() {
            return self.not_found().await;
        }
        let Some(page_asset) = self.site.assets().find_page(&self.route) else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("No compiled Svelte page for route `{}`", self.route),
            )
                .into_response();
        };
        let props_json = match serde_json::to_value(props) {
            Ok(v) => v,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to serialize page props: {e}"),
                )
                    .into_response();
            }
        };
        self.render_inner(page_asset.id, props_json, metadata, StatusCode::OK)
            .await
    }

    pub async fn not_found(self) -> Response {
        let mut meta = Metadata::title("Not Found").robots("noindex");
        meta.canonical = None;

        let props_json = serde_json::json!({ "path": self.path });
        if self.site.assets().has_not_found {
            self.render_inner("__not_found", props_json, meta, StatusCode::NOT_FOUND)
                .await
        } else {
            let html = format!(
                "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"robots\" content=\"noindex\"><title>404 Not Found</title></head><body><h1>404</h1></body></html>",
                crate::metadata::escape_html(&self.locale)
            );
            (
                StatusCode::NOT_FOUND,
                [(CONTENT_TYPE, "text/html; charset=utf-8")],
                html,
            )
                .into_response()
        }
    }

    pub(crate) async fn render_file_page(self) -> Response {
        if !self.is_valid_locale() {
            return self.not_found().await;
        }
        let props = serde_json::json!({ "params": self.params });
        self.session_independent()
            .render(props, Metadata::default())
            .await
    }

    async fn render_inner(
        self,
        id: &str,
        props: serde_json::Value,
        metadata: Metadata,
        status: StatusCode,
    ) -> Response {
        // Reject soft-nav on server_only pages so client performs a full document load.
        if self.is_soft_nav && self.server_only {
            return StatusCode::NO_CONTENT.into_response();
        }

        let _permit = match self.site.acquire_page_permit().await {
            Ok(p) => p,
            Err(()) => {
                return (StatusCode::SERVICE_UNAVAILABLE, "Server busy").into_response();
            }
        };

        let merged_meta = self.site.merged_metadata(&self.route, &metadata);
        let cache_duration = self
            .client_cache
            .unwrap_or_else(|| self.site.default_client_cache());
        let cache_control = self
            .cache_control
            .clone()
            .unwrap_or_else(|| HeaderValue::from_static("private"));
        let cc_allows_reuse = cache_control
            .to_str()
            .map(|s| {
                let l = s.to_ascii_lowercase();
                !l.contains("no-store") && !l.contains("no-cache")
            })
            .unwrap_or(false);
        let cache_seconds = if self.session_independent && cc_allows_reuse && status == StatusCode::OK {
            cache_duration.as_secs()
        } else {
            0
        };

        let ssr_req = SsrRequest {
            id: id.to_string(),
            props: props.clone(),
            meta: crate::renderer::SsrMeta {
                path: self.path.clone(),
                locale: self.locale.clone(),
                params: self.params.clone(),
            },
        };

        let ssr_out = match self.site.renderer().render(&ssr_req).await {
            Ok(out) => out,
            Err(e) => {
                eprintln!("[sverust] SSR error on `{}`: {e}", self.path);
                return (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response();
            }
        };

        let doc_input = DocumentInput {
            assets: self.site.assets(),
            public_url: self.site.public_url(),
            id,
            route: &self.route,
            path: &self.path,
            lang: &self.locale,
            params: &self.params,
            props: &props,
            metadata: &merged_meta,
            extra_meta: &self.extra_meta,
            json_ld: &self.json_ld,
            ssr_head: &ssr_out.head,
            ssr_body: &ssr_out.body,
            server_only: self.server_only,
            cache_seconds,
            status: status.as_u16(),
        };

        let mut resp = if self.is_soft_nav {
            let payload = render_soft_nav_json(&doc_input);
            match serde_json::to_string(&payload) {
                Ok(body) => (
                    status,
                    [(CONTENT_TYPE, PAGE_JSON_MEDIA_TYPE)],
                    body,
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Failed to serialize navigation JSON: {e}"),
                )
                    .into_response(),
            }
        } else {
            let html = render_html_document(&doc_input);
            (
                status,
                [(CONTENT_TYPE, "text/html; charset=utf-8")],
                html,
            )
                .into_response()
        };

        resp.headers_mut().insert(CACHE_CONTROL, cache_control);
        resp.headers_mut()
            .insert(VARY, HeaderValue::from_static("Accept"));
        resp
    }
}
