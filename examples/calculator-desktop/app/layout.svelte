<script>
  let { children } = $props();
</script>

<main class="calc-shell">
  {@render children?.()}
  <p class="meta">Zero-port offline Rust + Svelte 5 IPC (<code>POST /api/eval</code>)</p>
</main>
