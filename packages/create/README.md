# create-sepal

Starts a [Sepal](https://github.com/etherCorps/sepal) project: a Svelte app that runs in a native
window, without a webview.

```sh
pnpm create sepal my-app
cd my-app
pnpm install
pnpm dev        # opens the app, reloads on save
pnpm bundle     # my-app.app
```

The project is the one [sv](https://svelte.dev/docs/cli/overview), Svelte's
CLI, creates (a SvelteKit app in TypeScript, pages as files in
`src/routes`), made a Sepal app by Sepal's add-on for sv. On a SvelteKit
project that exists, the same add-on does it:

```sh
npx sv add sepal
```

`pnpm create sepal --plugin my-plugin` starts a plugin instead: a Rust
crate and its npm package.

[Documentation](https://github.com/etherCorps/sepal#readme).

MIT
