import fs from 'node:fs/promises';
import path from 'node:path';
import * as esbuild from 'esbuild';
import { compile } from 'svelte/compiler';

const root = process.cwd();
const mode = process.argv[2] === 'release' ? 'release' : 'dev';
const minify = mode === 'release';
const distDir = path.join(root, 'dist');
const publicAssetsDir = path.join(distDir, 'public', 'assets');

function sveltePlugin(generate, cssChunks) {
  return {
    name: `sverust-${generate}`,
    setup(build) {
      build.onLoad({ filter: /\.svelte$/ }, async (args) => {
        const source = await fs.readFile(args.path, 'utf8');
        const result = compile(source, {
          filename: args.path,
          generate,
          css: 'external',
          dev: false,
        });
        for (const w of result.warnings) {
          console.warn(`[svelte:${generate}] ${path.basename(args.path)} -> ${w.code}: ${w.message}`);
        }
        if (result.css?.code) {
          cssChunks.push(result.css.code);
        }
        return {
          contents: result.js.code,
          loader: 'js',
          resolveDir: path.dirname(args.path),
        };
      });
    },
  };
}

await fs.mkdir(publicAssetsDir, { recursive: true });

const serverCss = [];
const clientCss = [];

await esbuild.build({
  entryPoints: [path.join(distDir, 'server-entry.js')],
  bundle: true,
  platform: 'neutral',
  mainFields: ['svelte', 'module', 'main'],
  conditions: ['svelte', 'default'],
  format: 'iife',
  globalName: 'SverustServerBundle',
  target: ['es2022'],
  minify,
  outfile: path.join(distDir, 'server.js'),
  plugins: [sveltePlugin('server', serverCss)],
  logLevel: 'warning',
});

await esbuild.build({
  entryPoints: [path.join(distDir, 'client-entry.js')],
  bundle: true,
  platform: 'browser',
  mainFields: ['svelte', 'browser', 'module', 'main'],
  conditions: ['svelte', 'browser', 'default'],
  format: 'esm',
  target: ['es2022'],
  minify,
  outfile: path.join(publicAssetsDir, 'client.js'),
  plugins: [sveltePlugin('client', clientCss)],
  logLevel: 'warning',
});

const baseCss = await fs.readFile(path.join(root, 'app', 'style.css'), 'utf8');
const combinedCss = [baseCss, ...clientCss].join('\n');
await fs.writeFile(path.join(publicAssetsDir, 'style.css'), combinedCss, 'utf8');

const sStat = await fs.stat(path.join(distDir, 'server.js'));
const cStat = await fs.stat(path.join(publicAssetsDir, 'client.js'));
const cssStat = await fs.stat(path.join(publicAssetsDir, 'style.css'));
console.log(
  `[sverust] Built (${mode}): server.js=${sStat.size}B client.js=${cStat.size}B style.css=${cssStat.size}B`
);
