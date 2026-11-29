<script lang="ts">
	// The page asks the stem once; the tests drive everything else.
	let answer = $state('…');
	fetch('/api/hello')
		.then((response) => response.text())
		.then((text) => (answer = text), (error) => (answer = String(error)));
</script>

<main>
	<h1>The stem says</h1>
	<p id="answer">{answer}</p>
</main>

<style>
	main {
		font-family: system-ui, sans-serif;
		padding: 24px;
	}
</style>
