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

**A plugin fits one 0.x line of `sepal`.** `Cargo.toml` names sepal by a
caret (`"0.3.1"` is every 0.3 from 0.3.1 on, and no 0.4), and
`package.json`'s peer range is the same one. An app pins its sepal exactly
and a build holds one sepal, so the app's has to be in that range: each new
minor of sepal (0.3 to 0.4) needs a release of the plugin, with both ranges
moved to it. `sepal check` tells an app when its plugin and its sepal do
not fit.
