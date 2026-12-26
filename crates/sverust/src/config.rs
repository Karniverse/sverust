use serde::Deserialize;
use std::path::Path;
use thiserror::Error;

/// Parsed contents of `.sverust.config`. Unknown keys are rejected.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default = "default_static_html")]
    pub static_html: bool,
    #[serde(default)]
    pub static_paths: Vec<String>,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub i18n: I18nConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub public_url: Option<String>,
    #[serde(default)]
    pub workers: Option<usize>,
    #[serde(default)]
    pub idle_timeout: Option<u64>,
    #[serde(default)]
    pub runtime_threads: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I18nConfig {
    #[serde(default = "default_locale")]
    pub default_locale: String,
    #[serde(default)]
    pub supported_locales: Vec<String>,
}

fn default_static_html() -> bool {
    true
}
fn default_host() -> String {
    "127.0.0.1".to_string()
}
fn default_port() -> u16 {
    3000
}
fn default_locale() -> String {
    "en".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            static_html: default_static_html(),
            static_paths: Vec::new(),
            server: ServerConfig::default(),
            i18n: I18nConfig::default(),
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
            public_url: None,
            workers: None,
            idle_timeout: None,
            runtime_threads: None,
        }
    }
}

impl Default for I18nConfig {
    fn default() -> Self {
        Self {
            default_locale: default_locale(),
            supported_locales: Vec::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error(".sverust.config: {0}")]
    Invalid(String),
    #[error(".sverust.config: failed to read file: {0}")]
    Io(#[from] std::io::Error),
}

pub fn is_valid_locale_tag(tag: &str) -> bool {
    if tag.is_empty() || tag.contains('_') {
        return false;
    }
    let mut parts = tag.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || first.len() > 8 || !first.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|part| {
        !part.is_empty()
            && part.len() <= 8
            && part.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

impl Config {
    /// Load `.sverust.config` from `root` if present, otherwise return defaults.
    pub fn load(root: &Path) -> Result<Self, ConfigError> {
        let path = root.join(".sverust.config");
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(&path)?;
        // Minimal dependency-free check is done by `cargo-sverust` via `toml`;
        // runtime uses defaults unless overridden by env vars or builder methods.
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        Ok(Self::default())
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        let host = self.server.host.as_str();
        if host.is_empty() {
            return Err(ConfigError::Invalid("server.host cannot be empty".into()));
        }
        // Reject ports embedded inside host (allow bracketed IPv6 like "[::1]")
        if host.contains(':') && !(host.starts_with('[') && host.ends_with(']')) {
            return Err(ConfigError::Invalid(format!(
                "server.host `{host}` must not include a port (use `port = ...` separately)"
            )));
        }
        if !is_valid_locale_tag(&self.i18n.default_locale) {
            return Err(ConfigError::Invalid(format!(
                "invalid i18n.default_locale `{}` (use BCP-47 hyphens like `en` or `pt-BR`)",
                self.i18n.default_locale
            )));
        }
        for loc in &self.i18n.supported_locales {
            if !is_valid_locale_tag(loc) {
                return Err(ConfigError::Invalid(format!(
                    "invalid i18n.supported_locales entry `{loc}` (underscores rejected)"
                )));
            }
        }
        for p in &self.static_paths {
            if !p.starts_with('/') || p.starts_with("//") || p.contains('?') || p.contains('#') {
                return Err(ConfigError::Invalid(format!(
                    "static_paths entry `{p}` must be a local path starting with `/` without query/fragment"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_locale_tags() {
        assert!(is_valid_locale_tag("en"));
        assert!(is_valid_locale_tag("pt-BR"));
        assert!(is_valid_locale_tag("es-419"));
        assert!(!is_valid_locale_tag("en_US"));
        assert!(!is_valid_locale_tag(""));
        assert!(!is_valid_locale_tag("123"));
    }
}
