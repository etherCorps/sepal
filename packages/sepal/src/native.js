// Commands written in Rust: an app's own, registered in its `native/` crate
// (`sepal::App::new().command('tracker.import', …)`), and its plugins'
// (`watch.start`, usually called through the plugin's own package). The same
// in the page and in the stem.

import { host_call } from './host-call.js';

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
