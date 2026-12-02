import { sepal } from 'sepal/vite';
import { defineConfig } from 'vite';

// No DOM layer: what a form does in every app (crates/host/tests/forms.rs).
export default defineConfig({
	plugins: [sepal({ app: { name: 'forms' } })]
});
