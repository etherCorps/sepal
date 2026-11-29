<script lang="ts">
	// The package's main entry brings SuperDebug.svelte (legacy `on:`), which
	// Svelte refuses for a custom renderer; `/client` leaves it out.
	import { superForm } from 'sveltekit-superforms/client';

	let { data } = $props();
	let state = $state('…');
	try {
		const { form } = superForm(data.form);
		(globalThis as any).__superform = form;
		state = 'superForm made';
	} catch (error) {
		state = `superForm failed: ${error}`;
	}
</script>

<p id="superform">{state}</p>
