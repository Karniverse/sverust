<script>
  let { title = 'About Sverust' } = $props();
</script>

<svelte:head>
  <title>About — Sverust</title>
</svelte:head>

<section class="card">
  <h1>{title}</h1>
  <p>
    Sverust borrows the architectural blueprint of RustJX — Axum owns routing, data loaders,
    redirects, metadata, static HTML embedding, and SSE cache revalidation — while swapping
    React 19 for Svelte 5 and defaulting to a reused-context pure-Rust Boa worker pool.
  </p>
  <p>
    Check <a href="/api/health">/api/health</a> for the mounted Axum JSON endpoint, or visit
    <a href="/old/boa-engine?from=about">/old/boa-engine?from=about</a> to test a 308 redirect.
  </p>
</section>
