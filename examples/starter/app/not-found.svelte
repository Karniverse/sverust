<script>
  let { path = '' } = $props();
</script>

<svelte:head>
  <title>404 — Sverust</title>
</svelte:head>

<section class="card">
  <h1>404 — Not found</h1>
  <p>No route matched <code>{path}</code>.</p>
  <p><a href="/" data-sverust-link>Return home</a></p>
</section>
