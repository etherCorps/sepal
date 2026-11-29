<script lang="ts">
	import { enhance } from '$app/forms';
	import { addOne, echo, getCount, getItems, ticks, whoAmI } from '#lib/data.remote.ts';

	let { data, form } = $props();
	let count = $state<number | string>('…');

	// For the spike's drive scripts: the remote functions, callable from `eval:`.
	(globalThis as any).__spike = { addOne, echo, getCount, getItems, ticks, whoAmI };

	getCount().then((value) => (count = value), (error) => (count = String(error)));
</script>

<main>
	<p id="user">{data.user}</p>
	<p id="count">{count}</p>
	<form method="POST" use:enhance>
		<input id="name" name="name" value="Ada" />
		<button id="send">Send</button>
	</form>
	<p id="action">{form?.got ?? ''}</p>
</main>
