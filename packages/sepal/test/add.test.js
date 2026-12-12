// `sepal add` and `sepal check` (vite/add.js): the key written into
// sepal.config.ts in place, native/src/plugins.rs, what `add` runs for a
// plugin, for one of ours by its short name and for anything else (`sv
// add`), and what `check` finds. Commands are recorded, not run.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { add as sv_add, create } from 'sv';
import { add, add_permission, check, FIRST_PARTY, package_manager, plugins_rs, SV, unwrap, wrap } from '../vite/add.js';
import sepal_addon from '../vite/sv.js';
import { manifest, process_warnings } from '../vite/app.js';
import { caret_accepts } from '../vite/native.js';

const scratch = mkdtempSync(join(tmpdir(), 'sepal-add-'));
const watch_package = fileURLToPath(new URL('../../../plugins/watch', import.meta.url));

try {
	// The key goes where it belongs; nothing else changes.
	const config = `import { defineConfig } from 'sepal/vite';

export default defineConfig({
	app: { name: 'Notes', id: 'app.notes' },
	permissions: {
		fs: ['documents'],
	}
});
`;
	const edited = add_permission(config, 'watch', ['documents']);
	assert.ok(edited?.code.includes("\t\tfs: ['documents'],\n\t\twatch: ['documents'],\n"), edited?.code);
	assert.deepEqual(add_permission(edited?.code ?? '', 'watch', true), { code: edited?.code, changed: false }, 'there already');
	// No permissions yet, spaces, TypeScript in the file.
	const bare = `import { defineConfig } from 'sepal/vite';
const name: string = 'Notes';
export default defineConfig({
  app: { name } satisfies { name: string }
});
`;
	assert.ok(add_permission(bare, 'watch', true)?.code.includes("  app: { name } satisfies { name: string },\n  permissions: { watch: true }\n"));
	// On one line: stays on one line.
	assert.ok(
		add_permission("export default defineConfig({\n\tpermissions: { delay: true }\n});\n", 'watch', ['data'])?.code.includes(
			"\tpermissions: { delay: true, watch: ['data'] }\n"
		)
	);
	// Not an object literal: the line is printed instead.
	assert.equal(add_permission("import c from './c.js';\nexport default c;\n", 'watch', true), null);
	assert.equal(add_permission('export default defineConfig(make());', 'watch', true), null);

	assert.equal(
		plugins_rs([{ crate: 'sepal-watch', init: 'sepal_watch::init()', permission: { key: 'watch' } }]),
		'// Written by `sepal add`: it lists the app\'s plugins, and is written again\n// when one is added or removed. Edits here are lost.\npub fn add(app: sepal::App) -> sepal::App {\n    app\n        .plugin(sepal_watch::init())\n}\n'
	);

	// A project with sepal-watch installed from this workspace (by path).
	const app = join(scratch, 'app');
	mkdirSync(join(app, 'node_modules'), { recursive: true });
	symlinkSync(watch_package, join(app, 'node_modules/sepal-watch'));
	writeFileSync(join(app, 'package.json'), JSON.stringify({ name: 'notes', dependencies: { 'sepal-watch': 'workspace:*' } }));
	writeFileSync(join(app, 'sepal.config.ts'), config);
	/** @type {string[][]} */
	const ran = [];
	const run = (/** @type {string} */ command, /** @type {string[]} */ args) => (ran.push([command, ...args]), { status: 0 });
	const logged = [];
	const saved = process.env.SEPAL_CRATES;
	delete process.env.SEPAL_CRATES;
	add(app, ['watch'], { run, view: () => assert.fail('ours is never looked up'), crate_name: 'app-notes', log: (line) => logged.push(line) });
	if (saved !== undefined) process.env.SEPAL_CRATES = saved;
	assert.deepEqual(ran, [['cargo', 'add', 'sepal-watch', '--path', watch_package, '--manifest-path', join(app, 'native/Cargo.toml')]], 'installed already: only the crate');
	assert.ok(readFileSync(join(app, 'native/src/plugins.rs'), 'utf8').includes('.plugin(sepal_watch::init())'));
	assert.ok(readFileSync(join(app, 'sepal.config.ts'), 'utf8').includes("watch: ['documents']"));
	assert.deepEqual(check(app, { fs: ['documents'], watch: ['documents'] }), [], 'all agree');

	// What check finds.
	assert.deepEqual(check(app, { fs: true, tray: true }), [
		'permissions.tray is neither built in nor a plugin\'s the app has: the host stops at launch on it',
		'sepal-watch needs permissions.watch; without it its commands are refused'
	]);
	writeFileSync(join(app, 'native/src/plugins.rs'), plugins_rs([]));
	assert.match(check(app, { watch: true }).join('\n'), /plugins\.rs does not list the plugins/);

	// A plugin written for another line of sepal is named, before cargo's
	// resolver is. This workspace's own (`workspace:^`) is not judged.
	const tray = join(app, 'node_modules/sepal-tray');
	mkdirSync(tray);
	const tray_package = (/** @type {string} */ sepal) =>
		writeFileSync(join(tray, 'package.json'), JSON.stringify({ name: 'sepal-tray', version: '1.2.0', peerDependencies: { sepal }, sepal: { plugin: { crate: 'sepal-tray', init: 'sepal_tray::init()', permission: { key: 'tray' } } } }));
	writeFileSync(join(app, 'package.json'), JSON.stringify({ name: 'notes', dependencies: { 'sepal-watch': 'workspace:*', 'sepal-tray': '1.2.0' } }));
	const ranges = (/** @type {string} */ version) => check(app, { watch: true, tray: true }, version).filter((problem) => problem.includes('written for'));
	tray_package('^0.2.0-alpha.1');
	assert.deepEqual(ranges('0.2.0-alpha.3'), []);
	assert.deepEqual(ranges('0.2.4'), []);
	assert.deepEqual(ranges('0.3.0'), [
		'sepal-tray 1.2.0 is written for sepal ^0.2.0-alpha.1, and this is sepal 0.3.0: cargo finds no sepal that fits both. A plugin fits one 0.x line of sepal; install a sepal-tray released for this one'
	]);
	tray_package('>=0.2 <0.4');
	assert.deepEqual(ranges('0.9.0'), [], 'a range that is not a caret is not judged');
	rmSync(tray, { recursive: true });
	writeFileSync(join(app, 'package.json'), JSON.stringify({ name: 'notes', dependencies: { 'sepal-watch': 'workspace:*' } }));

	// The caret, as Cargo and npm read it.
	for (const [base, version, accepted] of /** @type {[string, string, boolean][]} */ ([
		['0.2.0-alpha.1', '0.2.0-alpha.1', true],
		['0.2.0-alpha.1', '0.2.0-alpha.10', true],
		['0.2.0-alpha.1', '0.2.0-beta', true],
		['0.2.0-alpha.1', '0.2.0', true],
		['0.2.0-alpha.1', '0.2.7', true],
		['0.2.0-alpha.1', '0.2.0-alpha.0', false],
		['0.2.0-alpha.1', '0.2.0-alpha', false],
		// A pre-release of another patch is in no range that does not name it.
		['0.2.0-alpha.1', '0.2.1-alpha.0', false],
		['0.2.0', '0.2.1-alpha.0', false],
		['0.2.0-alpha.1', '0.3.0', false],
		['0.2.0-alpha.1', '0.3.0-alpha.0', false],
		['0.2.3', '0.2.2', false],
		['0.0.3', '0.0.4', false],
		['1.2.3', '1.9.0', true],
		['1.2.3', '2.0.0', false],
		['0.2.0', 'next', false]
	])) {
		assert.equal(caret_accepts(base, version), accepted, `^${base} and ${version}`);
	}

	// Short names are ours only: one not on the list is never looked up as
	// sepal-<name>; it is checked as given, and goes to sv add.
	assert.deepEqual(Object.keys(FIRST_PARTY), ['watch']);
	ran.length = 0;
	/** @type {string[]} */
	const viewed = [];
	add(app, ['tailwindcss'], { run, view: (name) => (viewed.push(name), false), crate_name: 'app-notes', log: () => {} });
	assert.deepEqual(viewed, ['tailwindcss']);
	// One of sv's that cannot work in an app yet is refused, with the reason, before anything runs.
	ran.length = 0;
	assert.throws(() => add(app, ['playwright'], { run, view: () => false, crate_name: 'app-notes', log: () => {} }), /playwright is an sv add-on that does not work in a Sepal app yet: it tests pages in a browser/);
	assert.throws(() => add(app, ['sveltekit-adapter=adapter:node'], { run, view: () => false, crate_name: 'app-notes', log: () => {} }), /a Sepal app’s adapter is sepal\/adapter/);
	assert.deepEqual(ran, []);
	add(app, ['tailwindcss'], { run, view: () => false, crate_name: 'app-notes', log: () => {} });
	// To the pinned sv, the one sepal is tested with and `create-sepal` creates with.
	assert.deepEqual(ran, [['npx', `sv@${SV}`, 'add', 'tailwindcss', '--install', package_manager(app)]]);
	const sepal_package = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
	assert.equal(sepal_package.devDependencies.sv, SV, 'sepal is not developed with the sv it hands add-ons to');
	// `create-sepal` creates with that sv too, and with the sv-utils it ships,
	// which sepal's add-on is developed with.
	const create_package = JSON.parse(readFileSync(new URL('../../create/package.json', import.meta.url), 'utf8'));
	assert.equal(create_package.dependencies.sv, SV, 'create-sepal creates with another sv than `sepal add` hands add-ons to');
	assert.equal(create_package.dependencies['@sveltejs/sv-utils'], sepal_package.devDependencies['@sveltejs/sv-utils']);
	// The add-on is a copy inside the packed create-sepal (the template test
	// compares it with sepal's): creating must not install sepal for it.
	assert.equal(create_package.dependencies.sepal, undefined, 'create-sepal depends on sepal: the host and Vite are installed before there is a project');
	assert.equal(create_package.devDependencies.sepal, 'workspace:*', 'in a checkout create-sepal does not take the add-on from this release’s sepal');

	// One of ours, not installed yet: the package manager installs it.
	const fresh = join(scratch, 'fresh');
	mkdirSync(fresh);
	writeFileSync(join(fresh, 'package.json'), JSON.stringify({ name: 'fresh' }));
	writeFileSync(join(fresh, 'pnpm-lock.yaml'), '');
	ran.length = 0;
	assert.throws(() => add(fresh, ['watch'], { run, crate_name: 'fresh', log: () => {} }), /sepal-watch is not a Sepal plugin/);
	assert.deepEqual(ran, [['pnpm', 'add', 'sepal-watch']], 'installed by its own name, with the project\'s package manager');

	// `permissions.process` that can run anything is warned about, by the
	// build (the manifest's warnings) and by `sepal check`.
	assert.deepEqual(process_warnings({ process: ['git', '/usr/local/bin/ffmpeg'] }), []);
	assert.deepEqual(process_warnings({}), []);
	assert.match(process_warnings({ process: true })[0], /can run any program/);
	const shells = process_warnings({ process: ['git', 'bash', '/usr/bin/python3.12', 'nodemon', 'denoland'] });
	assert.equal(shells.length, 2);
	assert.equal(process_warnings({ process: ['bun', 'deno', 'npx'] }).length, 3);
	assert.match(shells[0], /lists `bash`: bash runs whatever it is given/);
	assert.match(shells[1], /lists `\/usr\/bin\/python3\.12`: python runs/);
	assert.equal(manifest({ app: { name: 'Notes', icon: undefined }, permissions: { process: ['sh'] } }, scratch, '')?.warnings.length, 1);

	// withSepal() around SvelteKit's options, off and on, in place.
	{
		const wrapped = `import { sveltekit } from '@sveltejs/kit/vite';
import adapter from 'sepal/adapter';
import { sepal, withSepal } from 'sepal/vite';
import { defineConfig, type UserConfig } from 'vite';

export default defineConfig({
	plugins: [
		sveltekit(
			withSepal({
				// kept
				compilerOptions: { runes: true },
				adapter: adapter()
			})
		),
		sepal()
	]
} satisfies UserConfig);
`;
		const bare = unwrap(wrapped);
		assert.ok(bare?.includes('sveltekit(\n\t\t\t{\n\t\t\t\t// kept\n\t\t\t\tcompilerOptions: { runes: true },\n\t\t\t\tadapter: adapter()\n\t\t\t}\n\t\t),'), String(bare));
		assert.equal(wrap(/** @type {string} */ (bare)), wrapped, 'off and on again is the file as it was');
		assert.equal(wrap(wrapped), wrapped, 'a config that has it stays as it is');
		assert.equal(unwrap(/** @type {string} */ (bare)), null);
		// Options that are not an object written there cannot be wrapped, or unwrapped.
		assert.equal(wrap('export default { plugins: [sveltekit(options), sepal()] };'), null);
		assert.equal(wrap('export default { plugins: [sveltekit()] };'), null);
		assert.equal(unwrap('export default { plugins: [sveltekit(withSepal(options))] };'), null);
		assert.equal(wrap('export default { plugins: [] };'), null);
	}

	// An add-on that edits SvelteKit's options, through `sepal add`, on the
	// project `sv create` writes with Sepal's add-on applied. sv's own
	// `experimental` replaces what sveltekit() is given when that is not an
	// object written there; the real one runs here (the workspace's sv, the
	// pinned one), with nothing installed.
	{
		const dir = join(scratch, 'kit');
		mkdirSync(dir);
		create({ cwd: dir, name: 'kit', template: 'minimal', types: 'typescript' });
		await sv_add({ addons: { sepal: sepal_addon }, cwd: dir, options: { sepal: { name: '' } }, packageManager: 'pnpm' });
		const config = () => readFileSync(join(dir, 'vite.config.ts'), 'utf8');
		const before = config();
		assert.match(before, /sveltekit\(withSepal\(\{/);

		const sv = fileURLToPath(new URL('../node_modules/sv/dist/bin.mjs', import.meta.url));
		/** @type {string[]} */
		const seen = [];
		/** The command `sepal add` runs, with the workspace's sv and no install. @type {import('../vite/add.js').Run} */
		const real = (command, args, cwd) => {
			assert.deepEqual([command, args[0], args[1]], ['npx', `sv@${SV}`, 'add']);
			seen.push(readFileSync(join(cwd, 'vite.config.ts'), 'utf8'));
			return spawnSync(process.execPath, [sv, 'add', args[2], '--no-install', '--no-git-check'], { cwd, stdio: 'ignore' });
		};
		add(dir, ['experimental=features:async'], { run: real, view: () => false, crate_name: 'kit', log: () => {} });
		// sv saw the options as it expects them, and they are wrapped again, with what it added inside.
		assert.match(seen[0], /sveltekit\(\{/);
		assert.match(config(), /sveltekit\(withSepal\(\{[\s\S]*experimental: \{\s*async: true\s*\}[\s\S]*adapter: adapter\(\)[\s\S]*\}\)\),\s*sepal\(\)/, config());
		assert.match(config(), /runes: \(\{ filename \}\)/, 'the app’s own options are gone');

		// sv fails: withSepal() is back all the same.
		const added = config();
		assert.throws(() => add(dir, ['nothing'], { run: () => ({ status: 1 }), view: () => false, crate_name: 'kit', log: () => {} }), /sv add nothing failed/);
		assert.equal(config(), added);

		// An add-on that leaves no object there: the file goes back to what it was, and that is said.
		/** @type {import('../vite/add.js').Run} */
		const breaks = (_command, _args, cwd) => {
			writeFileSync(join(cwd, 'vite.config.ts'), readFileSync(join(cwd, 'vite.config.ts'), 'utf8').replace(/sveltekit\(\{[\s\S]*\}\),/, 'sveltekit(options),'));
			return { status: 0 };
		};
		assert.throws(() => add(dir, ['breaks'], { run: breaks, view: () => false, crate_name: 'kit', log: () => {} }), /breaks left sveltekit\(\) in vite\.config\.ts without withSepal\(\)[\s\S]*as it was before/);
		assert.equal(config(), added);

		// A config sv's add-ons cannot be shown bare (its options by name) is
		// forwarded as it is, and restored when withSepal() is gone after.
		const by_name = "const options = withSepal({ adapter: adapter() });\nexport default { plugins: [sveltekit(options), sepal()] };\n";
		writeFileSync(join(dir, 'vite.config.ts'), by_name);
		/** @type {import('../vite/add.js').Run} */
		const wipes = (_command, _args, cwd) => (writeFileSync(join(cwd, 'vite.config.ts'), 'export default { plugins: [sveltekit({}), sepal()] };\n'), { status: 0 });
		assert.throws(() => add(dir, ['wipes'], { run: wipes, view: () => false, crate_name: 'kit', log: () => {} }), /wipes left sveltekit\(\)/);
		assert.equal(config(), by_name);
	}

	console.log('add: ok');
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
