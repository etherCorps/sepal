// Asking the host for something that takes time.
//
// `host_call` hands the request over and returns a promise. The host does the
// work off the UI thread and answers through `__sb.resolve` on a later turn.
// Making the call only queues it on the host side, so it is safe anywhere,
// including inside an event handler.

const host = /** @type {any} */ (globalThis).__sb_host ?? {};

/** @type {Map<number, { resolve: (value: any) => void, reject: (error: Error) => void }>} */
const pending = new Map();
let next_id = 1;

/**
 * @param {string} name e.g. `updater.check`
 * @param {unknown} [args] anything JSON can carry
 * @returns {Promise<any>} the host's answer, parsed from JSON
 */
export function host_call(name, args = null) {
	if (typeof host.call !== 'function') {
		return Promise.reject(new Error(`this host cannot do ${name}`));
	}
	return new Promise((resolve, reject) => {
		const id = next_id++;
		pending.set(id, { resolve, reject });
		host.call(id, name, JSON.stringify(args));
	});
}

/**
 * The host's answer to a call. Wired to `__sb.resolve`.
 * @param {number} id
 * @param {boolean} ok
 * @param {string} payload JSON when `ok`, an error message otherwise
 */
export function settle_call(id, ok, payload) {
	const waiting = pending.get(id);
	if (waiting === undefined) return;
	pending.delete(id);
	if (ok) waiting.resolve(JSON.parse(payload));
	else waiting.reject(new Error(payload));
}

// Events from Rust (`emit` in a command or a plugin's setup), by name. The
// host queues a name's events for this runtime only once it listens for it
// (`events.listen`), so an event nobody hears costs nothing.

/** @typedef {(value: any, cut?: { dropped: number }) => void} Listener */

/** @type {Map<string, Set<Listener>>} */
const listeners = new Map();

/**
 * Listen for the event `name`. Listening starts with the host calls of this
 * turn, in order, so a command called after this in the same turn cannot
 * send one too early.
 * @param {string} name
 * @param {Listener} listener
 * @returns {() => void} removes the listener
 */
export function listen(name, listener) {
	let set = listeners.get(name);
	if (set === undefined) {
		const added = /** @type {Set<Listener>} */ (new Set());
		set = added;
		listeners.set(name, added);
		host_call('events.listen', { name, listening: true }).catch((/** @type {Error} */ error) => {
			// Refused (a plugin's event without its key): nothing will come.
			if (listeners.get(name) === added) listeners.delete(name);
			/** @type {any} */ (globalThis).console.error(error.message);
		});
	}
	const own = set;
	own.add(listener);
	return () => {
		if (!own.delete(listener) || own.size > 0 || listeners.get(name) !== own) return;
		listeners.delete(name);
		host_call('events.listen', { name, listening: false }).catch(() => {});
	};
}

/**
 * An event from the host, as JSON: `[name, value]`, or `[name, null, dropped]`
 * where the host dropped `dropped` of them. Wired to `__sb.event`.
 * @param {string} json
 */
export function deliver_event(json) {
	const [name, value, dropped] = JSON.parse(json);
	const set = listeners.get(name);
	if (set === undefined) return;
	for (const listener of [...set]) {
		try {
			if (dropped === undefined) listener(value);
			else listener(undefined, { dropped });
		} catch (error) {
			/** @type {any} */ (globalThis).console.error(`Error in a listener for ${name}:`, error);
		}
	}
}
