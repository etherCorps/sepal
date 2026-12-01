// `sepal add` and `sepal check` (vite/add.js): the key written into
// sepal.config.ts in place, native/src/plugins.rs, what `add` runs for a
// plugin, for one of ours by its short name and for anything else (`sv
// add`), and what `check` finds. Commands are recorded, not run.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { add, add_permission, check, FIRST_PARTY, plugins_rs } from '../vite/add.js';
import { manifest, process_warnings } from '../vite/app.js';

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

	// Short names are ours only: one not on the list is never looked up as
	// sepal-<name>; it is checked as given, and goes to sv add.
	assert.deepEqual(Object.keys(FIRST_PARTY), ['watch']);
	ran.length = 0;
	/** @type {string[]} */
	const viewed = [];
	add(app, ['tailwindcss'], { run, view: (name) => (viewed.push(name), false), crate_name: 'app-notes', log: () => {} });
	assert.deepEqual(viewed, ['tailwindcss']);
	assert.deepEqual(ran, [['npx', 'sv', 'add', 'tailwindcss']]);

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

	console.log('add: ok');
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
