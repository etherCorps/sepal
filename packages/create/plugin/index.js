// The plugin's JavaScript side: its commands, as functions. They run in the
// app's own host, which `sepal add` builds with the crate in this folder.

import { invoke } from 'sepal/native';

/**
 * @param {string} name
 * @returns {Promise<string>}
 */
export function hello(name) {
	return invoke('__NAME__.hello', name);
}
