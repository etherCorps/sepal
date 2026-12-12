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
	// What the app itself writes into a field, and a field it is bound to.
	let kept = $state('as written');
	let draft = $state('');
	let heard = $state(0);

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
		<input id="kept" name="kept" value={kept} />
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
		<button id="rewrite" type="button" onclick={() => (kept = 'rewritten')}>The app writes a value</button>
	</p>
</form>
<button id="outside" form="all" name="intent" value="outside">Outside the form</button>

<!-- One field and no button: Enter submits. Two fields and no button: it does not. -->
<form onsubmit={send}>one field, no button: <input id="alone" name="q" /></form>
<form onsubmit={send}>two fields, no button: <input id="first" name="first" /><input name="second" /></form>

<!-- A bound field follows a reset, and its `oninput` hears nothing of one. -->
<form onsubmit={send}>
	bound: <input id="draft" name="draft" bind:value={draft} oninput={() => heard++} />
	<button id="draft-undo" type="reset">Reset</button>
	state: "<span id="draft-state">{draft}</span>", input events: <span id="heard">{heard}</span>
</form>

<!-- Nothing enforces a constraint yet, and no listener takes this submit: each is warned about, once. -->
<form id="strict" method="post" action="/nowhere">
	required, and nobody listens: <input name="email" required minlength="3" />
	<button id="lost">No listener</button>
</form>

<p>
	submits: <span id="submits">{submits}</span>, resets: <span id="resets">{resets}</span>, last submitted by:
	<span id="by">{by}</span>
</p>
<p>sent: <span id="sent">{sent}</span></p>

<!--
	Links. One out of the app goes to the system, which this app may not ask
	for (no `permissions.open`): the tests click them and nothing opens.
-->
<p>
	<a id="out" href="https://example.com/docs">out</a>
	<a id="keyed" href="https://example.com/keyed">out, by Enter</a>
	<a id="held" href="https://example.com/held">out, with a key held</a>
	<a id="middle" href="https://example.com/middle">out, by the middle button</a>
	<a id="blank" href="https://example.com/blank" target="_blank"><b id="blank-inner">out, in a new tab</b></a>
	<a id="mail" href="mailto:someone@example.com">mail</a>
	<a id="phone" href="tel:+15550100">phone</a>
	<a id="cancelled-link" href="https://example.com/kept" onclick={(event) => event.preventDefault()}>cancelled</a>
	<a id="inside" href="/elsewhere">inside</a>
	<a id="inside-blank" href="/elsewhere" target="_blank">inside, in a new tab</a>
	<a id="script" href="javascript:void(0)">a script</a>
	<a id="saved" href="https://example.com/file.zip" download>a download</a>
</p>
