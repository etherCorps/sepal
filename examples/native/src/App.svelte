<!--
	Rust from JavaScript: the app's own command answers, and the plugin
	`delay` sends an event back once, `ms` later.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke, on } from 'sepal/native';

	let greeting = $state('…');
	let later = $state('waiting');

	onMount(() => {
		invoke('hello', 'world').then((answer) => (greeting = String(answer)));
		const off = on('delay.done', (value) => (later = String(value)));
		invoke('delay.after', { ms: 300, value: 'a moment later' });
		return off;
	});
</script>

<main>
	<p id="greeting">{greeting}</p>
	<p id="later">{later}</p>
</main>

<style>
	main {
		font-family: system-ui, sans-serif;
		padding: 24px;
	}
</style>
