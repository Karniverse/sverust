use serde::Serialize;
use std::collections::BTreeMap;
use url::Url;

use crate::assets::Assets;
use crate::metadata::{HeadTag, Metadata, escape_html, escape_json_for_script};
use crate::REVALIDATION_PATH;

pub struct DocumentInput<'a> {
    pub assets: &'a Assets,
    pub build_id: &'a str,
    pub public_url: &'a Url,
    pub id: &'a str,
    pub route: &'a str,
    pub path: &'a str,
    pub lang: &'a str,
    pub params: &'a BTreeMap<String, String>,
    pub props: &'a serde_json::Value,
    pub metadata: &'a Metadata,
    pub extra_meta: &'a [HeadTag],
    pub json_ld: &'a [serde_json::Value],
    pub ssr_head: &'a str,
    pub ssr_body: &'a str,
    pub server_only: bool,
    pub cache_seconds: u64,
    pub status: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftNavPayload<'a> {
    pub build_id: &'a str,
    pub id: &'a str,
    pub route: &'a str,
    pub path: &'a str,
    pub lang: &'a str,
    pub params: &'a BTreeMap<String, String>,
    pub props: &'a serde_json::Value,
    pub title: Option<&'a str>,
    pub meta_tags: Vec<HeadTag>,
    pub json_ld: &'a [serde_json::Value],
    pub ssr_head: String,
    pub status: u16,
    pub cache_seconds: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientBootstrap<'a> {
    build_id: &'a str,
    id: &'a str,
    path: &'a str,
    lang: &'a str,
    params: &'a BTreeMap<String, String>,
    props: &'a serde_json::Value,
    cache_seconds: u64,
    revalidation_url: &'static str,
}

/// Remove `<title>...</title>` from Svelte `<svelte:head>` when Rust metadata overrides it.
fn strip_title_tag(head: &str) -> String {
    let lower = head.to_ascii_lowercase();
    let Some(start) = lower.find("<title") else {
        return head.to_string();
    };
    let Some(end_rel) = lower[start..].find("</title>") else {
        return head.to_string();
    };
    let end = start + end_rel + "</title>".len();
    let mut out = String::with_capacity(head.len() - (end - start));
    out.push_str(&head[..start]);
    out.push_str(&head[end..]);
    out
}

fn collect_meta_tags(metadata: &Metadata, extra: &[HeadTag], public_url: &Url) -> Vec<HeadTag> {
    let mut tags = Vec::new();
    if let Some(desc) = &metadata.description {
        tags.push(HeadTag {
            kind: "name",
            key: "description".into(),
            content: desc.clone(),
        });
    }
    if let Some(robots) = &metadata.robots {
        tags.push(HeadTag {
            kind: "name",
            key: "robots".into(),
            content: robots.clone(),
        });
    }
    if let Some(og_title) = metadata.og_title.as_deref().or(metadata.title.as_deref()) {
        tags.push(HeadTag {
            kind: "property",
            key: "og:title".into(),
            content: og_title.to_string(),
        });
    }
    if let Some(og_desc) = metadata
        .og_description
        .as_deref()
        .or(metadata.description.as_deref())
    {
        tags.push(HeadTag {
            kind: "property",
            key: "og:description".into(),
            content: og_desc.to_string(),
        });
    }
    if let Some(og_image) = &metadata.og_image {
        tags.push(HeadTag {
            kind: "property",
            key: "og:image".into(),
            content: Metadata::resolve_url(og_image, public_url),
        });
    }
    tags.extend(extra.iter().cloned());
    tags
}

pub fn render_html_document(input: &DocumentInput<'_>) -> String {
    let mut html = String::with_capacity(input.ssr_body.len() + 1024);
    html.push_str("<!doctype html><html lang=\"");
    html.push_str(&escape_html(input.lang));
    html.push_str("\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");

    let ssr_head = if let Some(title) = &input.metadata.title {
        html.push_str("<title>");
        html.push_str(&escape_html(title));
        html.push_str("</title>");
        strip_title_tag(input.ssr_head)
    } else {
        input.ssr_head.to_string()
    };

    if let Some(canonical) = &input.metadata.canonical {
        let href = Metadata::resolve_url(canonical, input.public_url);
        html.push_str("<link data-sverust-head rel=\"canonical\" href=\"");
        html.push_str(&escape_html(&href));
        html.push_str("\">");
    }

    for tag in collect_meta_tags(input.metadata, input.extra_meta, input.public_url) {
        html.push_str("<meta data-sverust-head ");
        html.push_str(tag.kind);
        html.push_str("=\"");
        html.push_str(&escape_html(&tag.key));
        html.push_str("\" content=\"");
        html.push_str(&escape_html(&tag.content));
        html.push_str("\">");
    }

    for ld in input.json_ld {
        if let Ok(json) = serde_json::to_string(ld) {
            html.push_str("<script data-sverust-head type=\"application/ld+json\">");
            html.push_str(&escape_json_for_script(&json));
            html.push_str("</script>");
        }
    }

    html.push_str(&ssr_head);
    html.push_str("<link rel=\"stylesheet\" href=\"");
    html.push_str(input.assets.style_css_path);
    html.push_str("\">");
    if !input.server_only {
        html.push_str("<link rel=\"modulepreload\" href=\"");
        html.push_str(input.assets.client_js_path);
        html.push_str("\">");
    }
    html.push_str("</head><body><div id=\"__sverust_app\">");
    html.push_str(input.ssr_body);
    html.push_str("</div>");

    if !input.server_only {
        let bootstrap = ClientBootstrap {
            build_id: input.build_id,
            id: input.id,
            path: input.path,
            lang: input.lang,
            params: input.params,
            props: input.props,
            cache_seconds: input.cache_seconds,
            revalidation_url: REVALIDATION_PATH,
        };
        if let Ok(json) = serde_json::to_string(&bootstrap) {
            html.push_str("<script id=\"__sverust_data\" type=\"application/json\">");
            html.push_str(&escape_json_for_script(&json));
            html.push_str("</script><script type=\"module\" src=\"");
            html.push_str(input.assets.client_js_path);
            html.push_str("\"></script>");
        }
    }

    html.push_str("</body></html>");
    html
}

pub fn render_soft_nav_json<'a>(input: &'a DocumentInput<'a>) -> SoftNavPayload<'a> {
    let ssr_head = if input.metadata.title.is_some() {
        strip_title_tag(input.ssr_head)
    } else {
        input.ssr_head.to_string()
    };

    SoftNavPayload {
        build_id: input.build_id,
        id: input.id,
        route: input.route,
        path: input.path,
        lang: input.lang,
        params: input.params,
        props: input.props,
        title: input.metadata.title.as_deref(),
        meta_tags: collect_meta_tags(input.metadata, input.extra_meta, input.public_url),
        json_ld: input.json_ld,
        ssr_head,
        status: input.status,
        cache_seconds: input.cache_seconds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_svelte_title_when_rust_overrides() {
        let out = strip_title_tag(r#"<meta name="a" content="b"><title>Old</title><meta name="c" content="d">"#);
        assert_eq!(out, r#"<meta name="a" content="b"><meta name="c" content="d">"#);
    }
}
