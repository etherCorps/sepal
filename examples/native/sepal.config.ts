import { defineConfig } from 'sepal/vite';

// An app with its own host (native/): a command of its own, `hello`, the
// plugin `delay` (delay/) and the plugin `watch` (plugins/watch, added with
// `sepal add watch`), each of which needs its key.
export default defineConfig({
	app: {
		name: 'Native',
		id: 'app.sepal.native',
		version: '0.1.0',
		window: { title: 'Native', width: 480, height: 320 }
	},
	permissions: { delay: true, watch: ['data'], fs: ['data'] }
});
