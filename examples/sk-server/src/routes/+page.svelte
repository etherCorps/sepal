<script lang="ts">
	import { enhance } from '$app/forms';
	import { addOne, echo, getCount, getItems, news, ping, ticks, whoAmI } from '#lib/data.remote.ts';

	let { data, form } = $props();
	let count = $state<number | string>('…');
	// Built with VITE_LIVE=1, the page keeps a live query open (the idle measurement).
	const live = import.meta.env.VITE_LIVE ? news() : null;

	// For the spike's drive scripts: the remote functions, callable from `eval:`.
	(globalThis as any).__spike = { addOne, echo, getCount, getItems, ping, ticks, whoAmI };

	// The page's first remote call, timed: SvelteKit's first request on the stem.
	const began = performance.now();
	getCount().then(
		(value) => {
			(globalThis as any).__first_call = performance.now() - began;
			count = value;
		},
		(error) => (count = String(error))
	);
</script>

<main>
	<p id="user">{data.user}</p>
	<p id="count">{count}</p>
	<form method="POST" use:enhance>
		<input id="name" name="name" value="Ada" />
		<button id="send">Send</button>
	</form>
	<p id="action">{form?.got ?? ''}</p>
	<a id="forms" href="/forms">forms</a>
	{#if live}<p id="news">{live.current ?? '…'}</p>{/if}
</main>
