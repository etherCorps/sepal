# __NAME__

A Sepal plugin: a Rust crate that an app builds into its own host, and the
npm package its JavaScript imports. Both are in this folder and are released
together, at one version.

- `src/lib.rs`: the plugin, `init()`. Its commands are `__NAME__.<name>`, and
  run only when the app grants `permissions.__NAME__`.
- `index.js`, `index.d.ts`: the commands as functions, and the key for
  `sepal.config.ts`.
- `tests/plugin.rs`: `cargo test`. The first run compiles Blitz, Stylo and
  wgpu and takes several minutes.

An app adds it with `sepal add <this package's name>`: the package, its
crate in the app's `native/`, the `.plugin()` line, and the key.
