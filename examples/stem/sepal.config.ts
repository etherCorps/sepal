import { defineConfig } from 'sepal/vite';

// No `name` or `id`: the fixture has no data directory, so its cookies stay
// in memory and the tests leave nothing behind.
export default defineConfig({
	app: {
		window: { title: 'Stem', width: 480, height: 320 }
	}
});
