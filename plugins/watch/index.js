// File watching, for an app whose own host has the sepal-watch plugin
// (`sepal add watch`). The Rust side collects changes per watch and signals
// once (`watch.changed`); this takes the batch (`watch.take`) and hands it
// to the callback. Nothing here runs on a timer.

import { invoke, on } from 'sepal/native';

/** @typedef {{ path: string, kind: 'create' | 'modify' | 'remove' }} Change */
/** @typedef {{ changes: Change[], rescan: boolean, error: string | null }} Batch */

/** The callbacks of the watches started here, by id. @type {Map<number, (batch: Batch) => void>} */
const callbacks = new Map();
/** @type {(() => void) | null} */
let off = null;

/**
 * Take what a watch has, and give it to its callback if there is anything.
 * Taking also clears its signal, so the next change signals again.
 * @param {number} id
 */
function take(id) {
	const handle = callbacks.get(id);
	if (!handle) return;
	invoke('watch.take', { id }).then(
		(/** @type {Batch} */ batch) => {
			if (batch.changes.length > 0 || batch.rescan || batch.error) handle(batch);
		},
		(/** @type {Error} */ error) => handle({ changes: [], rescan: false, error: error.message })
	);
}

/**
 * Watch a file or folder. `callback` gets the changes since the last call,
 * in a batch: each path once, with what it became (`create`, `modify`,
 * `remove`; a save is a `modify`). `rescan` means more changed than a batch
 * holds: read the folder again. `error` says a part of it could not be
 * watched (on Linux, the inotify limit).
 *
 * The path is absolute, or relative to a named folder with `dir` (`data`,
 * `documents`, `downloads`, `desktop`, `home`), and has to be inside what
 * `permissions.watch` allows, or a folder the user picked in a dialog.
 * `ignore` names folders and files that are neither listed nor reported,
 * anywhere under it: `['node_modules', 'target', '.git']` for a checkout.
 *
 * @param {string} path
 * @param {{ dir?: string, recursive?: boolean, ignore?: string[] }} options
 * @param {(batch: Batch) => void} callback
 * @returns {Promise<() => Promise<void>>} stops watching
 */
export async function watch(path, options, callback) {
	off ??= on('watch.changed', (/** @type {{ id: number } | undefined} */ signal, cut) => {
		// The host dropped events (step 3's bound): which watches they were
		// for is lost, so every watch takes what it has.
		if (cut) {
			for (const id of callbacks.keys()) take(id);
			return;
		}
		if (signal) take(signal.id);
	});
	const { id } = await invoke('watch.start', {
		path,
		dir: options.dir,
		recursive: options.recursive ?? false,
		ignore: options.ignore ?? []
	});
	callbacks.set(id, callback);
	// A signal that came before `watch.start` answered found no callback;
	// the watch counts as signalled until something takes it. Take now.
	take(id);
	return async () => {
		callbacks.delete(id);
		await invoke('watch.stop', { id });
	};
}
