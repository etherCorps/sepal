import staticAdapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

// A SvelteKit project as someone had it before Sepal: another adapter,
// under a name of its own and with options, and options of its own for
// SvelteKit. `sv.test.js` and the template test run Sepal's add-on on a copy.
export default defineConfig({
	plugins: [
		sveltekit({
			// What the app calls its own version.
			version: { name: 'field-notes-1' },
			adapter: staticAdapter({ fallback: '200.html' })
		})
	],
	build: { target: 'es2022' }
});
