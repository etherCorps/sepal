<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { page } from '$app/state';

	let { children }: { children: Snippet } = $props();

	// Where an app would ask about unsaved changes: how often it was asked.
	let guards = $state(0);
	beforeNavigate(() => {
		guards++;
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
	</nav>
	<main class="p-6">{@render children()}</main>
</div>
