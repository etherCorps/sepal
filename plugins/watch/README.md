# sepal-watch

File watching for [Sepal](https://github.com/etherCorps/sepal) apps: changes
on disk, as events to JavaScript, with no polling. A Sepal plugin: this Rust
crate, built into the app's own host, and the `sepal-watch` npm package its
JavaScript imports, released together at one version.

```sh
pnpm sepal add watch   # the package, the crate in native/, its line, its key
```

`sepal add watch` needs a sepal newer than 0.3.0-alpha.0: up to it, an
app's `native/` takes `sepal` from the repository's tag and this crate
takes it from crates.io, which are two crates to Cargo.

```ts
import { watch } from 'sepal-watch';

const stop = await watch('notes', { dir: 'documents', recursive: true }, ({ changes, rescan, error }) => {
	for (const { path, kind } of changes) console.log(kind, path); // 'create' | 'modify' | 'remove'
});
```

- **`permissions.watch`** in `sepal.config.ts` is scoped like `fs`: `true`,
  or a list of `data`, `documents`, `downloads`, `desktop`, `home` and
  absolute paths. A folder the user picked in a dialog may be watched outside
  that list, but the key has to be there.
- **Each path comes once a batch, as what it became.** A save is a `modify`,
  however the editor wrote it.
- **No polling:** FSEvents on macOS, inotify on Linux, and nothing on a
  timer. However many changes come while the app is busy, they cost one
  wake-up.

By hand, without `sepal add`:

```rust
sepal::App::new().plugin(sepal_watch::init()).run()
```

It fits one 0.x line of `sepal`: the crate's requirement and the package's
peer range are the same caret.

[Documentation](https://github.com/etherCorps/sepal#watching-files-sepal-watch).

MIT
