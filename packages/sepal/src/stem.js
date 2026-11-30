// The stem's runtime: what an app's server code runs on, on a thread and a
// JavaScript engine of its own (`crates/host/src/stem.rs`). The server code
// is a module, `_server/index.js`, that hands `serve()` its handler. Every
// request the page makes to the app's own origin that is not for a file
// reaches the handler as a `Request`; the `Response` it returns streams
// back to the page. `serve()` is experimental: what puts an app's code
// there is still open (HANDOVER.md, "The stem's API: open").
//
// The server code has what every app has (`web.js`: `fetch`, streams,
// `URL`, `FormData`, …), `console`, timers on the host's clock, and
// `node:async_hooks`, which the host provides (`async-context.js`). Not the
// DOM, and no other Node builtin. What it may do outside the app is what the
// app's manifest allows the page.

import { run_timers, next_timer, track_rejection, report_rejections } from './shims.js';
import { host_call, settle_call, deliver_event } from './host-call.js';
import { encode, decode, to_bytes } from './base64.js';
import { Request, Response } from './web.js';

/**
 * What `serve()` takes: a function from a `Request` to its `Response` (or a
 * promise of one), or an object with one as `fetch`, as servers on the web
 * platform take them. Typed loosely: the app's code knows these classes by
 * its own (DOM) types, and this package has none to name.
 * @typedef {((request: any) => unknown) | { fetch(request: any): unknown }} Handler
 */

/** @type {{ fetch(request: Request): unknown } | null} */
let handler = null;

/** The readers of the bodies being sent, by request id: the page can cancel one. */
const sending = new Map();

/**
 * The stores the page shares with the stem, as of the last change the host
 * passed on, for reading without asking. None is shared yet
 * (`sessionStorage` is the page's alone); the order is what is in place:
 * a request sees every change the page made before it.
 * @type {Map<string, string>}
 */
const stores = new Map();

// The host's entry points into the stem. It calls these and nothing else.
/** @type {any} */ (globalThis).__sb = {
	timers: run_timers,
	next_timer,
	resolve: settle_call,
	event: deliver_event,
	rejection: track_rejection,
	rejections: report_rejections,
	/** A request, as JSON: `{ id, method, url, headers, body }`, the body in base64 or null. @param {string} json */
	request: (json) => void respond(JSON.parse(json)),
	/** The page stopped reading this response. @param {string} id */
	cancel: (id) => void sending.get(Number(id))?.cancel().catch(() => {}),
	/** The page changed a shared store: `[[key, value or null], …]`. @param {string} json */
	storage: (json) => {
		for (const [key, value] of JSON.parse(json)) {
			if (value === null) stores.delete(key);
			else stores.set(key, value);
		}
	},
	stores
};

/**
 * Answer the page's requests to the app's origin with `next`. Call it once,
 * from the server code's entry module; a later call replaces the handler.
 * A request that arrives before it is answered with a 500.
 *
 * Experimental: what puts an app's code on the stem is not decided yet
 * (SvelteKit's own server, or functions of Sepal's own), and this may
 * change shape with it.
 * @experimental
 * @param {Handler} next
 */
export function serve(next) {
	handler = typeof next === 'function' ? { fetch: next } : next;
}

/**
 * @param {{ id: number, method: string, url: string, headers: [string, string][], body: string | null }} request
 */
async function respond({ id, method, url, headers, body }) {
	/** @type {Response} */
	let response;
	try {
		if (handler === null) throw new Error('the server code has not called serve()');
		const request = new Request(url, { method, headers, body: body === null ? null : decode(body) });
		const answer = await handler.fetch(request);
		if (!(answer instanceof Response)) throw new TypeError(`the handler answered with ${answer}, not a Response`);
		response = answer;
	} catch (error) {
		// As a server would: the page gets a 500, the details go to the log.
		/** @type {any} */ (globalThis).console.error(`[stem] ${method} ${url}:`, error);
		response = new Response('Internal Error', { status: 500 });
	}
	const head = { id, status: response.status, status_text: response.statusText, headers: [...response.headers] };
	try {
		await host_call('stem.head', head);
	} catch {
		// The page is no longer waiting.
		await response.body?.cancel().catch(() => {});
		return;
	}
	if (method === 'HEAD' || response.body === null) {
		await host_call('stem.end', { id });
		return;
	}
	const reader = response.body.getReader();
	sending.set(id, reader);
	try {
		for (;;) {
			const { value, done } = await reader.read();
			if (done) break;
			// One answer at a time: the next chunk is read once the host has this one.
			if (value.byteLength > 0) await host_call('stem.chunk', { id, chunk: encode(to_bytes(value)) });
		}
		await host_call('stem.end', { id });
	} catch (error) {
		await reader.cancel(error).catch(() => {});
		await host_call('stem.fail', { id, message: String(/** @type {any} */ (error)?.message ?? error) }).catch(() => {});
	} finally {
		sending.delete(id);
	}
}
