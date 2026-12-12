// Forms: what a form does, in every app.
//
// The host draws the controls and edits them: it types into a field, ticks a
// box, moves the focus. Submitting is not its business (Blitz's own ends in a
// navigation, and an app is not at an address that can be loaded again), so
// the rest is here: the `submit` event, from a click on a submit button or
// Enter in a field; the `reset` event and what it puts back; and what a
// form's controls hold, as `new FormData(form, submitter)` reads it.
//
// The DOM layer puts the DOM's names on these (`form.requestSubmit()`,
// `button.form`, `form.elements`). Without it an app has the two events and
// `FormData`.
//
// And links, the other thing a click does once its listeners have run: one
// that leads out of the app is handed to the system (`follow`).

import { File, FormData as Entries } from 'formdata-node';
import { abort_error } from './abort.js';
import { host_call } from './host-call.js';
import { lru } from './lru.js';
import { BlitzEvent, BlitzNode, add_listener, deliver, host_hooks, html, restore, text_of } from './renderer.js';
import { URL } from './url.js';

/** @param {BlitzNode} node @param {string} name */
const attr = (node, name) => node.attrs?.get(name) ?? null;
/** @param {BlitzNode} node @param {string} name */
const has = (node, name) => node.attrs?.has(name) ?? false;

/**
 * The first element below `scope`, in tree order, that `test` accepts.
 * @param {BlitzNode} scope @param {(node: BlitzNode) => boolean} test
 * @returns {BlitzNode | null}
 */
function find(scope, test) {
	for (let node = scope.first; node !== null; node = node.next) {
		if (node.kind !== 'element') continue;
		if (test(node)) return node;
		const inner = find(node, test);
		if (inner !== null) return inner;
	}
	return null;
}

/** The root of the tree a node is in: `<html>` for one on the page. @param {BlitzNode} node */
function top(node) {
	while (node.parent !== null) node = node.parent;
	return node;
}

/**
 * What a control is, as its `type` property says: `submit` for a `<button>`
 * without one, `text` for an `<input>` without one.
 * @param {BlitzNode} node
 */
export function control_type(node) {
	const type = attr(node, 'type') ?? '';
	if (node.tag === 'button') return /^(reset|button)$/i.test(type) ? type.toLowerCase() : 'submit';
	if (node.tag === 'input') return type.toLowerCase() || 'text';
	if (node.tag === 'select') return has(node, 'multiple') ? 'select-multiple' : 'select-one';
	return node.tag === 'textarea' ? 'textarea' : type;
}

/** Whether a node is a button that submits its form. @param {BlitzNode} node */
const submits = (node) => (node.tag === 'button' || node.tag === 'input') && /^(submit|image)$/.test(control_type(node));

/** `<button>`, and the `<input>`s that are buttons: they hold no data of their own. */
const BUTTONS = /^(submit|reset|button|image)$/;

/**
 * The form a control belongs to: the one its `form` attribute names by id,
 * or the nearest one around it.
 * @param {BlitzNode} control
 */
export function owner(control) {
	const id = attr(control, 'form');
	if (id !== null) {
		const named = find(top(control), (node) => attr(node, 'id') === id);
		return named !== null && named.tag === 'form' ? named : null;
	}
	for (let node = control.parent; node !== null; node = node.parent) if (node.tag === 'form') return node;
	return null;
}

/**
 * A form's controls in tree order: those inside it, and those anywhere in
 * its tree that name it with `form`.
 * ponytail: buttons, inputs, selects and textareas. The DOM's `elements`
 * also lists `<fieldset>`, `<output>` and `<object>`, which hold nothing a
 * form sends, and leaves out `<input type=image>`.
 * @param {BlitzNode} form
 */
export function controls(form) {
	/** @type {BlitzNode[]} */
	const list = [];
	// Only a form with an id can be named from outside it; without one,
	// what is inside it is all there is, and the rest of the page is not walked.
	find(has(form, 'id') ? top(form) : form, (node) => {
		if (/^(button|input|select|textarea)$/.test(node.tag) && owner(node) === form) list.push(node);
		return false;
	});
	return list;
}

/** What an `<option>` stands for: its `value`, or else its text. @param {BlitzNode} option */
const option_value = (option) => attr(option, 'value') ?? text_of(option).trim().replace(/\s+/g, ' ');

/**
 * The options of a `<select>` that are chosen. The host draws no list to
 * choose from, so the choice is the app's: Svelte writes it as the select's
 * `value` (an array for `multiple`), HTML marks options `selected`.
 * @param {BlitzNode} select
 */
export function selected(select) {
	/** @type {BlitzNode[]} */
	const all = [];
	find(select, (node) => (node.tag === 'option' && all.push(node), false));
	const multiple = has(select, 'multiple');
	if (select.value !== undefined) {
		const wanted = [select.value].flat().map(String);
		const chosen = all.filter((option) => wanted.includes(option_value(option)));
		return multiple ? chosen : chosen.slice(0, 1);
	}
	const chosen = all.filter((option) => has(option, 'selected'));
	if (multiple) return chosen;
	// One is always chosen: the last one marked, or the first that can be.
	const one = chosen.at(-1) ?? all.find((option) => !has(option, 'disabled'));
	return one === undefined ? [] : [one];
}

/**
 * The names and values a form sends, in the order of its controls: HTML's
 * "constructing the entry set". A box counts when it is ticked, a button
 * when it is the one that submitted, and nothing without a name or with
 * `disabled`.
 * ponytail: a control inside `<fieldset disabled>` still counts, the
 * `formdata` event is not sent, and an image button sends no coordinates.
 * @param {BlitzNode} form
 * @param {BlitzNode | null} [submitter]
 * @returns {[string, string | File][]}
 */
export function entries(form, submitter = null) {
	/** @type {[string, string | File][]} */
	const list = [];
	for (const control of controls(form)) {
		const name = attr(control, 'name');
		if (!name || has(control, 'disabled')) continue;
		const type = control_type(control);
		if (control.tag === 'button' || BUTTONS.test(type)) {
			if (control === submitter && type !== 'image') list.push([name, attr(control, 'value') ?? '']);
		} else if (type === 'checkbox' || type === 'radio') {
			if (control.checked) list.push([name, attr(control, 'value') ?? 'on']);
		} else if (control.tag === 'select') {
			for (const option of selected(control)) if (!has(option, 'disabled')) list.push([name, option_value(option)]);
		} else if (type === 'file') {
			// No file can be chosen: the host has no file input. This is what
			// a browser sends for one left empty.
			list.push([name, new File([], '', { type: 'application/octet-stream' })]);
		} else {
			list.push([name, String(control.value ?? (control.tag === 'textarea' ? text_of(control) : ''))]);
		}
	}
	return list;
}

/**
 * `submitter` has to be a submit button of `form`, as `requestSubmit()` and
 * `new FormData()` insist.
 * @param {BlitzNode} form @param {any} submitter
 */
export function check_submitter(form, submitter) {
	if (!(submitter instanceof BlitzNode) || !submits(submitter)) throw new TypeError('The specified element is not a submit button');
	if (owner(submitter) !== form) throw abort_error('The specified element is not owned by this form element', 'NotFoundError');
}

/** A form, as a warning names it. @param {BlitzNode} form */
const named = (form) => `<form${['id', 'name', 'action'].map((name) => (has(form, name) ? ` ${name}="${attr(form, name)}"` : '')).join('')}>`;

/** @param {string} message */
const warn = (message) => /** @type {any} */ (globalThis).console.warn(`sepal: ${message}`);

/**
 * The forms that have been warned about, each thing once per form: its
 * constraints, which nothing enforces, and a submit that nothing took.
 */
const warned = { constraints: new WeakSet(), untaken: new WeakSet() };

/** What a browser checks before it lets a form be submitted. */
const CONSTRAINTS = ['required', 'pattern', 'min', 'max', 'step', 'minlength', 'maxlength'];

/**
 * A submit that no listener took. A browser would load the form's `action`
 * now; an app has no page to load, so nothing happens, and the first time
 * for each form that is said.
 * @param {BlitzNode} form
 * @param {BlitzNode | null} [submitter]
 */
export function untaken(form, submitter = null) {
	if (warned.untaken.has(form)) return;
	warned.untaken.add(form);
	const method = ((submitter !== null ? attr(submitter, 'formmethod') : null) ?? attr(form, 'method') ?? 'get').toUpperCase();
	warn(`${named(form)} was submitted (${method}) and no listener took it. A browser would load the form's action; an app has no page to load, so nothing happened. Take it in a submit listener that calls preventDefault().`);
}

/**
 * Submit `form` as a user does: tell the page, with a `submit` event that
 * names the button. A form that is not on the page submits nothing.
 * @param {BlitzNode} form
 * @param {BlitzNode | null} [submitter]
 */
export function submit(form, submitter = null) {
	if (top(form) !== html) return;
	// A browser validates the form here and stops one that is invalid.
	// Nothing is validated yet, which a form that asks for it is told once.
	if (!warned.constraints.has(form) && !has(form, 'novalidate') && !(submitter !== null && has(submitter, 'formnovalidate'))) {
		const all = controls(form);
		const asked = CONSTRAINTS.filter((name) => all.some((control) => has(control, name)));
		if (asked.length > 0) {
			warned.constraints.add(form);
			warn(`${named(form)} was submitted without being validated: its controls have constraints (${asked.join(', ')}), and Sepal does not enforce them yet. Check the values in a submit listener; novalidate on the form says that is intended.`);
		}
	}
	const event = new BlitzEvent('submit', form, true, { submitter });
	deliver(form, event);
	if (!event.defaultPrevented) untaken(form, submitter);
}

/**
 * Reset `form`: the `reset` event, and unless a listener cancelled it, its
 * controls put back (`restore` in renderer.js).
 * @param {BlitzNode} form
 */
export function reset(form) {
	const event = new BlitzEvent('reset', form, true, null);
	deliver(form, event);
	if (event.defaultPrevented) return;
	const all = controls(form);
	for (const control of all) restore(control);
	// A tick later each control's binding is told, as Svelte tells its own
	// in a browser (its `bind:` is refused for a custom renderer; what
	// stands in for `bind:value` leaves a handler on the control, see
	// vite/bindings.js). No event is sent: an `oninput` hears nothing.
	Promise.resolve().then(() => {
		for (const control of all) /** @type {any} */ (control).__on_reset?.();
	});
}

/** The fields that stop a form without a submit button from being submitted by Enter when there are two of them. */
const FIELDS = /^(text|search|tel|url|email|password|date|month|week|time|datetime-local|number)$/;

/**
 * Enter in a field: HTML's implicit submission. The form's first submit
 * button is clicked, if it has one, and that click submits; a form without
 * one is submitted only when it has a single field.
 * @param {BlitzNode} field
 */
function implicit(field) {
	const form = owner(field);
	if (form === null) return;
	const all = controls(form);
	const button = all.find(submits);
	if (button !== undefined) {
		if (!has(button, 'disabled')) deliver(button, new BlitzEvent('click', button, true, { button: 0 }));
	} else if (all.filter((control) => control.tag === 'input' && FIELDS.test(control_type(control))).length <= 1) {
		submit(form);
	}
}

/** Where an app is, when nothing says (no DOM layer, so no `location`). */
const APP = 'http://app.localhost/';

/** The links a click on which has been said to do nothing: once each. @type {ReturnType<typeof lru<string, true>>} */
const said = lru('links that did nothing', 64);

/**
 * Follow the link that was clicked, if it leads out of the app: a web or
 * mail address goes to the system's default app for it, which is `open()`
 * in sepal/shell and needs its permission, `permissions.open`. The page
 * stays as it is. A click that does nothing says so once per address, a
 * refusal included: nobody awaits this call.
 *
 * An address in the app is not followed here. SvelteKit's router has
 * cancelled that click and navigated; without a router there is nowhere
 * to go. `target` asks for a new window or tab, and an app has one
 * window: out of the app it changes nothing, inside it nothing happens.
 * @param {BlitzNode} target what was clicked: the link, or something in it
 * @returns {boolean} whether there was a link
 */
function follow(target) {
	/** @type {BlitzNode | null} */
	let link = target;
	while (link !== null && !(/^(a|area)$/i.test(link.tag ?? '') && has(link, 'href'))) link = link.parent;
	if (link === null) return false;
	const here = /** @type {any} */ (globalThis).location?.href ?? APP;
	const url = URL.parse(attr(link, 'href') ?? '', here);
	// Not an address, a script (which runs nowhere here), or a file to save.
	if (url === null || url.protocol === 'javascript:' || has(link, 'download')) return true;
	/** @param {string} why */
	const nothing = (why) => {
		if (said.get(url.href)) return;
		said.set(url.href, true);
		warn(`a click on the link to ${url.href} did nothing: ${why}`);
	};
	if (url.origin === new URL(here).origin) {
		const window = attr(link, 'target') ?? '';
		if (window !== '' && !/^_(self|parent|top)$/i.test(window)) nothing(`target="${window}" asks for another window, and an app has one`);
		return true;
	}
	host_call('open.open', { target: url.href }).catch((error) => nothing(error.message));
	return true;
}

// What a click or a key does once the page's listeners have run and none
// cancelled it.
host_hooks.acted = (target, event) => {
	// Blitz sends no `click` for the middle button (a browser sends
	// `auxclick`), and on a link it is one: there is no tab to open it in.
	// Whatever keys are held, the same: Cmd+click has no tab either.
	// ponytail: the release alone, wherever the press was.
	if ((event.type === 'click' || (event.type === 'pointerup' && event.button === 1)) && follow(target)) return;
	if (event.type === 'click') {
		// What was clicked may be inside the button: its label, an icon.
		/** @type {BlitzNode | null} */
		let button = target;
		while (button !== null && button.tag !== 'button' && button.tag !== 'input') button = button.parent;
		if (button === null || has(button, 'disabled')) return;
		const resets = control_type(button) === 'reset';
		if (!resets && !submits(button)) return;
		const form = owner(button);
		if (form === null) return;
		if (resets) reset(form);
		else submit(form, button);
	} else if (event.type === 'keydown' && event.key === 'Enter' && event instanceof BlitzEvent) {
		// Only a key the user pressed: a script's `KeyboardEvent` submits nothing in a browser either.
		if (target.tag === 'input' && !BUTTONS.test(control_type(target)) && !/^(file|hidden)$/.test(control_type(target))) implicit(target);
	}
};

// The host sends only the events somebody listens for. These four are heard
// whether or not the app listens: `input` is what keeps a control's `value`
// and `checked` true, a click or Enter may submit, and a click or the
// middle button's release (`pointerup`) may be on a link.
for (const type of ['input', 'click', 'keydown', 'pointerup']) add_listener({ listeners: null }, type, () => {});

/** `FormData`, which can also be made from a form: `new FormData(form, submitter)`. */
class FormData extends Entries {
	/** @param {BlitzNode} [form] @param {BlitzNode | null} [submitter] */
	constructor(form, submitter) {
		super();
		if (form === undefined) return;
		if (!(form instanceof BlitzNode) || form.tag !== 'form') throw new TypeError('FormData: the first argument is not a form');
		if (submitter != null) check_submitter(form, submitter);
		for (const [name, value] of entries(form, submitter)) this.append(name, value);
	}
}
/** @type {any} */ (globalThis).FormData = FormData;
