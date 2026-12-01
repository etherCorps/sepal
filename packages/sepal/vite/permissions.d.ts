/**
 * What the app may do, beyond its own page: `permissions` in
 * `sepal.config.ts`. Each key is default-deny.
 *
 * A plugin's package adds its own key, which its commands need:
 *
 * ```ts
 * declare module 'sepal/permissions' {
 *   interface Permissions { watch?: boolean | string[] }
 * }
 * ```
 *
 * (`sepal/vite`'s `Permissions` is this one; augment it here, where it is
 * declared.) A key no installed package declares is an error here, as the
 * host's own check is at launch.
 */
export interface Permissions {
	/** Which URLs `fetch` may reach: origins, optionally with a path prefix, or a host with a wildcard. `true` allows any. */
	http?: boolean | string[];
	/** Which directories the file APIs may touch: `data`, `documents`, `downloads`, `desktop`, `home`, or absolute paths. `true` allows any. */
	fs?: boolean | string[];
	/** Open, save and message dialogs. */
	dialog?: boolean;
	/** Reading and writing the clipboard. */
	clipboard?: boolean;
	/** Opening web and mail links, and allowed files, in their default app. */
	open?: boolean;
	/** Changing the window: minimise, maximise, decorations, close, drag. */
	window?: boolean;
	/**
	 * The system's details (`info()` in `sepal/os`): platform, version, locale,
	 * host name, dark mode. Environment variables only by name, listed in
	 * `env`, which gives `info()` too.
	 */
	os?: boolean | { env?: string[] };
	/** The app's settings (`sepal/settings`), shared with the app's Rust. */
	settings?: boolean;
	/**
	 * The programs `sepal/process` may run: names (`'git'`, found in the
	 * app's `PATH` and the usual install folders) and absolute paths. `true`
	 * allows any. The list limits which programs start, not what they do:
	 * `git` runs hooks and aliases, and a shell or `node` runs anything.
	 */
	process?: boolean | string[];
	/**
	 * The OS's keychain (`sepal/secrets`): the login keychain on macOS, the
	 * Secret Service or the Secret portal on Linux. Kept under the app's id;
	 * on Linux other programs of the user's can read an unlocked keyring.
	 */
	secrets?: boolean;
	/**
	 * The system's notifications (`sepal/notifications`). On macOS the user
	 * is asked as well, the first time.
	 */
	notifications?: boolean;
}
