<!--
	Forms without the DOM layer: `submit` and `reset` reach `onsubmit` and
	`onreset`, and `new FormData(form, submitter)` reads the controls.
	One control of each kind; crates/host/tests/forms.rs drives it.
-->
<script lang="ts">
	let submits = $state(0);
	let resets = $state(0);
	let sent = $state('');
	let by = $state('');

	function send(event: SubmitEvent) {
		event.preventDefault();
		submits++;
		by = event.submitter?.getAttribute('id') ?? 'none';
		const data = new FormData(event.currentTarget as HTMLFormElement, event.submitter);
		sent = [...data].map(([name, value]) => `${name}=${typeof value === 'string' ? value : `file(${value.name},${value.size})`}`).join('&');
	}
</script>

<form id="all" onsubmit={send} onreset={() => resets++}>
	<p>
		<input id="title" name="title" />
		<input name="kept" value="as written" />
		<input type="hidden" name="token" value="t1" />
		<input name="off" value="never" disabled />
		<input value="nameless" />
		<input type="file" name="upload" />
	</p>
	<p><textarea id="notes" name="notes"></textarea></p>
	<p>
		<input id="agree" type="checkbox" name="agree" />
		<input id="news" type="checkbox" name="news" value="yes" checked />
		<input id="small" type="radio" name="size" value="s" checked />
		<input id="large" type="radio" name="size" value="l" />
	</p>
	<select name="colour">
		<option value="red">Red</option>
		<option selected>Green</option>
	</select>
	<select name="tags" multiple>
		<option selected>a</option>
		<option>b</option>
		<option value="c" selected>C</option>
	</select>
	<p>
		<button id="save" name="intent" value="save">Save</button>
		<button id="publish" name="intent" value="publish">Publish</button>
		<button id="plain" type="button">Not a submit button</button>
		<button id="disabled" disabled>Disabled</button>
		<button id="cancelled" onclick={(event) => event.preventDefault()}>Its click is cancelled</button>
		<button id="undo" type="reset">Reset</button>
	</p>
</form>
<button id="outside" form="all" name="intent" value="outside">Outside the form</button>

<!-- One field and no button: Enter submits. Two fields and no button: it does not. -->
<form onsubmit={send}><input id="alone" name="q" /></form>
<form onsubmit={send}><input id="first" name="first" /><input name="second" /></form>

<p id="submits">{submits}</p>
<p id="resets">{resets}</p>
<p id="by">{by}</p>
<p id="sent">{sent}</p>
