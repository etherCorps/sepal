// The packages are released together under one version, and the starter
// template is written against that version. The host crate carries it too,
// in Cargo.toml and in the tracked lockfiles that name it (its own, and
// examples/native's), so that `calyx --version` names the release a binary
// shipped in and no build here rewrites a lockfile. Fail if any of them
// have drifted.

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CRATE, LOCKED, LOCKS } from './release.js';

const packages = fileURLToPath(new URL('../packages', import.meta.url));
const versions = readdirSync(packages).map((directory) => {
	const { name, version } = JSON.parse(readFileSync(join(packages, directory, 'package.json'), 'utf8'));
	return { name, version };
});
const root = fileURLToPath(new URL('..', import.meta.url));
const crates = ['crates/host/Cargo.toml', ...LOCKS].map((name) => ({
	name,
	version: (name.endsWith('.lock') ? LOCKED : CRATE).exec(readFileSync(join(root, name), 'utf8'))?.[2] ?? '(no version found)'
}));
versions.push(...crates);

if (new Set(versions.map((entry) => entry.version)).size > 1) {
	console.error('Package versions differ; they must all be the same:');
	for (const { name, version } of versions) console.error(`  ${version}  ${name}`);
	process.exit(1);
}
console.log(`versions: ${versions.length - crates.length} packages and the host crate at ${versions[0].version}`);
