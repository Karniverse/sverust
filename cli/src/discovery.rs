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
pub struct AppManifest {
    pub pages: Vec<DiscoveredPage>,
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

    Ok(AppManifest {
        pages,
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
    }
}
