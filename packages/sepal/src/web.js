// The web platform's classes that are not ECMAScript, for both runtimes (the
// UI's, with or without the DOM layer, and the backend's): installed as
// globals when the engine has none.
//
//   URL, URLSearchParams             url.js
//   TextEncoder, TextDecoder         text.js
//   AbortController, AbortSignal     abort.js
//   fetch, Headers, Request, Response fetch.js
//   ReadableStream, WritableStream,  web-streams-polyfill (MIT)
//     TransformStream and the
//     queuing strategies
//   Blob, File, FormData             formdata-node (MIT)
//   btoa, atob                       base64.js (V8 has neither; QuickJS-ng both)
//
// `Event` and `EventTarget` are not here: the DOM layer has its own, which
// know about the renderer's events.

import { Blob, File, FormData } from 'formdata-node';
import { ByteLengthQueuingStrategy, CountQueuingStrategy, ReadableStream, TransformStream, WritableStream } from 'web-streams-polyfill';
import { AbortController, AbortSignal, abort_error } from './abort.js';
import { decode, encode } from './base64.js';
import { fetch, Headers, Request, Response } from './fetch.js';
import { TextDecoder, TextEncoder } from './text.js';
import { URL, URLSearchParams } from './url.js';

const classes = {
	URL,
	URLSearchParams,
	TextEncoder,
	TextDecoder,
	AbortController,
	AbortSignal,
	fetch,
	Headers,
	Request,
	Response,
	ReadableStream,
	WritableStream,
	TransformStream,
	ByteLengthQueuingStrategy,
	CountQueuingStrategy,
	Blob,
	File,
	FormData
};
for (const [name, value] of Object.entries(classes)) {
	if (typeof (/** @type {any} */ (globalThis)[name]) !== 'function') /** @type {any} */ (globalThis)[name] = value;
}

// QuickJS-ng has `btoa` and `atob`; a bare V8 isolate has neither, and
// libraries take them for granted (SvelteKit encodes remote functions'
// arguments with them).
if (typeof (/** @type {any} */ (globalThis).btoa) !== 'function') {
	/** @type {any} */ (globalThis).btoa = (/** @type {string} */ text) => {
		text = String(text);
		const bytes = new Uint8Array(text.length);
		for (let i = 0; i < text.length; i++) {
			const code = text.charCodeAt(i);
			if (code > 255) throw abort_error('btoa: the string has characters outside Latin-1', 'InvalidCharacterError');
			bytes[i] = code;
		}
		return encode(bytes);
	};
}
if (typeof (/** @type {any} */ (globalThis).atob) !== 'function') {
	/** @type {any} */ (globalThis).atob = (/** @type {string} */ text) => {
		const bytes = decode(String(text).replace(/[\t\n\f\r ]/g, ''));
		let out = '';
		for (let i = 0; i < bytes.length; i += 8192) out += String.fromCharCode(...bytes.subarray(i, i + 8192));
		return out;
	};
}

// `navigator`, as a web worker's (and Node's) has it: every app's, page and
// stem alike, with the user's locales and the system's `platform`
// (`MacIntel`, `Linux x86_64`, `Win32`: libraries choose between Cmd and
// Ctrl by it), which the host hands each runtime before its first script.
if (/** @type {any} */ (globalThis).navigator === undefined) {
	const host = /** @type {any} */ (globalThis).__sb_host;
	/** @type {string[]} */
	const locales = host?.locales ?? [];
	const languages = Object.freeze(locales.length > 0 ? [...locales] : ['en-US']);
	/** @type {any} */ (globalThis).navigator = { userAgent: 'sepal', platform: host?.platform ?? '', language: languages[0], languages, maxTouchPoints: 0, onLine: true };
}

export { URL, URLSearchParams, TextEncoder, TextDecoder, AbortController, AbortSignal, fetch, Headers, Request, Response, ReadableStream, WritableStream, TransformStream, Blob, File, FormData };
