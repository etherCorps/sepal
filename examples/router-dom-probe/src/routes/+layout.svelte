<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { page } from '$app/state';

	let { children }: { children: Snippet } = $props();

	// An app's guard for unsaved changes: how often it was asked, and, while
	// there are some, it keeps the user where they are.
	let guards = $state(0);
	let unsaved = $state(false);
	beforeNavigate((navigation) => {
		guards++;
		if (unsaved) navigation.cancel();
	});
</script>

<div class="bg-background text-foreground flex h-screen flex-col">
	<nav class="flex gap-4 border-b px-6 py-3">
		<a id="nav-a" href="/">A</a>
		<a id="nav-b" href="/b">B</a>
		<a id="nav-forms" href="/forms">Forms</a>
		<!-- Out of the app: not the router's. This app may not open links, so the test's click opens nothing. -->
		<a id="nav-out" href="https://svelte.dev/docs/kit">Docs</a>
		<span id="location">{page.url.pathname}{page.url.search}</span>
		<span id="guards">{guards}</span>
		<button id="unsaved" onclick={() => (unsaved = !unsaved)}>{unsaved ? 'unsaved' : 'saved'}</button>
	</nav>
	<main class="p-6">{@render children()}</main>
</div>
