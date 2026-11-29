import { sveltekit } from '@sveltejs/kit/vite';
import adapter from 'sepal/adapter';
import { sepal, withSepal } from 'sepal/vite';
import { defineConfig } from 'vite';

// Spike: SvelteKit's server on the stem. `ssr.noExternal` makes the server
// build self-contained, which the stem's loader needs (no package names).
export default defineConfig({
	plugins: [
		sveltekit(
			withSepal({
				adapter: adapter({ out: process.env.SK_OUT ?? 'dist' }),
				experimental: { remoteFunctions: true },
				// Svelte compiles a component for the server with `customRenderer`
				// as an empty function, imports and all: SvelteKit then never sees
				// the page's remote functions and the client build stops.
				dynamicCompileOptions: ({ compileOptions, environment }) =>
					environment.config.consumer === 'server'
						? { experimental: { ...compileOptions.experimental, customRenderer: undefined } }
						: undefined
			})
		),
		sepal()
	],
	ssr: { noExternal: true }
});
