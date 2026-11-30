// Write the licences of everything compiled into calyx to
// THIRD-PARTY-LICENSES.txt in this machine's platform package
// (packages/calyx-<platform>), which ships it next to the binary; `calyx
// --bundle` puts that file in every .app. The generator is the sepal
// package's (vite/licenses.js), which an app's own host build uses too.

import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { platform } from '../packages/host/index.js';
import { third_party_licenses } from '../packages/sepal/vite/licenses.js';

const root = fileURLToPath(new URL('..', import.meta.url));
const out = join(root, 'packages', `calyx-${platform()}`, 'THIRD-PARTY-LICENSES.txt');

// The features the shipped binary is built with (see build-host-package.js).
// All platforms at once: a superset is fine for a list of notices.
const { text, crates, texts } = third_party_licenses(join(root, 'crates/host/Cargo.toml'), ['screenshot']);
writeFileSync(out, text);
console.log(`third-party licences: ${crates} crates, ${texts} distinct texts, ${(Buffer.byteLength(text) / 1024).toFixed(0)} kB`);
