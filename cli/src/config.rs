use serde::Deserialize;
use std::path::Path;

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
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join(".sverust.config");
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!(".sverust.config: failed to read: {e}"))?;
        let cfg: Config =
            toml::from_str(&raw).map_err(|e| format!(".sverust.config: {e}"))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }

    fn validate(&self) -> Result<(), String> {
        let host = self.server.host.as_str();
        if host.is_empty() {
            return Err(".sverust.config: server.host cannot be empty".into());
        }
        if host.contains(':') && !(host.starts_with('[') && host.ends_with(']')) {
            return Err(format!(
                ".sverust.config: server.host `{host}` must not include a port"
            ));
        }
        if !is_valid_locale_tag(&self.i18n.default_locale) {
            return Err(format!(
                ".sverust.config: invalid i18n.default_locale `{}`",
                self.i18n.default_locale
            ));
        }
        for loc in &self.i18n.supported_locales {
            if !is_valid_locale_tag(loc) {
                return Err(format!(
                    ".sverust.config: invalid i18n.supported_locales entry `{loc}` (use hyphens, not underscores)"
                ));
            }
        }
        for p in &self.static_paths {
            if !p.starts_with('/') || p.starts_with("//") || p.contains('?') || p.contains('#') {
                return Err(format!(
                    ".sverust.config: static_paths entry `{p}` must be a local path starting with `/`"
                ));
            }
        }
        Ok(())
    }
}
