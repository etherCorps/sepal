// The package's side of a watch, against a stand-in host: a signal that
// comes before `watch.start` has answered is not lost, a drop notice
// (`listener(undefined, { dropped })`) takes every watch, and an empty take
// does not reach the callback. The Rust side is crates/host/tests/watch.rs.

import assert from 'node:assert/strict';

/** @type {{ id: number, name: string, args: any }[]} */
const calls = [];
/** @type {any} */ (globalThis).__sb_host = {
	call: (/** @type {number} */ id, /** @type {string} */ name, /** @type {string} */ args) =>
		calls.push({ id, name, args: JSON.parse(args) })
};
const { settle_call, deliver_event } = await import('../../packages/sepal/src/host-call.js');
const { watch } = await import('./index.js');

const turn = () => new Promise((done) => setTimeout(done, 0));
/** The calls of one name made since `from`. @param {string} name @param {number} from */
const made = (name, from = 0) => calls.slice(from).filter((call) => call.name === name);
/** Answer a call. @param {{ id: number }} call @param {unknown} value */
const answer = (call, value) => settle_call(call.id, true, JSON.stringify(value));
const empty = { changes: [], rescan: false, error: null };

/** @type {any[]} */
const first = [];
const starting = watch('/tmp/a', { recursive: true }, (batch) => first.push(batch));
await turn();
answer(made('events.listen')[0], null);
// The change signals before the start has answered: no callback yet.
deliver_event(JSON.stringify(['watch.changed', { id: 7 }]));
answer(made('native.watch.start')[0], { id: 7, path: '/tmp/a' });
await starting;
await turn();
const takes = made('native.watch.take');
assert.deepEqual(takes.map((call) => call.args), [{ id: 7 }], 'taken once the start has answered');
answer(takes[0], { changes: [{ path: '/tmp/a/x', kind: 'create' }], rescan: false, error: null });
await turn();
assert.deepEqual(first, [{ changes: [{ path: '/tmp/a/x', kind: 'create' }], rescan: false, error: null }]);

/** @type {any[]} */
const second = [];
const mark = calls.length;
const again = watch('/tmp/b', {}, (batch) => second.push(batch));
await turn();
answer(made('native.watch.start', mark)[0], { id: 8, path: '/tmp/b' });
await again;
await turn();
// Nothing there: an empty take does not reach the callback.
answer(made('native.watch.take', mark)[0], empty);
await turn();
assert.deepEqual(second, []);

// The host dropped some `watch.changed`: which watches they were for is
// lost, so every watch takes.
const before = calls.length;
deliver_event(JSON.stringify(['watch.changed', null, 3]));
await turn();
assert.deepEqual(
	made('native.watch.take', before).map((call) => call.args.id).sort(),
	[7, 8]
);

console.log('watch: ok');
