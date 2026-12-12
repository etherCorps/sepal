#!/usr/bin/env node
// Start a Sepal project: `pnpm create sepal my-app`.
// The project is the one sv, Svelte's CLI, creates (its minimal template,
// in TypeScript), made a Sepal app by Sepal's add-on for sv: the same
// add-on `npx sv add sepal` runs on a project that exists. sv is this
// package's dependency, at one exact version. The add-on is this release's
// sepal's own file, copied into this package when it is packed (./sepal,
// `prepack`): depending on sepal for it brought the host and Vite's
// toolchain, 64 MB, before there was a project to install them into.
//
// `pnpm create sepal --plugin my-plugin` starts a plugin instead, from
// ./plugin: a Rust crate and its npm package in one folder.

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { basename, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

/** @param {string} message @returns {never} */
function fail(message) {
	console.error(message);
	process.exit(1);
}

const USAGE = 'usage: create-sepal [--add <add-on>[,<add-on>…]] <directory>\n       create-sepal --plugin <directory>';

/** @type {string | undefined} */
let directory;
let plugin = false;
/** sv's official add-ons to create the project with. @type {string[]} */
const picked = [];
const args = process.argv.slice(2);
for (let index = 0; index < args.length; index++) {
	const arg = args[index];
	if (arg === '--plugin') plugin = true;
	else if (arg === '--add') picked.push(...(args[++index] ?? fail(`--add takes the names of add-ons\n${USAGE}`)).split(',').filter(Boolean));
	else if (arg.startsWith('-')) fail(`unknown option ${arg}\n${USAGE}`);
	else if (directory === undefined) directory = arg;
	else fail(USAGE);
}
if (!directory) fail(USAGE);
if (plugin && picked.length > 0) fail(`--add is for an app, not for a plugin\n${USAGE}`);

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

// sv's own functions, not its command: no prompts, and no sv to find.
const { add, create, officialAddons } = await import('sv');
// The copy, in a packed create-sepal; a checkout has none, and the
// workspace's sepal. The copy first: next to an installed create-sepal
// there may be a sepal of another release.
const copy = new URL('./sepal/vite/sv.js', import.meta.url);
const { default: sepal, NOT_YET, WORKS } = /** @type {typeof import('sepal/sv')} */ (await import(existsSync(copy) ? copy.href : 'sepal/sv'));
const official = /** @type {Record<string, any>} */ (officialAddons);
for (const name of picked) {
	if (!(name in official)) fail(`${name} is not one of sv's official add-ons (${WORKS.join(', ')}). Others are added to the project once it exists: sepal add <name>`);
	if (NOT_YET[name]) fail(`${name} does not work in a Sepal app yet: ${NOT_YET[name]}`);
	if (!WORKS.includes(name)) console.warn(`${name}: what it is for has not been tried in a Sepal app.`);
}
const manager = /** @type {'npm' | 'pnpm' | 'yarn' | 'bun'} */ (['pnpm', 'yarn', 'bun'].find((name) => process.env.npm_config_user_agent?.startsWith(name)) ?? 'npm');

mkdirSync(target, { recursive: true });
create({ cwd: target, name: slug, template: 'minimal', types: 'typescript' });
// Each add-on with its defaults; Sepal's own runs after them (its `setup` says so).
const { status } = await add({
	addons: { ...Object.fromEntries(picked.map((picked_name) => [picked_name, official[picked_name]])), sepal },
	cwd: target,
	options: /** @type {any} */ ({ ...Object.fromEntries(picked.map((picked_name) => [picked_name, {}])), sepal: { name } }),
	packageManager: manager
});
for (const [id, result] of Object.entries(status)) {
	if (result !== 'success') fail(`The add-on ${id} did not run on the project sv created:\n${result.join('\n')}`);
}

// sv's README is a web app's (`npm run dev -- --open`, deploying with an
// adapter). Here only: on a project that exists, the README is its owner's.
writeFileSync(
	join(target, 'README.md'),
	`# ${name}

A [Sepal](${own.homepage}) app: SvelteKit pages in a native window, with no webview.

\`\`\`sh
${manager} install
${manager} run dev      # opens the app, reloads on save
${manager} run start    # build once and open it
${manager} run build    # the app, in dist/
${manager} run bundle   # the packaged app, in bundle/
${manager} run check    # svelte-check
\`\`\`

Pages are files in \`src/routes\`. The app's name, id, window and
permissions are in \`sepal.config.ts\`. \`npx sepal add <name>\` adds a native
plugin or one of sv's add-ons.
`
);

console.log(`Created ${directory}.\n\n  cd ${directory}\n  ${manager} install\n  ${manager} run dev\n`);
