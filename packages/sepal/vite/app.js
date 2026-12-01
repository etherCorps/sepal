// What every way of building an app shares, whichever router it uses: reading
// `sepal.config.ts`, writing the manifest the host reads (`app.json`),
// compiling the modules to bytecode, and opening the app in dev and
// reloading it after each rebuild.
//
// Runs in Node.

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadConfigFromFile } from 'vite';
import { find_host } from '@ethercorps/calyx';

const CONFIG_FILES = ['sepal.config.ts', 'sepal.config.js', 'sepal.config.mjs'];

/**
 * What `sepal()` tells the SvelteKit adapter (`sepal/adapter`), which runs
 * inside SvelteKit's build and has no other way to reach it: the project,
 * the settings from `sepal.config.ts`, and what to do once the app is
 * written to a directory (open or reload the dev window). `null` until
 * `sepal()` has run.
 * @type {{ session: { root: string, options: import('./vite.js').Config, written: (out_dir: string) => void } | null }}
 */
export const kit = { session: null };

/**
 * Read the project's config file, if it has one.
 * @param {string} project
 * @param {import('vite').ConfigEnv} env
 * @returns {Promise<{ config: import('./vite.js').Config, path: string | null }>}
 */
export async function load_config(project, env) {
	const path = CONFIG_FILES.map((file) => join(project, file)).find((file) => existsSync(file));
	if (path === undefined) return { config: {}, path: null };
	// Vite's own loader: it handles TypeScript, and calls a function export with `env`.
	const loaded = await loadConfigFromFile(env, path, project, 'silent');
	return { config: /** @type {import('./vite.js').Config} */ (loaded?.config ?? {}), path };
}

/** The Sepal app icon, for an app that has none of its own. A byte copy of assets/brand/sepal-app-icon-1024.png. */
export const SEPAL_ICON = fileURLToPath(new URL('./icon.png', import.meta.url));

/**
 * The contents of `app.json`, or `null` when the config says nothing the host
 * needs. `icon` is a file to write into the build as `icon.png`: the Sepal
 * icon, when the app has no icon of its own. Throws with a message for the
 * user when the icon is not usable.
 * @param {import('./vite.js').Config} options
 * @param {string} root the project
 * @param {string} static_dir where the icon is looked for; empty when there is none
 * @returns {{ json: string, icon: string | null, warnings: string[] } | null}
 */
export function manifest(options, root, static_dir) {
	if (!options.app && !options.permissions) return null;
	const app = { ...options.app };
	// The version in package.json is the app's version unless the config says otherwise.
	if (app.version === undefined) {
		const pkg = join(root, 'package.json');
		if (existsSync(pkg)) app.version = JSON.parse(readFileSync(pkg, 'utf8')).version;
	}
	// The icon is one of the static files: it is copied into the build with
	// them, and the manifest names it by the same relative path.
	if (app.icon === undefined && static_dir && existsSync(join(static_dir, 'icon.png'))) app.icon = 'icon.png';
	let icon = null;
	if (app.icon === undefined) {
		// No icon of the app's own: the build gets the Sepal icon, under the
		// name a static one would have had.
		app.icon = 'icon.png';
		icon = SEPAL_ICON;
	} else {
		// The host decodes PNG only; fail here rather than when the app starts.
		if (!app.icon.toLowerCase().endsWith('.png')) throw new Error(`app.icon must be a PNG file, got ${app.icon}`);
		if (!static_dir || !existsSync(join(static_dir, app.icon))) {
			throw new Error(`app.icon: there is no ${app.icon} in the static directory (${static_dir || 'turned off'})`);
		}
	}
	const json = JSON.stringify(options.permissions ? { ...app, permissions: options.permissions } : app, null, '\t') + '\n';
	return { json, icon, warnings: process_warnings(options.permissions) };
}

/**
 * Programs that run whatever they are given (`SHELLS` in
 * crates/host/src/api/process.rs).
 */
const SHELLS = ['sh', 'bash', 'zsh', 'fish', 'dash', 'ksh', 'csh', 'tcsh', 'osascript', 'powershell', 'pwsh', 'cmd', 'env', 'xargs', 'python', 'perl', 'ruby', 'node', 'bun', 'deno', 'npx'];

/**
 * What to say about `permissions.process` when it allows running anything:
 * `true`, or a list that names a shell or a script runner. A warning, not
 * an error: some apps are for exactly that.
 * @param {{ process?: unknown } | undefined} permissions
 * @returns {string[]}
 */
export function process_warnings(permissions) {
	const allowed = permissions?.process;
	if (allowed === true) return ['permissions.process is true: the app can run any program. List the programs it needs instead'];
	if (!Array.isArray(allowed)) return [];
	return allowed.flatMap((entry) => {
		// Without its folder and version: `/usr/bin/python3.12` is `python`.
		const name = String(entry).split('/').pop()?.replace(/[\d.]+$/, '') ?? '';
		return SHELLS.includes(name) ? [`permissions.process lists \`${entry}\`: ${name} runs whatever it is given, so the app can run any program`] : [];
	});
}

/**
 * The flags for dev's throwaway bundle: `--dev`, which leaves the page out
 * of it and signs it for this Mac, with the app's identity when
 * `SEPAL_SIGN` names one. Its signature is then the same from one build
 * of the app to the next, and so is the program the keychain and the
 * notification settings know.
 */
export function dev_bundle_flags() {
	return process.env.SEPAL_SIGN ? ['--dev', '--sign', process.env.SEPAL_SIGN] : ['--dev'];
}

/**
 * The app's window in dev. The first call opens it; every later one reloads
 * it in place. Returns a function to call after each successful build.
 *
 * An app with `native/` runs its own host: built first (the window opens
 * when it is), built again on every change to it or to a crate it has by
 * path, and restarted when that changes the binary. A build that fails keeps
 * the last good host running; one that never succeeded opens nothing. Both
 * keep dev going until the next change.
 * @param {() => { root: string, out_dir: string, name: string | undefined }} project read at the first call
 */
export function dev_window(project) {
	/** @type {import('node:child_process').ChildProcess | null} */
	let host = null;
	let gave_up = false;
	/** The app's own host, once there is one; `undefined` until the first call looks. @type {Promise<void> | null | undefined} */
	let native;
	/** The binary to start once the running host has quit, for a restart. @type {string | null} */
	let next = null;

	/** Start the host on `bin`, out of a throwaway bundle on macOS. @param {string} bin */
	const open = (bin) => {
		const { root, out_dir, name } = project();
		// macOS takes an app's name and Dock icon from the bundle it runs
		// from, so in dev the host runs out of a throwaway one. It still
		// loads the app from the build directory, not from the copy inside the bundle.
		if (process.platform === 'darwin' && name) {
			const made = spawnSync(bin, ['--bundle', out_dir, resolve(root, 'node_modules/.sepal'), ...dev_bundle_flags()], {
				encoding: 'utf8'
			});
			if (made.status === 0) {
				const bundle = made.stdout.trim();
				bin = join(bundle, 'Contents/MacOS', basename(bundle, '.app'));
			} else {
				console.warn(`sepal: running unbundled: ${made.stderr.trim()}`);
			}
		}

		const started = bin;
		const child = spawn(started, ['--watch', out_dir], { stdio: ['pipe', 'inherit', 'inherit'] });
		host = child;
		child.on('error', (error) => {
			console.error(`sepal: cannot start ${started}: ${error.message}`);
			process.exit(1);
		});
		// Closing the window ends the session, unless it closed for a new
		// host. The other direction needs no code: when the build tool exits,
		// the host's stdin closes and it quits.
		child.on('exit', (code) => {
			if (next === null) process.exit(code ?? 0);
			const binary = next;
			next = null;
			open(binary);
		});
	};

	/** Build native/ and keep it built, opening and restarting the window. @param {string} manifest */
	const own_host = async (manifest) => {
		const { announce, build, path_crates, tag_problem, toolchain_problem, watch_crates, written, VERSION } =
			await import('./native.js');
		const problem = tag_problem(manifest, VERSION) ?? toolchain_problem();
		if (problem) {
			console.error(problem);
			process.exit(1);
		}
		let built_at = 0;
		const run = async () => {
			announce(manifest, 'dev');
			const started = Date.now();
			const built = await build(manifest, 'dev');
			if ('error' in built) {
				console.error(
					`sepal: native/ did not build (${built.error}); ${host ? 'the window stays on the last host that did' : 'the app opens once it does'}. Save again to retry.`
				);
				return;
			}
			console.error(`sepal: native/ built in ${((Date.now() - started) / 1000).toFixed(1)} s`);
			process.env.SEPAL_HOST = built.binary;
			const at = written(built.binary);
			if (host === null) open(built.binary);
			else if (at !== built_at) {
				// A new binary: the page starts over on it.
				next = built.binary;
				host.stdin?.end();
			}
			built_at = at;
		};
		// One build at a time; a change during one builds again after it.
		let building = Promise.resolve();
		let again = false;
		const rebuild = () => {
			if (again) return;
			again = true;
			building = building
				.then(() => {
					again = false;
					return run();
				})
				.catch((error) => console.error(`sepal: building native/ failed: ${error.message ?? error}`));
		};
		let stop = () => {};
		const watch_all = async () => {
			stop();
			stop = watch_crates(await path_crates(manifest), (file) => {
				// The crates by path may have changed with a manifest.
				if (file.endsWith('Cargo.toml')) void watch_all();
				rebuild();
			});
		};
		await watch_all();
		rebuild();
		await building;
	};

	return () => {
		if (gave_up) return;
		if (host !== null) {
			// The host reloads on every line it reads.
			host.stdin?.write('reload\n');
			return;
		}
		if (native === undefined) {
			// SEPAL_HOST, when set, is the host to run, whatever native/ has.
			const { root } = project();
			const manifest = process.env.SEPAL_HOST ? null : join(root, 'native', 'Cargo.toml');
			native = manifest && existsSync(manifest) ? own_host(manifest) : null;
		}
		// The window opens once the app's own host is built, on the build
		// that is newest then.
		if (native !== null) return;

		let bin;
		try {
			bin = find_host().path;
		} catch (error) {
			console.warn(`sepal: the app will not open: ${/** @type {Error} */ (error).message}`);
			gave_up = true;
			return;
		}
		open(bin);
	};
}

/**
 * Compile the app's modules to bytecode with this machine's calyx (`calyx
 * --compile`), which writes `x.js.qbc` next to each `x.js`: the host then
 * loads them without parsing them. The app folder is a new build, so every
 * module is compiled. Without a calyx that can, the app loads its
 * JavaScript, as it always could: the build says so, and goes on.
 * @param {string} dir the app folder
 * @param {(message: string) => void} warn
 * @returns {string | null} calyx's summary, or null when nothing was compiled
 */
export function compile_bytecode(dir, warn) {
	let bin;
	try {
		bin = find_host().path;
	} catch (error) {
		warn(`sepal: the app's modules were not compiled to bytecode, so it loads their JavaScript: ${/** @type {Error} */ (error).message}`);
		return null;
	}
	const done = spawnSync(bin, ['--compile', dir], { encoding: 'utf8' });
	if (done.error || done.status !== 0) {
		// A calyx from before --compile takes it for the app folder.
		if (done.stderr?.includes('--compile is not an app folder')) {
			warn(`sepal: ${bin} is a calyx from before \`--compile\`, so the app's modules were not compiled to bytecode and it loads their JavaScript. A current calyx compiles them.`);
			return null;
		}
		const why = done.error?.message ?? done.stderr.trim();
		warn(`sepal: compiling the app's modules to bytecode failed, so it loads their JavaScript: ${why}`);
		return null;
	}
	// Modules that stayed JavaScript, one line each.
	for (const line of done.stderr.split('\n').filter(Boolean)) warn(`sepal: ${line}`);
	return done.stdout.trim() || null;
}
