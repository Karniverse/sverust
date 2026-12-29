<script>
  let expr = $state('2 + 3 * (4 - 1)');
  let output = $state('11');
  let isError = $state(false);

  const buttons = [
    ['C', 'clear'], ['(', ''], [')', ''], ['/', 'op'],
    ['7', ''], ['8', ''], ['9', ''], ['*', 'op'],
    ['4', ''], ['5', ''], ['6', ''], ['-', 'op'],
    ['1', ''], ['2', ''], ['3', ''], ['+', 'op'],
    ['0', ''], ['.', ''], ['=', 'eq']
  ];

  async function evaluate() {
    if (!expr.trim()) {
      output = '0';
      isError = false;
      return;
    }
    const res = await fetch('/api/eval', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ expr })
    });
    const data = await res.json();
    if (data.ok) {
      output = String(data.value);
      isError = false;
    } else {
      output = data.error || 'Error';
      isError = true;
    }
  }

  function press(label) {
    if (label === 'C') {
      expr = '';
      output = '0';
      isError = false;
    } else if (label === '=') {
      evaluate();
    } else {
      expr += label;
    }
  }

  function onKeydown(ev) {
    if (ev.key === 'Enter' || ev.key === '=') {
      ev.preventDefault();
      evaluate();
    } else if (ev.key === 'Escape') {
      press('C');
    } else if (ev.key === 'Backspace') {
      expr = expr.slice(0, -1);
    } else if (/^[0-9+\-*/().]$/.test(ev.key)) {
      expr += ev.key;
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<section class="display" aria-label="Calculator display">
  <div class="expr">{expr || ' '}</div>
  <div class="result" class:error={isError}>{output}</div>
</section>

<section class="keys" aria-label="Calculator keypad">
  {#each buttons as [label, kind]}
    <button type="button" class={kind} onclick={() => press(label)}>{label}</button>
  {/each}
</section>
