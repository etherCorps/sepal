// The system the app runs on. `info()` needs `permissions.os`; an
// environment variable is read only by name, and only one listed in
// `permissions.os.env`: they often hold tokens. The locale is every app's,
// as `navigator.language`, with no permission.

import { host_call } from './host-call.js';

/**
 * @typedef {object} Info
 * @property {string} platform `macos`, `linux` or `windows`
 * @property {string} arch `arm64` or `x64`, as the npm packages and the update feed name them
 * @property {string | null} name the system's name: `macOS`, or the Linux distribution's (`Ubuntu`)
 * @property {string | null} version the system's version: `15.3`, `24.04`
 * @property {string} locale the user's preferred locale, `en-IN`
 * @property {string[]} locales every locale the user prefers, in order
 * @property {string | null} hostname
 * @property {boolean | null} dark whether the user chose a dark appearance; null where the host cannot tell
 */

/** @returns {Promise<Info>} */
export function info() {
	return host_call('os.info');
}

/**
 * An environment variable listed in `permissions.os.env`, or null when it
 * is not set. The app's own environment: a bundle opened from Finder does
 * not see what a shell profile exports, so this can answer differently in
 * dev and in the shipped app.
 * @param {string} name
 * @returns {Promise<string | null>}
 */
export function env(name) {
	return host_call('os.env', { name });
}
