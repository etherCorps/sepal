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
import { dirname, join, sep } from 'node:path';
import { tsPlugin } from '@sveltejs/acorn-typescript';
import { Parser } from 'acorn';
import MagicString from 'magic-string';
import { caret_accepts, init, native_manifest, tag_problem, VERSION } from './native.js';

/**
 * Sepal's own plugins, by short name. `sepal add watch` means these and
 * nothing else: never whatever `sepal-<name>` someone published, which would
 * then be installed as if it were ours, crate and all.
 */
export const FIRST_PARTY = /** @type {Record<string, string>} */ ({ watch: 'sepal-watch' });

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
	for (const name of names) {
		const pkg = FIRST_PARTY[name] ?? name;
		let plugin = dependencies(root).includes(pkg) ? installed_plugin(root, pkg) : null;
		if (!plugin && !FIRST_PARTY[name] && !view(name)) {
			// Not a Sepal plugin: sv's add-ons work on a Sepal app as they are.
			log(`sepal: ${name} is not a Sepal plugin; handing it to sv add`);
			if (run('npx', ['sv', 'add', name], root).status !== 0) throw new Error(`sv add ${name} failed`);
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
