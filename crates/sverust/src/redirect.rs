use axum::http::StatusCode;
use std::collections::HashSet;
use thiserror::Error;

/// HTTP redirect status class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedirectKind {
    /// 307 Temporary Redirect (preserves method and body).
    Temporary,
    /// 308 Permanent Redirect (preserves method and body).
    Permanent,
    /// 303 See Other (switch client to GET after POST).
    SeeOther,
}

impl RedirectKind {
    pub fn status(self) -> StatusCode {
        match self {
            Self::Temporary => StatusCode::TEMPORARY_REDIRECT,
            Self::Permanent => StatusCode::PERMANENT_REDIRECT,
            Self::SeeOther => StatusCode::SEE_OTHER,
        }
    }
}

#[derive(Debug, Error)]
#[error("invalid redirect `{source_path}` -> `{destination}`: {reason}")]
pub struct InvalidRedirect {
    pub source_path: String,
    pub destination: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub(crate) struct RedirectRule {
    pub source: String,
    pub destination: String,
    pub kind: RedirectKind,
}

fn extract_params(pattern: &str) -> Result<Vec<String>, String> {
    let mut params = Vec::new();
    for seg in pattern.split('/') {
        if seg.starts_with('{') && seg.ends_with('}') {
            let inner = &seg[1..seg.len() - 1];
            if inner.starts_with('*') {
                return Err("catch-all `{*rest}` captures are not supported in redirects".into());
            }
            if inner.is_empty()
                || !inner
                    .bytes()
                    .next()
                    .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                || !inner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err(format!("invalid capture segment `{seg}`"));
            }
            params.push(inner.to_string());
        } else if seg.contains('{') || seg.contains('}') {
            return Err(format!("captures must occupy a full path segment: `{seg}`"));
        }
    }
    Ok(params)
}

pub(crate) fn validate_redirect(
    source: &str,
    destination: &str,
) -> Result<(), InvalidRedirect> {
    let err = |reason: String| InvalidRedirect {
        source_path: source.to_string(),
        destination: destination.to_string(),
        reason,
    };

    if !source.starts_with('/') {
        return Err(err("source must start with `/`".into()));
    }
    if !destination.starts_with('/') || destination.starts_with("//") {
        return Err(err("destination must be a local path starting with `/` (not `//`)".into()));
    }
    if destination.contains(['?', '#', '\\']) || destination.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err(err("destination must not contain `?`, `#`, `\\`, or control characters".into()));
    }
    if destination.split('/').any(|seg| seg == "..") {
        return Err(err("destination must not contain `..` segments".into()));
    }

    let src_params = extract_params(source).map_err(err)?;
    let dst_params = extract_params(destination).map_err(err)?;
    let src_set: HashSet<&str> = src_params.iter().map(String::as_str).collect();
    for p in &dst_params {
        if !src_set.contains(p.as_str()) {
            return Err(err(format!(
                "destination capture `{{{p}}}` is missing from source pattern"
            )));
        }
    }
    Ok(())
}

pub(crate) fn build_location(
    destination: &str,
    params: &[(String, String)],
    query: Option<&str>,
) -> String {
    let mut loc = destination.to_string();
    for (name, val) in params {
        loc = loc.replace(&format!("{{{name}}}"), val);
    }
    if let Some(q) = query
        && !q.is_empty()
    {
        loc.push('?');
        loc.push_str(q);
    }
    loc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_builds_location() {
        assert!(validate_redirect("/old/{slug}", "/items/{slug}").is_ok());
        assert!(validate_redirect("/old/{*rest}", "/items/{*rest}").is_err());
        assert!(validate_redirect("/old", "https://evil.example").is_err());
        assert!(validate_redirect("/old", "//evil.example").is_err());
        assert!(validate_redirect("/old", "/items/../secret").is_err());
        assert_eq!(
            build_location(
                "/items/{slug}",
                &[("slug".into(), "hello%20world".into())],
                Some("ref=home"),
            ),
            "/items/hello%20world?ref=home"
        );
    }
}
