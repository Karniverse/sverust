import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as esbuild from 'esbuild';
import { compile } from 'svelte/compiler';

const root = path.dirname(fileURLToPath(import.meta.url));
const distDir = path.join(root, 'dist');
await fs.rm(distDir, { recursive: true, force: true });
await fs.mkdir(distDir, { recursive: true });

function sveltePlugin(generate, extraCss) {
  return {
    name: `svelte-${generate}`,
    setup(build) {
      build.onLoad({ filter: /\.svelte$/ }, async (args) => {
        const source = await fs.readFile(args.path, 'utf8');
        const result = compile(source, {
          filename: args.path,
          generate,
          css: 'external',
          dev: false,
        });
        if (result.warnings.length > 0) {
          for (const w of result.warnings) {
            console.warn(`[svelte:${generate}] ${w.code}: ${w.message}`);
          }
        }
        let contents = result.js.code;
        if (result.css?.code) {
          extraCss.push(result.css.code);
        }
        return {
          contents,
          loader: 'js',
          resolveDir: path.dirname(args.path),
        };
      });
    },
  };
}

const serverCss = [];
const clientCss = [];

// 1. Server SSR bundle (single IIFE with globalThis.sverustRender)
const serverBuild = await esbuild.build({
  entryPoints: [path.join(root, 'fixtures/server-entry.js')],
  bundle: true,
  platform: 'neutral',
  mainFields: ['svelte', 'module', 'main'],
  conditions: ['svelte', 'default'],
  format: 'iife',
  globalName: 'SverustBundle',
  // Target ES2022 so esbuild avoids cutting-edge syntax while keeping modern JS lean for Boa
  target: ['es2022'],
  minify: true,
  outfile: path.join(distDir, 'server.js'),
  metafile: true,
  plugins: [sveltePlugin('server', serverCss)],
  logLevel: 'warning',
});

// 2. Also emit an unminified server bundle for inspecting generated Svelte 5 runtime code
await esbuild.build({
  entryPoints: [path.join(root, 'fixtures/server-entry.js')],
  bundle: true,
  platform: 'neutral',
  mainFields: ['svelte', 'module', 'main'],
  conditions: ['svelte', 'default'],
  format: 'iife',
  globalName: 'SverustBundle',
  target: ['es2022'],
  minify: false,
  outfile: path.join(distDir, 'server.dev.js'),
  plugins: [sveltePlugin('server', [])],
  logLevel: 'warning',
});

// 3. Client hydration bundle
const clientBuild = await esbuild.build({
  entryPoints: [path.join(root, 'fixtures/client-entry.js')],
  bundle: true,
  platform: 'browser',
  mainFields: ['svelte', 'browser', 'module', 'main'],
  conditions: ['svelte', 'browser', 'default'],
  format: 'esm',
  target: ['es2022'],
  minify: true,
  outfile: path.join(distDir, 'client.js'),
  metafile: true,
  plugins: [sveltePlugin('client', clientCss)],
  logLevel: 'warning',
});

await fs.writeFile(path.join(distDir, 'style.css'), clientCss.join('\n'), 'utf8');

const serverStat = await fs.stat(path.join(distDir, 'server.js'));
const serverDevStat = await fs.stat(path.join(distDir, 'server.dev.js'));
const clientStat = await fs.stat(path.join(distDir, 'client.js'));
const cssStat = await fs.stat(path.join(distDir, 'style.css'));

console.log('Built Svelte 5 SSR spike bundles:');
console.log(`  dist/server.js     : ${serverStat.size.toLocaleString()} bytes (minified)`);
console.log(`  dist/server.dev.js : ${serverDevStat.size.toLocaleString()} bytes (unminified)`);
console.log(`  dist/client.js     : ${clientStat.size.toLocaleString()} bytes (minified)`);
console.log(`  dist/style.css     : ${cssStat.size.toLocaleString()} bytes`);
console.log(`  server inputs      : ${Object.keys(serverBuild.metafile.inputs).length}`);
console.log(`  client inputs      : ${Object.keys(clientBuild.metafile.inputs).length}`);
