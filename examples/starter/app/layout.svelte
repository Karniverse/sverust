<script>
  let { path = '/', locale = 'en', children } = $props();
</script>

<div class="shell" data-current-path={path} data-locale={locale}>
  <header class="topbar">
    <a href="/" class="brand" data-sverust-link data-sverust-prefetch>
      <span class="dot"></span>
      Sverust
    </a>
    <nav aria-label="Primary">
      <a href="/" class={{ active: path === '/' }} data-sverust-link data-sverust-prefetch>Home</a>
      <a href="/counter" class={{ active: path === '/counter' }} data-sverust-link data-sverust-prefetch>Counter</a>
      <a href="/items/boa-engine" class={{ active: path.startsWith('/items/') }} data-sverust-link data-sverust-prefetch>Items</a>
      <a href="/about" class={{ active: path === '/about' }} data-sverust-link data-sverust-prefetch>About</a>
    </nav>
  </header>

  <main class="container">
    {@render children?.()}
  </main>

  <footer class="container foot">
    Forged with Rust + Axum 0.8 + Svelte 5 + pure-Rust Boa workers.
    <span class="route-tag">route: {path}</span>
  </footer>
</div>

<style>
  .topbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.9rem 1.5rem;
    background: #ffffff;
    border-bottom: 1px solid #e2e8f0;
  }
  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-weight: 800;
    text-decoration: none;
    color: #0f172a;
    letter-spacing: -0.02em;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 999px;
    background: #ea580c;
  }
  nav {
    display: flex;
    gap: 1.1rem;
  }
  nav a {
    text-decoration: none;
    color: #475569;
    font-weight: 500;
  }
  nav a.active {
    color: #ea580c;
    font-weight: 700;
  }
  .foot {
    color: #64748b;
    font-size: 0.85rem;
    border-top: 1px solid #e2e8f0;
    margin-top: 2rem;
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .route-tag {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8rem;
  }
</style>
