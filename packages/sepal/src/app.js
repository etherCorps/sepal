// The app as a whole, beyond its window.

import { host_call } from './host-call.js';

/**
 * Quit the app: its window, its server code, the process. Needs no
 * permission. An app with `background: true` keeps running when its last
 * window closes, and ends only through this (or the system's Quit).
 * @returns {Promise<void>}
 */
export function quit() {
	return host_call('app.quit');
}
