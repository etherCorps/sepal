import { defineConfig } from 'vite';
import { sepal } from 'sepal/vite';

// The page. Its server code is built by vite.server.config.ts.
export default defineConfig({
	plugins: [sepal()]
});
