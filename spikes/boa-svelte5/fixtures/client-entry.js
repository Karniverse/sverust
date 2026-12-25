import { hydrate } from 'svelte';
import Layout from './Layout.svelte';
import HomePage from './HomePage.svelte';
import ItemPage from './ItemPage.svelte';

const routes = {
  home: HomePage,
  item: ItemPage,
};

const bootEl = document.getElementById('__sverust_data');
if (bootEl) {
  const payload = JSON.parse(bootEl.textContent || '{}');
  const Page = routes[payload.route];
  if (Page) {
    hydrate(Layout, {
      target: document.getElementById('app'),
      props: {
        title: payload.layoutTitle ?? 'Sverust',
        path: payload.path ?? '/',
        children: (target) => {
          hydrate(Page, {
            target,
            props: payload.props ?? {},
          });
        },
      },
    });
  }
}
