// Commands written in Rust: an app's own, registered in its `native/` crate
// (`sepal::App::new().command('tracker.import', …)`), and its plugins'
// (`watch.start`, usually called through the plugin's own package). The same
// in the page and in the stem. And the events they send back.

import { host_call, listen } from './host-call.js';

/**
 * Call a command. A plugin's needs its key in `permissions`; an app's own
 * needs none.
 * @param {string} name e.g. `tracker.import`
 * @param {unknown} [args] anything JSON can carry
 * @returns {Promise<any>} the command's answer; rejects with its error
 */
export function invoke(name, args = null) {
	return host_call(`native.${name}`, args);
}

/**
 * Listen for an event a command or a plugin sends from Rust. A plugin's
 * events (`watch.change`) need its key in `permissions`, as its commands do;
 * without it the refusal is printed and nothing arrives. Events are dropped
 * when they come faster than the app takes them: the listener is then called
 * once with no value and the count, `listener(undefined, { dropped })`,
 * where they would have been.
 * @param {string} name e.g. `watch.change`
 * @param {(value: any, cut?: { dropped: number }) => void} listener
 * @returns {() => void} removes the listener
 */
export function on(name, listener) {
	return listen(name, listener);
}
