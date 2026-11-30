export interface Change {
	/** Absolute and canonical, as `sepal/fs` gives paths. */
	path: string;
	/** What the path became since the last batch. A save is a `modify`. */
	kind: 'create' | 'modify' | 'remove';
}

export interface Batch {
	changes: Change[];
	/** More changed than a batch holds: read the folder again. */
	rescan: boolean;
	/** A part of it could not be watched (on Linux, the inotify limit). */
	error: string | null;
}

/**
 * Watch a file or folder; `callback` gets each batch of changes. Resolves to
 * a function that stops watching.
 */
export function watch(
	path: string,
	options: {
		dir?: 'data' | 'documents' | 'downloads' | 'desktop' | 'home';
		recursive?: boolean;
		/** Names of folders and files neither listed nor reported: `['node_modules', 'target', '.git']`. */
		ignore?: string[];
	},
	callback: (batch: Batch) => void
): Promise<() => Promise<void>>;

declare module 'sepal/permissions' {
	interface Permissions {
		/**
		 * The folders `watch` may watch, read as `fs`'s: `true`, or a list of
		 * `data`, `documents`, `downloads`, `desktop`, `home` and absolute
		 * paths. A folder the user picks in a dialog may be watched whatever
		 * this says, but the key has to be there: `[]` means only those.
		 */
		watch?: boolean | string[];
	}
}
