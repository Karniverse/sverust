(() => {
  const root = document.documentElement;

  // Theme toggle (persisted; initial theme set inline in <head> to prevent FOUC).
  const themeBtn = document.querySelector("[data-theme-toggle]");
  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const next = root.getAttribute("data-theme") === "dark" ? "light" : "dark";
      root.setAttribute("data-theme", next);
      try { localStorage.setItem("sverust-theme", next); } catch {}
    });
  }

  // Mobile nav drawer.
  const menuBtn = document.querySelector("[data-menu-toggle]");
  if (menuBtn) {
    menuBtn.addEventListener("click", () => {
      const open = document.body.classList.toggle("nav-open");
      menuBtn.setAttribute("aria-expanded", String(open));
    });
  }

  // Copy buttons (install box + code blocks).
  document.addEventListener("click", async (ev) => {
    const btn = ev.target.closest("[data-copy]");
    if (!btn) return;
    const selector = btn.getAttribute("data-copy-target");
    const text = selector
      ? document.querySelector(selector)?.textContent || ""
      : btn.getAttribute("data-copy") || "";
    try {
      await navigator.clipboard.writeText(text.trim());
    } catch {
      const ta = document.createElement("textarea");
      ta.value = text.trim();
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      ta.remove();
    }
    const prev = btn.textContent;
    btn.textContent = "Copied";
    btn.classList.add("copied");
    setTimeout(() => {
      btn.textContent = prev;
      btn.classList.remove("copied");
    }, 1500);
  });

  // Keyboard-accessible target tabs on landing page.
  const tabBtns = Array.from(document.querySelectorAll('[role="tab"]'));
  if (tabBtns.length) {
    const activate = (targetBtn) => {
      const id = targetBtn.getAttribute("aria-controls");
      tabBtns.forEach((b) => {
        const selected = b === targetBtn;
        b.setAttribute("aria-selected", String(selected));
        b.tabIndex = selected ? 0 : -1;
      });
      document.querySelectorAll('[role="tabpanel"]').forEach((panel) => {
        panel.classList.toggle("active", panel.id === id);
      });
    };
    tabBtns.forEach((btn, idx) => {
      btn.addEventListener("click", () => activate(btn));
      btn.addEventListener("keydown", (ev) => {
        let next = -1;
        if (ev.key === "ArrowRight") next = (idx + 1) % tabBtns.length;
        else if (ev.key === "ArrowLeft") next = (idx - 1 + tabBtns.length) % tabBtns.length;
        else if (ev.key === "Home") next = 0;
        else if (ev.key === "End") next = tabBtns.length - 1;
        if (next >= 0) {
          ev.preventDefault();
          tabBtns[next].focus();
          activate(tabBtns[next]);
        }
      });
    });
  }

  // Client-side docs search.
  const searchInput = document.querySelector("[data-docs-search]");
  const resultsBox = document.querySelector("[data-search-results]");
  let searchIndex = null;
  if (searchInput && resultsBox) {
    const loadIndex = async () => {
      if (searchIndex) return searchIndex;
      try {
        const res = await fetch("/docs-index.json");
        if (res.ok) searchIndex = await res.json();
      } catch {}
      return searchIndex || [];
    };
    const renderResults = (items, q) => {
      if (!q) {
        resultsBox.classList.remove("open");
        resultsBox.innerHTML = "";
        return;
      }
      if (!items.length) {
        resultsBox.innerHTML = '<div class="search-item"><small>No matching docs found.</small></div>';
        resultsBox.classList.add("open");
        return;
      }
      resultsBox.innerHTML = items.slice(0, 8).map((item) => {
        const esc = (s) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
        return `<a class="search-item" href="${esc(item.url)}">${esc(item.title)}<small>${esc(item.snippet)}</small></a>`;
      }).join("");
      resultsBox.classList.add("open");
    };
    searchInput.addEventListener("input", async () => {
      const q = searchInput.value.trim().toLowerCase();
      const idx = await loadIndex();
      if (!q) return renderResults([], "");
      const scored = idx
        .map((entry) => {
          const hayTitle = entry.title.toLowerCase();
          const hayBody = entry.text.toLowerCase();
          let score = 0;
          if (hayTitle.includes(q)) score += 10;
          if (hayBody.includes(q)) score += 3;
          const pos = hayBody.indexOf(q);
          const snippet = pos >= 0
            ? entry.text.slice(Math.max(0, pos - 30), pos + 80).replace(/\s+/g, " ").trim()
            : entry.description;
          return { ...entry, score, snippet };
        })
        .filter((e) => e.score > 0)
        .sort((a, b) => b.score - a.score);
      renderResults(scored, q);
    });
    document.addEventListener("keydown", (ev) => {
      if (ev.key === "/" && !["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName)) {
        ev.preventDefault();
        searchInput.focus();
      } else if (ev.key === "Escape") {
        resultsBox.classList.remove("open");
        searchInput.blur();
      }
    });
    document.addEventListener("click", (ev) => {
      if (!ev.target.closest(".search-wrap")) resultsBox.classList.remove("open");
    });
  }

  // Highlight active heading in right-hand TOC.
  const tocLinks = Array.from(document.querySelectorAll(".toc-link"));
  if (tocLinks.length && "IntersectionObserver" in window) {
    const map = new Map(tocLinks.map((a) => [a.getAttribute("href")?.slice(1), a]));
    const io = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.isIntersecting && map.has(e.target.id)) {
          tocLinks.forEach((a) => a.classList.remove("active"));
          map.get(e.target.id).classList.add("active");
        }
      }
    }, { rootMargin: "-72px 0px -70% 0px", threshold: 0 });
    map.forEach((_, id) => {
      const el = document.getElementById(id);
      if (el) io.observe(el);
    });
  }
})();
