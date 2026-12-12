// The starter, the way a user gets it: pack every package, install the
// packed `create-sepal` with what it depends on (sv; Sepal's add-on is a
// copy inside it, and sepal is not installed), run it, install the project
// from the tarballs, type-check and build.
//
// When this platform's host binary has been built (`pnpm run build:host`), the
// app is also rendered through the CLI with no `SEPAL_HOST`: the whole
// path a user without Rust takes.
//
// Needs the npm registry, or a warm pnpm store, for the project's dependencies.
//
// Then Sepal's add-on for sv, out of the packed sepal and loaded the way sv
// loads a community add-on (`npx sv add sepal`): on the project `sv create`
// writes and on one someone already had. Each is built, rendered, and given
// the add-on a second time, which changes nothing.
//
// SEPAL_ADDONS=<name>,<name> also creates a project with each of those
// add-ons of sv's (`create-sepal --add <name>`), and checks, builds and
// renders it: the run behind the list in sepal's vite/addons.js. By hand,
// and when the sv pin moves; never in CI.
//
// SEPAL_KIT=<version or tag> builds everything against another
// @sveltejs/kit than the one pinned (CI's `kit-latest` job: the newest).
// SEPAL_SV=<version or tag> runs the add-on on another sv than the one
// sepal is developed with (the same job: the newest).

import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { platform } from '../host/index.js';

const packages = fileURLToPath(new URL('..', import.meta.url));
const scratch = mkdtempSync(join(tmpdir(), 'sepal-template-'));

// A host from the environment would hide a broken host package.
const env = { ...process.env };
delete env.SEPAL_HOST;

/** @param {string} command @param {string[]} args @param {string} cwd */
const run = (command, args, cwd) =>
	execFileSync(command, args, {
		cwd,
		env,
		stdio: ['ignore', 'pipe', 'inherit'],
		encoding: 'utf8',
		// On Windows pnpm is a .cmd file, which only a shell can start. Nothing
		// passed to it here has a space in it.
		shell: process.platform === 'win32' && command === 'pnpm'
	});
/** @param {unknown} condition @param {string} message */
const assert = (condition, message) => {
	if (!condition) throw new Error(message);
};

try {
	// Pack everything: name -> tarball.
	/** @type {Record<string, string>} */
	const tarballs = {};
	for (const directory of readdirSync(packages)) {
		const before = new Set(readdirSync(scratch));
		run('pnpm', ['pack', '--pack-destination', scratch], join(packages, directory));
		const tarball = readdirSync(scratch).find((file) => file.endsWith('.tgz') && !before.has(file));
		assert(tarball, `pnpm pack wrote no tarball for packages/${directory}`);
		const { name } = JSON.parse(readFileSync(join(packages, directory, 'package.json'), 'utf8'));
		tarballs[name] = join(scratch, /** @type {string} */ (tarball));
	}

	// The sepal package carries the host's lock, which `native init` starts
	// an app's native/ on, and packing leaves no copy behind in the checkout.
	{
		const packed = execFileSync('tar', ['-xzOf', tarballs.sepal, 'package/vite/Cargo.lock'], { maxBuffer: 16 * 1024 * 1024 });
		assert(packed.equals(readFileSync(join(packages, '../crates/host/Cargo.lock'))), 'the packed sepal does not carry the host’s Cargo.lock');
		assert(!existsSync(join(packages, 'sepal/vite/Cargo.lock')), 'packing left the host’s lock in packages/sepal/vite');
	}

	// `create-sepal` carries the add-on as a copy, made while it is packed,
	// so that creating installs no sepal: the files sepal itself ships, and
	// what the add-on reads of sepal's manifest.
	{
		/** @param {string} tarball @param {string} file */
		const packed = (tarball, file) => execFileSync('tar', ['-xzOf', tarball, `package/${file}`]);
		for (const file of ['vite/sv.js', 'vite/addons.js']) {
			assert(packed(tarballs['create-sepal'], `sepal/${file}`).equals(packed(tarballs.sepal, file)), `create-sepal's copy of sepal's ${file} is not the file sepal ships`);
		}
		const copy = JSON.parse(packed(tarballs['create-sepal'], 'sepal/package.json').toString());
		const whole = JSON.parse(packed(tarballs.sepal, 'package.json').toString());
		for (const key of ['version', 'homepage', 'peerDependencies']) {
			assert(JSON.stringify(copy[key]) === JSON.stringify(whole[key]), `create-sepal's copy of sepal's manifest has another ${key}`);
		}
		assert(!existsSync(join(packages, 'create/sepal')), 'packing left the copy of the add-on in packages/create');
	}

	/**
	 * Install a project's dependencies, or add one to it. What is tested is
	 * this checkout, not what is published: the overrides stand in for the
	 * registry. Its own workspace file also keeps the project out of this
	 * repository's workspace.
	 * @param {string} app @param {string} [adding] a package to add
	 */
	const install = (app, adding) => {
		const overrides = Object.entries(tarballs)
			.filter(([name]) => name !== 'create-sepal')
			// `/` on Windows too: a backslash in a quoted YAML string starts an escape.
			.map(([name, tarball]) => `  "${name}": "file:${tarball.replaceAll('\\', '/')}"\n`);
		// Outside sepal's peer range on purpose: this is how a new SvelteKit gets tried.
		if (process.env.SEPAL_KIT) overrides.push(`  "@sveltejs/kit": "${process.env.SEPAL_KIT}"\n`);
		writeFileSync(join(app, 'pnpm-workspace.yaml'), `packages: []\noverrides:\n${overrides.join('')}`);
		run('pnpm', adding ? ['add', adding, '--prefer-offline'] : ['install', '--prefer-offline'], app);
	};
	const host_built = existsSync(join(packages, `calyx-${platform()}`, 'bin'));

	// The create script out of its tarball, so a file missing from the package shows up here.
	const create = join(scratch, 'create');
	mkdirSync(create);
	run('tar', ['-xzf', tarballs['create-sepal'], '-C', create], scratch);
	{
		// What `pnpm create sepal` does first: install create-sepal, with sv.
		const creator = join(scratch, 'creator');
		mkdirSync(creator);
		writeFileSync(join(creator, 'package.json'), '{ "private": true }\n');
		const started = Date.now();
		install(creator, `create-sepal@file:${tarballs['create-sepal'].replaceAll('\\', '/')}`);
		const seconds = (Date.now() - started) / 1000;
		// Each package once: pnpm's folder of them, without the links between them.
		/** @param {string} dir @returns {number} */
		const bytes = (dir) =>
			readdirSync(dir, { withFileTypes: true }).reduce((sum, entry) => sum + (entry.isDirectory() ? bytes(join(dir, entry.name)) : entry.isFile() ? statSync(join(dir, entry.name)).size : 0), 0);
		const packages_installed = readdirSync(join(creator, 'node_modules/.pnpm')).filter((entry) => entry.includes('@'));
		console.log(
			`template: create-sepal and what it depends on: ${packages_installed.length} packages, ${(bytes(join(creator, 'node_modules/.pnpm')) / 1e6).toFixed(0)} MB on disk, installed in ${seconds.toFixed(1)} s with a warm store`
		);

		// No sepal, and so no host and no Vite: they come with the project's install.
		const early = packages_installed.filter((entry) => /^(sepal|@ethercorps\+calyx|vite|rolldown|svelte)[@-]/.test(entry));
		assert(early.length === 0 && !existsSync(join(creator, 'node_modules/create-sepal/node_modules/sepal')), `creating installs ${early.join(', ') || 'sepal'}`);

		const app = join(scratch, 'My App');
		const said = run('node', [join(creator, 'node_modules/create-sepal/index.js'), app], scratch);
		assert(said.includes('Created ') && said.includes('install'), `create-sepal said:\n${said}`);
		assert(existsSync(join(app, '.gitignore')), 'the project has no .gitignore');

		const pkg = JSON.parse(readFileSync(join(app, 'package.json'), 'utf8'));
		assert(pkg.name === 'my-app', `package name is ${pkg.name}`);
		assert('@sveltejs/kit' in pkg.devDependencies, 'the starter is not a SvelteKit app');
		assert(/^\^\d/.test(pkg.dependencies.sepal), 'sepal is not a versioned entry in dependencies');
		// SvelteKit 3 has no `$lib`: the starter declares `#lib` itself.
		assert(pkg.imports?.['#lib/*'] === './src/lib/*', 'the starter does not declare #lib');
		// svelte-check reads the tsconfig `svelte-kit sync` writes.
		assert(pkg.scripts.check.startsWith('svelte-kit sync && svelte-check'), `check does not sync first: ${pkg.scripts.check}`);
		assert(readFileSync(join(app, 'sepal.config.ts'), 'utf8').includes('name: "My App"'), 'app name not filled in');
		// The README is Sepal's, not sv's, which is a web app's.
		const readme = readFileSync(join(app, 'README.md'), 'utf8');
		assert(readme.startsWith('# My App\n') && readme.includes('run bundle') && !readme.includes('--open'), `the starter's README:\n${readme}`);

		install(app);
		const kit = JSON.parse(readFileSync(join(app, 'node_modules/@sveltejs/kit/package.json'), 'utf8')).version;
		console.log(`template: @sveltejs/kit ${kit}`);

		// Every Sepal package came from the tarballs, none from the registry, and of
		// the four platform packages only this machine's was installed.
		const ours = readdirSync(join(app, 'node_modules/.pnpm')).filter((entry) => /^(sepal|@ethercorps\+calyx[a-z0-9-]*)@/.test(entry));
		for (const entry of ours) assert(entry.includes('@file+'), `${entry} was not installed from a local tarball`);
		const platforms = ours.filter((entry) => entry.startsWith('@ethercorps+calyx-')).map((entry) => entry.split('@')[1]);
		assert(platforms.length === 1 && platforms[0] === `ethercorps+calyx-${platform()}`, `platform packages installed: ${platforms.join(', ') || 'none'}`);

		run('pnpm', ['run', 'check'], app);
		run('pnpm', ['run', 'build'], app);
		const manifest = JSON.parse(readFileSync(join(app, 'dist/app.json'), 'utf8'));
		assert(manifest.name === 'My App' && manifest.id === 'com.example.my-app', 'manifest not written from the project’s name');
		// The link on sv's page opens: a new app may hand links to the system, and nothing else.
		assert(JSON.stringify(manifest.permissions) === '{"open":true}', `a new app's permissions: ${JSON.stringify(manifest.permissions)}`);
		// A web build: SvelteKit's shell, its chunks and the version file, as SvelteKit writes them.
		const dist = join(app, 'dist');
		const page = readFileSync(join(dist, 'index.html'), 'utf8');
		assert(page.includes('__sveltekit'), 'not built with SvelteKit');
		assert(existsSync(join(dist, '_app/version.json')), '_app/version.json missing');
		assert(!existsSync(join(dist, 'app.js')), 'an app.js from the old build');
		const built = readdirSync(dist, { recursive: true }).map(String);
		/** @param {string} ending */
		const all = (ending) => built.filter((file) => file.endsWith(ending)).map((file) => readFileSync(join(dist, file), 'utf8')).join('\n');
		// The starter has no icon of its own, so the packed package has to supply one.
		const sepal_icon = readFileSync(join(packages, 'sepal/vite/icon.png'));
		assert(readFileSync(join(app, 'dist/icon.png')).equals(sepal_icon), 'the build does not have the Sepal icon');
		assert(existsSync(join(app, 'dist/robots.txt')), 'static/ was not copied into the build');
		// sv's page is in the build only if src/routes was read.
		assert(all('.js').includes('Welcome to SvelteKit'), 'routes were not built');

		if (host_built) {
			const shot = join(scratch, 'template.png');
			run('pnpm', ['exec', 'sepal', 'screenshot', shot], app);
			assert(existsSync(shot), 'the CLI did not render a screenshot');
			console.log(`template: rendered with the packaged ${platform()} host`);
		} else {
			console.log(`template: no built host for ${platform()}; skipped the render`);
		}

		// sv's add-ons, one project each. One that fails is reported, and the
		// next is tried: the run is for the list.
		const tried = (process.env.SEPAL_ADDONS ?? '').split(',').filter(Boolean);
		/** @type {string[]} */
		const failed = [];
		for (const name of tried) {
			const with_addon = join(scratch, `with-${name}`);
			try {
				execFileSync('node', [join(creator, 'node_modules/create-sepal/index.js'), '--add', name, with_addon], { cwd: scratch, env, stdio: 'pipe', encoding: 'utf8' });
				install(with_addon);
				for (const step of [['run', 'check'], ['run', 'build'], ...(host_built ? [['exec', 'sepal', 'screenshot', join(scratch, `with-${name}.png`)]] : [])]) {
					execFileSync('pnpm', step, { cwd: with_addon, env, stdio: 'pipe', encoding: 'utf8' });
				}
				assert(readFileSync(join(with_addon, 'vite.config.ts'), 'utf8').includes('sveltekit(withSepal('), 'withSepal() is not around SvelteKit’s options');
				if (process.env.SEPAL_KEEP) cpSync(join(scratch, `with-${name}.png`), join(process.env.SEPAL_KEEP, `with-${name}.png`));
				console.log(`template: add-on ${name}: checked, built${host_built ? ', rendered' : ''}`);
			} catch (error) {
				const failure = /** @type {any} */ (error);
				failed.push(name);
				console.log(`template: add-on ${name}: FAILED\n${[failure.message, failure.stdout, failure.stderr].filter(Boolean).join('\n').split('\n').slice(-25).join('\n')}`);
			}
		}
		assert(failed.length === 0, `add-ons that did not work: ${failed.join(', ')}`);
	}
	// Sepal's add-on, as `npx sv add sepal` gets it: sv unpacks sepal's
	// tarball inside its own node_modules and imports `sepal/sv` from
	// there, with nothing installed for it. npm and pnpm both put what sv
	// depends on next to sv, so one layout stands for both.
	{
		let sv = realpathSync(join(packages, 'sepal/node_modules/sv'));
		if (process.env.SEPAL_SV) {
			const other = join(scratch, 'other-sv');
			mkdirSync(other);
			writeFileSync(join(other, 'package.json'), '{ "private": true }\n');
			writeFileSync(join(other, 'pnpm-workspace.yaml'), 'packages: []\n');
			run('pnpm', ['add', `sv@${process.env.SEPAL_SV}`], other);
			sv = realpathSync(join(other, 'node_modules/sv'));
		}
		const layout = join(scratch, 'sv/node_modules');
		// Not what an earlier `sv add` left inside sv: the add-ons it loaded.
		for (const name of ['sv', '@sveltejs/sv-utils']) {
			cpSync(join(dirname(sv), name), join(layout, name), { recursive: true, dereference: true, filter: (from) => from !== join(sv, 'node_modules') });
		}
		const loaded = join(layout, 'sv/node_modules/sepal');
		mkdirSync(loaded, { recursive: true });
		run('tar', ['-xzf', tarballs.sepal, '-C', loaded, '--strip-components', '1'], scratch);
		console.log(`template: sv ${JSON.parse(readFileSync(join(layout, 'sv/package.json'), 'utf8')).version}`);
		// What `create-sepal` does: sv's own `create()` and `add()`, with the add-on handed to it.
		const apply = join(layout, 'sv/apply.mjs');
		writeFileSync(
			apply,
			`import { add, create } from 'sv';
const [cwd, fresh] = process.argv.slice(2);
if (fresh) create({ cwd, name: 'fresh', template: 'minimal', types: 'typescript' });
const { default: sepal } = await import('sepal/sv');
const { status } = await add({ addons: { sepal }, cwd, options: { sepal: { name: 'From sv' } }, packageManager: 'pnpm' });
if (status.sepal !== 'success') throw new Error(status.sepal.join('\\n'));
console.log(sepal.nextSteps({ packageManager: 'pnpm' }).join('\\n'));
`
		);

		/** A project's own files and their text. @param {string} dir */
		const snapshot = (dir) =>
			readdirSync(dir, { recursive: true })
				.map(String)
				.filter((file) => !/(^|[\\/])(node_modules|dist|\.svelte-kit)([\\/]|$)|^pnpm-(lock|workspace)\.yaml$/.test(file) && !existsSync(join(dir, file, '.')))
				.sort()
				.map((file) => `${file}\n${readFileSync(join(dir, file), 'utf8')}`)
				.join('\n');

		const fresh = join(scratch, 'fresh');
		mkdirSync(fresh);
		const existing = join(scratch, 'existing');
		cpSync(join(packages, 'sepal/test/sv-existing'), existing, { recursive: true });
		renameSync(join(existing, 'gitignore'), join(existing, '.gitignore'));

		for (const app of [fresh, existing]) {
			const said = run('node', [apply, app, ...(app === fresh ? ['create'] : [])], scratch);
			// A project on a newer SvelteKit than sepal's range is told why it was moved.
			// The README is the project's own: only `create-sepal` writes one.
			if (app === fresh) assert(!readFileSync(join(app, 'README.md'), 'utf8').includes('Sepal'), 'the add-on wrote the project’s README');
			if (app === existing) assert(/@sveltejs\/kit was \^3\.5\.0 and is now /.test(said), `the add-on did not say that it moved SvelteKit:\n${said}`);
			install(app);
			if (app === fresh) run('pnpm', ['run', 'check'], app);
			run('pnpm', ['run', 'build'], app);
			const manifest = JSON.parse(readFileSync(join(app, 'dist/app.json'), 'utf8'));
			assert(manifest.name === 'From sv', `the add-on's project is called ${manifest.name}`);
			assert(readFileSync(join(app, 'dist/index.html'), 'utf8').includes('__sveltekit'), 'the add-on’s project was not built with SvelteKit');
			const text = readdirSync(join(app, 'dist'), { recursive: true }).map(String).filter((file) => file.endsWith('.js')).map((file) => readFileSync(join(app, 'dist', file), 'utf8')).join('\n');
			assert(text.includes(app === fresh ? 'Welcome to SvelteKit' : 'Field notes'), 'the project’s page is not in the build');
			if (host_built) {
				const shot = join(scratch, 'addon.png');
				rmSync(shot, { force: true });
				run('pnpm', ['exec', 'sepal', 'screenshot', shot], app);
				assert(existsSync(shot), 'the CLI did not render the add-on’s project');
			}
			const first = snapshot(app);
			run('node', [apply, app], scratch);
			assert(snapshot(app) === first, `a second run of the add-on changed the ${app === fresh ? 'fresh' : 'existing'} project`);
			console.log(`template: the add-on on ${app === fresh ? 'what sv creates' : 'an existing project'}: built${host_built ? ' and rendered' : ''}`);
		}
	}

	// The plugin template, as someone outside this repository gets it: sepal
	// from crates.io by a caret, in the crate and in the package's peer range,
	// and the patched crates from the release's tag. Not built here: its
	// `cargo test` is a build of the host.
	{
		const plugin = join(scratch, 'my-plugin');
		const outside = { ...env };
		delete outside.SEPAL_CRATES;
		execFileSync('node', [join(create, 'package/index.js'), '--plugin', plugin], { cwd: scratch, env: outside, stdio: ['ignore', 'pipe', 'inherit'] });
		const { version } = JSON.parse(readFileSync(join(create, 'package/package.json'), 'utf8'));
		// The template's manifest has placeholders and is not TOML: under the
		// name Cargo.toml, cargo reports it in every app that takes the
		// patched crates from this repository.
		assert(!existsSync(join(create, 'package/plugin/Cargo.toml')), 'the plugin template has a Cargo.toml that cargo will read');
		const cargo = readFileSync(join(plugin, 'Cargo.toml'), 'utf8');
		assert(cargo.includes(`sepal = { version = "${version}", default-features = false }`), `the plugin does not name sepal by a caret:\n${cargo}`);
		assert(cargo.includes(`sepal = { version = "${version}", features = ["screenshot"] }`), 'the plugin’s tests do not name the same sepal');
		const tagged = cargo.match(/^[\w-]+ = \{ git = "https:\/\/github\.com\/etherCorps\/sepal", tag = "v([^"]+)" \}$/gm) ?? [];
		assert(tagged.length === 5 && tagged.every((line) => line.includes(`tag = "v${version}"`)), `the plugin's patch lines:\n${tagged.join('\n')}`);
		assert(!/__[A-Z]+__/.test(cargo), 'a placeholder is left in the plugin’s Cargo.toml');
		const pkg = JSON.parse(readFileSync(join(plugin, 'package.json'), 'utf8'));
		assert(pkg.peerDependencies.sepal === `^${version}`, `the plugin's peer range is ${pkg.peerDependencies.sepal}`);
		assert(readFileSync(join(plugin, 'README.md'), 'utf8').includes('fits one 0.x line'), 'the plugin’s README does not say what its range means');
	}
	console.log('template: ok');
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
