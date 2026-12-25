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

// Remove stale hashed JS chunks from previous builds so they are not embedded.
for (const entry of await fs.readdir(publicAssetsDir)) {
  if (entry.endsWith('.js')) {
    await fs.rm(path.join(publicAssetsDir, entry), { force: true });
  }
}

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

// Route-level code splitting: all chunks live flat under dist/public/assets/ with
// content hashes and the reserved `sverust-v1-` prefix so relative ESM imports
// resolve verbatim and every chunk is embedded into the single Rust binary.
const clientBuild = await esbuild.build({
  entryPoints: { client: path.join(distDir, 'client-entry.js') },
  bundle: true,
  splitting: true,
  metafile: true,
  platform: 'browser',
  mainFields: ['svelte', 'browser', 'module', 'main'],
  conditions: ['svelte', 'browser', 'default'],
  format: 'esm',
  target: ['es2022'],
  minify,
  entryNames: 'sverust-v1-[name]-[hash]',
  chunkNames: 'sverust-v1-chunk-[hash]',
  outdir: publicAssetsDir,
  plugins: [sveltePlugin('client', clientCss)],
  logLevel: 'warning',
});

const baseCss = await fs.readFile(path.join(root, 'app', 'style.css'), 'utf8');
const combinedCss = [baseCss, ...clientCss].join('\n');
await fs.writeFile(path.join(publicAssetsDir, 'style.css'), combinedCss, 'utf8');

const outputs = Object.entries(clientBuild.metafile?.outputs ?? {}).filter(([outPath]) =>
  outPath.endsWith('.js')
);
let entryFile = '';
const chunkFiles = [];
let totalClientBytes = 0;
let entryBytes = 0;

for (const [outPath, info] of outputs) {
  const file = path.basename(outPath);
  const size = info.bytes ?? (await fs.stat(path.join(publicAssetsDir, file))).size;
  totalClientBytes += size;
  if (info.entryPoint && file.startsWith('sverust-v1-client-')) {
    entryFile = file;
    entryBytes = size;
  } else {
    chunkFiles.push(file);
  }
}
chunkFiles.sort();

if (!entryFile) {
  throw new Error('Could not locate compiled client entry chunk (sverust-v1-client-*.js)');
}

await fs.writeFile(
  path.join(distDir, 'client-manifest.json'),
  JSON.stringify({ entry: entryFile, chunks: chunkFiles }, null, 2),
  'utf8'
);

const sStat = await fs.stat(path.join(distDir, 'server.js'));
const cssStat = await fs.stat(path.join(publicAssetsDir, 'style.css'));
console.log(
  `[sverust] Built (${mode}): server.js=${sStat.size}B client_entry=${entryBytes}B chunks=${chunkFiles.length} (${totalClientBytes}B total) style.css=${cssStat.size}B`
);
