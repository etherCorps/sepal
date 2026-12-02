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

import { File, FormData as Entries } from 'formdata-node';
import { abort_error } from './abort.js';
import { BlitzEvent, BlitzNode, add_listener, deliver, host_hooks, html, restore, text_of } from './renderer.js';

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

/**
 * Submit `form` as a user does: tell the page, with a `submit` event that
 * names the button. A form that is not on the page submits nothing.
 * @param {BlitzNode} form
 * @param {BlitzNode | null} [submitter]
 */
export function submit(form, submitter = null) {
	if (top(form) !== html) return;
	deliver(form, new BlitzEvent('submit', form, true, { submitter }));
}

/**
 * Reset `form`: the `reset` event, and unless a listener cancelled it, every
 * control the user changed back to what it held before (`restore`).
 * @param {BlitzNode} form
 */
export function reset(form) {
	const event = new BlitzEvent('reset', form, true, null);
	deliver(form, event);
	if (event.defaultPrevented) return;
	for (const control of controls(form)) {
		// The control is told with an `input` event of its own, which does
		// not bubble: state that follows the control (`bind:value`, an
		// `oninput`) follows it back. A browser sends none; there Svelte
		// listens for the form's reset instead.
		if (restore(control)) deliver(control, new BlitzEvent('input', control, false, null));
	}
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

// What a click or a key does once the page's listeners have run and none
// cancelled it.
host_hooks.acted = (target, event) => {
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

// The host sends only the events somebody listens for. These three are heard
// whether or not the app listens: `input` is what keeps a control's `value`
// and `checked` true, and a click or Enter may submit.
for (const type of ['input', 'click', 'keydown']) add_listener({ listeners: null }, type, () => {});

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
