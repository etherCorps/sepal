<!--
	Rust from JavaScript: the app's own command answers, the plugin `delay`
	sends an event back once, `ms` later, and `sepal-watch` reports what
	changes in the app's data folder.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke, on } from 'sepal/native';
	import { mkdir } from 'sepal/fs';
	import { watch } from 'sepal-watch';

	let greeting = $state('…');
	let later = $state('waiting');
	let changes = $state('not watching yet');

	onMount(() => {
		invoke('hello', 'world').then((answer) => (greeting = String(answer)));
		const off = on('delay.done', (value) => (later = String(value)));
		invoke('delay.after', { ms: 300, value: 'a moment later' });
		let stop: (() => Promise<void>) | undefined;
		mkdir('', { dir: 'data' })
			.then(() =>
				watch('', { dir: 'data', recursive: true }, (batch) => {
					changes = batch.changes.map((change) => `${change.kind} ${change.path.split('/').pop()}`).join(', ');
				})
			)
			.then((stopping) => {
				stop = stopping;
				changes = 'watching';
			})
			.catch((error: Error) => (changes = error.message));
		return () => {
			off();
			void stop?.();
		};
	});
</script>

<main>
	<p id="greeting">{greeting}</p>
	<p id="later">{later}</p>
	<p id="changes">{changes}</p>
</main>

<style>
	main {
		font-family: system-ui, sans-serif;
		padding: 24px;
	}
</style>
