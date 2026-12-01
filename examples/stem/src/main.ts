import { mount } from 'sepal';
import { invoke, on } from 'sepal/native';
import * as settings from 'sepal/settings';
import * as programs from 'sepal/process';
import App from './App.svelte';
mount(App);

// For the host's tests (crates/host/tests/commands.rs, events.rs): commands
// called from the page, and the events they send back.
declare global {
	var invoke: (name: string, args?: unknown) => Promise<unknown>;
	var on: typeof import('sepal/native').on;
	var settings: typeof import('sepal/settings');
	var programs: typeof import('sepal/process');
}
globalThis.invoke = invoke;
globalThis.on = on;
globalThis.settings = settings;
globalThis.programs = programs;
