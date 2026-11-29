import { readFileSync, writeFileSync } from 'node:fs';
import { defineConfig } from 'vite';

// The fixture's server code: src/server.ts as dist/_server/index.js, one
// self-contained module, and `server: true` in the manifest the page's
// build wrote. SvelteKit apps get theirs from `sepal/adapter`.
export default defineConfig({
	build: {
		ssr: 'src/server.ts',
		outDir: 'dist/_server',
		emptyOutDir: false,
		target: 'es2023',
		rolldownOptions: { output: { entryFileNames: 'index.js' } }
	},
	ssr: { noExternal: true, external: ['node:async_hooks'] },
	plugins: [
		{
			name: 'stem-manifest',
			closeBundle() {
				const path = 'dist/app.json';
				const manifest = JSON.parse(readFileSync(path, 'utf8'));
				writeFileSync(path, JSON.stringify({ ...manifest, server: true }, null, '\t') + '\n');
			}
		}
	]
});
