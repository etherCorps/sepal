// The OS's keychain, under `permissions.secrets`: the login keychain on
// macOS; on Linux the Secret Service (GNOME Keyring, KWallet), or inside
// Flatpak the Secret portal. Kept under the app's id, which no call can
// name: through this API an app reads its own secrets only. What keeps
// other programs out is the OS's keychain: macOS asks the user before
// another program reads an item; on Linux, outside Flatpak, any program
// running as the user can read the items of an unlocked keyring. Dev keeps
// its secrets apart from the shipped app's (`<id>.dev`). For tokens and
// passwords; anything else belongs in `sepal/settings` or a file.

import { host_call } from './host-call.js';

/**
 * A secret, or null when there is none under `key`. The OS may ask the user
 * first: to unlock the keychain, or, on macOS, to let this build of the app
 * read what another build of it stored.
 * @param {string} key
 * @returns {Promise<string | null>} rejects when there is no keychain, or the user refuses
 */
export function getSecret(key) {
	return host_call('secrets.get', { key });
}

/**
 * Keep a secret under `key`, in place of what was there. A string, up to
 * 64 KB.
 * @param {string} key
 * @param {string} value
 * @returns {Promise<void>}
 */
export function setSecret(key, value) {
	return host_call('secrets.set', { key, value });
}

/**
 * Forget a secret. Nothing under `key` is not an error.
 * @param {string} key
 * @returns {Promise<void>}
 */
export function deleteSecret(key) {
	return host_call('secrets.delete', { key });
}
