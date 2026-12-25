<script>
  let quickCount = $state(0);
  const doubled = $derived(quickCount * 2);

  const items = [
    { slug: 'boa-engine', title: 'Pure-Rust Boa Pool', summary: '25× faster p50 via reused worker contexts.' },
    { slug: 'svelte-5', title: 'Svelte 5 SSR + Hydration', summary: 'Native wrapper components without seams.' },
    { slug: 'static-html', title: 'Embedded Static HTML', summary: 'Concrete routes served straight from memory.' },
  ];
</script>

<section>
  <span class="pill">v0.1 vertical slice</span>
  <h1>Single-binary Svelte 5 SSR</h1>
  <p>
    Rendered on the server by pure-Rust <strong>Boa</strong> inside <strong>Axum 0.8</strong>,
    then hydrated seamlessly in the browser with <strong>Svelte 5</strong>.
  </p>

  <div class="card">
    <h2>Instant hydration check</h2>
    <p>Count: <strong id="home-count">{quickCount}</strong> (doubled: <strong id="home-doubled">{doubled}</strong>)</p>
    <button id="home-inc" class="primary" type="button" onclick={() => (quickCount += 1)}>
      Increment
    </button>
    <button type="button" onclick={() => (quickCount = 0)}>Reset</button>
  </div>

  <div class="card">
    <h2>Dynamic Rust-loaded routes</h2>
    <ul>
      {#each items as item (item.slug)}
        <li>
          <a href={`/items/${item.slug}`} data-sverust-link data-sverust-prefetch>{item.title}</a>
          — {item.summary}
        </li>
      {/each}
    </ul>
  </div>
</section>
