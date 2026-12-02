// An app's own host (vite/native.js): what `sepal native init` writes, the
// check that native/ is this release's and the update that fixes it, the
// message for a missing toolchain, and what a rebuild in dev watches. The
// build itself is cargo's: examples/native is built through the CLI by hand
// (HANDOVER, step 4), and crates/host/tests/native.rs runs its plugin.

import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
	PATCHED,
	REPOSITORY,
	VERSION,
	clean,
	compiler_dir,
	crate_name,
	init,
	init_files,
	prune,
	seed_lock,
	sign_dev_host,
	tag_problem,
	toolchain_problem,
	update_tag,
	watch_crates
} from '../vite/native.js';

const scratch = mkdtempSync(join(tmpdir(), 'sepal-native-'));
const sleep = (/** @type {number} */ ms) => new Promise((done) => setTimeout(done, ms));

try {
	// The crate's name: from the app's id, else its package's.
	assert.equal(crate_name('app.sepal.tracker', 'whatever'), 'app-sepal-tracker');
	assert.equal(crate_name(undefined, '@scope/My App'), 'my-app');
	assert.equal(crate_name(undefined, undefined), 'app');
	assert.equal(crate_name('1st.app', undefined), 'st-app', 'a crate name starts with a letter');

	// This release's: sepal from crates.io, pinned exactly, and the five
	// patched crates from its tag.
	const files = init_files({ name: 'app-x', version: '9.9.9', native: '/tmp/x/native' });
	const manifest = files['native/Cargo.toml'];
	const tag = `git = "${REPOSITORY}", tag = "v9.9.9"`;
	assert.ok(manifest.includes('sepal = { version = "=9.9.9", features = ["screenshot"] }'), manifest);
	for (const crate of PATCHED) assert.ok(manifest.includes(`${crate} = { ${tag} }`), crate);
	assert.ok(manifest.includes('name = "app-x"'));
	// Cargo reads profiles from the top manifest only: calyx's own are copied in.
	for (const line of ['[profile.dev]', '[profile.dev.package."*"]', 'opt-level = 2', '[profile.dist]', 'lto = "fat"', 'codegen-units = 1']) {
		assert.ok(manifest.includes(line), line);
	}
	assert.ok(files['native/src/main.rs'].includes('plugins::add(sepal::App::new())'));
	assert.ok(files['native/src/plugins.rs'].startsWith('// Written by `sepal add`'));

	// SEPAL_CRATES (this repository): by path, relative to native/.
	const by_path = init_files({ name: 'app-x', version: '9.9.9', native: '/repo/examples/a/native', crates: '/repo/crates' })['native/Cargo.toml'];
	assert.ok(by_path.includes('sepal = { path = "../../../crates/host", features = ["screenshot"] }'), by_path);
	assert.ok(by_path.includes('rquickjs-sys = { path = "../../../crates/rquickjs-sys" }'));
	assert.ok(!by_path.includes('git ='));

	// init writes the three files, and never over a native/ that exists.
	const app = join(scratch, 'app');
	mkdirSync(app);
	const saved = process.env.SEPAL_CRATES;
	delete process.env.SEPAL_CRATES;
	assert.deepEqual(init(app, 'app-y'), ['native/Cargo.toml', 'native/src/main.rs', 'native/src/plugins.rs']);
	if (saved !== undefined) process.env.SEPAL_CRATES = saved;
	assert.throws(() => init(app, 'app-y'), /native\/ exists already/);

	// The host's lock: the packed package carries a copy (this checkout has
	// none, so the init above wrote three files), and `native init` starts
	// the app on it.
	const lock = join(scratch, 'host.lock');
	writeFileSync(lock, '# the host\'s\n');
	const seeded = join(scratch, 'seeded');
	mkdirSync(seeded);
	assert.deepEqual(init(seeded, 'app-z', lock), ['native/Cargo.toml', 'native/src/main.rs', 'native/src/plugins.rs', 'native/Cargo.lock']);
	const seeded_lock = join(seeded, 'native/Cargo.lock');
	assert.equal(readFileSync(seeded_lock, 'utf8'), '# the host\'s\n');
	// `native update` puts the new release's over what cargo has made of it.
	writeFileSync(seeded_lock, '# resolved since\n');
	assert.equal(seed_lock(join(seeded, 'native'), lock), 'replaced');
	assert.equal(readFileSync(seeded_lock, 'utf8'), '# the host\'s\n');
	rmSync(seeded_lock);
	assert.equal(seed_lock(join(seeded, 'native'), lock), 'written');
	// A sepal without a lock to give leaves the app's alone.
	writeFileSync(seeded_lock, '# resolved since\n');
	assert.equal(seed_lock(join(seeded, 'native'), join(scratch, 'no.lock')), null);
	assert.equal(readFileSync(seeded_lock, 'utf8'), '# resolved since\n');

	// This release passes; another release's lines stop, naming the fix.
	const written = join(app, 'native/Cargo.toml');
	const fresh = readFileSync(written, 'utf8');
	assert.equal(tag_problem(written, VERSION), null);
	const old = fresh.replaceAll(`tag = "v${VERSION}"`, 'tag = "v0.0.1"').replace(`version = "=${VERSION}"`, 'version = "=0.0.1"');
	writeFileSync(written, old);
	const problem = tag_problem(written, VERSION) ?? '';
	assert.match(problem, /sepal v0\.0\.1, and this is/);
	assert.match(problem, /sepal native update/);
	// The update rewrites the six lines init wrote, and nothing else.
	assert.equal(update_tag(written, VERSION), 6);
	assert.equal(tag_problem(written, VERSION), null);
	assert.equal(readFileSync(written, 'utf8'), fresh);
	assert.equal(update_tag(written, VERSION), 0);
	// sepal's line alone at another release stops too: its patches would be this one's.
	writeFileSync(written, fresh.replace(`version = "=${VERSION}"`, 'version = "=0.0.2"'));
	assert.match(tag_problem(written, VERSION) ?? '', /sepal v0\.0\.2, and this is/);
	assert.equal(update_tag(written, VERSION), 1);
	// A native/ from 0.3.0-alpha.0 or before has sepal by tag as well. At
	// its own release it still builds; the update makes its sepal crates.io's,
	// which is the one a plugin from crates.io names, at any release.
	const by_tag = (/** @type {string} */ version) =>
		fresh
			.replace(`sepal = { version = "=${VERSION}"`, `sepal = { git = "${REPOSITORY}", tag = "v${version}"`)
			.replaceAll(`tag = "v${VERSION}"`, `tag = "v${version}"`);
	assert.notEqual(by_tag(VERSION), fresh);
	writeFileSync(written, by_tag(VERSION));
	assert.equal(tag_problem(written, VERSION), null);
	assert.equal(update_tag(written, VERSION), 1);
	assert.equal(readFileSync(written, 'utf8'), fresh);
	writeFileSync(written, by_tag('0.0.1'));
	assert.match(tag_problem(written, VERSION) ?? '', /sepal v0\.0\.1, and this is/);
	assert.equal(update_tag(written, VERSION), 6);
	assert.equal(readFileSync(written, 'utf8'), fresh);
	// A plugin's line is not sepal's.
	writeFileSync(written, fresh.replace('[patch.crates-io]', 'sepal-watch = { version = "=0.1.0" }\n\n[patch.crates-io]'));
	assert.equal(tag_problem(written, VERSION), null);
	assert.equal(update_tag(written, VERSION), 0);
	// Lines by path are nobody's release.
	writeFileSync(written, by_path);
	assert.equal(tag_problem(written, VERSION), null);

	// No Rust on this machine: what to install, in one message.
	const missing = toolchain_problem({ PATH: join(scratch, 'empty') }) ?? '';
	assert.match(missing, /needs what this machine is missing/);
	assert.match(missing, /Rust 1\.95 or later/);
	assert.match(missing, /sh\.rustup\.rs/);
	if (process.platform === 'linux') assert.match(missing, /libxkbcommon-dev/);
	if (process.platform === 'darwin') assert.match(missing, /xcode-select --install/);
	assert.match(missing, /without native\/ runs on the prebuilt calyx/);

	// A rebuild in dev: one call per burst of changes, none for target/.
	const crate = join(scratch, 'crate');
	mkdirSync(join(crate, 'src'), { recursive: true });
	mkdirSync(join(crate, 'target'), { recursive: true });
	/** @type {string[]} */
	const changes = [];
	const stop = watch_crates([crate], (file) => changes.push(file));
	// FSEvents may still report making the directories above: let it settle.
	await sleep(500);
	changes.length = 0;
	writeFileSync(join(crate, 'target/out.o'), 'object');
	await sleep(300);
	assert.deepEqual(changes, [], 'target/ does not count');
	writeFileSync(join(crate, 'src/main.rs'), 'fn main() {}');
	writeFileSync(join(crate, 'src/lib.rs'), '');
	await sleep(400);
	assert.equal(changes.length, 1, `one rebuild for a burst: ${changes}`);
	stop();

	// The shared build directory: one subdirectory per compiler.
	assert.equal(
		compiler_dir('rustc 1.95.0 (59807616e 2026-04-14)\nbinary: rustc\ncommit-hash: 59807616e1b1c3c7c5e2a0d8c3b8b0f6d8f9b2a1\nrelease: 1.95.0\n'),
		'rustc-1.95.0-59807616e'
	);
	assert.equal(compiler_dir(''), 'rustc-unknown-unknown');
	// Another compiler's, unused for 30 days, goes; a recent one, the one in
	// use and anything not ours stay.
	const base = join(scratch, 'cache');
	const day = 24 * 60 * 60 * 1000;
	for (const dir of ['rustc-1.90.0-aaaaaaaaa', 'rustc-1.94.0-bbbbbbbbb', 'rustc-1.95.0-ccccccccc', 'someone-else']) {
		mkdirSync(join(base, dir), { recursive: true });
		writeFileSync(join(base, dir, '.sepal-used'), '');
	}
	const old_time = new Date(Date.now() - 31 * day);
	for (const dir of ['rustc-1.90.0-aaaaaaaaa', 'rustc-1.95.0-ccccccccc', 'someone-else']) {
		utimesSync(join(base, dir, '.sepal-used'), old_time, old_time);
		utimesSync(join(base, dir), old_time, old_time);
	}
	assert.deepEqual(prune(base, 'rustc-1.95.0-ccccccccc'), ['rustc-1.90.0-aaaaaaaaa']);
	assert.ok(existsSync(join(base, 'rustc-1.94.0-bbbbbbbbb')), 'used 0 days ago');
	assert.ok(existsSync(join(base, 'rustc-1.95.0-ccccccccc')), 'in use');
	assert.ok(existsSync(join(base, 'someone-else')), 'not ours');
	// `sepal native clean`: all of it.
	assert.match(clean({ ...process.env, SEPAL_CARGO_DIR: base }), /cache/);
	assert.ok(!existsSync(base));

	// Dev's host is signed with the app's identity only when cargo has just
	// linked it (the linker's ad-hoc signature), so an unchanged host is not
	// touched; without an identity, or off macOS, never.
	if (process.platform === 'darwin') {
		/** @type {string[][]} */
		const ran = [];
		const codesign = (/** @type {string} */ shown, status = 0) =>
			/** @type {any} */ (
				(/** @type {string} */ _tool, /** @type {string[]} */ args) => {
					ran.push(args);
					return args[0] === '--display' ? { status: 0, stderr: shown } : { status, stderr: 'no identity found' };
				}
			);
		assert.equal(sign_dev_host('/x/notes', undefined, codesign('Signature=adhoc')), false);
		assert.equal(ran.length, 0, 'no identity: codesign is not run');
		assert.equal(sign_dev_host('/x/notes', 'Developer ID Application: Me', codesign('Signature=adhoc')), true);
		assert.deepEqual(ran[1], ['--force', '--sign', 'Developer ID Application: Me', '--identifier', 'notes', '/x/notes']);
		ran.length = 0;
		assert.equal(sign_dev_host('/x/notes', 'Developer ID Application: Me', codesign('Signature size=9050')), false);
		assert.equal(ran.length, 1, 'signed already: left alone');
		assert.equal(sign_dev_host('/x/notes', 'Nobody', codesign('Signature=adhoc', 1)), false, 'an identity that is not there is said, and dev goes on');
	}

	console.log('native: ok');
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
