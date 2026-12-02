#!/usr/bin/env node
// The sepal command: run, bundle and screenshot an app, and write and build
// its own host (`native/`). Building the JavaScript is Vite's job (`vite
// build`, and `vite build --watch` for dev).

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { find_host, platform_package } from '@ethercorps/calyx';

// What native/ needs is loaded only for an app that has it.
const native_tools = () => import('./vite/native.js');

const own = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));

const USAGE = `usage:
  sepal run [dist]                          open the built app in a window
  sepal bundle [dist] [out-dir] [--sign <identity>] [--notarize <keychain-profile>]
               [--update-key <private-key-file>] [--update-notes <text>]
                                            build a macOS .app; with a key, also the signed update
                                            (SEPAL_SIGN names the identity when --sign does not;
                                            dev signs an app's own host with it too)
  sepal signer generate <private-key-file>  make the key pair updates are signed with
  sepal screenshot <out.png> [dist] [WIDTHxHEIGHT]
  sepal native init                         write native/: the app's own host, in Rust
  sepal native build [--profile dev|dist]   build it (dev and bundle do this too); prints the binary
  sepal native update                       point native/ at this release of sepal
  sepal native clean                        remove the build cache every app on this machine shares
  sepal add <name>…                         add a plugin (watch, or a package by its full name); anything
                                            else is handed to \`sv add\`
  sepal check                               check that the plugins, native/ and permissions agree, then svelte-check

Build first with \`vite build\`. For dev, \`vite build --watch\` opens the app
and reloads it on every save. With native/, run, screenshot, bundle and dev
build the app's own host first, with cargo.
To start a project: pnpm create sepal my-app`;

/** @param {string} message @returns {never} */
function fail(message) {
	console.error(message);
	process.exit(1);
}

/** This machine's calyx, once its version is known to fit. @returns {string} */
function calyx() {
	/** @type {ReturnType<typeof find_host>} */
	let found;
	try {
		found = find_host();
	} catch (error) {
		fail(`sepal: ${/** @type {Error} */ (error).message}`);
	}
	// The pins are exact (sepal -> calyx -> the platform package), so this only
	// happens to a node_modules put together by hand or half updated. A
	// calyx from SEPAL_HOST is the user's choice and is not checked.
	if (found.version !== null && found.version !== own.version) {
		fail(
			`sepal: this is sepal ${own.version}, but its calyx binary (${platform_package()}) is ${found.version}.\n` +
				`They have to be the same version. Reinstall sepal@${own.version} (or remove node_modules and install\n` +
				'again). To run a different calyx on purpose, point SEPAL_HOST at it.'
		);
	}
	return found.path;
}

/** Run a binary with these arguments and exit with its status. @param {string} bin @param {string[]} args @returns {never} */
function start(bin, args) {
	const { status, error } = spawnSync(bin, args, { stdio: 'inherit' });
	if (error) fail(`sepal: cannot start ${bin}: ${error.message}`);
	process.exit(status ?? 1);
}

/** Run the host with these arguments and exit with its status. @param {string[]} args @returns {never} */
function host(args) {
	start(calyx(), args);
}

/**
 * macOS takes the name in the Dock, the app switcher and Activity Monitor
 * from the bundle a process runs from; a bare calyx is called "calyx". So on
 * macOS an app with a name runs out of a throwaway bundle in
 * node_modules/.sepal, as it does in dev, and still loads from `dir`.
 * @param {string} bin @param {string} dir
 */
function bundled(bin, dir) {
	if (process.platform !== 'darwin') return bin;
	let name;
	try {
		name = JSON.parse(readFileSync(join(dir, 'app.json'), 'utf8')).name;
	} catch {
		return bin;
	}
	if (!name) return bin;
	const made = spawnSync(bin, ['--bundle', dir, resolve('node_modules/.sepal'), ...(process.env.SEPAL_SIGN ? ['--dev', '--sign', process.env.SEPAL_SIGN] : ['--dev'])], { encoding: 'utf8' });
	if (made.status !== 0) {
		console.warn(`sepal: running unbundled: ${made.stderr.trim()}`);
		return bin;
	}
	const bundle = made.stdout.trim();
	return join(bundle, 'Contents/MacOS', basename(bundle, '.app'));
}

/** The crate name for native/: from the app's id, else its package's name. */
async function app_crate_name() {
	const { load_config } = await import('./vite/app.js');
	const { config } = await load_config(process.cwd(), { command: 'build', mode: 'production' });
	/** @type {{ name?: string }} */
	let pkg = {};
	try {
		pkg = JSON.parse(readFileSync('package.json', 'utf8'));
	} catch {}
	const { crate_name } = await native_tools();
	return { name: crate_name(config.app?.id, pkg.name), config };
}

/** `sepal native …`. @param {string[]} args @returns {Promise<never>} */
async function native(args) {
	const { build_or_exit, clean, init, native_manifest, seed_lock, update_tag, VERSION } = await native_tools();
	const manifest = native_manifest(process.cwd());
	switch (args[0]) {
		case 'init': {
			const { name } = await app_crate_name();
			try {
				const written = init(process.cwd(), name);
				console.log(`sepal: wrote ${written.join(', ')}. \`vite build --watch\` builds it from now on.`);
			} catch (error) {
				fail(`sepal: ${/** @type {Error} */ (error).message}`);
			}
			process.exit(0);
		}
		case 'build': {
			if (!manifest) fail('sepal: there is no native/Cargo.toml here; `sepal native init` writes one');
			const profile = args[1] === '--profile' ? args[2] : 'dev';
			if (profile !== 'dev' && profile !== 'dist') fail(USAGE);
			console.log(await build_or_exit(manifest, profile));
			process.exit(0);
		}
		case 'update': {
			if (!manifest) fail('sepal: there is no native/Cargo.toml here');
			const changed = update_tag(manifest, VERSION);
			console.log(
				changed > 0 ? `sepal: native/Cargo.toml now builds from sepal v${VERSION} (${changed} ${changed === 1 ? 'line' : 'lines'})` : `sepal: native/Cargo.toml already builds from sepal v${VERSION}`
			);
			// With the release, the versions it was built with. Only when the
			// release moved: run again, this would undo what cargo resolved since.
			const lock = changed > 0 ? seed_lock(dirname(manifest)) : null;
			if (lock === 'replaced') {
				console.log(
					`sepal: native/Cargo.lock is this release's now, in place of the one that was there: the versions calyx ${VERSION} was built and tested with.\n` +
						'Crates only this app has (a plugin’s, your own) are resolved again by the next build. The lock as it was is in git.'
				);
			} else if (lock === 'written') {
				console.log(`sepal: wrote native/Cargo.lock: the versions calyx ${VERSION} was built and tested with.`);
			}
			process.exit(0);
		}
		case 'clean':
			console.log(`sepal: removed ${clean()}. The next build of any app's native/ compiles everything again.`);
			process.exit(0);
		default:
			fail(USAGE);
	}
}

/**
 * Before `run`, `screenshot` and `bundle`: an app with native/ runs its own
 * host, built now, unless `SEPAL_HOST` names one already.
 * @param {'dev' | 'dist'} profile
 * @returns {Promise<string | null>} the native/ manifest, if it was built
 */
async function own_host(profile) {
	const manifest = resolve('native/Cargo.toml');
	if (process.env.SEPAL_HOST || !existsSync(manifest)) return null;
	await (await native_tools()).build_or_exit(manifest, profile);
	return manifest;
}

const [command, ...given] = process.argv.slice(2);
// The identity the app is signed with, said once: `bundle` signs with it
// unless told otherwise, and dev signs an app's own host with it.
const args = command === 'bundle' && process.env.SEPAL_SIGN && !given.includes('--sign') ? [...given, '--sign', process.env.SEPAL_SIGN] : given;
// `bundle --sign x` with no directory still means `dist`.
const dist = args[0] !== undefined && !args[0].startsWith('--') ? args : ['dist', ...args];

switch (command) {
	case 'native':
		await native(args);
	case 'add': {
		if (args.length === 0) fail(USAGE);
		const { add } = await import('./vite/add.js');
		try {
			add(process.cwd(), args, { crate_name: (await app_crate_name()).name });
		} catch (error) {
			fail(`sepal: ${/** @type {Error} */ (error).message}`);
		}
		process.exit(0);
	}
	case 'check': {
		const { check } = await import('./vite/add.js');
		const { config } = await app_crate_name();
		const problems = check(process.cwd(), /** @type {any} */ (config.permissions));
		for (const problem of problems) console.error(`sepal: ${problem}`);
		const { process_warnings } = await import('./vite/app.js');
		for (const warning of process_warnings(/** @type {any} */ (config.permissions))) console.warn(`sepal: warning: ${warning}`);
		if (problems.length === 0) console.log('sepal: the plugins, native/ and permissions agree');
		const svelte_check = resolve('node_modules/.bin/svelte-check');
		const checked = existsSync(svelte_check) ? spawnSync(svelte_check, [], { stdio: 'inherit' }).status : 0;
		process.exit(problems.length > 0 || checked !== 0 ? 1 : 0);
	}
	case 'run':
		await own_host('dev');
		// `--dev`: what this command runs from the project is dev's (its
		// secrets are `<id>.dev`), on every OS; what ships is the app.
		start(bundled(calyx(), dist[0]), ['--dev', ...dist]);
	case 'bundle': {
		const manifest = await own_host('dist');
		if (manifest === null) host(['--bundle', ...dist]);
		// The notices of this binary, plugins included: calyx's own file is not it.
		const notices = resolve('node_modules/.sepal/THIRD-PARTY-LICENSES.txt');
		mkdirSync(resolve('node_modules/.sepal'), { recursive: true });
		const { third_party_licenses } = await import('./vite/licenses.js');
		writeFileSync(notices, third_party_licenses(manifest).text);
		host(['--bundle', ...dist, '--licenses', notices]);
	}
	case 'signer':
		if (args[0] !== 'generate' || !args[1]) fail(USAGE);
		host(['--updater-keygen', args[1]]);
	case 'screenshot':
		if (!args[0]) fail(USAGE);
		await own_host('dev');
		host(['--dev', '--screenshot', args[0], ...(args.length > 1 ? args.slice(1) : ['dist'])]);
	default:
		fail(USAGE);
}
