// The cargo config that `cargo package` and `cargo publish` need here:
//
//   node scripts/crate-config.js > /tmp/patches.toml
//   cargo package --manifest-path crates/host/Cargo.toml \
//     --config /tmp/patches.toml --target-dir /tmp/sepal-package
//
// Cargo leaves `[patch.crates-io]` out of the manifest it packages, so the
// verify build would compile the stock crates, and sepal's build script
// stops that. These are the same five lines, for this checkout, where the
// verify build can see them. Not a .cargo/config.toml in the repository: it
// would apply to every build here, and its paths are relative to a
// directory the verify build is not under. A target directory of its own,
// too: in the workspace's, the workspace's later builds ran the packaged
// copy's build script.

import { fileURLToPath } from 'node:url';
import { PATCHED } from '../packages/sepal/vite/native.js';

for (const crate of PATCHED) {
	// A JSON string is a TOML string.
	console.log(`[patch.crates-io.${crate}]\npath = ${JSON.stringify(fileURLToPath(new URL(`../crates/${crate}`, import.meta.url)))}\n`);
}
