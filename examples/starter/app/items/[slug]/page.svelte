<script>
  let { slug, title, summary, highlights = [], loadedBy = '' } = $props();
</script>

<article class="card" data-item-slug={slug}>
  <span class="pill">{loadedBy}</span>
  <h1>{title}</h1>
  <p>{summary}</p>
  {#if highlights.length > 0}
    <ul>
      {#each highlights as point}
        <li>{point}</li>
      {/each}
    </ul>
  {/if}
  <p>
    <a href="/" data-sverust-link>← Back home</a>
    · <a href="/items/svelte-5" data-sverust-link>Svelte 5</a>
    · <a href="/items/static-html" data-sverust-link>Static HTML</a>
  </p>
</article>
