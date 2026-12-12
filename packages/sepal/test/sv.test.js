// Sepal's add-on for sv (`sepal/sv`), run through sv's own `add()` on two
// projects: the one `sv create` writes, and one someone already had
// (./sv-existing: another adapter, options of its own, a vite.config.js).
// What it writes, that a second run changes nothing, and what it refuses.
// Nothing is installed or built here; the template test builds and renders
// both.

import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { add, create } from 'sv';
import { unwrap, wrap } from '../vite/add.js';
import addon, { tidy } from '../vite/sv.js';

/** @param {string} path */
const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const own = JSON.parse(readFileSync(here('../package.json'), 'utf8'));
const scratch = mkdtempSync(join(tmpdir(), 'sepal-sv-'));

/** Every file of a project and its text. @param {string} dir */
const snapshot = (dir) =>
	Object.fromEntries(
		readdirSync(dir, { recursive: true, withFileTypes: true })
			.filter((entry) => entry.isFile())
			.map((entry) => join(entry.parentPath, entry.name))
			.sort()
			.map((file) => [file.slice(dir.length + 1), readFileSync(file, 'utf8')])
	);

/**
 * Run the add-on on a project, as `create-sepal` does. Returns what it
 * said afterwards, or why it did not run.
 * @param {string} cwd @param {string} [name]
 */
async function apply(cwd, name) {
	const { status } = await add({ addons: { sepal: addon }, cwd, options: { sepal: { name: name ?? '' } }, packageManager: 'pnpm' });
	const said = /** @type {any} */ (addon).nextSteps({ packageManager: 'pnpm' });
	return status.sepal === 'success' ? { said, refused: undefined } : { said: [], refused: status.sepal.join('\n') };
}

/** A copy of the project someone already had. @param {string} name */
function existing(name) {
	const dir = join(scratch, name);
	cpSync(here('./sv-existing'), dir, { recursive: true });
	renameSync(join(dir, 'gitignore'), join(dir, '.gitignore'));
	return dir;
}

/** @param {string} dir @param {string} file */
const read = (dir, file) => readFileSync(join(dir, file), 'utf8');

/**
 * What `sepal add` does to the config around an add-on of sv's that leaves
 * it alone: withSepal() off, and on again. Byte for byte the file it was.
 * @param {string} config
 */
function off_and_on(config) {
	const bare = unwrap(config);
	assert.ok(bare && !bare.includes('withSepal('), `withSepal() did not come off:\n${bare}`);
	assert.equal(wrap(bare), config, 'withSepal() off and on again changed the config');
}

try {
	assert.equal(tidy('>=3.4 <3.5'), '~3.4.0');
	assert.equal(tidy('>=3.4 <3.6'), '~3.5.0');
	assert.equal(tidy('>=3.4 <4.0'), '>=3.4 <4.0');
	assert.equal(tidy('^5.59.0'), '^5.59.0');
	const kit_range = tidy(own.peerDependencies['@sveltejs/kit']);

	// What `sv create` writes, as `create-sepal` asks for it.
	{
		const dir = join(scratch, 'fresh');
		mkdirSync(dir);
		create({ cwd: dir, name: 'fresh', template: 'minimal', types: 'typescript' });
		assert.match(read(dir, 'vite.config.ts'), /sveltekit\(\{/, 'sv no longer puts SvelteKit’s options in vite.config.ts');
		const { refused } = await apply(dir, 'My App');
		assert.equal(refused, undefined);

		const config = read(dir, 'vite.config.ts');
		assert.match(config, /import adapter from 'sepal\/adapter';/);
		assert.match(config, /import \{ sepal, withSepal \} from 'sepal\/vite';/);
		assert.match(config, /sveltekit\(withSepal\(\{[\s\S]*adapter: adapter\(\)\s*\}\)\),\s*sepal\(\)/, config);
		// The project's own options are still the ones passed on.
		assert.match(config, /runes: \(\{ filename \}\)/);
		assert.doesNotMatch(config, /adapter-auto/, 'the note about adapter-auto is left');
		off_and_on(config);

		const pkg = JSON.parse(read(dir, 'package.json'));
		assert.equal(pkg.dependencies.sepal, `^${own.version}`);
		assert.equal(pkg.devDependencies['@sveltejs/kit'], kit_range);
		assert.equal(pkg.devDependencies['@sveltejs/adapter-auto'], undefined);
		assert.deepEqual(
			{ dev: pkg.scripts.dev, build: pkg.scripts.build, start: pkg.scripts.start, bundle: pkg.scripts.bundle, preview: pkg.scripts.preview },
			{ dev: 'vite build --watch', build: 'vite build', start: 'vite build && sepal run', bundle: 'vite build && sepal bundle', preview: undefined }
		);
		assert.match(pkg.scripts.check, /^svelte-kit sync && svelte-check/, 'the check script is sv’s own');

		assert.match(read(dir, 'sepal.config.ts'), /name: "My App",[\s\S]*id: "com\.example\.fresh"/);
		// The one permission a new app has, and what it is for: a link out of
		// the app, sv's own page has one, opens instead of doing nothing.
		assert.match(read(dir, 'sepal.config.ts'), /permissions: \{\n\t\t\/\/ A click on an http, https or mailto link opens it in the default browser or mail app\.\n\t\topen: true,\n/);
		assert.match(read(dir, 'src/routes/+layout.ts'), /^export const ssr = false;$/m);
		assert.ok(JSON.parse(read(dir, 'tsconfig.json')).include.includes('sepal.config.ts'));
		assert.match(read(dir, '.gitignore'), /^dist\nbundle$/m);

		const first = snapshot(dir);
		assert.equal((await apply(dir, 'My App')).refused, undefined);
		assert.deepEqual(snapshot(dir), first, 'a second run changed the fresh project');

		// An app that took `open` out stays without it: the config is its owner's.
		const without = read(dir, 'sepal.config.ts').replace(/\t\t\/\/ A click[^\n]*\n\t\topen: true,\n/, '');
		assert.doesNotMatch(without, /^\t\topen:/m);
		writeFileSync(join(dir, 'sepal.config.ts'), without);
		assert.equal((await apply(dir, 'My App')).refused, undefined);
		assert.equal(read(dir, 'sepal.config.ts'), without, 'a second run gave the app a permission it had taken out');
	}

	// A project someone already had.
	{
		const dir = existing('existing');
		const { said, refused } = await apply(dir);
		assert.equal(refused, undefined);

		const config = read(dir, 'vite.config.js');
		// Their import and its name, pointed at Sepal's adapter; their options kept.
		assert.match(config, /import staticAdapter from 'sepal\/adapter';/);
		assert.doesNotMatch(config, /adapter-static/);
		assert.match(config, /sveltekit\(withSepal\(\{[\s\S]*version: \{ name: 'field-notes-1' \},[\s\S]*adapter: staticAdapter\(\)\s*\}\)\),\s*sepal\(\)/, config);
		assert.match(config, /build: \{ target: 'es2022' \}/);
		off_and_on(config);

		const pkg = JSON.parse(read(dir, 'package.json'));
		assert.equal(pkg.devDependencies['@sveltejs/adapter-static'], undefined);
		assert.equal(pkg.devDependencies['@sveltejs/kit'], kit_range);
		// Already inside sepal's range: left as it was.
		assert.equal(pkg.devDependencies.svelte, '^5.60.0');
		assert.equal(pkg.scripts.dev, 'vite build --watch');
		assert.match(read(dir, 'sepal.config.js'), /name: "@acme\/field-notes",[\s\S]*id: "com\.example\.field-notes"[\s\S]*\n\t\topen: true,\n/);
		// Their layout file, with what it had.
		assert.equal(read(dir, 'src/routes/+layout.js'), 'export const prerender = true;\n\n// An app in a window has no server: every page is rendered here.\nexport const ssr = false;\n');
		assert.match(read(dir, '.gitignore'), /^\/build\n\n# Sepal.*\ndist\nbundle\n$/m);

		// Nothing of theirs is changed without a word: the SvelteKit range,
		// which let in releases sepal is not tested with, the adapter's
		// options, the dev script.
		const all = said.join('\n');
		assert.match(all, new RegExp(`@sveltejs/kit was \\^3\\.5\\.0 and is now ${kit_range.replace('.', '\\.')}: Sepal edits SvelteKit's client`), all);
		assert.match(all, /the options @sveltejs\/adapter-static was given are gone/, all);
		assert.match(all, /the dev script was `vite dev --port 3000` and is now `vite build --watch`/, all);
		assert.doesNotMatch(all, /svelte was/, all);

		const first = snapshot(dir);
		const again = await apply(dir);
		assert.equal(again.refused, undefined);
		assert.deepEqual(snapshot(dir), first, 'a second run changed the existing project');
		assert.equal(again.said.length, 2, `a second run had something to say: ${again.said.join('\n')}`);
	}

	// Refused, with the project as it was: options sv cannot edit where they are.
	{
		const dir = existing('by-name');
		const config = read(dir, 'vite.config.js').replace(/sveltekit\(\{[\s\S]*?\n\t\t\}\)/, 'sveltekit(options)').replace('export default', "const options = { adapter: staticAdapter() };\n\nexport default");
		writeFileSync(join(dir, 'vite.config.js'), config);
		const before = snapshot(dir);
		const { refused } = await apply(dir);
		assert.match(String(refused), /not given its options as an object written there[\s\S]*By hand: sveltekit\(withSepal\(/);
		assert.deepEqual(snapshot(dir), before, 'a refused run changed the project');
	}
	{
		const dir = existing('svelte-config');
		writeFileSync(join(dir, 'svelte.config.js'), "import adapter from '@sveltejs/adapter-static';\n\nexport default { kit: { adapter: adapter() } };\n");
		const before = snapshot(dir);
		assert.match(String((await apply(dir)).refused), /options are in svelte\.config\.js/);
		assert.deepEqual(snapshot(dir), before);
	}
	{
		const dir = existing('kit-2');
		writeFileSync(join(dir, 'package.json'), read(dir, 'package.json').replace('"@sveltejs/kit": "^3.5.0"', '"@sveltejs/kit": "^2.70.0"'));
		const before = snapshot(dir);
		assert.match(String((await apply(dir)).refused), /needs SvelteKit 3, and this project is on 2\.70\.0/);
		assert.deepEqual(snapshot(dir), before);
	}

	// What sv asks of a community add-on's package before it runs one: the
	// `./sv` export it looks for first, `sv` among the peers (it refuses a
	// package without), and what is not bundled declared as a peer too.
	assert.equal(own.exports['./sv'].default, './vite/sv.js');
	assert.ok(own.keywords.includes('sv-add'));
	for (const peer of ['sv', '@sveltejs/sv-utils']) {
		assert.match(own.peerDependencies[peer], /^\^\d/, `${peer} is not a peer by a caret`);
		assert.equal(own.peerDependenciesMeta[peer]?.optional, true, `${peer} is not optional: every app would be asked for it`);
	}
	// The file is loaded with nothing of sepal's installed around it.
	const imports = [...readFileSync(here('../vite/sv.js'), 'utf8').matchAll(/^import .* from '([^']+)';$/gm)].map((match) => match[1]);
	assert.deepEqual(imports, ['node:fs', 'sv', '@sveltejs/sv-utils']);
	// The one file of sepal's it hands on imports nothing, and names real add-ons.
	const source = readFileSync(here('../vite/sv.js'), 'utf8');
	assert.deepEqual([...source.matchAll(/^export .* from '([^']+)';$/gm)].map((match) => match[1]), ['./addons.js']);
	assert.doesNotMatch(readFileSync(here('../vite/addons.js'), 'utf8'), /^import /m);
	const { NOT_YET, TRIED_WITH, WORKS } = await import('../vite/sv.js');
	const { officialAddons } = await import('sv');
	for (const name of [...WORKS, ...Object.keys(NOT_YET)]) assert.ok(name in officialAddons, `${name} is not one of sv's official add-ons`);
	assert.equal(WORKS.filter((name) => name in NOT_YET).length, 0);
	// The list was made with the sv that add-ons are handed to.
	assert.equal(TRIED_WITH, own.devDependencies.sv, 'the sv pin moved: try the add-ons again (SEPAL_ADDONS, see addons.js), then move TRIED_WITH');

	console.log('sv: ok');
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
