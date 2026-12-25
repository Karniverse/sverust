<script>
  let { slug, title, body, tags = [], throwOnRender = false } = $props();

  if (throwOnRender) {
    throw new Error('Intentional SSR failure for isolation check');
  }

  let tagCount = $derived(tags.length);
  let tagLine = $derived(tags.join(', '));
</script>

<svelte:head>
  <title>{title}</title>
</svelte:head>

<article data-slug={slug}>
  <h1>{title}</h1>
  <p>{body}</p>
  {#if tagCount > 0}
    <p class="tags">Tags ({tagCount}): {tagLine}</p>
  {/if}
</article>
