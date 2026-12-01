// The starter template, the way a user gets it: pack every package, run the
// packed `create-sepal`, install from the tarballs, type-check and build.
//
// When this platform's host binary has been built (`pnpm run build:host`), the
// app is also rendered through the CLI with no `SEPAL_HOST`: the whole
// path a user without Rust takes.
//
// Needs the npm registry, or a warm pnpm store, for the template's dependencies.
//
// SEPAL_KIT=<version or tag> builds the starter against another
// @sveltejs/kit than the one it pins (CI's `kit-latest` job: the newest).

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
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

	// Run the create script out of its tarball, so a file missing from the package shows up here.
	const create = join(scratch, 'create');
	mkdirSync(create);
	run('tar', ['-xzf', tarballs['create-sepal'], '-C', create], scratch);
	{
		const app = join(scratch, 'My App');
		run('node', [join(create, 'package/index.js'), app], scratch);
		assert(existsSync(join(app, '.gitignore')), '.gitignore was not restored');

		const pkg = JSON.parse(readFileSync(join(app, 'package.json'), 'utf8'));
		assert(pkg.name === 'my-app', `package name is ${pkg.name}`);
		assert('@sveltejs/kit' in pkg.devDependencies, 'the starter is not a SvelteKit app');
		assert(/^\^\d/.test(pkg.dependencies.sepal), 'sepal is not a versioned entry in dependencies');
		// SvelteKit 3 has no `$lib`: the starter declares `#lib` itself.
		assert(pkg.imports?.['#lib/*'] === './src/lib/*', 'the starter does not declare #lib');
		// svelte-check reads the tsconfig `svelte-kit sync` writes.
		assert(pkg.scripts.check.startsWith('svelte-kit sync && svelte-check'), `check does not sync first: ${pkg.scripts.check}`);
		assert(readFileSync(join(app, 'sepal.config.ts'), 'utf8').includes('name: "My App"'), 'app name not filled in');

		// What is tested is this checkout, not what is published: the overrides stand in for the registry. Its own
		// workspace file also keeps the project out of this repository's workspace.
		const overrides = Object.entries(tarballs)
			.filter(([name]) => name !== 'create-sepal')
			// `/` on Windows too: a backslash in a quoted YAML string starts an escape.
			.map(([name, tarball]) => `  "${name}": "file:${tarball.replaceAll('\\', '/')}"\n`);
		// Outside sepal's peer range on purpose: this is how a new SvelteKit gets tried.
		if (process.env.SEPAL_KIT) overrides.push(`  "@sveltejs/kit": "${process.env.SEPAL_KIT}"\n`);
		writeFileSync(join(app, 'pnpm-workspace.yaml'), `packages: []\noverrides:\n${overrides.join('')}`);
		run('pnpm', ['install', '--prefer-offline'], app);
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
		assert(manifest.name === 'My App' && manifest.id === 'com.example.my-app', 'manifest not written from the template');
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
		assert(existsSync(join(app, 'dist/logo.svg')), 'static/ was not copied into the build');
		// The template is file-routed: the About page only exists in the build if src/routes was read.
		assert(all('.js').includes('back home'), 'routes were not built');
		assert(all('.css').includes('.bg-indigo-600'), 'Tailwind classes are missing from the stylesheets');

		if (existsSync(join(packages, `calyx-${platform()}`, 'bin'))) {
			const shot = join(scratch, 'template.png');
			run('pnpm', ['exec', 'sepal', 'screenshot', shot], app);
			assert(existsSync(shot), 'the CLI did not render a screenshot');
			console.log(`template: rendered with the packaged ${platform()} host`);
		} else {
			console.log(`template: no built host for ${platform()}; skipped the render`);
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
