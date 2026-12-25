use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DiscoveredPage {
    /// Axum route template, e.g. `/`, `/about`, `/items/{slug}`
    pub route: String,
    /// Stable JS/filename identifier, e.g. `home`, `about`, `items__slug`
    pub id: String,
    /// Path relative to app root with forward slashes, e.g. `app/items/[slug]/page.svelte`
    pub page_rel: String,
    /// Optional sibling `page.rs` relative path with forward slashes
    pub loader_rel: Option<String>,
    /// Ancestor `layout.svelte` files ordered outermost -> innermost
    pub layouts_rel: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PublicFile {
    /// Public URL path, e.g. `/favicon.ico`, `/images/logo.png`
    pub url_path: String,
    /// Path relative to app root with forward slashes, e.g. `public/favicon.ico`
    pub rel_path: String,
    /// Detected MIME type
    pub content_type: &'static str,
}

#[derive(Debug, Clone)]
pub struct AppManifest {
    pub pages: Vec<DiscoveredPage>,
    pub public_files: Vec<PublicFile>,
    pub not_found_rel: Option<String>,
    pub not_found_layouts_rel: Vec<String>,
}

fn to_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn validate_param_name(name: &str, seg: &str) -> Result<(), String> {
    if name.starts_with("...") {
        return Err(format!(
            "catch-all segment `{seg}` is not supported in file routing; use App::api / App::page programmatically"
        ));
    }
    let valid = !name.is_empty()
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !valid {
        return Err(format!(
            "invalid dynamic route segment `{seg}` (expected [A-Za-z_][A-Za-z0-9_]*)"
        ));
    }
    Ok(())
}

fn segments_to_route_and_id(segments: &[String]) -> Result<(String, String), String> {
    if segments.is_empty() {
        return Ok(("/".to_string(), "home".to_string()));
    }
    let mut route_parts = Vec::new();
    let mut id_parts = Vec::new();
    for seg in segments {
        if seg.starts_with('[') && seg.ends_with(']') {
            let name = &seg[1..seg.len() - 1];
            validate_param_name(name, seg)?;
            route_parts.push(format!("{{{name}}}"));
            id_parts.push(format!("p_{name}"));
        } else {
            route_parts.push(seg.clone());
            let clean: String = seg
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            id_parts.push(clean);
        }
    }
    Ok((format!("/{}", route_parts.join("/")), id_parts.join("__")))
}

fn collect_pages(
    app_dir: &Path,
    dir: &Path,
    segments: &[String],
    layouts: &[String],
    out: &mut Vec<DiscoveredPage>,
) -> Result<(), String> {
    let mut current_layouts = layouts.to_vec();
    let layout_path = dir.join("layout.svelte");
    if layout_path.is_file() {
        let rel = format!(
            "app/{}",
            to_slash(layout_path.strip_prefix(app_dir).unwrap())
        )
        .trim_end_matches('/')
        .to_string();
        current_layouts.push(rel);
    }

    let page_path = dir.join("page.svelte");
    if page_path.is_file() {
        let (route, id) = segments_to_route_and_id(segments)?;
        let page_rel = format!("app/{}", to_slash(page_path.strip_prefix(app_dir).unwrap()));
        let loader_path = dir.join("page.rs");
        let loader_rel = if loader_path.is_file() {
            Some(format!(
                "app/{}",
                to_slash(loader_path.strip_prefix(app_dir).unwrap())
            ))
        } else {
            None
        };
        out.push(DiscoveredPage {
            route,
            id,
            page_rel,
            loader_rel,
            layouts_rel: current_layouts.clone(),
        });
    }

    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read `{}`: {e}", dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| !n.starts_with('.'))
        })
        .collect();
    subdirs.sort();

    for sub in subdirs {
        let name = sub.file_name().unwrap().to_string_lossy().into_owned();
        let mut next_segs = segments.to_vec();
        next_segs.push(name);
        collect_pages(app_dir, &sub, &next_segs, &current_layouts, out)?;
    }
    Ok(())
}

pub(crate) fn mime_type_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "ico" => "image/x-icon",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "wasm" => "application/wasm",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

fn collect_public_files(public_dir: &Path, dir: &Path, out: &mut Vec<PublicFile>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read `{}`: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| !n.starts_with('.'))
        })
        .collect();
    entries.sort();

    for path in entries {
        if path.is_dir() {
            collect_public_files(public_dir, &path, out)?;
        } else if path.is_file() {
            let sub = to_slash(path.strip_prefix(public_dir).unwrap());
            let url_path = format!("/{sub}");
            if url_path == "/_sverust/revalidation" || url_path.starts_with("/assets/sverust-v1-") {
                return Err(format!(
                    "public file `public/{sub}` collides with reserved Sverust path `{url_path}`"
                ));
            }
            out.push(PublicFile {
                url_path,
                rel_path: format!("public/{sub}"),
                content_type: mime_type_for(&path),
            });
        }
    }
    Ok(())
}

pub fn discover(root: &Path) -> Result<AppManifest, String> {
    let app_dir = root.join("app");
    if !app_dir.is_dir() {
        return Err("missing `app/` directory".into());
    }
    if !app_dir.join("style.css").is_file() {
        return Err("missing required `app/style.css`".into());
    }

    let mut pages = Vec::new();
    collect_pages(&app_dir, &app_dir, &[], &[], &mut pages)?;
    if pages.is_empty() {
        return Err("no `page.svelte` files found under `app/`".into());
    }

    // Ensure unique component IDs even if distinct paths sanitize similarly.
    for i in 0..pages.len() {
        for j in (i + 1)..pages.len() {
            if pages[i].id == pages[j].id {
                return Err(format!(
                    "route ID collision between `{}` and `{}` (`{}`)",
                    pages[i].route, pages[j].route, pages[i].id
                ));
            }
        }
    }

    let root_layout = app_dir.join("layout.svelte");
    let not_found_layouts_rel = if root_layout.is_file() {
        vec!["app/layout.svelte".to_string()]
    } else {
        vec![]
    };
    let not_found_rel = if app_dir.join("not-found.svelte").is_file() {
        Some("app/not-found.svelte".to_string())
    } else {
        None
    };

    let mut public_files = Vec::new();
    let public_dir = root.join("public");
    if public_dir.is_dir() {
        collect_public_files(&public_dir, &public_dir, &mut public_files)?;
    }

    Ok(AppManifest {
        pages,
        public_files,
        not_found_rel,
        not_found_layouts_rel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_segments_and_rejects_catch_all() {
        assert_eq!(
            segments_to_route_and_id(&[]).unwrap(),
            ("/".to_string(), "home".to_string())
        );
        assert_eq!(
            segments_to_route_and_id(&["items".into(), "[slug]".into()]).unwrap(),
            ("/items/{slug}".to_string(), "items__p_slug".to_string())
        );
        assert!(segments_to_route_and_id(&["[...rest]".into()])
            .unwrap_err()
            .contains("catch-all"));
        assert!(segments_to_route_and_id(&["[123bad]".into()]).is_err());
    }

    #[test]
    fn rejects_missing_style_and_discovers_routes() {
        let base = std::env::temp_dir().join(format!(
            "sverust-discovery-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("app/blog/[slug]")).unwrap();
        std::fs::write(base.join("app/page.svelte"), "<h1>hi</h1>").unwrap();
        assert!(discover(&base).unwrap_err().contains("style.css"));

        std::fs::write(base.join("app/style.css"), "").unwrap();
        std::fs::write(base.join("app/layout.svelte"), "<slot />").unwrap();
        std::fs::write(base.join("app/not-found.svelte"), "<h1>404</h1>").unwrap();
        std::fs::write(base.join("app/blog/[slug]/page.svelte"), "<h1>post</h1>").unwrap();
        std::fs::write(base.join("app/blog/[slug]/page.rs"), "").unwrap();

        let manifest = discover(&base).unwrap();
        let _ = std::fs::remove_dir_all(&base);

        assert_eq!(manifest.pages.len(), 2);
        assert!(manifest.not_found_rel.is_some());
        let blog = manifest.pages.iter().find(|p| p.route == "/blog/{slug}").unwrap();
        assert_eq!(blog.id, "blog__p_slug");
        assert!(blog.loader_rel.is_some());
        assert_eq!(blog.layouts_rel, vec!["app/layout.svelte"]);
        assert!(manifest.public_files.is_empty());
    }

    #[test]
    fn discovers_public_files_and_rejects_reserved_collision() {
        let base = std::env::temp_dir().join(format!(
            "sverust-public-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("app")).unwrap();
        std::fs::create_dir_all(base.join("public/images")).unwrap();
        std::fs::write(base.join("app/style.css"), "").unwrap();
        std::fs::write(base.join("app/page.svelte"), "<h1>hi</h1>").unwrap();
        std::fs::write(base.join("public/favicon.ico"), b"ico").unwrap();
        std::fs::write(base.join("public/images/logo.png"), b"png").unwrap();
        std::fs::write(base.join("public/.hidden"), b"skip").unwrap();

        let manifest = discover(&base).unwrap();
        assert_eq!(manifest.public_files.len(), 2);
        assert_eq!(manifest.public_files[0].url_path, "/favicon.ico");
        assert_eq!(manifest.public_files[0].content_type, "image/x-icon");
        assert_eq!(manifest.public_files[1].url_path, "/images/logo.png");
        assert_eq!(manifest.public_files[1].content_type, "image/png");

        std::fs::create_dir_all(base.join("public/assets")).unwrap();
        std::fs::write(base.join("public/assets/sverust-v1-bad.js"), b"x").unwrap();
        assert!(discover(&base).unwrap_err().contains("reserved"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
