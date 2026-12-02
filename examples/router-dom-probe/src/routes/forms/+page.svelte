<!--
	Forms under SvelteKit: a GET form its router takes, one whose own
	listener cancels the submit, and a POST form with `use:enhance`.
	There is no server here, so the enhanced one stops at its callback.
-->
<script lang="ts">
	import { enhance } from '$app/forms';

	let kept = $state(0);
	let resets = $state(0);
	let seen = $state('');
</script>

<h1 id="title">Forms</h1>

<form id="search" action="/b" class="flex gap-2">
	<input id="q" name="q" class="border" />
	<button id="go" name="via" value="button" class="border px-2">Search</button>
</form>

<form
	id="stay"
	action="/b"
	onsubmit={(event) => {
		event.preventDefault();
		kept++;
	}}
>
	<button id="stay-go" class="border px-2">Cancelled</button>
	<span id="kept">{kept}</span>
</form>

<form
	id="post"
	method="POST"
	action="?/save"
	class="flex gap-2"
	onreset={() => resets++}
	use:enhance={({ action, formData, submitter, cancel }) => {
		seen = `${new URLSearchParams(formData as any)} by ${submitter?.id || 'nothing'} to ${action.pathname}${action.search}`;
		cancel();
	}}
>
	<input id="name" name="name" class="border" />
	<input id="remember" type="checkbox" name="remember" />
	<button id="send" name="intent" value="send" class="border px-2">Send</button>
	<span id="resets">{resets}</span>
</form>
<p id="seen">{seen}</p>
