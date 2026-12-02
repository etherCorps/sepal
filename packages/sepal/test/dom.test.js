// The DOM layer (`sepal/dom`), as examples/shadcn loads it
// with `dom: true`. The mock host's context has ECMAScript built-ins only, so
// everything a library finds here was put there by the layer.

import vm from 'node:vm';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { MockHost } from './mock-host.js';

const host = new MockHost();
await host.load(fileURLToPath(new URL('../../../examples/shadcn/dist', import.meta.url)));
// The router shows the page once its module has loaded.
await host.flush_microtasks();
assert.deepEqual(host.logs.filter(([level]) => level === 2), [], 'no errors logged during mount');

/** Run source in the app's context. Values come back from another realm: compare primitives. */
const run = (source) => vm.runInContext(source, host.context);
const squash = (s) => s.replace(/\s+/g, ' ').trim();

// --- the globals a browser library reaches for --------------------------------
assert.equal(run('window === globalThis && document.body.tagName'), 'BODY');
assert.equal(run('document.body instanceof HTMLElement && !(document.body instanceof SVGElement)'), true);

// --- selectors ------------------------------------------------------------------
assert.equal(run(`document.querySelector('#count').tagName`), 'BUTTON');
assert.equal(run(`document.querySelectorAll('main > div [data-slot=button]').length`), 8);
assert.equal(run(`document.getElementById('count').closest('main') === document.querySelector('main')`), true);
// A selector of one tag, attribute, id or class has a test of its own, which a
// walk of the page calls on every element. Each answers what the general
// matcher does, which `:not(:not(…))` goes through.
for (const selector of ['div', 'DIV', '[data-slot]', '#count', '.flex', 'button[data-slot]', 'main div']) {
	const fast = run(`[...document.querySelectorAll(${JSON.stringify(selector)})].map((node) => node.node_id).join()`);
	const general = selector.includes(' ') ? fast : run(`[...document.querySelectorAll(${JSON.stringify(`:not(:not(${selector}))`)})].map((node) => node.node_id).join()`);
	assert.ok(fast.length > 0, `${selector} finds something`);
	assert.equal(fast, general, selector);
}
assert.equal(run(`document.querySelector('[data-none]')`), null);
// Selectors with generated ids in them, a few thousand: the caches stay at
// their limit, and each still finds what it names.
run(`
	globalThis.marked = document.createElement('i');
	marked.setAttribute('data-n', '2999');
	document.body.appendChild(marked);
	globalThis.found = 0;
	for (let i = 0; i < 3000; i++) if (document.querySelector('[data-n="' + i + '"]') === (i === 2999 ? marked : null)) found++;
`);
assert.equal(run('found'), 3000);
assert.deepEqual(run('JSON.stringify([__sb.stats().caches.selectors, __sb.stats().caches["selector tests"]])'), '[256,256]');
assert.equal(run(`document.querySelector('[data-n="2999"]') === marked && document.querySelector('[data-n="0"]') === null`), true, 'dropped ones parse again');
run('marked.remove()');
assert.equal(run(`document.body.matches('body') && !document.body.matches('[id]') && document.getElementById('count').matches('#count')`), true);

// A selector that ends in a tag tries only the elements of that tag. The
// answers are the walk's (`*` always walks): document order, below the scope,
// nothing detached or removed.
run(`
	globalThis.made = (tag, id) => Object.assign(document.createElement(tag), { id });
	globalThis.a = made('aside', 'a');
	globalThis.b = made('aside', 'b');
	globalThis.c = made('aside', 'c');
	made('aside', 'never-inserted');
	document.body.appendChild(b);
	document.body.insertBefore(a, b);
	a.appendChild(c);
	const gone = made('aside', 'removed');
	document.body.appendChild(gone);
	gone.remove();
	globalThis.svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
	svg.appendChild(made('linearGradient', 'gradient'));
	document.body.appendChild(svg);
	for (let i = 0; i < 70; i++) document.body.appendChild(made('section', 's' + i));
	globalThis.ids = (nodes) => [...nodes].map((node) => node.id || node.tagName).join(' ');
	globalThis.walked = (selector, scope = document) => ids([...scope.querySelectorAll('*')].filter((node) => node.matches(selector)));
`);
for (const selector of ['aside', 'aside aside', 'body > aside', 'aside, svg', 'svg, aside', 'linearGradient', 'LINEARGRADIENT', 'meta[property=csp-nonce]', 'title', 'section', 'html', 'aside:not(#a)']) {
	assert.equal(run(`ids(document.querySelectorAll(${JSON.stringify(selector)}))`), run(`walked(${JSON.stringify(selector)})`), selector);
	assert.equal(run(`document.querySelector(${JSON.stringify(selector)})?.id ?? null`), run(`[...document.querySelectorAll('*')].find((node) => node.matches(${JSON.stringify(selector)}))?.id ?? null`), selector);
}
assert.equal(run(`ids(document.querySelectorAll('aside'))`), 'a c b');
assert.equal(run(`ids(a.querySelectorAll('aside'))`), 'c', 'below the scope only');
assert.equal(run(`ids(document.getElementsByTagName('aside'))`), 'a c b');
assert.equal(run(`document.querySelector('meta[property=csp-nonce]')`), null);
run(`document.head.appendChild(Object.assign(document.createElement('meta'), { id: 'nonce' })).setAttribute('property', 'csp-nonce')`);
assert.equal(run(`document.querySelector('meta[property=csp-nonce]').id`), 'nonce');
run(`document.getElementById('nonce').remove(); for (const node of document.querySelectorAll('aside, svg, section')) node.remove()`);
assert.equal(run(`document.querySelector('meta[property=csp-nonce]') ?? document.querySelector('aside') ?? document.querySelector('section')`), null);
// Libraries borrow methods from the class, not from the node.
assert.equal(run(`Element.prototype.matches.call(document.getElementById('count'), 'button[data-slot^=but]:not([disabled])')`), true);

// --- events: capture on the way down, then the target, then up -------------------
run(`
	globalThis.order = [];
	const button = document.getElementById('count');
	const note = (what) => (event) => order.push(what + (event.target === button ? '' : '?'));
	window.addEventListener('click', note('window'));
	document.addEventListener('click', note('document'));
	document.addEventListener('click', note('document capture'), true);
	document.body.addEventListener('click', note('body capture, once'), { capture: true, once: true });
	button.addEventListener('click', note('button'));
`);
host.dispatch(host.by_id('count'), 'click');
assert.equal(run('order.join(" > ")'), 'document capture > body capture, once > button > document > window');
host.dispatch(host.by_id('count'), 'click');
assert.equal(run('order.slice(5).join(" > ")'), 'document capture > button > document > window');
await host.flush_microtasks();
assert.equal(squash(host.text(host.by_id('count'))), 'Clicked 2', "Svelte's own handler ran too");

// --- writes go through the op buffer, like Svelte's --------------------------------
run(`
	const made = document.createElement('div');
	made.id = 'made';
	made.className = 'a b';
	made.classList.add('c');
	made.style.setProperty('color', 'red');
	made.textContent = 'hello';
	document.body.appendChild(made);
`);
assert.equal(host.by_id('made'), null, 'nothing reaches the host before the turn ends');
host.settle();
assert.equal(host.by_id('made').attrs.class, 'a b c');
assert.match(host.by_id('made').attrs.style, /color:\s*red/);
assert.equal(host.text(host.by_id('made')), 'hello');
run(`document.getElementById('made').remove()`);
host.settle();
assert.equal(host.by_id('made'), null);

// --- layout: the host reports boxes, nothing asks for them ---------------------------
const count = host.by_id('count');
assert.ok(host.measured.has(host.root.id), '<body> is measured from the start, for the viewport size');
run(`
	globalThis.sizes = [];
	globalThis.observer = new ResizeObserver((entries) => {
		sizes.push(entries.map((entry) => entry.target.id + ' ' + entry.contentRect.width + 'x' + entry.contentRect.height).join());
	});
	observer.observe(document.getElementById('count'));
	globalThis.resizes = 0;
	window.addEventListener('resize', () => resizes++);
`);
assert.equal(run(`document.getElementById('count').getBoundingClientRect().width`), 0, 'not laid out yet');
await host.flush_microtasks();
assert.ok(host.measured.has(count.id), 'observing a node asks the host to report it');
assert.equal(run('sizes.length'), 0, 'nothing to report before the first layout');

host.layout(900, 700, [[count, 32, 90, 84, 36]]);
assert.equal(run('sizes.join("|")'), 'count 84x36');
assert.equal(run(`JSON.stringify(document.getElementById('count').getBoundingClientRect())`), '{"x":32,"y":90,"width":84,"height":36,"top":90,"left":32,"right":116,"bottom":126}');
assert.equal(run(`document.getElementById('count').offsetWidth`), 84);
assert.equal(run('[innerWidth, innerHeight, document.documentElement.clientWidth, resizes].join()'), '900,700,900,1');

// Moved, same size: the box is new, the observer has nothing to say.
host.layout(900, 700, [[count, 40, 90, 84, 36]]);
assert.equal(run(`document.getElementById('count').getBoundingClientRect().left`), 40);
assert.equal(run('sizes.length + "," + resizes'), '1,1');
host.layout(800, 600, [[count, 40, 90, 60, 36]]);
assert.equal(run('sizes.join("|") + "," + resizes'), 'count 84x36|count 60x36,2');
run('observer.disconnect()');

// --- scrolling: positions are reported, writes are ops -----------------------------------
run(`
	globalThis.list = document.createElement('div');
	list.id = 'list';
	document.body.appendChild(list);
	globalThis.heard = [];
	list.addEventListener('scroll', (event) => heard.push(event.target.id + ' ' + event.target.scrollTop + ' ' + event.bubbles));
	document.addEventListener('scroll', () => heard.push('document'));
`);
host.settle();
const list = host.by_id('list');
assert.equal(run('list.scrollTop + list.scrollLeft'), 0, 'nothing has scrolled yet');
// The mock host lays nothing out, so sizes come from the box until a scroll says more.
assert.equal(run('list.clientHeight'), 0);
host.scroll(list, [0, 40, 300, 1000, 300, 100]);
assert.equal(run('heard.join()'), 'list 40 false', 'heard on the box itself, and it does not bubble');
assert.equal(run('[list.scrollTop, list.scrollHeight, list.clientHeight, list.clientWidth].join()'), '40,1000,100,300');
// A write reads back at once, clamped to what the host last said the box can scroll.
assert.equal(run('list.scrollTop = 250, list.scrollTop'), 250);
assert.equal(run('list.scrollTop = 5000, list.scrollTop'), 900, 'the host is asked for 5000: the turn may make room for it');
assert.equal(run('list.scrollTop = -10, list.scrollTop'), 0);
assert.equal(run('list.scrollTo({ top: 300 }), list.scrollBy(7, 20), [list.scrollLeft, list.scrollTop].join()'), '0,320', 'nothing to scroll sideways');
run(`list.scrollIntoView({ block: 'nearest' }); list.scrollIntoView(false); list.scrollIntoView()`);
host.settle();
assert.deepEqual(
	host.scrolls.map(([node, ...rest]) => [node.id, ...rest]),
	[[list.id, 0, 250], [list.id, 0, 5000], [list.id, 0, 0], [list.id, 0, 300], [list.id, 7, 320], [list.id, 'into view', 3, 3], [list.id, 'into view', 2, 3], [list.id, 'into view', 0, 3]]
);
run('list.remove()');
host.settle();

// --- an event that hit nothing the app made belongs to <html> -------------------------
run(`globalThis.outside = null; document.addEventListener('pointerdown', (event) => (outside = event.target === document.documentElement));`);
host.settle();
host.dispatch({ id: 0 }, 'pointerdown');
assert.equal(run('outside'), true);

// --- focus: JavaScript moves it with an op, and hears its own events at once ----------
run(`
	globalThis.focus_log = [];
	for (const type of ['focusin', 'focusout']) document.addEventListener(type, (event) => focus_log.push(type + ' ' + event.target.id));
`);
host.settle();
assert.equal(run(`document.activeElement === document.body`), true);
assert.equal(run(`document.getElementById('count').focus(), document.activeElement.id`), 'count');
assert.equal(host.focused, null, 'the host is told at the end of the turn');
host.settle();
assert.equal(host.focused, host.by_id('count'));
// Focus does not land on something that cannot take it.
assert.equal(run(`document.getElementById('greeting').focus(), document.activeElement.id`), 'count');
assert.equal(run(`document.getElementById('name').focus(), focus_log.join()`), 'focusin count,focusout count,focusin name');
// When the host moves the focus (a click, Tab), it says so with events.
host.dispatch(host.by_id('count'), 'focusin');
assert.equal(run(`document.activeElement.id`), 'count');
run(`document.activeElement.blur()`);
host.settle();
assert.equal(host.focused, null);
assert.equal(run(`document.activeElement === document.body`), true);

// --- timers are tasks: the host runs them one at a time --------------------------------
run(`globalThis.ran = []; setTimeout(() => ran.push('a'), 5); setTimeout(() => ran.push('b'), 5); setTimeout(() => { ran.push('c'); setTimeout(() => ran.push('late'), 0); }, 1);`);
host.time += 10;
assert.equal(run('__sb.timers()'), true);
assert.equal(run('ran.join()'), 'c', 'one per call, soonest first');
assert.equal(run('[__sb.timers(), __sb.timers(), __sb.timers()].join() + " " + ran.join()'), 'true,true,false c,a,b');
assert.equal(run('__sb.timers() + " " + ran.join()'), 'true c,a,b,late', 'a timer set during a round waits for the next');
run('__sb.timers()');

// --- the address: `location`, `history`, and links that know where they lead ----------
assert.equal(run('location.href'), 'http://app.localhost/');
run(`
	globalThis.pops = [];
	window.addEventListener('popstate', (event) => pops.push(location.pathname + ' ' + JSON.stringify(event.state)));
	history.pushState({ n: 1 }, '', '/one?x=1');
	history.pushState({ n: 2 }, '', 'two#top');
`);
assert.equal(run('[location.pathname, location.search, location.hash, history.length, history.state.n, document.URL].join(" ")'), '/two  #top 3 2 http://app.localhost/two#top');
assert.equal(run('pops.length'), 0, 'pushState is not a navigation');
run('history.back()');
assert.equal(run('location.pathname'), '/two', 'back() happens in a later task');
host.advance(1);
assert.equal(run('pops.join() + " " + location.href'), '/one {"n":1} http://app.localhost/one?x=1');
run('history.go(-1)');
host.advance(1);
run('history.forward()');
host.advance(1);
assert.equal(run('pops.join("|")'), '/one {"n":1}|/ null|/one {"n":1}');
assert.throws(() => run(`history.pushState(null, '', 'http://elsewhere.test/')`), /Cannot go/);
// A link's `href` is where it leads from here, whatever was written in the attribute.
run(`const link = document.createElement('a'); link.id = 'link'; link.setAttribute('href', '../up?q#h'); document.body.appendChild(link);`);
assert.equal(run(`document.getElementById('link').href + ' ' + document.getElementById('link').getAttribute('href')`), 'http://app.localhost/up?q#h ../up?q#h');
// Asked again, it answers from what is written now and from where the page is
// now: a changed attribute, or a navigation, gives a fresh answer.
run(`document.getElementById('link').setAttribute('href', 'next')`);
assert.equal(run(`document.getElementById('link').href`), 'http://app.localhost/next');
run(`history.pushState(null, '', '/deep/page')`);
assert.equal(run(`document.getElementById('link').href`), 'http://app.localhost/deep/next');
run(`history.back()`);
host.advance(1);
assert.equal(run(`location.pathname + ' ' + document.getElementById('link').href`), '/one http://app.localhost/next');
// A link whose address keeps changing, a few thousand times: the cache stays
// at its limit, and every answer is where the link leads now.
run(`
	globalThis.right = 0;
	const moving = document.getElementById('link');
	for (let i = 0; i < 3000; i++) {
		moving.setAttribute('href', 'item-' + i);
		if (moving.href === 'http://app.localhost/item-' + i) right++;
	}
	moving.setAttribute('href', 'next');
`);
assert.equal(run('right'), 3000);
assert.equal(run('__sb.stats().caches.links'), 1024);
run(`document.getElementById('link').remove(); sessionStorage.setItem('k', 'v'); sessionStorage.other = 1`);
assert.equal(run(`[sessionStorage.getItem('k'), sessionStorage.k, sessionStorage.getItem('other'), sessionStorage.length, sessionStorage.getItem('none')].join()`), 'v,v,1,2,');
assert.equal(run(`new TextDecoder().decode(new TextEncoder().encode('héllo'))`), 'héllo');

// --- events pass through <html> on the way from <body> to the document ----------------
run(`globalThis.through = []; document.documentElement.addEventListener('click', () => through.push('html')); document.addEventListener('click', () => through.push('document'));`);
host.dispatch(host.by_id('count'), 'click');
assert.equal(run('through.join()'), 'html,document');
host.dispatch({ id: 0 }, 'click');
assert.equal(run('through.join()'), 'html,document,html,document', 'an event that starts at <html> is heard there once');

// --- a node cannot go inside itself ------------------------------------------------
// The host would loop forever on a tree with a cycle in it.
assert.throws(() => run(`document.querySelector('main').firstElementChild.appendChild(document.querySelector('main'))`), /descendant/);

// --- a Bits UI component, end to end -------------------------------------------------
assert.equal(squash(host.text(host.by_id('switch-state'))), 'Switch is off');
host.dispatch(host.by_id('switch'), 'click');
await host.flush_microtasks();
assert.equal(squash(host.text(host.by_id('switch-state'))), 'Switch is on');
assert.equal(host.by_id('switch').attrs['data-state'], 'checked');

// --- forms ----------------------------------------------------------------------------
// What SvelteKit's router, `use:enhance` and remote `form()` read, and the
// standard behaviour around it. crates/host/tests/forms.rs and
// router_dom.rs have the same through real clicks and keys.
run(`
	globalThis.el = (tag, attrs = {}, ...children) => {
		const node = document.createElement(tag);
		for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
		node.append(...children);
		return node;
	};
	globalThis.form = el('form', { id: 'f', action: '/save?x=1', 'data-sveltekit-reload': '' },
		el('input', { id: 'f-name', name: 'name', value: 'Ada' }),
		el('input', { id: 'f-box', type: 'checkbox', name: 'box', checked: '' }),
		el('input', { id: 'f-one', type: 'radio', name: 'pick', value: '1', checked: '' }),
		el('input', { id: 'f-two', type: 'radio', name: 'pick', value: '2' }),
		el('button', { id: 'f-go', name: 'go', value: 'yes', formaction: '/other', formmethod: 'POST' }, el('span', { id: 'f-label' }, 'Go')),
		el('button', { id: 'f-off', disabled: '' }, 'Off'));
	document.body.append(form, el('button', { id: 'f-far', form: 'f' }, 'Far'), el('button', { id: 'f-stray' }, 'No form'));
	globalThis.byId = (id) => document.getElementById(id);
	globalThis.heard = [];
	form.addEventListener('submit', (event) => {
		heard.push([event.submitter?.id ?? null, event instanceof SubmitEvent, event.cancelable, event.bubbles, event.target === form].join());
		event.preventDefault();
	});
	byId('f-go').addEventListener('click', () => heard.push('click'));
	globalThis.sent = (...args) => new URLSearchParams(new FormData(form, ...args)).toString();
`);
host.settle();
assert.ok(['input', 'click', 'keydown'].every((type) => host.listening.has(type)), 'the host is asked for what forms run on');

// The properties, as a browser gives them: keywords in lower case with their
// defaults, addresses in full, and the page's own address for a missing one.
assert.equal(run(`[form.method, form.action, form.enctype, form.target, form.noValidate, form.length, form.elements.map((control) => control.id).join(' ')].join()`), 'get,http://app.localhost/save?x=1,application/x-www-form-urlencoded,,false,7,f-name f-box f-one f-two f-go f-off f-far');
assert.equal(run(`const go = byId('f-go'); [go.form === form, go.type, go.name, go.formMethod, go.formAction, go.formEnctype, go.formTarget, go.formNoValidate].join()`), 'true,submit,go,post,http://app.localhost/other,,,false');
assert.equal(run(`const off = byId('f-off'); [off.formMethod, off.formAction === location.href, byId('f-far').form === form, byId('f-name').type, byId('f-box').type, document.body.form, form.form].join()`), ',true,true,text,checkbox,,');
// A shallow copy for SvelteKit, which reads `method` and `action` off one so
// that an <input name="action"> cannot stand in the way.
assert.equal(run(`const copy = HTMLFormElement.prototype.cloneNode.call(form); [copy !== form, copy.tagName, copy.id, copy.action === form.action, copy.childNodes.length, copy.isConnected, HTMLElement.prototype.cloneNode.call(form).method].join()`), 'true,FORM,f,true,0,false,get');
assert.equal(run(`const deep = form.cloneNode(true); [deep.childNodes.length, deep.querySelector('span').textContent, deep.querySelector('span') !== byId('f-label'), deep.firstChild.value].join()`), '6,Go,true,Ada');

// A click inside a submit button submits, and the event names the button.
host.dispatch(host.by_id('f-label'), 'click');
assert.equal(run('heard.join(" ")'), 'click f-go,true,true,true,true');
// So does a click a script makes, and `requestSubmit()`, with or without a button.
run(`heard.length = 0; byId('f-go').click(); byId('f-far').click(); form.requestSubmit(); form.requestSubmit(byId('f-far'))`);
assert.equal(run('heard.map((entry) => entry.split(",")[0]).join()'), 'click,f-go,f-far,,f-far');
// A disabled button, `submit()` and a key event a script made do not.
run(`heard.length = 0; form.submit(); byId('f-name').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))`);
host.dispatch(host.by_id('f-off'), 'click');
assert.equal(run('heard.length'), 0);
// Enter from the keyboard clicks the form's first submit button.
host.dispatch(host.by_id('f-name'), 'keydown', { key: 'Enter' });
assert.equal(run('heard.join(" ")'), 'click f-go,true,true,true,true');
assert.equal(run(`const tried = (...args) => { try { form.requestSubmit(...args); return 'taken'; } catch (error) { return error.name; } }; [tried(byId('f-name')), tried(byId('f-stray')), (() => { try { document.body.requestSubmit(); } catch (error) { return error.name; } })()].join()`), 'TypeError,NotFoundError,TypeError');

// What the form sends follows the host's `input` events, heard here
// whether or not the page listens: text as typed, a box by whether it is
// ticked, and a radio button unticks the rest of its group.
assert.equal(run('sent()'), 'name=Ada&box=on&pick=1');
host.dispatch(host.by_id('f-name'), 'input', { value: 'Grace & co' });
host.dispatch(host.by_id('f-box'), 'input', { value: 'false' });
host.dispatch(host.by_id('f-two'), 'input', { value: 'true' });
assert.equal(run(`[sent(), sent(byId('f-go')), byId('f-box').checked, byId('f-box').matches(':checked'), byId('f-one').checked, form.querySelectorAll(':checked').length].join()`), 'name=Grace+%26+co&pick=2,name=Grace+%26+co&pick=2&go=yes,false,false,false,1');
assert.equal(run(`[() => new FormData(document.body), () => new FormData(form, byId('f-name')), () => new FormData(form, byId('f-stray'))].map((make) => { try { make(); return 'made'; } catch (error) { return error.name; } }).join()`), 'TypeError,TypeError,NotFoundError');

// `reset()`: the event, which can be cancelled, then every control the user
// changed back to what it held, in the host too (the attribute written again).
run(`globalThis.resets = 0; globalThis.keep = true; form.addEventListener('reset', (event) => { resets++; if (keep) event.preventDefault(); }); form.reset();`);
assert.equal(run('[resets, sent()].join()'), '1,name=Grace+%26+co&pick=2');
const before_reset = host.stats.batches;
run('keep = false; HTMLFormElement.prototype.reset.call(form)');
host.settle();
assert.equal(run('[resets, sent()].join()'), '2,name=Ada&box=on&pick=1');
assert.equal(host.by_id('f-name').attrs.value, 'Ada');
assert.ok(host.stats.batches > before_reset, 'the host was told');
// A reset sends the controls no `input` event. What stands in for
// `bind:value` leaves a handler on the control instead, called a tick
// later, as Svelte calls its own bindings' in a browser.
await host.flush_microtasks();
run(`globalThis.inputs = 0; globalThis.told = 0; byId('f-name').addEventListener('input', () => inputs++); byId('f-name').__on_reset = () => told++;`);
host.dispatch(host.by_id('f-name'), 'input', { value: 'typed' });
run('form.reset()');
assert.equal(run('[inputs, told, byId("f-name").value].join()'), '1,0,Ada');
await host.flush_microtasks();
assert.equal(run('[inputs, told].join()'), '1,1');
// `defaultValue` and `defaultChecked`, which Svelte hands a custom renderer
// as attributes, are where a reset goes when a control has them: also for
// one nobody edited, and whatever it held before the edit.
run(`byId('f-name').setAttribute('defaultValue', 'Default'); byId('f-box').setAttribute('defaultChecked', ''); form.reset();`);
assert.equal(run('sent()'), 'name=Default&box=on&pick=1');
host.dispatch(host.by_id('f-name'), 'input', { value: 'typed again' });
host.dispatch(host.by_id('f-box'), 'input', { value: 'false' });
run('form.reset()');
host.settle();
assert.equal(run('sent()'), 'name=Default&box=on&pick=1');
assert.equal(host.by_id('f-name').attrs.value, 'Default');

// What is not done is said once per form. `submit()` would load the form's
// action in a browser, as would a submit that no listener takes; and
// constraints are not enforced.
const warnings = () => host.logs.filter(([level, message]) => level === 1 && message.startsWith('sepal: <form')).map(([, message]) => message);
assert.equal(warnings().length, 1, 'the submit() above');
assert.match(warnings()[0], /^sepal: <form id="f" action="\/save\?x=1"> was submitted \(GET\) and no listener took it/);
run(`
	globalThis.strict = el('form', { id: 'strict', method: 'post' }, el('input', { name: 'age', required: '', min: '18' }), el('button', { id: 'strict-go' }), el('button', { id: 'strict-skip', formnovalidate: '' }));
	globalThis.lenient = el('form', { id: 'lenient', novalidate: '' }, el('input', { name: 'age', required: '' }), el('button', {}));
	document.body.append(strict, lenient);
	lenient.addEventListener('submit', (event) => event.preventDefault());
	lenient.requestSubmit();
	strict.requestSubmit(byId('strict-skip'));
`);
assert.deepEqual(warnings().slice(1), ['sepal: <form id="strict"> was submitted (POST) and no listener took it. A browser would load the form\'s action; an app has no page to load, so nothing happened. Take it in a submit listener that calls preventDefault().'], 'novalidate and formnovalidate say validation is not wanted');
run(`strict.requestSubmit(); strict.requestSubmit(byId('strict-go')); strict.submit();`);
assert.equal(warnings().length, 3);
assert.match(warnings()[2], /^sepal: <form id="strict"> was submitted without being validated: its controls have constraints \(required, min\), and Sepal does not enforce them yet\./);
run('strict.remove(); lenient.remove()');

// Off the page a form submits nothing.
run(`heard.length = 0; form.remove(); byId = null; form.requestSubmit(); document.body.lastChild.remove(); document.body.lastChild.remove()`);
assert.equal(run('heard.length'), 0);

assert.deepEqual(host.logs.filter(([level]) => level === 2), [], 'no errors logged');
console.log('dom layer: ok');
