<script>
  let { title = 'Sverust', path = '/', children } = $props();
</script>

<svelte:head>
  <meta name="generator" content="sverust" />
</svelte:head>

<div class="shell" data-path={path}>
  <header class="topbar">
    <a href="/" class="brand">{title}</a>
    <nav>
      <a href="/">Home</a>
      <a href="/items/rust-boa">Sample Item</a>
    </nav>
  </header>
  <main>
    {@render children?.()}
  </main>
  <footer>Forged with Rust + Axum + Svelte 5</footer>
</div>

<style>
  .shell {
    font-family: system-ui, sans-serif;
    max-width: 720px;
    margin: 0 auto;
    padding: 1.5rem;
  }
  .topbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid #ddd;
    padding-bottom: 0.75rem;
  }
  .brand {
    font-weight: 700;
    text-decoration: none;
    color: inherit;
  }
  nav a {
    margin-left: 1rem;
  }
  footer {
    margin-top: 2rem;
    color: #666;
    font-size: 0.875rem;
  }
</style>
