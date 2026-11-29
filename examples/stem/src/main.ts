import { mount } from 'sepal';
import { invoke } from 'sepal/native';
import App from './App.svelte';
mount(App);

// For the host's tests (crates/host/tests/commands.rs): commands called
// from the page.
declare global {
	var invoke: (name: string, args?: unknown) => Promise<unknown>;
}
globalThis.invoke = invoke;
