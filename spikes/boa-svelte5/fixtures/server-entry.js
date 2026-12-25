import { render } from 'svelte/server';
import { createRawSnippet } from 'svelte';
import Layout from './Layout.svelte';
import HomePage from './HomePage.svelte';
import ItemPage from './ItemPage.svelte';

const routes = {
  home: HomePage,
  item: ItemPage,
};

// Track whether module-level state persists inside reused worker contexts
let renderCount = 0;

function renderPage(input) {
  renderCount += 1;
  const PageComponent = routes[input.route];
  if (!PageComponent) {
    throw new Error(`Unknown route: ${input.route}`);
  }

  const useLayout = input.layout !== false;
  let result;

  if (useLayout) {
    // Render page first, inject its SSR HTML body inside layout children snippet
    // (Compare with wrapping via createRawSnippet so Layout + Page stay decoupled!)
    const pageOut = render(PageComponent, { props: input.props ?? {} });
    const children = createRawSnippet(() => ({
      render: () => pageOut.body,
    }));
    const layoutOut = render(Layout, {
      props: {
        title: input.layoutTitle ?? 'Sverust',
        path: input.path ?? '/',
        children,
      },
    });
    result = {
      head: layoutOut.head + pageOut.head,
      body: layoutOut.body,
    };
  } else {
    const pageOut = render(PageComponent, { props: input.props ?? {} });
    result = {
      head: pageOut.head,
      body: pageOut.body,
    };
  }

  return {
    head: result.head,
    body: result.body,
    renderCount,
    keys: Object.keys(result),
    hasThen: typeof result.then === 'function',
  };
}

globalThis.sverustRender = function sverustRender(inputJson) {
  const input = typeof inputJson === 'string' ? JSON.parse(inputJson) : inputJson;
  return JSON.stringify(renderPage(input));
};

globalThis.sverustProbeBuiltins = function sverustProbeBuiltins() {
  const check = (name, fn) => {
    try {
      const val = fn();
      return { name, ok: true, value: String(val).slice(0, 60) };
    } catch (e) {
      return { name, ok: false, error: `${e.name}: ${e.message}` };
    }
  };
  return JSON.stringify([
    check('Symbol', () => typeof Symbol('x')),
    check('Map/Set', () => new Map([['a', 1]]).size + new Set([1, 2]).size),
    check('WeakMap', () => typeof WeakMap),
    check('Object.hasOwn', () => Object.hasOwn({ a: 1 }, 'a')),
    check('Array.prototype.at', () => [10, 20, 30].at(-1)),
    check('structuredClone', () => structuredClone({ a: [1, 2] }).a.length),
    check('TextEncoder', () => new TextEncoder().encode('hi').length),
    check('URL', () => new URL('https://example.com/a?b=1').pathname),
    check('crypto.randomUUID', () => crypto.randomUUID()),
    check('Intl.NumberFormat', () => new Intl.NumberFormat('en-US').format(12345.67)),
    check('Intl.DateTimeFormat', () => new Intl.DateTimeFormat('en-US').format(new Date(0))),
    check('console.warn', () => typeof console?.warn),
    check('queueMicrotask', () => typeof queueMicrotask),
    check('Date.now', () => Date.now()),
  ]);
};
