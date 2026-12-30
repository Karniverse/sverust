import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SITE_DIR = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(SITE_DIR, "..");
const DIST = path.join(SITE_DIR, "dist");
const BRAND_DIR = path.join(ROOT, "assets", "brand");

// Read workspace version from root Cargo.toml
const cargoToml = fs.readFileSync(path.join(ROOT, "Cargo.toml"), "utf8");
const VERSION = (cargoToml.match(/^\s*version\s*=\s*"([^"]+)"/m) || [])[1] || "0.3.x";

// Documentation pages built straight from repository Markdown (never stale!)
const DOC_PAGES = [
  {
    slug: "index",
    out: "docs/index.html",
    url: "/docs/",
    title: "Overview (README)",
    group: "Start",
    desc: "Project overview, quick start, verified binary sizes, and roadmap.",
    source: path.join(ROOT, "README.md"),
    isReadme: true,
  },
  {
    slug: "getting-started",
    out: "docs/getting-started.html",
    url: "/docs/getting-started.html",
    title: "Getting Started",
    group: "Start",
    desc: "Prerequisites, install, interactive package managers, new, dev, check, doctor.",
    source: path.join(ROOT, "docs", "getting-started.md"),
  },
  {
    slug: "routing-and-loaders",
    out: "docs/routing-and-loaders.html",
    url: "/docs/routing-and-loaders.html",
    title: "Routing & Loaders",
    group: "Guides",
    desc: "File routing, [param], [locale], layouts, page.rs loaders, APIs, redirects.",
    source: path.join(ROOT, "docs", "routing-and-loaders.md"),
  },
  {
    slug: "rendering-and-caching",
    out: "docs/rendering-and-caching.html",
    url: "/docs/rendering-and-caching.html",
    title: "Rendering, Memory & Caching",
    group: "Guides",
    desc: "Boa worker pool, GC, idle retirement, boa-intl, server_only, client_cache, SSE.",
    source: path.join(ROOT, "docs", "rendering-and-caching.md"),
  },
  {
    slug: "static-html-and-config",
    out: "docs/static-html-and-config.html",
    url: "/docs/static-html-and-config.html",
    title: "Static HTML & Configuration",
    group: "Guides",
    desc: ".sverust.config, static_paths, prerender(), with_static_dir(), schema_version.",
    source: path.join(ROOT, "docs", "static-html-and-config.md"),
  },
  {
    slug: "deployment",
    out: "docs/deployment.html",
    url: "/docs/deployment.html",
    title: "Deployment & Cross-Compile",
    group: "Ship",
    desc: "Prerequisites by OS, pack (HTTP/desktop/Android), musl, zigbuild, systemd.",
    source: path.join(ROOT, "docs", "deployment.md"),
  },
  {
    slug: "cli-reference",
    out: "docs/cli-reference.html",
    url: "/docs/cli-reference.html",
    title: "CLI Flags Reference",
    group: "Reference",
    desc: "Every cargo sverust command, flag, default, runtime env var, and example.",
    source: path.join(ROOT, "docs", "cli-reference.md"),
  },
  {
    slug: "api-reference",
    out: "docs/api-reference.html",
    url: "/docs/api-reference.html",
    title: "API Reference",
    group: "Reference",
    desc: "App, Page, Metadata, Revalidator, DesktopOptions, Site, render(), macros.",
    source: path.join(ROOT, "docs", "api-reference.md"),
  },
  {
    slug: "sqlite-crud",
    out: "docs/sqlite-crud.html",
    url: "/docs/sqlite-crud.html",
    title: "SQLite & Form CRUD",
    group: "Guides",
    desc: "Full-stack rusqlite, App::extension, Post-Redirect-Get forms, and page.rs.",
    source: path.join(ROOT, "docs", "sqlite-crud.md"),
  },
  {
    slug: "cli-crate",
    out: "docs/cargo-sverust.html",
    url: "/docs/cargo-sverust.html",
    title: "cargo-sverust CLI",
    group: "Reference",
    desc: "CLI crate README, install modes, command summary, and prerequisites.",
    source: path.join(ROOT, "cli", "README.md"),
  },
  {
    slug: "brand",
    out: "docs/brand.html",
    url: "/docs/brand.html",
    title: "Brand & Logo Guide",
    group: "Reference",
    desc: "Official Crate S-Core mark, palette tokens, clear space, and asset kit.",
    source: path.join(BRAND_DIR, "BRAND.md"),
  },
];

function escHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  })[c]);
}

function slugify(text) {
  return text
    .replace(/`([^`]+)`/g, "$1")
    .replace(/<[^>]+>/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9\s-]/g, "")
    .trim()
    .replace(/\s+/g, "-") || "section";
}

function rewriteHref(rawHref, page) {
  const href = rawHref.trim();
  if (/^(https?:|mailto:|#)/i.test(href)) return href;
  const [filePart, hashPart] = href.split("#");
  const hash = hashPart ? `#${hashPart}` : "";
  const clean = filePart.replace(/^\.\//, "").replace(/^docs\//, "");
  const routeMap = {
    "README.md": "/docs/",
    "getting-started.md": "/docs/getting-started.html",
    "routing-and-loaders.md": "/docs/routing-and-loaders.html",
    "rendering-and-caching.md": "/docs/rendering-and-caching.html",
    "static-html-and-config.md": "/docs/static-html-and-config.html",
    "deployment.md": "/docs/deployment.html",
    "cli-reference.md": "/docs/cli-reference.html",
    "api-reference.md": "/docs/api-reference.html",
    "sqlite-crud.md": "/docs/sqlite-crud.html",
    "BRAND.md": "/docs/brand.html",
  };
  if (routeMap[clean]) return routeMap[clean] + hash;
  if (clean === "LICENSE") return `https://github.com/Karniverse/sverust/blob/main/LICENSE${hash}`;
  if (page?.source && filePart) {
    return `https://github.com/Karniverse/sverust/blob/main/${clean}${hash}`;
  }
  return href;
}

function renderInline(raw, page) {
  // Protect inline code spans first.
  const codes = [];
  let s = raw.replace(/`([^`]+)`/g, (_, code) => {
    const idx = codes.push(`<code>${escHtml(code)}</code>`) - 1;
    return `\x00C${idx}\x00`;
  });

  // Protect inline images ![alt](src) (used in shields.io badges).
  const imgs = [];
  s = s.replace(/!\[([^\]]*)\]\(([^)]+)\)/g, (_, alt, src) => {
    const idx = imgs.push(`<img alt="${escHtml(alt)}" src="${escHtml(src)}" loading="lazy" />`) - 1;
    return `\x00I${idx}\x00`;
  });

  // Protect links [label](href)
  const links = [];
  s = s.replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, label, href) => {
    const url = rewriteHref(href, page);
    const ext = /^https?:/i.test(url) ? ' target="_blank" rel="noopener"' : "";
    const inner = label
      .replace(/\x00I(\d+)\x00/g, (__, i) => imgs[Number(i)])
      .replace(/\x00C(\d+)\x00/g, (__, i) => codes[Number(i)]);
    const cleanInner = /\x00|<img|<code>/.test(label) ? inner : renderEmphasis(escHtml(inner));
    const idx = links.push(`<a href="${escHtml(url)}"${ext}>${cleanInner}</a>`) - 1;
    return `\x00L${idx}\x00`;
  });

  s = escHtml(s);
  s = renderEmphasis(s);
  s = s.replace(/\x00L(\d+)\x00/g, (_, i) => links[Number(i)]);
  s = s.replace(/\x00I(\d+)\x00/g, (_, i) => imgs[Number(i)]);
  s = s.replace(/\x00C(\d+)\x00/g, (_, i) => codes[Number(i)]);
  return s;
}

function renderEmphasis(s) {
  return s
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*\n]+)\*/g, "<em>$1</em>");
}

function splitTableRow(line) {
  const trimmed = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  const cells = [];
  let cur = "";
  for (let i = 0; i < trimmed.length; i++) {
    if (trimmed[i] === "\\" && trimmed[i + 1] === "|") {
      cur += "|";
      i++;
    } else if (trimmed[i] === "|") {
      cells.push(cur.trim());
      cur = "";
    } else {
      cur += trimmed[i];
    }
  }
  cells.push(cur.trim());
  return cells;
}

function markdownToHtml(mdRaw, page) {
  let md = mdRaw.replace(/\r\n/g, "\n");
  const toc = [];
  const usedIds = new Map();

  const uniqueId = (base) => {
    const count = usedIds.get(base) || 0;
    usedIds.set(base, count + 1);
    return count === 0 ? base : `${base}-${count}`;
  };

  let prefixHtml = "";
  if (page.isReadme) {
    // Replace top GitHub <picture> header + badge paragraph with local themed brand artwork
    md = md.replace(/<p align="center">\s*<picture>[\s\S]*?<\/picture>\s*<\/p>\s*/i, "");
    const badgeMatch = md.match(/<p align="center">([\s\S]*?)<\/p>\s*/i);
    let badgeHtml = "";
    if (badgeMatch) {
      const badges = badgeMatch[1]
        .trim()
        .split("\n")
        .map((l) => l.trim())
        .filter(Boolean)
        .map((l) => renderInline(l, page))
        .join("\n");
      badgeHtml = `<div class="badge-row">${badges}</div>`;
      md = md.replace(badgeMatch[0], "");
    }
    prefixHtml = `
      <div class="readme-hero">
        <img class="logo-light" src="/assets/sverust-lockup-light.svg" alt="Sverust" width="360" height="105" />
        <img class="logo-dark" src="/assets/sverust-lockup-dark.svg" alt="Sverust" width="360" height="105" />
      </div>
      ${badgeHtml}
    `;
  }

  const lines = md.split("\n");
  const out = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Blank line
    if (!line.trim()) {
      i++;
      continue;
    }

    // Fenced code block
    const fence = line.match(/^```(\w*)/);
    if (fence) {
      const lang = fence[1] || "text";
      const buf = [];
      i++;
      while (i < lines.length && !lines[i].startsWith("```")) {
        buf.push(lines[i]);
        i++;
      }
      i++; // skip closing ```
      const codeId = `code-${out.length}`;
      out.push(
        `<div class="code-block"><div class="code-head"><span class="code-lang">${escHtml(lang)}</span><button type="button" class="copy-btn" data-copy-target="#${codeId}">Copy</button></div><pre><code id="${codeId}">${escHtml(buf.join("\n"))}</code></pre></div>`
      );
      continue;
    }

    // Horizontal rule
    if (/^---+\s*$/.test(line)) {
      out.push("<hr />");
      i++;
      continue;
    }

    // Heading
    const heading = line.match(/^(#{1,4})\s+(.+?)\s*$/);
    if (heading) {
      const depth = heading[1].length;
      const rawText = heading[2];
      const id = uniqueId(slugify(rawText));
      const inner = renderInline(rawText, page);
      if (depth === 2 || depth === 3) {
        toc.push({
          depth,
          id,
          label: rawText
            .replace(/`([^`]+)`/g, "$1")
            .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
            .replace(/\*([^*]+)\*/g, "$1"),
        });
      }
      const anchor = depth >= 2 ? `<a class="heading-anchor" href="#${id}" aria-label="Link to section">#</a>` : "";
      out.push(`<h${depth} id="${id}">${inner}${anchor}</h${depth}>`);
      i++;
      continue;
    }

    // Table
    if (line.trim().startsWith("|") && i + 1 < lines.length && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1])) {
      const headerCells = splitTableRow(line);
      const alignCells = splitTableRow(lines[i + 1]).map((c) => {
        if (c.startsWith(":") && c.endsWith(":")) return "center";
        if (c.endsWith(":")) return "right";
        return "left";
      });
      i += 2;
      const rows = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        rows.push(splitTableRow(lines[i]));
        i++;
      }
      const thead = `<thead><tr>${headerCells.map((c, idx) => `<th style="text-align:${alignCells[idx] || "left"}">${renderInline(c, page)}</th>`).join("")}</tr></thead>`;
      const tbody = `<tbody>${rows.map((r) => `<tr>${headerCells.map((_, idx) => `<td style="text-align:${alignCells[idx] || "left"}">${renderInline(r[idx] || "", page)}</td>`).join("")}</tr>`).join("")}</tbody>`;
      out.push(`<div class="table-wrap"><table>${thead}${tbody}</table></div>`);
      continue;
    }

    // Blockquote
    if (line.trimStart().startsWith(">")) {
      const qLines = [];
      while (i < lines.length && lines[i].trimStart().startsWith(">")) {
        qLines.push(lines[i].replace(/^\s*>\s?/, ""));
        i++;
      }
      const inner = markdownToHtml(qLines.join("\n"), { ...page, isReadme: false }).html;
      out.push(`<blockquote>${inner}</blockquote>`);
      continue;
    }

    // Unordered / Ordered list (supports single-level indented continuation lines)
    if (/^(\s*)([-*]|\d+\.)\s+/.test(line)) {
      const ordered = /^\s*\d+\.\s+/.test(line);
      const tag = ordered ? "ol" : "ul";
      const items = [];
      while (i < lines.length && /^(\s*)([-*]|\d+\.)\s+/.test(lines[i])) {
        const m = lines[i].match(/^(\s*)([-*]|\d+\.)\s+(.*)$/);
        const indent = m[1].length;
        let text = m[3];
        i++;
        // Gather continuation / nested simple bullets
        const nested = [];
        while (i < lines.length && lines[i].trim() && !/^(```|#{1,4}\s|\|)/.test(lines[i])) {
          const nm = lines[i].match(/^(\s*)([-*]|\d+\.)\s+(.*)$/);
          if (nm && nm[1].length > indent) {
            nested.push(nm[3]);
            i++;
          } else if (lines[i].startsWith("  ") && !nm) {
            text += " " + lines[i].trim();
            i++;
          } else {
            break;
          }
        }
        const nestedHtml = nested.length ? `<ul>${nested.map((n) => `<li>${renderInline(n, page)}</li>`).join("")}</ul>` : "";
        items.push(`<li>${renderInline(text, page)}${nestedHtml}</li>`);
      }
      out.push(`<${tag}>${items.join("")}</${tag}>`);
      continue;
    }

    // Paragraph
    const para = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^(```|#{1,4}\s|---+\s*$|>\s?|\s*[-*]\s|\s*\d+\.\s|\|)/.test(lines[i])
    ) {
      para.push(lines[i]);
      i++;
    }
    out.push(`<p>${renderInline(para.join(" "), page)}</p>`);
  }

  return { html: prefixHtml + out.join("\n"), toc };
}

function plainText(md) {
  return md
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/!\[[^\]]*\]\([^)]+\)/g, " ")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/[#>*_`|]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function layoutShell({ title, description, activeNav, body, canonicalPath }) {
  const fullTitle = title === "Sverust" ? "Sverust — Single-binary Svelte 5 SSR on Rust" : `${title} · Sverust`;
  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escHtml(fullTitle)}</title>
  <meta name="description" content="${escHtml(description)}" />
  <meta name="theme-color" content="#181A20" />
  <link rel="icon" href="/favicon.ico" sizes="48x48" />
  <link rel="icon" href="/favicon.svg" type="image/svg+xml" />
  <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
  <link rel="manifest" href="/site.webmanifest" />
  <meta property="og:title" content="${escHtml(fullTitle)}" />
  <meta property="og:description" content="${escHtml(description)}" />
  <meta property="og:type" content="website" />
  <meta property="og:image" content="/assets/og-card.png" />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content="${escHtml(fullTitle)}" />
  <meta name="twitter:description" content="${escHtml(description)}" />
  <meta name="twitter:image" content="/assets/og-card.png" />
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800&family=JetBrains+Mono:wght@400;500;600&display=swap" />
  <script>
    (() => {
      try {
        const saved = localStorage.getItem("sverust-theme");
        const theme = saved || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
        document.documentElement.setAttribute("data-theme", theme);
      } catch {}
    })();
  </script>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body>
  <a class="skip-link" href="#main-content">Skip to content</a>
  <header class="site-header">
    <div class="header-inner">
      <a class="brand-link" href="/" aria-label="Sverust Home">
        <img class="logo-light" src="/assets/sverust-lockup-light.svg" alt="Sverust" width="104" height="30" />
        <img class="logo-dark" src="/assets/sverust-lockup-dark.svg" alt="Sverust" width="104" height="30" />
      </a>
      <nav class="top-nav" aria-label="Primary">
        <a class="nav-link" href="/docs/"${activeNav === "docs" ? ' aria-current="page"' : ""}>Docs</a>
        <a class="nav-link" href="/docs/getting-started.html"${activeNav === "start" ? ' aria-current="page"' : ""}>Quick Start</a>
        <a class="nav-link" href="/docs/cli-reference.html"${activeNav === "cli" ? ' aria-current="page"' : ""}>CLI Flags</a>
        <a class="nav-link" href="/docs/deployment.html"${activeNav === "pack" ? ' aria-current="page"' : ""}>Pack &amp; Deploy</a>
        <a class="nav-link" href="/docs/brand.html"${activeNav === "brand" ? ' aria-current="page"' : ""}>Brand</a>
      </nav>
      <div class="header-actions">
        <a class="icon-btn hide-sm" href="https://crates.io/crates/sverust" target="_blank" rel="noopener">crates.io</a>
        <a class="icon-btn" href="https://github.com/Karniverse/sverust" target="_blank" rel="noopener" aria-label="GitHub repository">
          <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 .5a12 12 0 0 0-3.79 23.4c.6.11.82-.26.82-.58v-2.03c-3.34.73-4.04-1.61-4.04-1.61-.55-1.39-1.34-1.76-1.34-1.76-1.09-.75.08-.73.08-.73 1.2.09 1.84 1.24 1.84 1.24 1.07 1.83 2.8 1.3 3.49 1 .11-.78.42-1.3.76-1.6-2.66-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.12-.3-.54-1.52.12-3.17 0 0 1.01-.32 3.3 1.23a11.5 11.5 0 0 1 6 0c2.29-1.55 3.3-1.23 3.3-1.23.66 1.65.24 2.87.12 3.17.77.84 1.24 1.91 1.24 3.22 0 4.61-2.81 5.63-5.48 5.92.43.37.81 1.1.81 2.22v3.29c0 .32.22.7.82.58A12 12 0 0 0 12 .5Z"/></svg>
        </a>
        <button type="button" class="icon-btn" data-theme-toggle aria-label="Toggle color theme">
          <svg class="theme-icon-moon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z"/></svg>
          <svg class="theme-icon-sun" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/></svg>
        </button>
        <button type="button" class="icon-btn menu-btn" data-menu-toggle aria-label="Toggle navigation" aria-expanded="false">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16"/></svg>
        </button>
      </div>
    </div>
  </header>
  ${body}
  <footer class="site-footer">
    <div class="footer-inner">
      <span>Sverust v${escHtml(VERSION)} · MIT License · Built with Rust, Axum 0.8, Svelte 5 &amp; Boa</span>
      <div class="footer-links">
        <a href="/docs/">Documentation</a>
        <a href="/docs/cli-reference.html">CLI Flags</a>
        <a href="https://docs.rs/sverust" target="_blank" rel="noopener">docs.rs</a>
        <a href="https://crates.io/crates/sverust" target="_blank" rel="noopener">crates.io</a>
        <a href="https://github.com/Karniverse/sverust" target="_blank" rel="noopener">GitHub</a>
      </div>
    </div>
  </footer>
  <script src="/app.js" defer></script>
</body>
</html>
`;
}

function buildLanding() {
  const docCards = DOC_PAGES.slice(0, 9).map((p) => `
    <a class="doc-card" href="${p.url}">
      <span class="doc-card-title">${escHtml(p.title)} <span class="doc-card-arrow" aria-hidden="true">→</span></span>
      <span class="doc-card-desc">${escHtml(p.desc)}</span>
    </a>`).join("\n");

  const body = `
  <main id="main-content">
    <section class="hero">
      <div class="container hero-grid">
        <div>
          <div class="eyebrow">
            <span class="eyebrow-dot" aria-hidden="true"></span>
            <span>Latest release <code>v${escHtml(VERSION)}</code> · MIT · Pure Rust SSR</span>
          </div>
          <h1>Svelte 5 SSR in a <span class="accent">single Rust binary.</span></h1>
          <p class="hero-lead">
            Axum 0.8 owns routing, loaders, APIs, and static HTML while a lazy pure-Rust Boa worker renders Svelte 5. Deploy one tiny executable — or pack any static site, HTML file, or URL into a zero-port desktop window or a 45 KB Android APK.
          </p>
          <div class="install-box">
            <code id="install-cmd"><span class="prompt">$</span>cargo install cargo-sverust --locked</code>
            <button type="button" class="copy-btn" data-copy="cargo install cargo-sverust --locked">Copy</button>
          </div>
          <div class="hero-ctas">
            <a class="btn btn-primary" href="/docs/">Read the Docs</a>
            <a class="btn btn-secondary" href="https://github.com/Karniverse/sverust" target="_blank" rel="noopener">View on GitHub</a>
          </div>
        </div>
        <div class="terminal" aria-label="Example Sverust terminal session">
          <div class="terminal-bar" aria-hidden="true">
            <span class="dot"></span><span class="dot"></span><span class="dot"></span>
            <span class="terminal-title">sverust — terminal</span>
          </div>
          <pre><span class="t-dim">$</span> <span class="t-hi">cargo sverust new my-app</span>
<span class="t-ok">Created</span> Sverust full (with /docs) app \`my-app\`.

<span class="t-dim">$</span> <span class="t-hi">cargo sverust build --target aarch64-unknown-linux-musl</span>
<span class="t-acc">[sverust]</span> release bundle ready (100% single binary)
<span class="t-ok">[sverust]</span> Final binary: target/.../my-app <span class="t-hi">(8.18 MB)</span>

<span class="t-dim">$</span> <span class="t-hi">cargo sverust pack ./my-app.html --android --cleartext</span>
<span class="t-ok">[sverust]</span> Final binary: ./out/my-app.apk <span class="t-hi">(56.8 KB)</span>

<span class="t-dim">$</span> <span class="t-hi">cargo sverust pack ./my-app.html --desktop --icon ./app.png</span>
<span class="t-ok">[sverust]</span> Final binary: ./out/my-app.exe <span class="t-hi">(1.14 MB)</span></pre>
        </div>
      </div>
    </section>

    <section class="metrics" aria-label="Verified benchmarks and binary sizes">
      <div class="container metrics-grid">
        <div class="metric">
          <div class="metric-val">1.09 MB</div>
          <div class="metric-label">Idle private RAM (release)</div>
        </div>
        <div class="metric">
          <div class="metric-val">6.06 MB</div>
          <div class="metric-label">Active dynamic SSR RAM</div>
        </div>
        <div class="metric">
          <div class="metric-val">8.18 MB</div>
          <div class="metric-label">Static ARM64 musl binary</div>
        </div>
        <div class="metric">
          <div class="metric-val">44.9 KB</div>
          <div class="metric-label">Zero-Gradle Android APK</div>
        </div>
        <div class="metric">
          <div class="metric-val">0 deps</div>
          <div class="metric-label">No Node or Bun in production</div>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="section-header">
          <div class="section-kicker">One CLI · Four Targets</div>
          <h2>Ship web servers, desktop apps, and APKs from one toolchain.</h2>
          <p class="sub">Zero Docker, zero Gradle, zero Node.js at runtime. Pick the output that fits the device.</p>
        </div>
        <div class="tabs" role="tablist" aria-label="Deployment targets">
          <button type="button" role="tab" id="tab-web" aria-controls="panel-web" aria-selected="true" class="tab-btn">Web Server (SSR)</button>
          <button type="button" role="tab" id="tab-desktop" aria-controls="panel-desktop" aria-selected="false" tabindex="-1" class="tab-btn">Desktop Window</button>
          <button type="button" role="tab" id="tab-android" aria-controls="panel-android" aria-selected="false" tabindex="-1" class="tab-btn">Android APK</button>
          <button type="button" role="tab" id="tab-musl" aria-controls="panel-musl" aria-selected="false" tabindex="-1" class="tab-btn">ARM64 / Linux musl</button>
        </div>

        <div role="tabpanel" id="panel-web" aria-labelledby="tab-web" class="tab-panel active">
          <div class="tab-copy">
            <h3>Full-stack Svelte 5 SSR + Rust APIs</h3>
            <p>Rust handles routing, typed loaders (<code>page.rs</code>), redirects, SEO sitemaps, optional gzip/brotli compression, and SSE cache revalidation — with route-level JS code splitting embedded straight inside the binary.</p>
            <ul>
              <li>1 lazy Boa worker default; auto-retires after 60s idle</li>
              <li>Interactive <code>npm</code>, <code>bun</code>, <code>pnpm</code>, or <code>yarn</code> setup</li>
              <li>Measured <strong>3.26 MiB RAM</strong> on real Orange Pi Zero 2W</li>
            </ul>
          </div>
          <div class="code-block">
            <div class="code-head"><span class="code-lang">sh</span><button type="button" class="copy-btn" data-copy-target="#tp-web">Copy</button></div>
            <pre><code id="tp-web">cargo sverust new my-app
cd my-app
cargo sverust dev --port 8080
SVERUST_PUBLIC_URL=https://example.com cargo sverust build</code></pre>
          </div>
        </div>

        <div role="tabpanel" id="panel-desktop" aria-labelledby="tab-desktop" class="tab-panel">
          <div class="tab-copy">
            <h3>Zero open network ports</h3>
            <p>Both <code>new --desktop</code> and <code>pack --desktop</code> use the OS WebView (<code>wry</code> + <code>tao</code>) with in-memory custom protocol routing — no local TCP port, no Electron bundle.</p>
            <ul>
              <li>Custom <code>--icon</code> (PNG/JPG/ICO/WebP) in <code>.exe</code>, taskbar &amp; tray</li>
              <li>Remembers window size &amp; position automatically</li>
              <li>WebView2 crash recovery, low-RAM tray mode &amp; <code>--disable-gpu</code></li>
            </ul>
          </div>
          <div class="code-block">
            <div class="code-head"><span class="code-lang">sh</span><button type="button" class="copy-btn" data-copy-target="#tp-desktop">Copy</button></div>
            <pre><code id="tp-desktop"># Full-stack offline Rust + Svelte 5 desktop app
cargo sverust new my-tool --desktop

# Or pack a static folder, single .html file, or URL
cargo sverust pack ./my-app.html --desktop --icon ./logo.png --out ./out</code></pre>
          </div>
        </div>

        <div role="tabpanel" id="panel-android" aria-labelledby="tab-android" class="tab-panel">
          <div class="tab-copy">
            <h3>~45 KB signed APKs — zero Gradle</h3>
            <p>Drives Android SDK tools (<code>aapt2</code>, <code>d8</code>, <code>zipalign</code>, <code>apksigner</code>) and JDK 17+ directly. No AndroidX, Kotlin stdlib, Gradle daemon, or NDK bloat.</p>
            <ul>
              <li>Fullscreen ON by default (<code>--no-fullscreen</code> opts out)</li>
              <li><code>--cleartext</code> for LAN <code>http://</code>/<code>ws://</code>; <code>--keep-external-links</code> to stay in-app</li>
              <li>Auto-signed (v2 + v3) with persistent debug keystore or custom <code>--keystore</code></li>
            </ul>
          </div>
          <div class="code-block">
            <div class="code-head"><span class="code-lang">sh</span><button type="button" class="copy-btn" data-copy-target="#tp-android">Copy</button></div>
            <pre><code id="tp-android"># Local single-file HTML / static folder
cargo sverust pack ./my-app.html --android --cleartext --out ./out

# Website URL keeping links inside the app
cargo sverust pack https://example.com --android --keep-external-links --out ./out</code></pre>
          </div>
        </div>

        <div role="tabpanel" id="panel-musl" aria-labelledby="tab-musl" class="tab-panel">
          <div class="tab-copy">
            <h3>Cross-compile from Windows with zero Docker</h3>
            <p>Pure-Rust builds use bundled <code>rust-lld</code> automatically. When <code>zig</code> and <code>cargo-zigbuild</code> are installed, Sverust switches over automatically so C crates like <code>ring</code> and SQLite build cleanly too.</p>
            <ul>
              <li><code>x86_64-unknown-linux-musl</code>: <strong>9.74 MB</strong></li>
              <li><code>aarch64-unknown-linux-musl</code> (Orange Pi Zero 2W): <strong>8.18 MB</strong></li>
              <li>Drop one file onto your server and run under <code>systemd</code></li>
            </ul>
          </div>
          <div class="code-block">
            <div class="code-head"><span class="code-lang">sh</span><button type="button" class="copy-btn" data-copy-target="#tp-musl">Copy</button></div>
            <pre><code id="tp-musl">rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo sverust build --target x86_64-unknown-linux-musl
cargo sverust build --target aarch64-unknown-linux-musl</code></pre>
          </div>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="section-header">
          <div class="section-kicker">Architecture</div>
          <h2>Engineered to stay tiny without giving up ergonomics.</h2>
        </div>
        <div class="bento">
          <div class="bento-card span-7">
            <h3>Reused-context pure-Rust Boa worker pool</h3>
            <p>Svelte 5 compiles pages to lightweight string builders rather than a Virtual DOM runtime. Reusing one Boa <code>Context</code> per worker delivered <strong>1.49 ms p50 (~598 req/s single-thread)</strong> in our Day-1 spike — 25× faster than re-parsing per request — with zero C++ or V8 downloads.</p>
          </div>
          <div class="bento-card span-5">
            <h3>Static HTML by default</h3>
            <p>Concrete loader-free routes are rendered at build time and embedded via <code>include_bytes!</code>. Static-only apps never even boot Boa.</p>
          </div>
          <div class="bento-card span-4">
            <h3>Zero-config SEO &amp; compression</h3>
            <p>Chain <code>.with_sitemap()</code> and <code>.robots_allow_all()</code>, plus opt-in <code>features = ["compression"]</code> for gzip + brotli (skipping SSE streams).</p>
          </div>
          <div class="bento-card span-4">
            <h3>Built-in <code>public/</code> &amp; code splitting</h3>
            <p>Embedded static files with MIME, <code>ETag</code>, and <code>304</code> support, plus route-level JS chunks served with immutable cache headers.</p>
          </div>
          <div class="bento-card span-4">
            <h3>Per-command help &amp; <code>doctor</code></h3>
            <p>Run <code>cargo sverust pack --help</code> for every flag, or <code>cargo sverust doctor --check-updates</code> to audit runtimes, SDKs, and crate versions.</p>
          </div>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="section-header">
          <div class="section-kicker">Documentation</div>
          <h2>Everything from quick start to API reference.</h2>
          <p class="sub">Generated directly from the repository <code>README.md</code> and <code>docs/</code> on every push — always in sync with GitHub.</p>
        </div>
        <div class="doc-grid">
          ${docCards}
        </div>
      </div>
    </section>
  </main>`;

  return layoutShell({
    title: "Sverust",
    description: "Single-binary server-rendered Svelte 5 applications on Rust + Axum 0.8 + pure-Rust Boa. ~1 MB idle RAM, zero-port desktop windows, and ~45 KB zero-Gradle Android APKs.",
    activeNav: "",
    body,
    canonicalPath: "/",
  });
}

function buildDocsSidebar(currentUrl) {
  const groups = new Map();
  for (const p of DOC_PAGES) {
    if (!groups.has(p.group)) groups.set(p.group, []);
    groups.get(p.group).push(p);
  }
  const navHtml = Array.from(groups.entries()).map(([group, pages]) => `
    <div class="side-group">
      <div class="side-title">${escHtml(group)}</div>
      ${pages.map((p) => `<a class="side-link" href="${p.url}"${p.url === currentUrl ? ' aria-current="page"' : ""}>${escHtml(p.title)}</a>`).join("\n      ")}
    </div>`).join("\n");

  return `
    <aside class="docs-sidebar" aria-label="Documentation navigation">
      <div class="search-wrap">
        <label class="sr-only" for="docs-search">Search documentation</label>
        <input id="docs-search" class="search-input" type="search" placeholder="Search docs… ( / )" data-docs-search autocomplete="off" />
        <div class="search-results" data-search-results role="listbox" aria-label="Search results"></div>
      </div>
      ${navHtml}
    </aside>`;
}

function build() {
  fs.rmSync(DIST, { recursive: true, force: true });
  fs.mkdirSync(path.join(DIST, "docs"), { recursive: true });
  fs.mkdirSync(path.join(DIST, "assets"), { recursive: true });

  // Copy static assets
  fs.copyFileSync(path.join(SITE_DIR, "styles.css"), path.join(DIST, "styles.css"));
  fs.copyFileSync(path.join(SITE_DIR, "app.js"), path.join(DIST, "app.js"));

  // Copy brand SVGs + avatar + web icon set
  for (const file of [
    "sverust-lockup-light.svg",
    "sverust-lockup-dark.svg",
    "sverust-symbol.svg",
    "sverust-symbol-dark.svg",
    "sverust-avatar-square.svg",
    "github-avatar-512.png",
  ]) {
    const src = path.join(BRAND_DIR, file);
    if (fs.existsSync(src)) fs.copyFileSync(src, path.join(DIST, "assets", file));
  }
  const ogSrc = path.join(SITE_DIR, "static", "og-card.png");
  if (fs.existsSync(ogSrc)) {
    fs.copyFileSync(ogSrc, path.join(DIST, "assets", "og-card.png"));
  }
  const webDir = path.join(BRAND_DIR, "web");
  if (fs.existsSync(webDir)) {
    for (const file of fs.readdirSync(webDir)) {
      fs.copyFileSync(path.join(webDir, file), path.join(DIST, file));
    }
  }

  // Write landing page
  fs.writeFileSync(path.join(DIST, "index.html"), buildLanding(), "utf8");

  // Write doc pages + search index
  const searchIndex = [];
  for (let idx = 0; idx < DOC_PAGES.length; idx++) {
    const page = DOC_PAGES[idx];
    const raw = fs.readFileSync(page.source, "utf8");
    const { html, toc } = markdownToHtml(raw, page);
    const prev = idx > 0 ? DOC_PAGES[idx - 1] : null;
    const next = idx + 1 < DOC_PAGES.length ? DOC_PAGES[idx + 1] : null;
    const pagerHtml = `
      <nav class="doc-pager" aria-label="Pagination">
        ${prev ? `<a class="pager-link prev" href="${prev.url}"><span class="pager-kicker">← Previous</span><span class="pager-title">${escHtml(prev.title)}</span></a>` : "<span></span>"}
        ${next ? `<a class="pager-link next" href="${next.url}"><span class="pager-kicker">Next →</span><span class="pager-title">${escHtml(next.title)}</span></a>` : ""}
      </nav>`;

    const tocHtml = toc.length
      ? `<aside class="docs-toc" aria-label="On this page"><div class="toc-title">On this page</div>${toc.map((t) => `<a class="toc-link depth-${t.depth}" href="#${t.id}">${escHtml(t.label)}</a>`).join("\n")}</aside>`
      : `<aside class="docs-toc" aria-hidden="true"></aside>`;

    const activeNav =
      page.slug === "getting-started" ? "start"
      : page.slug === "cli-reference" || page.slug === "cli-crate" ? "cli"
      : page.slug === "deployment" ? "pack"
      : page.slug === "brand" ? "brand"
      : "docs";

    const body = `
      <div class="docs-shell">
        ${buildDocsSidebar(page.url)}
        <main id="main-content" class="docs-main">
          <article class="prose">${html}</article>
          ${pagerHtml}
        </main>
        ${tocHtml}
      </div>`;

    fs.writeFileSync(
      path.join(DIST, page.out),
      layoutShell({
        title: page.title,
        description: page.desc,
        activeNav,
        body,
        canonicalPath: page.url,
      }),
      "utf8"
    );

    searchIndex.push({
      title: page.title,
      url: page.url,
      description: page.desc,
      text: plainText(raw).slice(0, 6000),
    });
  }

  fs.writeFileSync(path.join(DIST, "docs-index.json"), JSON.stringify(searchIndex), "utf8");
  fs.writeFileSync(path.join(DIST, "404.html"), layoutShell({
    title: "Page Not Found",
    description: "The page you requested could not be found.",
    activeNav: "",
    canonicalPath: "/404.html",
    body: `<main id="main-content" class="container section" style="text-align:center;min-height:60vh;display:flex;flex-direction:column;justify-content:center;align-items:center"><h1>404</h1><p class="sub">That page does not exist.</p><p style="margin-top:24px"><a class="btn btn-primary" href="/">Back to Home</a> <a class="btn btn-secondary" href="/docs/">Read Docs</a></p></main>`,
  }), "utf8");

  console.log(`[sverust-site] Built landing page + ${DOC_PAGES.length} doc pages into site/dist/ (v${VERSION})`);
}

build();
