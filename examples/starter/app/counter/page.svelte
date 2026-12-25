<script>
  let count = $state(1);
  let text = $state('');
  let entries = $state([
    { id: 1, label: 'Pure-Rust Boa SSR' },
    { id: 2, label: 'Native layout wrappers' },
  ]);
  let nextId = $state(3);
  const summary = $derived(`${entries.length} item(s), count = ${count}`);

  function addEntry(event) {
    event.preventDefault();
    const trimmed = text.trim();
    if (!trimmed) return;
    entries.push({ id: nextId, label: trimmed });
    nextId += 1;
    text = '';
  }

  function removeEntry(id) {
    entries = entries.filter((e) => e.id !== id);
  }
</script>

<svelte:head>
  <title>Counter — Sverust</title>
</svelte:head>

<section class="card">
  <h1>Interactive Runes Workbench</h1>
  <p id="counter-summary">{summary}</p>
  <div class="row">
    <button id="counter-dec" type="button" onclick={() => (count -= 1)}>-</button>
    <strong id="counter-value">{count}</strong>
    <button id="counter-inc" class="primary" type="button" onclick={() => (count += 1)}>+</button>
  </div>

  <form onsubmit={addEntry} class="form-row">
    <input id="entry-input" type="text" placeholder="Add a note..." bind:value={text} />
    <button id="entry-add" type="submit" class="primary">Add</button>
  </form>

  <ul class="entry-list">
    {#each entries as entry (entry.id)}
      <li>
        <span>{entry.label}</span>
        <button type="button" onclick={() => removeEntry(entry.id)}>Remove</button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin: 0.75rem 0 1.25rem;
  }
  .form-row {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 1rem;
  }
  .entry-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 0.5rem;
  }
  .entry-list li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.5rem 0.75rem;
    border: 1px solid #e2e8f0;
    border-radius: 8px;
  }
</style>
