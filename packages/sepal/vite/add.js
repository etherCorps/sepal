// `sepal add` and `sepal check`: adding a plugin to an app (its npm
// package, its crate in native/, its line in native/src/plugins.rs, its key
// in sepal.config.ts), handing anything else to `sv add`, and checking that
// those agree. Runs in Node.
//
// An add-on that is a plugin says so in its package.json:
//
//   "sepal": { "plugin": { "crate": "sepal-watch", "init": "sepal_watch::init()",
//                          "permission": { "key": "watch", "default": ["documents"] } } }

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, sep } from 'node:path';
import { tsPlugin } from '@sveltejs/acorn-typescript';
import { Parser } from 'acorn';
import MagicString from 'magic-string';
import { NOT_YET } from './addons.js';
import { caret_accepts, init, native_manifest, tag_problem, VERSION } from './native.js';

/**
 * Sepal's own plugins, by short name. `sepal add watch` means these and
 * nothing else: never whatever `sepal-<name>` someone published, which would
 * then be installed as if it were ours, crate and all.
 */
export const FIRST_PARTY = /** @type {Record<string, string>} */ ({ watch: 'sepal-watch' });

/**
 * The sv add-ons are handed to: the one sepal is developed and tested
 * with, exactly, and the one `create-sepal` creates with (`add.test.js`
 * keeps the three the same).
 */
export const SV = '1.9.0';

/** The keys the host reads itself (`BUILT_IN` in crates/host/src/api/mod.rs). */
const BUILT_IN = ['http', 'fs', 'dialog', 'clipboard', 'open', 'window', 'os', 'settings', 'process', 'secrets', 'notifications'];

/** @typedef {{ crate: string, init: string, permission: { key: string, default?: unknown } }} PluginInfo */

/** @param {string} root */
export function package_manager(root) {
	if (existsSync(join(root, 'pnpm-lock.yaml')) || process.env.npm_config_user_agent?.startsWith('pnpm')) return 'pnpm';
	if (existsSync(join(root, 'yarn.lock'))) return 'yarn';
	if (existsSync(join(root, 'bun.lock')) || existsSync(join(root, 'bun.lockb'))) return 'bun';
	return 'npm';
}

/** @param {string} file */
const json = (file) => JSON.parse(readFileSync(file, 'utf8'));

/**
 * The plugin an installed package is, or null. `sepal` is its peer range
 * on sepal, which is its crate's requirement too.
 * @param {string} root @param {string} name
 * @returns {{ info: PluginInfo, version: string, dir: string, sepal: string | undefined } | null}
 */
export function installed_plugin(root, name) {
	const manifest = join(root, 'node_modules', name, 'package.json');
	if (!existsSync(manifest)) return null;
	const pkg = json(manifest);
	return pkg.sepal?.plugin ? { info: pkg.sepal.plugin, version: pkg.version, dir: realpathSync(dirname(manifest)), sepal: pkg.peerDependencies?.sepal } : null;
}

/** The project's dependencies, by name. @param {string} root @returns {string[]} */
function dependencies(root) {
	const pkg = json(join(root, 'package.json'));
	return Object.keys({ ...pkg.dependencies, ...pkg.devDependencies });
}

/** Every plugin the project depends on, in name order. @param {string} root */
export function plugins(root) {
	return dependencies(root)
		.sort()
		.map((name) => installed_plugin(root, name))
		.filter((plugin) => plugin !== null);
}

/** `native/src/plugins.rs` for these plugins. @param {PluginInfo[]} infos */
export function plugins_rs(infos) {
	const lines = infos.map((info) => `\n        .plugin(${info.init})`).join('');
	return `// Written by \`sepal add\`: it lists the app's plugins, and is written again
// when one is added or removed. Edits here are lost.
pub fn add(app: sepal::App) -> sepal::App {
    app${lines}
}
`;
}

/** @param {unknown} value as TypeScript source */
function source(value) {
	return JSON.stringify(value).replaceAll('"', "'");
}

/**
 * Add `key: value` to `permissions` in a `sepal.config.ts`, in place: the
 * file is parsed (acorn with TypeScript) and the text inserted where it
 * goes, nothing reprinted. Null when the file is not `export default
 * defineConfig({ … })` with an object literal, which then needs the line
 * by hand.
 * @param {string} code @param {string} key @param {unknown} value
 * @returns {{ code: string, changed: boolean } | null}
 */
export function add_permission(code, key, value) {
	/** @type {any} */
	let ast;
	try {
		ast = Parser.extend(/** @type {any} */ (tsPlugin())).parse(code, { sourceType: 'module', ecmaVersion: 'latest' });
	} catch {
		return null;
	}
	const declaration = ast.body.find((/** @type {any} */ node) => node.type === 'ExportDefaultDeclaration')?.declaration;
	const config = declaration?.type === 'CallExpression' ? declaration.arguments[0] : declaration;
	if (config?.type !== 'ObjectExpression') return null;
	const name = (/** @type {any} */ property) => property.key?.name ?? property.key?.value;
	const edited = new MagicString(code);
	/** Insert `text` as the last property of `object`, indented as its others. @param {any} object @param {string} text */
	const append = (object, text) => {
		const last = object.properties.at(-1);
		if (!last) {
			const indent = code.slice(code.lastIndexOf('\n', object.start) + 1).match(/^\s*/)?.[0] ?? '';
			edited.appendLeft(object.start + 1, `\n${indent}\t${text}\n${indent}`);
			return;
		}
		// On one line with its braces (`{ delay: true }`): stays on one line.
		if (!code.slice(object.start, last.start).includes('\n')) {
			edited.appendLeft(last.end, `, ${text}`);
			return;
		}
		const indent = code.slice(code.lastIndexOf('\n', last.start) + 1).match(/^[ \t]*/)?.[0] ?? '';
		edited.appendLeft(last.end, `,\n${indent}${text}`);
	};
	const permissions = config.properties.find((/** @type {any} */ property) => name(property) === 'permissions');
	if (!permissions) {
		append(config, `permissions: { ${key}: ${source(value)} }`);
	} else if (permissions.value.type !== 'ObjectExpression') {
		return null;
	} else if (permissions.value.properties.some((/** @type {any} */ property) => name(property) === key)) {
		return { code, changed: false };
	} else {
		append(permissions.value, `${key}: ${source(value)}`);
	}
	return { code: edited.toString(), changed: true };
}

/**
 * The options `sveltekit()` is given in a Vite config, and `withSepal()`
 * around them when it is there.
 * ponytail: by the names everyone writes, `sveltekit` and `withSepal`; an
 * import under another name is not followed, and such a config is
 * forwarded as it is.
 * @param {string} code
 * @returns {{ wrapper: any, options: any } | null} null without a `sveltekit()` call
 */
function kit_options(code) {
	/** @type {any} */
	let ast;
	try {
		ast = Parser.extend(/** @type {any} */ (tsPlugin())).parse(code, { sourceType: 'module', ecmaVersion: 'latest' });
	} catch {
		return null;
	}
	/** @param {any} node @returns {any} */
	const find = (node) => {
		if (node === null || typeof node !== 'object') return undefined;
		if (node.type === 'CallExpression' && node.callee.type === 'Identifier' && node.callee.name === 'sveltekit') return node;
		for (const value of Array.isArray(node) ? node : Object.values(node)) {
			const found = find(value);
			if (found) return found;
		}
	};
	const call = find(ast.body);
	if (!call) return null;
	const given = call.arguments[0];
	const wrapped = given?.type === 'CallExpression' && given.callee.type === 'Identifier' && given.callee.name === 'withSepal' && given.arguments.length === 1;
	return wrapped ? { wrapper: given, options: given.arguments[0] } : { wrapper: null, options: given };
}

/**
 * `sveltekit(withSepal({ … }))` as `sveltekit({ … })`, in place: what sv's
 * add-ons expect to find. Null when the config is not written that way.
 * @param {string} code
 */
export function unwrap(code) {
	const found = kit_options(code);
	if (!found?.wrapper || found.options.type !== 'ObjectExpression') return null;
	return code.slice(0, found.wrapper.start) + code.slice(found.options.start, found.options.end) + code.slice(found.wrapper.end);
}

/**
 * `sveltekit({ … })` as `sveltekit(withSepal({ … }))`, in place; a config
 * that has it stays as it is. Null when `sveltekit()` is not given its
 * options as an object written there.
 * @param {string} code
 */
export function wrap(code) {
	const found = kit_options(code);
	if (found?.wrapper) return code;
	if (found?.options?.type !== 'ObjectExpression') return null;
	return `${code.slice(0, found.options.start)}withSepal(${code.slice(found.options.start, found.options.end)})${code.slice(found.options.end)}`;
}

/**
 * Hand an add-on to sv. sv's add-ons that edit SvelteKit's options look
 * for an object passed to `sveltekit()`, and replace anything else there
 * by a new, empty one: `withSepal()` and the app's options inside it (sv
 * 1.9.0's `experimental` does). So `withSepal()` is taken off for sv and
 * put back after it, whether or not sv succeeded.
 * @param {string} root @param {string} name @param {Run} run
 */
function forward(root, name, run) {
	const file = ['ts', 'js', 'mts', 'mjs'].map((extension) => join(root, `vite.config.${extension}`)).find(existsSync);
	const before = file ? readFileSync(file, 'utf8') : '';
	const bare = unwrap(before);
	if (file && bare !== null) writeFileSync(file, bare);
	const { status } = run('npx', [`sv@${SV}`, 'add', name, '--install', package_manager(root)], root);
	if (file) {
		const after = readFileSync(file, 'utf8');
		const again = bare !== null ? wrap(after) : after;
		// Not an object any more, or `withSepal()` gone from a config that was
		// not unwrapped: nothing here can put the app's options back but the copy.
		if (again === null || (before.includes('withSepal(') && !again.includes('withSepal('))) {
			writeFileSync(file, before);
			throw new Error(
				`${name} left sveltekit() in ${basename(file)} without withSepal() around its options, and it could not be put back. ${basename(file)} is as it was before; what else ${name} changed is still there, and what it meant to add to SvelteKit's options has to go into withSepal({ … }) by hand.`
			);
		}
		if (again !== after) writeFileSync(file, again);
	}
	if (status !== 0) throw new Error(`sv add ${name} failed`);
}

/** @typedef {(command: string, args: string[], cwd: string) => { status: number | null }} Run */

/** @type {Run} */
const run_inheriting = (command, args, cwd) => spawnSync(command, args, { cwd, stdio: 'inherit' });

/**
 * `sepal add <names…>`.
 * @param {string} root the project
 * @param {string[]} names
 * @param {{ run?: Run, view?: (name: string) => boolean, crate_name: string, log?: (line: string) => void }} options
 *   `view` says whether a package that is not one of ours is a plugin (by default, the registry's word)
 */
export function add(root, names, { run = run_inheriting, view = registry_says_plugin, crate_name, log = console.log }) {
	for (const given of names) {
		// sv's way of giving an add-on its options: `name=option:value`.
		const name = given.split('=')[0];
		const pkg = FIRST_PARTY[name] ?? name;
		let plugin = dependencies(root).includes(pkg) ? installed_plugin(root, pkg) : null;
		if (!plugin && !FIRST_PARTY[name] && !view(name)) {
			if (NOT_YET[name]) throw new Error(`${name} is an sv add-on that does not work in a Sepal app yet: ${NOT_YET[name]}`);
			// Not a Sepal plugin: sv's add-ons work on a Sepal app as they are.
			log(`sepal: ${name} is not a Sepal plugin; handing it to sv add`);
			forward(root, given, run);
			continue;
		}
		if (!plugin) {
			const manager = package_manager(root);
			if (run(manager, [manager === 'npm' ? 'install' : 'add', pkg], root).status !== 0) {
				throw new Error(`${manager} could not install ${pkg}`);
			}
			plugin = installed_plugin(root, pkg);
			if (!plugin) throw new Error(`${pkg} is not a Sepal plugin: its package.json has no "sepal": { "plugin" }`);
		}
		if (!native_manifest(root)) {
			init(root, crate_name);
			log('sepal: wrote native/, the app’s own host');
		}
		// A plugin from this workspace (not from node_modules) is added by
		// path; a published one at the package's version, its crate's.
		const local = !plugin.dir.split(sep).includes('node_modules') && existsSync(join(plugin.dir, 'Cargo.toml'));
		const manifest = join(root, 'native', 'Cargo.toml');
		const crate = local ? [plugin.info.crate, '--path', plugin.dir] : [`${plugin.info.crate}@=${plugin.version}`];
		if (run('cargo', ['add', ...crate, '--manifest-path', manifest], root).status !== 0) {
			throw new Error(`cargo add ${plugin.info.crate} failed`);
		}
		write_plugins_rs(root);
		const key = plugin.info.permission.key;
		const config = ['sepal.config.ts', 'sepal.config.js', 'sepal.config.mjs'].map((file) => join(root, file)).find(existsSync);
		const value = plugin.info.permission.default ?? true;
		const edited = config ? add_permission(readFileSync(config, 'utf8'), key, value) : null;
		if (config && edited) {
			if (edited.changed) writeFileSync(config, edited.code);
			log(`sepal: added ${pkg}: its crate to native/, \`${plugin.info.init}\` to native/src/plugins.rs, and ${edited.changed ? `\`${key}: ${source(value)}\` to permissions` : `\`${key}\` was in permissions already`}.`);
		} else {
			log(`sepal: added ${pkg} to native/. Add this to \`permissions\` in sepal.config.ts:\n\n  ${key}: ${source(value)}\n`);
		}
		log('sepal: the next `vite build --watch` builds it into the app’s own host.');
	}
}

/**
 * Whether a package that is not one of ours is a Sepal plugin, by asking
 * the registry for its `sepal` field. Only then is it installed.
 * @param {string} name
 */
function registry_says_plugin(name) {
	const viewed = spawnSync('npm', ['view', name, 'sepal', '--json'], { encoding: 'utf8' });
	return viewed.status === 0 && viewed.stdout.includes('"plugin"');
}

/** Write native/src/plugins.rs again from the plugins the project has. @param {string} root */
export function write_plugins_rs(root) {
	writeFileSync(join(root, 'native', 'src', 'plugins.rs'), plugins_rs(plugins(root).map((plugin) => plugin.info)));
}

/**
 * `sepal check`'s own part: what has to agree between the npm packages,
 * native/ and the config. svelte-check runs beside it.
 * @param {string} root @param {Record<string, unknown> | undefined} permissions the config's
 * @param {string} [version] this sepal's
 * @returns {string[]} the problems
 */
export function check(root, permissions, version = VERSION) {
	const problems = [];
	const installed = plugins(root);
	for (const plugin of installed) {
		// Said here, before cargo says "failed to select a version for `sepal`":
		// native/ pins sepal exactly, and a build holds one sepal 0.x.
		// ponytail: carets only, which is what the template and `workspace:^`
		// publish; a range of another shape is not judged. A range parser
		// when a plugin ships one.
		const range = /^\^(\S+)$/.exec(plugin.sepal ?? '')?.[1];
		if (range && !caret_accepts(range, version)) {
			problems.push(
				`${plugin.info.crate} ${plugin.version} is written for sepal ^${range}, and this is sepal ${version}: cargo finds no sepal that fits both. A plugin fits one 0.x line of sepal; install a ${plugin.info.crate} released for this one`
			);
		}
	}
	const manifest = native_manifest(root);
	if (manifest) {
		const tag = tag_problem(manifest, VERSION);
		if (tag) problems.push(tag.trim());
		const written = readFileSync(join(root, 'native', 'src', 'plugins.rs'), 'utf8');
		if (written !== plugins_rs(installed.map((plugin) => plugin.info))) {
			problems.push('native/src/plugins.rs does not list the plugins the app depends on: run `sepal add` again, or remove the package');
		}
	} else if (installed.length > 0) {
		problems.push(`the app depends on ${installed.map((plugin) => plugin.info.crate).join(', ')} but has no native/ to build it into: \`sepal add\` writes one`);
	}
	const keys = installed.map((plugin) => plugin.info.permission.key);
	for (const key of Object.keys(permissions ?? {})) {
		if (!BUILT_IN.includes(key) && !keys.includes(key)) {
			problems.push(`permissions.${key} is neither built in nor a plugin's the app has: the host stops at launch on it`);
		}
	}
	for (const plugin of installed) {
		if (!(plugin.info.permission.key in (permissions ?? {}))) {
			problems.push(`${plugin.info.crate} needs permissions.${plugin.info.permission.key}; without it its commands are refused`);
		}
	}
	return problems;
}
