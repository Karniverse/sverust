<script>
  let { heading, badge, children, actions } = $props();
</script>

<article class="card">
  <div class="card-head">
    <h2>{heading}</h2>
    {#if badge}
      <span class="badge">{badge}</span>
    {/if}
  </div>
  <div class="card-body">
    {@render children?.()}
  </div>
  {#if actions}
    <div class="card-actions">
      {@render actions()}
    </div>
  {/if}
</article>

<style>
  .card {
    border: 1px solid #e2e8f0;
    border-radius: 8px;
    padding: 1rem;
    margin-top: 1rem;
  }
  .card-head {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .badge {
    font-size: 0.75rem;
    background: #fef3c7;
    color: #92400e;
    padding: 0.125rem 0.5rem;
    border-radius: 999px;
  }
</style>
