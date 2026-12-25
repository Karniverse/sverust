use serde::{Deserialize, Serialize};
use url::Url;

/// Page SEO & social metadata. Plain text fields are automatically HTML-escaped.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub description: Option<String>,
    pub canonical: Option<String>,
    pub robots: Option<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub og_image: Option<String>,
}

impl Metadata {
    pub fn title(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            ..Default::default()
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn canonical(mut self, canonical: impl Into<String>) -> Self {
        self.canonical = Some(canonical.into());
        self
    }

    pub fn robots(mut self, robots: impl Into<String>) -> Self {
        self.robots = Some(robots.into());
        self
    }

    pub fn og_image(mut self, og_image: impl Into<String>) -> Self {
        self.og_image = Some(og_image.into());
        self
    }

    /// Overlay `child` onto `self`; any `Some` field in `child` replaces `self`.
    pub fn merge(&self, child: &Metadata) -> Metadata {
        Metadata {
            title: child.title.clone().or_else(|| self.title.clone()),
            description: child
                .description
                .clone()
                .or_else(|| self.description.clone()),
            canonical: child.canonical.clone().or_else(|| self.canonical.clone()),
            robots: child.robots.clone().or_else(|| self.robots.clone()),
            og_title: child.og_title.clone().or_else(|| self.og_title.clone()),
            og_description: child
                .og_description
                .clone()
                .or_else(|| self.og_description.clone()),
            og_image: child.og_image.clone().or_else(|| self.og_image.clone()),
        }
    }

    pub fn resolve_url(raw: &str, public_url: &Url) -> String {
        if raw.starts_with("http://") || raw.starts_with("https://") {
            raw.to_string()
        } else {
            public_url
                .join(raw)
                .map(|u| u.to_string())
                .unwrap_or_else(|_| raw.to_string())
        }
    }
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_json_for_script(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

#[derive(Debug, Clone, Serialize)]
pub struct HeadTag {
    pub kind: &'static str, // "name" | "property"
    pub key: String,
    pub content: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_only_some_fields() {
        let base = Metadata::title("Site").description("Base desc");
        let page = Metadata::title("About");
        let merged = base.merge(&page);
        assert_eq!(merged.title.as_deref(), Some("About"));
        assert_eq!(merged.description.as_deref(), Some("Base desc"));
    }

    #[test]
    fn escapes_script_breakouts() {
        let s = escape_json_for_script(r#"{"x":"</script>"}"#);
        assert!(!s.contains("</script>"));
        assert!(s.contains("\\u003c/script>"));
    }
}
