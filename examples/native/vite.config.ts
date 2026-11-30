import { defineConfig } from 'vite';
import { sepal } from 'sepal/vite';

// App settings live in sepal.config.ts; the app's own host is native/.
export default defineConfig({
	plugins: [sepal()]
});
