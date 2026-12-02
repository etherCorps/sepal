#!/usr/bin/env node
// Start a Sepal project: `pnpm create sepal my-app`.
// Copies the starter in ./template, a SvelteKit app with pages in
// `src/routes`, and fills in the project's name.
//
// `pnpm create sepal --plugin my-plugin` starts a plugin instead, from
// ./plugin: a Rust crate and its npm package in one folder.

import { cpSync, existsSync, readFileSync, readdirSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { basename, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

/** @param {string} message @returns {never} */
function fail(message) {
	console.error(message);
	process.exit(1);
}

const USAGE = 'usage: create-sepal [--plugin] <directory>';

/** @type {string | undefined} */
let directory;
let plugin = false;
for (const arg of process.argv.slice(2)) {
	if (arg === '--plugin') plugin = true;
	else if (arg.startsWith('-')) fail(`unknown option ${arg}\n${USAGE}`);
	else if (directory === undefined) directory = arg;
	else fail(USAGE);
}
if (!directory) fail(USAGE);

const target = resolve(directory);
if (existsSync(target) && readdirSync(target).length > 0) {
	fail(`${directory} exists and is not empty`);
}

const name = basename(target);
const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'app';
const package_root = fileURLToPath(new URL('.', import.meta.url));
const own = JSON.parse(readFileSync(join(package_root, 'package.json'), 'utf8'));

if (plugin) {
	// The plugin's name is its namespace, its permission key, and the name of
	// its crate and its package.
	if (!/^[a-z]/.test(slug)) fail(`a plugin's name starts with a letter: ${slug}`);
	const crates = process.env.SEPAL_CRATES;
	cpSync(join(package_root, 'plugin'), target, { recursive: true });
	// Real paths at both ends: Cargo resolves a path from the real one
	// (/tmp is /private/tmp on macOS).
	const real = realpathSync(target);
	// sepal from crates.io by a caret, which is one 0.x line of it: an app
	// pins its sepal exactly, a build holds one, and the app's pin has to be
	// in the plugin's range. The patched crates are not on crates.io under
	// their names, and come from the release's tag.
	/** @param {string} dir */
	const from = (dir) =>
		crates
			? `path = "${relative(real, join(realpathSync(crates), dir)).split(sep).join('/')}"`
			: dir === 'host'
				? `version = "${own.version}"`
				: `git = "https://github.com/etherCorps/sepal", tag = "v${own.version}"`;
	const patched = ['blitz-dom', 'anyrender_vello_hybrid', 'vello_gpu', 'wgpu-hal', 'rquickjs-sys'];
	const fill = (/** @type {string} */ text) =>
		text
			.replaceAll('__SEPAL__', from('host'))
			.replaceAll('__PATCHES__', patched.map((crate) => `${crate} = { ${from(crate)} }`).join('\n'))
			.replaceAll('__RUST__', slug.replaceAll('-', '_'))
			.replaceAll('__VERSION__', own.version)
			.replaceAll('__NAME__', slug);
	renameSync(join(target, 'gitignore'), join(target, '.gitignore'));
	// Not `Cargo.toml` in this repository: an app's native/ takes Sepal's
	// patched crates from the repository, cargo reads every Cargo.toml it
	// finds there, and this one, with its placeholders, is not TOML. Every
	// build of every app printed its "error:" (0.3.0-alpha.0).
	renameSync(join(target, 'Cargo.template.toml'), join(target, 'Cargo.toml'));
	for (const file of ['Cargo.toml', 'README.md', 'package.json', 'index.js', 'index.d.ts', 'src/lib.rs', 'tests/plugin.rs']) {
		writeFileSync(join(target, file), fill(readFileSync(join(target, file), 'utf8')));
	}
	console.log(`Created the plugin ${slug} in ${directory}.\n\n  cd ${directory}\n  cargo test\n`);
	process.exit(0);
}

cpSync(join(package_root, 'template'), target, { recursive: true });
// npm leaves `.gitignore` out of published packages, so it ships under another name.
renameSync(join(target, 'gitignore'), join(target, '.gitignore'));

const pkg_path = join(target, 'package.json');
const pkg = JSON.parse(readFileSync(pkg_path, 'utf8'));
pkg.name = slug;
// The sepal package is released together with this one, under one version.
for (const group of [pkg.dependencies, pkg.devDependencies]) {
	for (const dependency of Object.keys(group)) {
		if (dependency === 'sepal') group[dependency] = `^${own.version}`;
	}
}
writeFileSync(pkg_path, JSON.stringify(pkg, null, '\t') + '\n');

const config_path = join(target, 'sepal.config.ts');
const config = readFileSync(config_path, 'utf8')
	.replace("'__NAME__'", JSON.stringify(name))
	.replace("'__ID__'", JSON.stringify(`com.example.${slug}`));
writeFileSync(config_path, config);

console.log(`Created ${directory}.\n\n  cd ${directory}\n  pnpm install\n  pnpm dev\n`);
