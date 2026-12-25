<script>
  import Card from './Card.svelte';

  let {
    greeting = 'Hello',
    count = 0,
    items = [],
    requestId = '',
  } = $props();

  let clicks = $state(0);
  // Intentional derived calculation across incoming props + state
  let totalItems = $derived(items.length);
  let totalScore = $derived(items.reduce((sum, item) => sum + item.score, 0));
  let isHeavy = $derived(totalScore >= 100);
</script>

<svelte:head>
  <title>{greeting} — Sverust</title>
  <meta name="description" content="Rendered {totalItems} items (score {totalScore})" />
</svelte:head>

<section>
  <h1>{greeting}</h1>
  <p data-req={requestId}>Items: {totalItems} | Score: {totalScore} | Count: {count}</p>
  <button type="button" onclick={() => (clicks += 1)}>
    Clicked {clicks} times
  </button>

  {#if items.length === 0}
    <p class="empty">No items yet.</p>
  {:else}
    {#each items as item (item.id)}
      <Card heading={item.title} badge={isHeavy ? 'hot' : 'ok'}>
        <p>{item.summary}</p>
        {#snippet actions()}
          <a href={`/items/${item.slug}`}>Open {item.slug}</a>
        {/snippet}
      </Card>
    {/each}
  {/if}
</section>
