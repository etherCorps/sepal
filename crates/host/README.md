# sepal

The host of [Sepal](https://github.com/etherCorps/sepal): Svelte apps in a
native window, drawn by Blitz, with no webview and no Node at run time. This
crate parses the app's page, runs its JavaScript in QuickJS and draws it.

It is on crates.io for one use: **an app's own host**, the Rust crate in an
app's `native/` folder, which is the host plus the app's commands and
plugins.

```rust
fn main() -> std::process::ExitCode {
    sepal::App::new()
        .command("hello", |_call: &sepal::Call, name: String| {
            Ok(format!("Hello, {name}!"))
        })
        .run()
}
```

```ts
import { invoke } from 'sepal/native';
await invoke('hello', 'world'); // 'Hello, world!'
```

## Use it through the `sepal` command

```sh
pnpm sepal native init     # writes native/: Cargo.toml, src/main.rs
pnpm dev                   # builds it with cargo, then opens the window
```

`sepal native init` writes the dependency, pinned to the release (`sepal =
{ version = "=<version>", features = ["screenshot"] }`), and the lines
below, and `sepal native update` moves them to a new release. The crate and
the `sepal` npm package are released together, at one version, and an app
uses the pair.

## It needs five patched crates

sepal builds against Sepal's own copies of `blitz-dom`,
`anyrender_vello_hybrid`, `vello_gpu`, `wgpu-hal` and `rquickjs-sys` (each
one's `PATCH.md` in the repository says what it changes). They are other
people's crates and cannot be on crates.io under those names, so the crate
that is built names them, from the same release's tag:

```toml
[patch.crates-io]
blitz-dom = { git = "https://github.com/etherCorps/sepal", tag = "v<version>" }
anyrender_vello_hybrid = { git = "https://github.com/etherCorps/sepal", tag = "v<version>" }
vello_gpu = { git = "https://github.com/etherCorps/sepal", tag = "v<version>" }
wgpu-hal = { git = "https://github.com/etherCorps/sepal", tag = "v<version>" }
rquickjs-sys = { git = "https://github.com/etherCorps/sepal", tag = "v<version>" }
```

A build without them stops in sepal's build script, which prints these
lines. Two things follow:

- **`cargo install sepal` does not work.** It has nowhere to take the lines
  from. The prebuilt host, calyx, ships through npm (`@ethercorps/calyx`),
  and the `sepal` command runs it.
- **docs.rs builds its pages against the stock crates.** It builds the
  crate alone and without the network; the build script lets it through
  (`DOCS_RS`), since rustdoc needs only the API. Nothing else builds that
  way.

## Documentation

The API is on [docs.rs](https://docs.rs/sepal). How an app gets a host of
its own, and how a plugin is written, is in the repository's README:
[Your own host: `native/`](https://github.com/etherCorps/sepal#your-own-host-native)
and [Plugins](https://github.com/etherCorps/sepal#plugins).

The API is `App`, `Plugin`, `Call`, `Setup`, `Events`, `Emitted` and
`Settings`. The crate's other modules are public for the host's own tests
and hidden from its documentation: anything not documented can change in
any release.

## A plugin

A plugin is a crate that depends on sepal without its window, and the npm
package its JavaScript imports:

```toml
[dependencies]
sepal = { version = "<version>", default-features = false }
```

`pnpm create sepal --plugin my-plugin` starts one, with a `cargo test` on
`App::invoke`.

MIT
