// Sepal's add-on for sv, Svelte's CLI (`sepal/sv`): `npx sv add sepal` makes
// a SvelteKit project a Sepal app, and `pnpm create sepal` applies it to the
// project sv creates. Runs in Node.
//
// sv loads this file out of sepal's tarball, unpacked inside its own
// node_modules with nothing installed for it. So it imports `sv`,
// `@sveltejs/sv-utils` (sv ships both) and Node's own modules, and nothing
// else: none of sepal's dependencies, and of its own files only one that
// imports nothing (addons.js).

import { readFileSync } from 'node:fs';
import { defineAddon, defineAddonOptions, officialAddons } from 'sv';
import { fileExists, isRangeWithin, loadPackageJson, svelteConfig, transforms, Walker } from '@sveltejs/sv-utils';

// Which of sv's official add-ons work in an app, for `create-sepal`: a file
// of this package's with no imports of its own.
export { NOT_YET, TRIED_WITH, WORKS } from './addons.js';

const own = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));

const SCRIPTS = {
	dev: 'vite build --watch',
	build: 'vite build',
	start: 'vite build && sepal run',
	bundle: 'vite build && sepal bundle'
};

const BY_HAND = `sveltekit(withSepal({ adapter: adapter() })), then sepal(), with \`import adapter from 'sepal/adapter'\` and \`import { sepal, withSepal } from 'sepal/vite'\``;

/**
 * What a project's package.json gets for one of sepal's peer ranges. For
 * `>=3.4 <3.6` that is `~3.5.0`: the newest minor sepal is tested with,
 * and no further, which is what the range says.
 * @param {string} range
 */
export function tidy(range) {
	const minors = /^>=(\d+)\.(\d+) <(\d+)\.(\d+)$/.exec(range);
	if (minors && minors[1] === minors[3] && Number(minors[4]) > Number(minors[2])) return `~${minors[1]}.${Number(minors[4]) - 1}.0`;
	return range;
}

/**
 * Whether everything `range` allows is in `peer`. A range that is not
 * semver (`workspace:*`, a path, a tag) is someone's own arrangement, and
 * counts as inside.
 * @param {string} range @param {string} peer
 */
function inside(range, peer) {
	try {
		return isRangeWithin(range, peer);
	} catch {
		return true;
	}
}

/** @param {string} name the package's name */
const slug = (name) => name.toLowerCase().replace(/^@[^/]*\//, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'app';

/** @param {string} name @param {string} id */
const config = (name, id) => `import { defineConfig } from 'sepal/vite';

export default defineConfig({
	app: {
		name: ${JSON.stringify(name)},
		// Change this to an identifier you own before you ship.
		id: ${JSON.stringify(id)},
		// Put your own icon at static/icon.png (PNG, square, 1024×1024).
		// Until then the app has the Sepal icon.
		window: { width: 800, height: 600 }
		// Self-update: see "Updates" in the Sepal README.
		// updater: { url: 'https://example.com/latest.json', pubkey: '…' }
	},

	// What the app may do outside its window. Everything is off until listed.
	permissions: {
		// A click on an http, https or mailto link opens it in the default browser or mail app.
		open: true,
		// http: ['https://api.example.com'],
		// fs: ['data'],
		// dialog: true,
		// clipboard: true,
		// window: true
	}
});
`;

const options = defineAddonOptions()
	.add('name', {
		question: 'What is the app called? It is the window’s title and the name in the Dock (empty: the package’s name)',
		type: 'string',
		default: ''
	})
	.build();

/**
 * Why this project cannot be made a Sepal app as it is, or undefined.
 * @param {{ isKit: boolean, cwd: string, dependencyVersion: (name: string) => string | undefined }} workspace
 */
function blocked({ isKit, cwd, dependencyVersion }) {
	if (!isKit) return 'A Sepal app is a SvelteKit app: start one with `pnpm create sepal`, or add SvelteKit first';
	const kit = dependencyVersion('@sveltejs/kit');
	if (kit !== undefined && /^\d/.test(kit) && Number.parseInt(kit) < 3) return `Sepal needs SvelteKit 3, and this project is on ${kit}: migrate first (\`npx sv migrate\`)`;
	if (svelteConfig.find(cwd)?.kind === 'svelte') {
		return `SvelteKit's options are in svelte.config.js. Sepal adds its own to the ones passed to sveltekit() in the Vite config, which is where SvelteKit 3 takes them: move them there and run this again`;
	}
}

/**
 * What the last run changed that someone has to know: said after it, in
 * sv's next steps. An add-on runs once per process.
 * @type {string[]}
 */
let said = [];

export default defineAddon({
	id: 'sepal',
	name: 'Sepal',
	shortDescription: 'a native desktop app',
	homepage: own.homepage,
	options,

	setup: (workspace) => {
		const reason = blocked(workspace);
		if (reason) return workspace.unsupported(reason);
		const { runsAfter } = workspace;
		// Whatever else edits SvelteKit's options finds them as sv expects,
		// an object passed to sveltekit(); withSepal() goes around it last.
		for (const id of Object.keys(officialAddons)) runsAfter(id);
	},

	run: (workspace) => {
		const { sv, cwd, file, language, options, cancel } = workspace;
		said = [];
		// sv's own command stops at what `setup` calls unsupported; its `add()`,
		// which `create-sepal` calls, does not.
		const reason = blocked(workspace);
		if (reason) return cancel(reason);
		const pkg = loadPackageJson(cwd).data;
		/** @param {string} name @returns {string | undefined} */
		const declared = (name) => pkg.dependencies?.[name] ?? pkg.devDependencies?.[name];

		// The Vite config first: it is the one edit that can be refused, and
		// then nothing else is changed.
		/** @type {string | undefined} */
		let refused;
		/** @type {string | undefined} */
		let previous_adapter;
		sv.file(
			file.viteConfig,
			transforms.script(({ ast, js, comments }) => {
				/** @param {string} from @param {string} name */
				const local = (from, name) => js.imports.bindings(ast, { from, name })[0]?.local ?? name;
				/** @param {string} name @returns {any} */
				const call_of = (name) => {
					/** @type {any} */
					let found;
					Walker.walk(/** @type {any} */ (ast), null, {
						CallExpression(/** @type {any} */ node, /** @type {any} */ { next }) {
							if (node.callee.type === 'Identifier' && node.callee.name === name) found ??= node;
							next();
						}
					});
					return found;
				};

				const kit = call_of(local('@sveltejs/kit/vite', 'sveltekit'));
				if (!kit) {
					refused = `${file.viteConfig} has no sveltekit() call to put Sepal's options in. By hand: ${BY_HAND}`;
					return false;
				}
				const with_sepal = local('sepal/vite', 'withSepal');
				let given = kit.arguments[0];
				const wrapper = given?.type === 'CallExpression' && given.callee.type === 'Identifier' && given.callee.name === with_sepal ? given : undefined;
				if (wrapper) given = wrapper.arguments[0];
				given ??= js.object.create({});
				if (given.type !== 'ObjectExpression') {
					refused = `sveltekit() in ${file.viteConfig} is not given its options as an object written there, so they cannot be edited. By hand: ${BY_HAND}`;
					return false;
				}

				// The adapter: the import the project has is pointed at Sepal's, under
				// the name it already has there.
				const current = js.object.findProperty(given, { name: 'adapter' })?.value;
				const current_name = current?.type === 'CallExpression' && current.callee.type === 'Identifier' ? current.callee.name : undefined;
				/** @param {import('@sveltejs/sv-utils').js.imports.FoundImport} found */
				const default_of = (found) => (found.kind === 'static' ? found.node.specifiers?.find((specifier) => specifier.type === 'ImportDefaultSpecifier')?.local.name : undefined);
				const imports = js.imports.findAll(ast);
				const sepals = imports.find((found) => found.source === 'sepal/adapter' && default_of(found));
				const currents = current_name ? imports.find((found) => default_of(found) === current_name) : undefined;
				let adapter = 'adapter';
				if (sepals) {
					adapter = /** @type {string} */ (default_of(sepals));
				} else if (currents) {
					previous_adapter = currents.source;
					js.imports.setSource(currents, 'sepal/adapter');
					adapter = /** @type {string} */ (current_name);
					// sv's note above `adapter`, about what adapter-auto supports.
					comments.remove((comment) => /adapter-auto|switch out the adapter|svelte\.dev\/docs\/kit\/adapters/.test(comment.value));
				} else {
					js.imports.addDefault(ast, { from: 'sepal/adapter', as: adapter });
				}
				const given_options = current?.type === 'CallExpression' && current.arguments.length > 0;
				if (current_name !== adapter || given_options) {
					if (given_options) said.push(`the options ${previous_adapter ?? 'the adapter'} was given are gone from ${file.viteConfig}: sepal/adapter takes none`);
					js.object.overrideProperties(given, { adapter: js.functions.createCall({ name: adapter, args: [], useIdentifiers: true }) });
				}

				if (wrapper) wrapper.arguments[0] = given;
				else kit.arguments[0] = js.functions.createCall({ name: with_sepal, args: [given] });
				js.imports.addNamed(ast, { imports: ['sepal', 'withSepal'], from: 'sepal/vite' });
				if (!call_of(local('sepal/vite', 'sepal'))) js.vite.addPlugin(ast, { code: `${local('sepal/vite', 'sepal')}()` });
			})
		);
		if (refused) return cancel(refused);

		// What sepal's peer ranges ask of the project. A range that lets in a
		// version outside them is moved, and that is said: sepal edits
		// SvelteKit's client, and is tested with the SvelteKit in its range.
		/** @param {string} name @param {string} why */
		const within_peer = (name, why) => {
			const peer = own.peerDependencies[name];
			const range = declared(name);
			if (range !== undefined && inside(range, peer)) return;
			const to = tidy(peer);
			if (pkg.dependencies?.[name] !== undefined) sv.dependency(name, to);
			else sv.devDependency(name, to);
			if (range !== undefined) said.push(`${name} was ${range} and is now ${to}: ${why}`);
		};
		within_peer('@sveltejs/kit', `Sepal edits SvelteKit's client, and sepal ${own.version} is tested with SvelteKit ${own.peerDependencies['@sveltejs/kit']}`);
		within_peer('svelte', `sepal ${own.version} needs svelte ${own.peerDependencies.svelte}, for the renderer API it is built on`);
		if (declared('sepal') === undefined) sv.dependency('sepal', `^${own.version}`);

		sv.file(
			file.package,
			transforms.json(({ data }) => {
				if (previous_adapter) {
					delete data.dependencies?.[previous_adapter];
					delete data.devDependencies?.[previous_adapter];
				}
				data.scripts ??= {};
				for (const [name, script] of Object.entries(SCRIPTS)) {
					const was = data.scripts[name];
					if (was === script) continue;
					// `vite dev` and `vite preview` serve a web page; an app is built and opened.
					if (was !== undefined && was !== 'vite dev') said.push(`the ${name} script was \`${was}\` and is now \`${script}\``);
					data.scripts[name] = script;
				}
				if (data.scripts.preview === 'vite preview') {
					delete data.scripts.preview;
					said.push('the preview script is gone: `vite preview` serves a web page, and there is none');
				}
			})
		);

		// An app in a window has no server: every page is rendered in it.
		const layout = ['ts', 'js'].map((extension) => `src/routes/+layout.${extension}`).find((path) => fileExists(cwd, path)) ?? `src/routes/+layout.${language}`;
		sv.file(
			layout,
			transforms.text(({ content }) => {
				const ssr = /^(export\s+const\s+ssr\s*=\s*)(\w+)/m.exec(content);
				if (ssr?.[2] === 'false') return false;
				if (ssr) {
					said.push(`${layout} had \`ssr = ${ssr[2]}\` and now has \`ssr = false\`: an app has no server to render on`);
					return content.replace(ssr[0], `${ssr[1]}false`);
				}
				const line = '// An app in a window has no server: every page is rendered here.\nexport const ssr = false;\n';
				return content === '' ? line : `${content.replace(/\n*$/, '\n\n')}${line}`;
			})
		);

		if (!['ts', 'js', 'mjs'].some((extension) => fileExists(cwd, `sepal.config.${extension}`))) {
			const name = String(options.name ?? '').trim() || pkg.name || 'App';
			sv.file(`sepal.config.${language}`, () => config(name, `com.example.${slug(pkg.name ?? name)}`));
			// svelte-check reads what tsconfig.json includes.
			if (language === 'ts' && fileExists(cwd, 'tsconfig.json')) {
				sv.file(
					'tsconfig.json',
					transforms.json(
						({ data }) => {
							if (!Array.isArray(data.include) || data.include.some((/** @type {string} */ entry) => entry === '*' || entry === 'sepal.config.ts')) return false;
							data.include.push('sepal.config.ts');
						},
						// A tsconfig with comments stays as it is.
						{ onError: () => {} }
					)
				);
			}
		}

		sv.file(
			file.gitignore,
			transforms.text(({ content }) => {
				const lines = new Set(content.split(/\r?\n/).map((line) => line.trim().replace(/^\//, '').replace(/\/$/, '')));
				const missing = ['dist', 'bundle'].filter((line) => !lines.has(line));
				if (missing.length === 0) return false;
				return `${content.replace(/\n*$/, content === '' ? '' : '\n\n')}# Sepal: the built app, and what \`sepal bundle\` writes\n${missing.join('\n')}\n`;
			})
		);
	},

	nextSteps: ({ packageManager }) => [...said, `${packageManager} run dev opens the app in a window and reloads it on save`, 'App settings and permissions are in sepal.config.ts (or .js)']
});
