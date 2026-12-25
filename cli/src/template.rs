use std::path::Path;

pub fn scaffold(name: &str) -> Result<(), String> {
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("directory `{name}` already exists"));
    }
    std::fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir.join("app")).map_err(|e| e.to_string())?;

    let sverust_version = env!("CARGO_PKG_VERSION");
    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
sverust = "{sverust_version}"
"#
    );
    let package_json = format!(
        r#"{{
  "name": "{name}",
  "private": true,
  "type": "module",
  "devDependencies": {{
    "esbuild": "^0.28.2",
    "svelte": "^5.63.0"
  }}
}}
"#
    );
    let config_toml = r#"static_html = true

[server]
host = "127.0.0.1"
port = 3000

[i18n]
default_locale = "en"
supported_locales = ["en"]
"#;
    let main_rs = r#"fn main() -> std::io::Result<()> {
    sverust::app!().serve()
}
"#;
    let style_css = r#"*, *::before, *::after { box-sizing: border-box; }
body {
  margin: 0;
  font-family: system-ui, -apple-system, sans-serif;
  background: #fafafa;
  color: #111827;
}
main {
  max-width: 760px;
  margin: 0 auto;
  padding: 2rem 1.5rem;
}
"#;
    let layout_svelte = r#"<script>
  let { children } = $props();
</script>

<main>
  {@render children?.()}
</main>
"#;
    let page_svelte = r#"<script>
  let count = $state(0);
</script>

<svelte:head>
  <title>Welcome to Sverust</title>
</svelte:head>

<h1>Welcome to Sverust</h1>
<p>Pure-Rust Boa SSR + Svelte 5 hydration in a single executable.</p>
<button type="button" onclick={() => (count += 1)}>Clicked {count} times</button>
"#;
    let not_found_svelte = r#"<svelte:head>
  <title>Not Found</title>
</svelte:head>

<h1>404 — Page not found</h1>
<p><a href="/" data-sverust-link>Go home</a></p>
"#;

    std::fs::write(dir.join("Cargo.toml"), cargo_toml).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("package.json"), package_json).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".sverust.config"), config_toml).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("src/main.rs"), main_rs).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/style.css"), style_css).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/layout.svelte"), layout_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/page.svelte"), page_svelte).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("app/not-found.svelte"), not_found_svelte)
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".gitignore"), "/target/\n/dist/\nnode_modules/\n")
        .map_err(|e| e.to_string())?;

    println!("Created Sverust app `{name}`.");
    println!("Next:\n  cd {name}\n  npm install\n  cargo sverust dev");
    Ok(())
}
