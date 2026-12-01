// An app's own host: the Rust crate in `native/`, which builds calyx with the
// app's commands and plugins (`sepal::App`). When `native/Cargo.toml` exists,
// dev (`vite build --watch`) and `sepal run`, `screenshot` and `bundle` build
// it with cargo and run that binary, through `SEPAL_HOST`, instead of the
// prebuilt calyx. Everything here runs in Node.
//
// Every app on a machine shares one Cargo build directory (`cargo_dir()`),
// so Blitz, Stylo and wgpu compile once per profile; each app's own binary
// goes to its own target directory, `node_modules/.sepal/native`. Cargo
// keys what it builds by the compiler, so each compiler gets a subdirectory
// of its own (`rustc-<release>-<commit>`, about 5 GB with both profiles):
// a Rust update starts a new one, and one no build has used for 30 days is
// removed by the next build. `sepal native clean` removes them all.

import { execFile, spawn, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, statSync, watch, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const REPOSITORY = 'https://github.com/etherCorps/sepal';

/** Sepal's patched crates, in the order `[patch.crates-io]` lists them. */
export const PATCHED = ['blitz-dom', 'anyrender_vello_hybrid', 'vello_gpu', 'wgpu-hal', 'rquickjs-sys'];

/**
 * The newest release a dependency of the host asks for: oo7, the keychain on
 * Linux. (Cargo's split of build-dir from target-dir, which the shared build
 * directory needs, is stable from 1.91.) The crate's `rust-version` is the
 * same number; crates/host/tests/package.rs compares them.
 */
const RUST = /** @type {const} */ ([1, 95]);

/** The system libraries a Linux build links against, as `.github/actions/setup` installs them. */
const LINUX_LIBRARIES = ['fontconfig', 'wayland-client', 'xkbcommon', 'x11', 'xcursor', 'xi', 'xrandr'];

/** The version of this sepal, which `native/` has to build its host from. */
export const VERSION = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')).version;

/** @typedef {{ numbers: number[], pre: string[] | undefined }} Version */

/** @param {string} version @returns {Version | null} */
function parsed(version) {
	const parts = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(version);
	return parts && { numbers: [Number(parts[1]), Number(parts[2]), Number(parts[3])], pre: parts[4]?.split('.') };
}

/** Semver's order: negative when `a` is before `b`. @param {Version} a @param {Version} b */
function order(a, b) {
	for (let at = 0; at < 3; at++) if (a.numbers[at] !== b.numbers[at]) return a.numbers[at] - b.numbers[at];
	// A release is after its pre-releases.
	if (!a.pre || !b.pre) return Number(!a.pre) - Number(!b.pre);
	for (let at = 0; at < Math.max(a.pre.length, b.pre.length); at++) {
		const [x, y] = [a.pre[at], b.pre[at]];
		if (x === y) continue;
		// `alpha` is before `alpha.0`.
		if (x === undefined || y === undefined) return x === undefined ? -1 : 1;
		const [number_x, number_y] = [/^\d+$/.test(x), /^\d+$/.test(y)];
		if (number_x && number_y) return Number(x) - Number(y);
		// A number is before a word.
		if (number_x !== number_y) return number_x ? -1 : 1;
		return x < y ? -1 : 1;
	}
	return 0;
}

/**
 * Whether `version` is in the caret range `^base`, as Cargo and npm both
 * read one: at `base` or after it, in its 0.x line (its major from 1.0 on),
 * and a pre-release only of `base`'s own major.minor.patch. This is how a
 * plugin names sepal, in its crate and in its package's peer range.
 * @param {string} base @param {string} version
 */
export function caret_accepts(base, version) {
	const [from, to] = [parsed(base), parsed(version)];
	if (!from || !to) return false;
	const same = (/** @type {number} */ count) => from.numbers.slice(0, count).every((number, at) => number === to.numbers[at]);
	// What a caret holds still: up to the first number that is not zero.
	if (!same(from.numbers[0] > 0 ? 1 : from.numbers[1] > 0 ? 2 : 3)) return false;
	if (to.pre && !(from.pre && same(3))) return false;
	return order(from, to) <= 0;
}

/** @param {string} root the project @returns {string | null} `native/Cargo.toml`, if the app has one */
export function native_manifest(root) {
	const manifest = join(root, 'native', 'Cargo.toml');
	return existsSync(manifest) ? manifest : null;
}

/** How long another compiler's build directory is kept unused. */
const KEEP_DAYS = 30;

/** Touched by every build in a compiler's build directory: when it was last used. */
const STAMP = '.sepal-used';

/** The build directory every app on this machine shares: one subdirectory per compiler. */
export function cargo_dir(env = process.env) {
	if (env.SEPAL_CARGO_DIR) return resolve(env.SEPAL_CARGO_DIR);
	if (process.platform === 'darwin') return join(homedir(), 'Library/Caches/sepal/cargo');
	return join(env.XDG_CACHE_HOME || join(homedir(), '.cache'), 'sepal/cargo');
}

/**
 * The crate's name, from the app's id (`app.sepal.tracker` is
 * `app-sepal-tracker`) or else its package name.
 * @param {string | undefined} id @param {string | undefined} package_name
 */
export function crate_name(id, package_name) {
	const base = (id || package_name?.replace(/^@[^/]+\//, '') || 'app').toLowerCase();
	const name = base.replace(/[^a-z0-9_-]+/g, '-').replace(/^[^a-z]+/, '').replace(/-+$/, '');
	return name || 'app';
}

/**
 * Where `native/Cargo.toml` takes sepal and the patched crates from: sepal
 * from crates.io, pinned to this release, and the patched crates, which are
 * other people's and cannot be there under their names, from this release's
 * tag in the repository. With `SEPAL_CRATES` (this repository's own examples
 * and tests), all of them by path.
 *
 * The pin is exact: a caret would take the next release as it appears, while
 * the patch lines still name this one's tag.
 * @param {string} native the native/ directory
 * @param {string} version
 * @param {string | undefined} crates `SEPAL_CRATES`
 * @returns {(name: string) => string} the source of the crate in `crates/<dir>`, as TOML
 */
function source(native, version, crates) {
	if (crates) {
		// Real paths at both ends: Cargo resolves a path from the real one
		// (/tmp is /private/tmp on macOS).
		const real = (/** @type {string} */ path) => (existsSync(path) ? realpathSync(path) : resolve(path));
		const from = existsSync(native) ? real(native) : join(real(dirname(native)), 'native');
		return (dir) => `path = "${relative(from, join(real(crates), dir)).split(sep).join('/')}"`;
	}
	return (dir) => (dir === 'host' ? `version = "=${version}"` : `git = "${REPOSITORY}", tag = "v${version}"`);
}

/**
 * What `sepal native init` writes, by path under the project.
 * @param {{ name: string, version: string, native: string, crates?: string }} options
 * @returns {Record<string, string>}
 */
export function init_files({ name, version, native, crates }) {
	const from = source(native, version, crates);
	const patches = PATCHED.map((crate) => `${crate} = { ${from(crate)} }`).join('\n');
	return {
		'native/Cargo.toml': `# This app's own host: everything calyx does, plus the commands and plugins in
# src/. \`vite build --watch\` (dev) and \`sepal bundle\` build it, and so does
# \`sepal native build\` on its own.
[package]
name = "${name}"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
sepal = { ${from('host')}, features = ["screenshot"] }

# Sepal's patched crates, from the same release (each one's PATCH.md says
# what it changes). Keep them: without them sepal stops the build and names
# what is missing. \`sepal native update\` moves all of these to a new release.
[patch.crates-io]
${patches}

# Cargo reads profiles from this file only: these are calyx's own, so a dev
# build is fast enough to use and a bundle is the size calyx is.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2

[profile.release]
lto = "thin"
strip = true

[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
`,
		'native/src/main.rs': `//! This app's own host. JavaScript calls a command with \`invoke('hello',
//! 'world')\` from \`sepal/native\`; see ${REPOSITORY}.
mod plugins;

fn main() -> std::process::ExitCode {
    plugins::add(sepal::App::new())
        .command("hello", |_call: &sepal::Call, name: String| {
            Ok(format!("Hello, {name}!"))
        })
        .run()
}
`,
		'native/src/plugins.rs': `// Written by \`sepal add\`: it lists the app's plugins, and is written again
// when one is added or removed. Edits here are lost.
pub fn add(app: sepal::App) -> sepal::App {
    app
}
`
	};
}

/** The lines `native init` wrote that name a release of the repository: the patched crates'. */
const TAGGED = /(git\s*=\s*"https:\/\/github\.com\/etherCorps\/sepal(?:\.git)?"\s*,\s*tag\s*=\s*")([^"]*)(")/g;

/** sepal's own line as `native init` writes it: crates.io's, pinned to a release. */
const PINNED = /^(sepal\s*=\s*\{\s*version\s*=\s*"=)([^"]*)(")/m;

/** sepal's line as `native init` wrote it up to 0.3.0-alpha.0: by tag, like the patched crates. */
const SEPAL_TAGGED = /^(sepal\s*=\s*\{\s*)git\s*=\s*"https:\/\/github\.com\/etherCorps\/sepal(?:\.git)?"\s*,\s*tag\s*=\s*"[^"]*"/m;

/**
 * Why `native/` cannot be built with this sepal, or null: its lines name
 * another release, sepal's by its version or any of them by its tag. The
 * host and the JavaScript are released together.
 * @param {string} manifest @param {string} version
 */
export function tag_problem(manifest, version) {
	const text = readFileSync(manifest, 'utf8');
	const named = [...text.matchAll(TAGGED)].map((match) => match[2]);
	const pinned = PINNED.exec(text)?.[2];
	if (pinned !== undefined) named.push(`v${pinned}`);
	const other = [...new Set(named.filter((tag) => tag !== `v${version}`))];
	if (other.length === 0) return null;
	return (
		`sepal: native/Cargo.toml builds this app's host from sepal ${other.join(', ')}, and this is sepal ${version}.\n` +
		'The host and the JavaScript are released together, and that pair is not. To build it from this release:\n\n' +
		'  sepal native update\n'
	);
}

/**
 * Point the lines that name a release at this one. A sepal line by tag
 * becomes crates.io's: a plugin from crates.io names crates.io's sepal, and
 * the same crate from the repository is another crate to Cargo, whose types
 * do not fit.
 * @param {string} manifest @param {string} version @returns {number} the lines changed
 */
export function update_tag(manifest, version) {
	let changed = 0;
	const text = readFileSync(manifest, 'utf8')
		.replace(SEPAL_TAGGED, (_, before) => {
			changed++;
			return `${before}version = "=${version}"`;
		})
		.replace(PINNED, (_, before, pinned, after) => {
			if (pinned !== version) changed++;
			return `${before}${version}${after}`;
		})
		.replace(TAGGED, (_, before, tag, after) => {
			if (tag !== `v${version}`) changed++;
			return `${before}v${version}${after}`;
		});
	writeFileSync(manifest, text);
	return changed;
}

/**
 * The host's own `Cargo.lock`, as this release's calyx was built and tested:
 * the package carries a copy (`prepack`). Not in this repository, where
 * `native/` is by path and has the crates' own lock next door.
 */
const LOCK = fileURLToPath(new URL('./Cargo.lock', import.meta.url));

/**
 * Start `native/` on the versions calyx was built with: the host's lock, as
 * `native/Cargo.lock`. Without it cargo resolves on the day of the first
 * build, to whatever is newest (26 crates newer than calyx's on the day
 * 0.3.0-alpha.0 was released). Cargo takes the file as what to prefer, not
 * as it is: the first build adds the app's own crate, sepal from crates.io
 * and the patched crates' commit, and drops what the app does not build.
 * @param {string} native the native/ directory @param {string} [lock] the lock to copy
 * @returns {'written' | 'replaced' | null} null when this sepal has no lock to give
 */
export function seed_lock(native, lock = LOCK) {
	if (!existsSync(lock)) return null;
	const target = join(native, 'Cargo.lock');
	const replaced = existsSync(target);
	copyFileSync(lock, target);
	return replaced ? 'replaced' : 'written';
}

/** @param {string} command @param {string[]} args @param {NodeJS.ProcessEnv} env @param {string} [cwd] */
function works(command, args, env, cwd) {
	const done = spawnSync(command, args, { encoding: 'utf8', env, cwd });
	return done.error || done.status !== 0 ? null : done.stdout;
}

/**
 * The subdirectory for a compiler, from `rustc -vV`: `rustc-1.95.0-59807616e`.
 * The commit tells nightlies of one release apart.
 * @param {string} verbose
 */
export function compiler_dir(verbose) {
	const field = (/** @type {string} */ name) => verbose.match(new RegExp(`^${name}: (.+)$`, 'm'))?.[1].trim();
	return `rustc-${field('release') ?? 'unknown'}-${(field('commit-hash') ?? 'unknown').slice(0, 9)}`;
}

/**
 * The build directory for `native/`: the shared one's subdirectory for the
 * compiler cargo uses there (rustup picks it from the directory, with its
 * rust-toolchain file).
 * @param {string} manifest @param {NodeJS.ProcessEnv} [env]
 */
export function build_dir(manifest, env = process.env) {
	return join(cargo_dir(env), compiler_dir(works('rustc', ['-vV'], env, dirname(manifest)) ?? ''));
}

/**
 * Remove the other compilers' build directories that no build has used for
 * 30 days. Only `rustc-*` directories: nothing else in `base` is ours.
 * @param {string} base @param {string} keep the one in use @param {number} [now]
 * @returns {string[]} what was removed
 */
export function prune(base, keep, now = Date.now()) {
	/** @type {string[]} */
	const removed = [];
	let entries;
	try {
		entries = readdirSync(base, { withFileTypes: true });
	} catch {
		return removed;
	}
	for (const entry of entries) {
		if (!entry.isDirectory() || !entry.name.startsWith('rustc-') || entry.name === keep) continue;
		const dir = join(base, entry.name);
		const used = existsSync(join(dir, STAMP)) ? statSync(join(dir, STAMP)).mtimeMs : statSync(dir).mtimeMs;
		if (now - used > KEEP_DAYS * 24 * 60 * 60 * 1000) {
			rmSync(dir, { recursive: true, force: true });
			removed.push(entry.name);
		}
	}
	return removed;
}

/** `sepal native clean`: the whole shared directory, every compiler's. @returns {string} what was removed */
export function clean(env = process.env) {
	const base = cargo_dir(env);
	const size = works('du', ['-sh', base], env)?.split('\t')[0];
	rmSync(base, { recursive: true, force: true });
	return size ? `${base} (${size})` : base;
}

/**
 * What this machine is missing to build `native/`, as the message to print,
 * or null.
 * @param {NodeJS.ProcessEnv} [env]
 */
export function toolchain_problem(env = process.env) {
	const cargo = works('cargo', ['--version'], env);
	const version = cargo?.match(/(\d+)\.(\d+)/)?.slice(1).map(Number);
	const old = version !== undefined && (version[0] < RUST[0] || (version[0] === RUST[0] && version[1] < RUST[1]));
	/** @type {string[]} */
	const missing = [];
	/** @type {string[]} */
	const steps = [];
	if (cargo === null) {
		missing.push(`Rust ${RUST.join('.')} or later`);
		steps.push(`  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh     (https://rustup.rs)`);
	} else if (old) {
		missing.push(`Rust ${RUST.join('.')} or later (this machine has ${cargo.trim()})`);
		steps.push('  rustup update');
	}
	if (process.platform === 'darwin' && works('xcode-select', ['-p'], env) === null) {
		missing.push("Xcode's command line tools (the linker)");
		steps.push('  xcode-select --install');
	}
	if (
		process.platform === 'linux' &&
		(works('cc', ['--version'], env) === null || works('pkg-config', ['--exists', ...LINUX_LIBRARIES], env) === null)
	) {
		missing.push('a C compiler, pkg-config and the system libraries the window links against');
		steps.push(
			'  sudo apt install build-essential pkg-config libfontconfig1-dev libwayland-dev libxkbcommon-dev \\',
			'    libx11-dev libxcursor-dev libxi-dev libxrandr-dev                (Debian, Ubuntu)',
			'  sudo dnf install gcc pkgconf-pkg-config fontconfig-devel wayland-devel libxkbcommon-devel \\',
			'    libX11-devel libXcursor-devel libXi-devel libXrandr-devel         (Fedora)'
		);
	}
	if (steps.length === 0) return null;
	return (
		'sepal: this app has native/ (its own host, in Rust), and building it needs what this machine is missing:\n' +
		`${missing.map((what) => `  - ${what}`).join('\n')}\n\nTo install it:\n\n${steps.join('\n')}\n\n` +
		'Then run this again. An app without native/ runs on the prebuilt calyx and needs none of this.'
	);
}

/** Whether this compiler has built a host here before: the first build compiles everything. @param {string} dir */
function first_build(dir) {
	return !existsSync(join(dir, 'debug')) && !existsSync(join(dir, 'dist'));
}

/**
 * Build `native/` with cargo, its progress on this terminal. Resolves to the
 * binary, or to the error when cargo fails.
 * @param {string} manifest `native/Cargo.toml`
 * @param {'dev' | 'dist'} profile
 * @returns {Promise<{ binary: string } | { error: string }>}
 */
export function build(manifest, profile) {
	const project = dirname(dirname(manifest));
	const args = [
		'build',
		'--manifest-path',
		manifest,
		'--profile',
		profile,
		'--target-dir',
		join(project, 'node_modules/.sepal/native'),
		// Diagnostics as cargo prints them, on stderr; on stdout, the binary's path.
		'--message-format=json-render-diagnostics'
	];
	const env = { ...process.env, CARGO_BUILD_BUILD_DIR: process.env.CARGO_BUILD_BUILD_DIR ?? shared(manifest) };
	return new Promise((done) => {
		const cargo = spawn('cargo', args, { stdio: ['ignore', 'pipe', 'inherit'], env });
		/** @type {string | null} */
		let binary = null;
		let rest = '';
		cargo.stdout.setEncoding('utf8');
		cargo.stdout.on('data', (chunk) => {
			const lines = (rest + chunk).split('\n');
			rest = lines.pop() ?? '';
			for (const line of lines) {
				if (!line.startsWith('{')) continue;
				const message = JSON.parse(line);
				if (message.reason === 'compiler-artifact' && message.executable && resolve(message.manifest_path) === resolve(manifest)) {
					binary = message.executable;
				}
			}
		});
		cargo.on('error', (error) => done({ error: `cannot start cargo: ${error.message}` }));
		cargo.on('close', (code) => {
			if (code === 0 && binary) {
				if (profile === 'dev') sign_dev_host(binary, process.env.SEPAL_SIGN);
				done({ binary });
			} else done({ error: code === 0 ? 'cargo built no binary' : `cargo stopped (exit ${code})` });
		});
	});
}

/**
 * Sign dev's host with the app's signing identity (`SEPAL_SIGN`), on macOS.
 *
 * The keychain knows a program by its code signature, and the linker signs
 * each build ad hoc, as a hash of the binary: to the keychain every rebuild
 * is another program, asked before it reads a secret the last one stored.
 * Signed with one identity under one identifier, the builds are one
 * program. Only a binary cargo just linked is signed (its signature is the
 * linker's again), so an unchanged host is not touched and dev does not
 * restart it.
 * @param {string} binary @param {string | undefined} identity
 * @param {typeof spawnSync} [run]
 * @returns {boolean} whether it signed it
 */
export function sign_dev_host(binary, identity, run = spawnSync) {
	if (process.platform !== 'darwin' || !identity) return false;
	const signature = run('codesign', ['--display', '--verbose', binary], { encoding: 'utf8' });
	if (!String(signature.stderr).includes('Signature=adhoc')) return false;
	const signed = run('codesign', ['--force', '--sign', identity, '--identifier', basename(binary), binary], { encoding: 'utf8' });
	if (signed.status !== 0) {
		console.error(`sepal: could not sign dev's host with SEPAL_SIGN (${identity}); macOS will ask before it reads secrets an earlier build stored.\n${String(signed.stderr).trim()}`);
		return false;
	}
	return true;
}

/**
 * The directories of every crate `native/` has by path, itself included:
 * what a rebuild in dev watches.
 * @param {string} manifest
 * @returns {Promise<string[]>}
 */
export function path_crates(manifest) {
	return new Promise((done) => {
		execFile(
			'cargo',
			['metadata', '--format-version', '1', '--manifest-path', manifest],
			{ encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
			(error, stdout) => {
				if (error) return done([dirname(manifest)]);
				const metadata = JSON.parse(stdout);
				done(
					metadata.packages
						.filter((/** @type {any} */ pkg) => pkg.source === null)
						.map((/** @type {any} */ pkg) => dirname(pkg.manifest_path))
				);
			}
		);
	});
}

/**
 * Watch `dirs` (told by the OS: FSEvents, inotify; nothing polls) and call
 * `changed` once for every burst of changes, a burst being changes less than
 * 100 ms apart. What is under a `target/` directory does not count.
 * @param {string[]} dirs @param {(file: string) => void} changed
 * @returns {() => void} stops watching
 */
export function watch_crates(dirs, changed) {
	/** @type {ReturnType<typeof setTimeout> | undefined} */
	let timer;
	const watchers = dirs.map((dir) =>
		watch(dir, { recursive: true }, (_, file) => {
			if (!file || String(file).split(/[\\/]/).includes('target')) return;
			clearTimeout(timer);
			timer = setTimeout(() => changed(join(dir, String(file))), 100);
		})
	);
	return () => {
		clearTimeout(timer);
		for (const watcher of watchers) watcher.close();
	};
}

/** When the binary was last written, to tell a rebuild that changed it from one that did not. @param {string} binary */
export function written(binary) {
	try {
		return statSync(binary).mtimeMs;
	} catch {
		return 0;
	}
}

/**
 * Check, build and hand over: everything `sepal run`, `screenshot` and
 * `bundle` need before they start the host. Exits with the message when the
 * app cannot be built. Sets `SEPAL_HOST` to the binary.
 * @param {string} manifest @param {'dev' | 'dist'} profile
 * @returns {Promise<string>} the binary
 */
export async function build_or_exit(manifest, profile) {
	const problem = tag_problem(manifest, VERSION) ?? toolchain_problem();
	if (problem) {
		console.error(problem);
		process.exit(1);
	}
	announce(manifest, profile);
	const started = Date.now();
	const built = await build(manifest, profile);
	if ('error' in built) {
		console.error(`sepal: native/ did not build: ${built.error}`);
		process.exit(1);
	}
	console.error(`sepal: native/ built in ${((Date.now() - started) / 1000).toFixed(1)} s`);
	process.env.SEPAL_HOST = built.binary;
	return built.binary;
}

/**
 * The shared build directory for `native/`, made ready: its compiler's
 * subdirectory, stamped as used now, with other compilers' unused ones
 * removed. A `CARGO_BUILD_BUILD_DIR` the user set is theirs to manage.
 * @param {string} manifest
 */
function shared(manifest) {
	const dir = build_dir(manifest);
	mkdirSync(dir, { recursive: true });
	writeFileSync(join(dir, STAMP), `${new Date().toISOString()}\n`);
	const removed = prune(dirname(dir), basename(dir));
	if (removed.length > 0) console.error(`sepal: removed builds no compiler here has used for ${KEEP_DAYS} days: ${removed.join(', ')}`);
	return dir;
}

/** The line before a build, and what a first one costs. @param {string} manifest @param {'dev' | 'dist'} profile */
export function announce(manifest, profile) {
	console.error(`sepal: building native/ (${profile} profile)`);
	const dir = process.env.CARGO_BUILD_BUILD_DIR ?? build_dir(manifest);
	if (first_build(dir)) {
		console.error(
			`sepal: the first build with this Rust compiler compiles Blitz, Stylo and wgpu, once per profile, and takes\n` +
				`several minutes; later builds, of this app or another, take seconds. They share ${dir}.`
		);
	}
}

/**
 * Write `native/` for the project at `root`, with the host's lock when this
 * sepal has it. Refuses if it exists.
 * @param {string} root @param {string} name the crate's name
 * @param {string} [lock] the lock to start on
 * @returns {string[]} the files written
 */
export function init(root, name, lock) {
	const native = join(root, 'native');
	if (existsSync(native)) throw new Error('native/ exists already; init writes a new one only');
	const files = init_files({ name, version: VERSION, native, crates: process.env.SEPAL_CRATES });
	for (const [file, text] of Object.entries(files)) {
		mkdirSync(dirname(join(root, file)), { recursive: true });
		writeFileSync(join(root, file), text);
	}
	return [...Object.keys(files), ...(seed_lock(native, lock) ? ['native/Cargo.lock'] : [])];
}
