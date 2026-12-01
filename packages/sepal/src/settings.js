// The app's settings: a store of JSON values by key, kept by the host in
// `settings.json` in the app's data directory. The page, the server code and
// the app's Rust share it, and each hears the others' changes. Needs
// `permissions.settings`. Two running instances of one app overwrite each
// other's settings.

import { host_call, listen } from './host-call.js';

/**
 * A setting's value, or undefined when it is not set.
 * @param {string} key
 * @returns {Promise<any>}
 */
export async function get(key) {
	return (await host_call('settings.get', { key })).value;
}

/**
 * Set a setting to anything JSON can carry, on disk before the promise
 * settles. Undefined removes it, as JSON drops it.
 * Every call is a flush to the disk (milliseconds): set on a choice made,
 * not on every key press.
 * @param {string} key
 * @param {unknown} value
 * @returns {Promise<void>} rejects past 1 MB of settings
 */
export function set(key, value) {
	if (value === undefined) return remove(key);
	return host_call('settings.set', { key, value });
}

/** @param {string} key @returns {Promise<void>} */
export function remove(key) {
	return host_call('settings.remove', { key });
}

/** Every setting. @returns {Promise<Record<string, any>>} */
export function all() {
	return host_call('settings.all');
}

/**
 * Hear the changes the rest of the app makes (the other runtime, or Rust),
 * not this runtime's own, as the web's `storage` event. `value` is
 * undefined for a removal. When changes came faster than the app took
 * them and some were dropped, `key` is null: read them again with `all()`.
 * @param {(key: string | null, value: any) => void} listener
 * @returns {() => void} stops listening
 */
export function onChange(listener) {
	return listen('settings.change', (/** @type {any} */ change) => (change ? listener(change.key, change.value) : listener(null, undefined)));
}
