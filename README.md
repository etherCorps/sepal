<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/sepal-logo-white.svg">
    <img src="assets/brand/sepal-logo.svg" width="280" alt="Sepal">
  </picture>
</p>

# Sepal

**Native Svelte apps, drawn by Blitz.**

A sepal is the leaf that wraps a bud and holds up the flower. Sepal wraps your
Svelte app and holds it up natively. Formerly svelte-blitz.

Svelte apps in a native window, without a webview and without Node at runtime.

Svelte components are compiled with Svelte's custom renderer API. Instead of the
browser DOM they drive [Blitz](https://github.com/DioxusLabs/blitz), a Rust
HTML/CSS engine (Stylo for CSS, Taffy for layout, Parley for text, Vello for
painting). The JavaScript runs in an embedded QuickJS-ng. Styling is ordinary
CSS, so Tailwind works as it does on the web.

Sepal is an alpha (0.1.0-alpha.1). It runs on macOS; on Linux it builds and
passes its tests headless, but its window has not been tried yet, and Windows
is on hold. Today it has:

- **Svelte 5 and Tailwind v4 as on the web**, with pages as files in
  `src/routes`, run by SvelteKit's own router as a single-page app.
- **Component libraries written for the web**: shadcn-svelte's Switch,
  Checkbox, Tabs, Accordion, Dialog, Select and Tooltip work, mouse and
  keyboard, through an opt-in DOM layer.
- **Desktop APIs behind permissions**, off until the app lists them: `fetch`,
  files, dialogs, clipboard, opening links, the window.
- **Packaging and updates**: a macOS `.app` from one command, signed with your
  Developer ID (notarising is written but has not been run yet), and
  self-update from a signed feed.
- **No frame loop**: an idle app does no work and draws nothing, and a change
  repaints only the part of the window that changed.
- **No Rust needed to use it**: `pnpm create sepal` and a prebuilt host for
  macOS (arm64, x64) and Linux (x64, arm64).

The Tracker, an issue tracker built with SvelteKit, shadcn-svelte and
Tailwind (`examples/tracker`), in a Sepal window:

![The Tracker example in a Sepal window on macOS](docs/tracker.png)

<!-- CLIP: a short clip of the Tracker goes here. -->

## Numbers

The Tracker with 1,000 issues, on an Apple M4 Pro (macOS 27, window 1200×800
at 2×). Medians of three runs, with the range in brackets; how they were
measured, and the same app on Tauri 2 and gpuix-svelte, are in
[compare.md](compare/results/compare.md).

| | |
|---|---|
| Idle CPU, 1,000 issues | 4 ms of CPU time in 20 s (4–5), 0.02% of a core |
| Idle memory, 1,000 issues | 107 MB RAM (88–107), 43 MB GPU memory (28–43) |
| Memory after wheel-scrolling the whole list, 1,000 issues | 305 MB RAM (305–306), 220 MB GPU memory (220–221) |

## Run it

Requires Node 22+, a recent stable Rust (built here with 1.97) and, on Linux, the usual windowing libraries
(`libxkbcommon`, X11 or Wayland dev packages, a Vulkan driver).

```sh
pnpm install
pnpm test              # type checks, JS renderer test, then the headless end-to-end tests
pnpm run check         # type checks only (tsc for the package, svelte-check for the examples)
pnpm run screenshot    # render examples/counter to screenshot.png on the CPU
pnpm start             # open the example in a window
pnpm dev               # the same, reloading on every save
```

## Start a project

```sh
pnpm create sepal my-app   # a SvelteKit app in TypeScript: file-based routes, manifest, static/
cd my-app
pnpm install
pnpm dev                   # opens the app, reloads on save
pnpm start                 # build once and open it
pnpm bundle                # my-app.app
pnpm check                 # svelte-check
```

The starter is a SvelteKit app: pages are files in `src/routes`, and
SvelteKit's router runs them as a single-page app. See "Routing".

### sv, and its add-ons

The project is the one [sv](https://svelte.dev/docs/cli/overview), Svelte's
CLI, creates (its minimal template, in TypeScript), made a Sepal app by
Sepal's add-on for sv. A SvelteKit 3 project you already have becomes one
the same way:

```sh
npx sv add sepal                             # in the project
pnpm create sepal my-app --add tailwindcss   # a new one, with sv's add-ons
pnpm sepal add mdsvex                        # later: sv's add-ons, and Sepal's plugins
```

- **What the add-on changes:**
  - the options `sveltekit()` is given go through `withSepal()`, the
    adapter's import points at `sepal/adapter`, and `sepal()` follows;
  - `sepal` is added, with `sepal.config.ts` (one permission in it,
    `open: true`, so that links out of the app open), `export const ssr =
    false` in the root layout file, and `dist` and `bundle` in `.gitignore`;
  - `dev`, `build`, `start` and `bundle` are Sepal's scripts.
- **What it says after:** anything of the project's own it replaced, with
  the reason. That is a `dev` script, an adapter's options, and a
  SvelteKit or Svelte range that lets in versions sepal is not tested
  with, which becomes one inside sepal's peer range.
- **What it refuses, leaving the project as it was:** SvelteKit 2, options
  in a `svelte.config.js`, and options that are not an object written
  inside `sveltekit( … )`.
- **sv's official add-ons that work in an app:** tailwindcss, mdsvex,
  enhanced-img, prettier, eslint, vitest (its unit tests; its component
  tests need a browser) and ai-tools. Not yet: playwright and storybook
  (they need a browser), better-auth and drizzle (server code), paraglide
  (it needs `Intl`), sveltekit-adapter (an app's is `sepal/adapter`).
  `sepal add` and `create sepal --add` refuse those, and say when one has
  not been tried (devtools, experimental).
- **Add them with `sepal add`, not `npx sv add`.** sv's add-ons that edit
  SvelteKit's options (experimental, and others' may) replace what
  `sveltekit()` is given when it is not a plain object, which takes
  `withSepal()` and your options inside it out of `vite.config.ts`. `sepal
  add` takes `withSepal()` off for sv and puts it back after. If it is
  gone, the build stops and says so.
- **Which sv:** `create sepal` and `sepal add` use one exact version, the
  one sepal is tested with (1.9.0). `npx sv add sepal` runs on the sv you
  have.

The packages are on npm as `0.1.0-alpha.1`, an alpha: expect rough edges and
changes between versions. Prebuilt hosts exist for macOS (arm64, x64) and
Linux (x64, arm64, glibc 2.35 or newer); on anything else, build the host
from `crates/host` and point `SEPAL_HOST` at it.

## Names

Anything you type is plain and starts with `sepal`: the package, its imports,
the command, `sepal.config.ts`, the `SEPAL_*` variables. The parts have plant
names, used in these docs:

| Word | What it is |
|---|---|
| bud | an app |
| calyx | the host: the native program that opens the window and runs the bud, prebuilt (`@ethercorps/calyx`) or built per app |
| seed | a starter template (`pnpm create sepal`) |
| bloom | the packaged app that `sepal bundle` (`--bundle`) produces |
| stem | the JS backend thread (planned) |
| graft | a native plugin (planned); in code it stays `Plugin` and `.plugin()` |

Permissions, sidecars, adapters and Vite plugins keep their usual names.

## Packages

| Package | What it is | Directory |
|---|---|---|
| `sepal` | The runtime (`mount`, the renderer, the op protocol, the desktop APIs), the Vite preset and SvelteKit's options (`sepal()` and `withSepal()` from `sepal/vite`), the SvelteKit adapter (`sepal/adapter`), and the `sepal` command. The runtime has no Node code. | `packages/sepal` |
| `create-sepal` | The seeds: the starter templates. | `packages/create` |
| `@ethercorps/calyx` | Calyx, the host: the lookup that finds this machine's binary. | `packages/host` |
| `@ethercorps/calyx-<platform>` | The binary for one platform; only the matching one installs. | `packages/calyx-<platform>` |

They are released together under one version (`pnpm run check` fails if they
drift). An app depends on `sepal`; calyx comes with it.

```
sepal run [dist]
sepal bundle [dist] [out-dir] [--sign <identity>] [--notarize <keychain-profile>]
sepal screenshot <out.png> [dist] [WIDTHxHEIGHT]
```

### Where calyx, the host binary, comes from

Each platform's binary is a package of its own, so nobody who installs from
npm needs Rust, and nobody downloads the other platforms' binaries.
`@ethercorps/calyx` lists them as optional dependencies; each sets `os` and
`cpu` (and `libc` on Linux), so the package manager installs only the one
that fits. The Vite preset (to compile the app's modules after each build,
and for the dev window) and the CLI ask `@ethercorps/calyx` for the path;
`SEPAL_HOST` overrides it with a host you built yourself.

| Package | Binary | Download |
|---|---|---|
| `@ethercorps/calyx-darwin-arm64` | 25.4 MB | 11.3 MB |
| `@ethercorps/calyx-darwin-x64` | 26.3 MB | 12.0 MB |
| `@ethercorps/calyx-linux-arm64-gnu` | 29.3 MB | 13.1 MB |
| `@ethercorps/calyx-linux-x64-gnu` (glibc 2.35 and newer) | 32.3 MB | 13.9 MB |

Windows is not built yet. The release workflow
(`.github/workflows/release.yml`) builds each on its own runner;
`pnpm run build:host` builds the one for this machine into
`packages/calyx-<platform>/bin/calyx`.

The versions are pinned exactly, from `sepal` down to the binary, and
`sepal run` refuses a binary whose version is not `sepal`'s. If the
platform package is missing, the error names it: usually optional
dependencies were turned off, or `node_modules` was copied from another OS
or CPU.

Each platform package also carries `THIRD-PARTY-LICENSES.txt`: the licences
of the Rust crates and of QuickJS, which are compiled into the binary
(`packages/sepal/vite/licenses.js` collects them from the crates themselves).
`sepal bundle` puts the same file in every `.app`, in
`Contents/SharedSupport/`.

## Dev: reload on save

`vite build --watch` is the dev command (`pnpm dev` in this repository builds
the host first and points `SEPAL_HOST` at it). The preset starts the
host after the first build and tells it to reload after each later one. The window stays open and keeps its size,
position and page scroll; the app itself starts over, so component state is
lost. This is a live reload, not Svelte HMR.

- A build error leaves the last good build on screen; so does a bundle that
  throws while it loads. Fix and save again.
- Closing the window ends Vite. Stopping Vite closes the window.
- Changes to `app.json` (title, size, icon) need a restart.
- On macOS the host runs out of a throwaway bundle in
  `node_modules/.sepal/`, so the Dock and the app switcher show the
  app's name and icon in dev too. This needs `app.name` in the manifest.
- There is no file watcher and no polling in the host: Vite writes one line to
  the host's stdin per rebuild. `calyx --watch dist` run by hand
  reloads when you press Enter.


## App config

An app describes itself in `sepal.config.ts`, next to `vite.config.ts`:

```ts
import { defineConfig } from 'sepal/vite';

export default defineConfig({
	app: {
		name: 'Counter',
		id: 'com.example.counter',
		// icon: static/icon.png when it exists (PNG, square, 1024×1024 recommended); the Sepal icon otherwise
		window: { title: 'Svelte on Blitz', width: 800, height: 600 }
		// window.minWidth, window.minHeight: how small the window can be made
		// version: defaults to the one in package.json
		// updater: see "Updates"
	},
	permissions: {
		// what the app may do outside its window; see "Desktop APIs"
	}
	// dom: true, for component libraries written for the web; see "Component libraries"
});
```

That leaves `vite.config.ts` as a list of plugins:

```ts
export default defineConfig({
	plugins: [tailwindcss(), sepal()]
});
```

The file can also be `.js` or `.mjs`, and can export a function, which gets
Vite's `{ mode, command }`. Anything passed to `sepal({ … })` directly
overrides the file, key by key. In watch mode, edits to `app` and
`permissions` are picked up on the next build; a change to `dom` needs
Vite restarted.

The icon is a static file: put it in `static/` and it is copied with the
rest. `app.icon` names another file there if it is not called `icon.png`.
An app with neither gets the Sepal icon, written into the build as
`icon.png`; the starter relies on that until you add your own.

The build writes `dist/app.json`. Point
the host at the directory and it picks it up: `calyx dist`. Every field is
optional.

| Platform | Where the icon shows |
|---|---|
| macOS | Dock, set at runtime through AppKit. Leave a transparent margin around the artwork (an 824px tile on the 1024px canvas) or it looks larger than its neighbours. |
| Windows, X11 | Window icon through winit. Not run yet. |
| Wayland | Nothing at runtime: compositors take the icon from a `.desktop` file. Not done yet. |

A missing or undecodable icon stops the app with an error naming the file.

On macOS `name` also becomes the process name, which is what the menu bar
items ("Quit Counter") use. The Dock label, the app switcher and Activity
Monitor come from the app bundle a process runs from, so `sepal run` and dev
run an app with a `name` out of a throwaway bundle in `node_modules/.sepal`.
Started by hand (`calyx dist`), or without a `name`, it shows as `calyx`.

## The app folder

A build is a web build. `vite build` writes `dist/`:

```
dist/
  index.html      the page the app starts from
  assets/         its ES module chunks, stylesheet and fonts (_app/ in a SvelteKit app,
                  which has a stylesheet per route and _app/version.json)
  …               the files from static/, as they are
  app.json        what the host needs: name, window, permissions, updater
  icon.png        the icon, when the app has one, or the Sepal icon
  **/*.js.qbc     each module compiled to bytecode, next to it (below)
```

The host loads it as a browser loads a site, from `http://app.localhost/`,
an address that only names the folder: it parses `index.html`, runs its
scripts, and loads modules, stylesheets, fonts and images from the folder.
Nothing on the page comes from the network. A path that leaves the folder,
through `..` or a symlink, is refused.

After the build, calyx compiles every module of the folder to QuickJS
bytecode (`calyx --compile dist`; the adapter and `sepal()` run it): `x.js`
gets `x.js.qbc` next to it, and the host loads that instead of parsing and
compiling the module, which takes about 20 ms off the Tracker's start-up.
The bytecode has no source text, and keeps file, line and column for error
stacks. It is used only when its header says this host wrote it, for this
module, on this platform, from a `.js` of the size the file has now (in dev,
of the same contents); otherwise the host loads the JavaScript and says why.
It is read only from the app folder, as modules are. The `.js` files ship
too, and V8 hosts load only those. A machine without a calyx builds the
app all the same, without bytecode, and says so.

What the host does with what a page holds:

| In the page | |
|---|---|
| `<script type="module">`, with `src` or inline | runs after the page is parsed, in document order; its imports and `import()` load from the app folder |
| an inline classic `<script>` | runs before the modules, in document order; one that throws does not stop the next. `document.currentScript` is its element |
| `<link rel="stylesheet">`, `<style>` | applied as the page is parsed; one the app adds later gets a `load` or `error` event |
| `<link rel="modulepreload">` | allowed; the module loads when it is imported |
| `<title>` | the window's title, unless `app.window.title` sets one; `document.title` changes it later, with no permission needed |
| `<meta>`, `<link rel="icon">` | kept in the page, and otherwise ignored: the icon is `app.json`'s |
| `@font-face`, `<img>`, `url()` in CSS | from the app folder, or `data:` URLs |
| a script, stylesheet, `modulepreload` or font from `http(s)://` | **stops the build**; the host refuses it too |
| `<script src>` without `type="module"`, import maps, `on*` attributes, `<iframe>`, `document.write()` | not run, or not supported; the build warns |

## Bundle a macOS app

The bundle is the bloom: the bud and its calyx, packed as one `.app`.

```sh
pnpm run bundle        # examples/counter/bundle/Counter.app
calyx --bundle dist [out-dir]
```

```
Counter.app/Contents/
  Info.plist           name, id, version, icon
  MacOS/Counter        the host binary that did the bundling
  Resources/           everything from dist/, plus AppIcon.icns; its modules'
                       bytecode compiled again by that host, so the two fit
```

The manifest needs a `name`. `id` (default `app.sepal.<name>`) and
`version` (default `0.1.0`) should be set for anything you ship. The icon must
be square; the `.icns` is generated from it at every size up to its own.
Double-clicking the app runs the host with no arguments, and it loads the app
from `Resources`.

- Without `--sign` the bundle is ad-hoc signed, which is enough to run it on
  the Mac that built it.
- It replaces a previous bundle of the same name, and refuses to touch an
  `.app` it did not build.
- Use a release build of the host (`pnpm run bundle` does). The binary is about
  25 MB today.
- macOS only. There is no Windows or Linux packaging yet.

### Signing for other Macs

A downloaded app only opens without warnings if it is signed with a Developer
ID certificate and notarised by Apple.

```sh
# once: store an app-specific password in the keychain under a profile name
xcrun notarytool store-credentials my-profile --apple-id you@example.com --team-id TEAMID

sepal bundle dist --sign "Developer ID Application: Your Name (TEAMID)" --notarize my-profile
```

`--sign` signs with the hardened runtime and a secure timestamp; the host
needs no entitlements. `--notarize` zips the app, submits it with `notarytool`,
waits for the result and staples the ticket to the bundle. `--sign` alone has
been run here with a real Developer ID and the result launches; Gatekeeper
then reports "Unnotarized Developer ID" until it is notarised. **`--notarize`
has not been run**: it uploads to Apple and needs your credentials.

## Routing

Pages are files in `src/routes`, with SvelteKit's conventions, and SvelteKit's
own client router runs them: links, `goto`, parameters, `load`, layouts,
error pages, `$app/state`, `$app/navigation` and the back button. The app is
a SvelteKit single-page app; the starter is one, and so are
`examples/tracker`, `examples/sveltekit` and `examples/quakes`.

In `vite.config.ts`, SvelteKit's own plugin gets its options through
`withSepal()`, with Sepal's adapter, and `sepal()` comes after it:

```ts
import { sveltekit } from '@sveltejs/kit/vite';
import adapter from 'sepal/adapter';
import { sepal, withSepal } from 'sepal/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [sveltekit(withSepal({ adapter: adapter() })), sepal()]
});
```

`withSepal()` keeps the app's own options (anything SvelteKit or
vite-plugin-svelte takes) and adds what every app needs: components
compiled for the Sepal renderer (`compilerOptions.experimental.customRenderer`),
no version polling (`version.pollInterval: 0`), and Sepal's rewrites of
`bind:` and `<svelte:head>` after the app's own preprocessors. It throws on
an adapter other than `sepal/adapter`, another renderer, or a
`pollInterval` above 0. An app that sets these options by hand adds the
rewrites with `sepalPreprocess()` from `sepal/vite`, last in `preprocess`;
`sepal()` stops the build, naming `withSepal()`, when any of the three is
missing. `adapter({ out })` writes somewhere other than `dist/`.

and the root layout turns server rendering off, since there is no server:

```ts
// src/routes/+layout.ts
export const ssr = false;
```

Everything else is as for any Sepal app: settings in `sepal.config.ts`,
the icon and other files in `static/`, `vite build` writes `dist/`,
`vite build --watch` opens the app and reloads it on every save, and
`sepal run` and `bundle` work on the result. Needs `@sveltejs/kit` 3.4 or 3.5 in
the project (sepal's peer range is `>=3.4 <3.6`), and SvelteKit's
`src/app.html`. Run
`svelte-kit sync` before `svelte-check` (the starter's `check` does), since
the project's `tsconfig.json` extends the one it writes.

```ts
// src/routes/items/[id]/+page.ts
import { error } from '@sveltejs/kit';
import { items } from '#lib/items.ts';

export function load({ params }) {
	const item = items.find((item) => item.id === params.id);
	if (!item) error(404, `No item ${params.id}`);
	return { item };
}
```

What is different from SvelteKit on the web:

- **No server.** The app is a single-page app, always. `+page.server.*`,
  `+layout.server.*`, `+server.*`, `hooks.server.*` and remote functions
  (`*.remote.*`) stop the build: they would need the app's backend thread,
  which Sepal does not have yet. Form actions and prerendering do not exist
  here. A `load` in `+page.ts` runs in the app.
- **Unknown addresses need a route.** SvelteKit answers an address no route
  takes with a page load from the server; an app has neither, so `goto`
  rejects and a link does nothing. A catch-all route that throws a 404
  shows your error page instead (`src/routes/[...path]/+page.ts` in the
  Tracker).
- **`#lib`, not `$lib`.** SvelteKit 3 has no `$lib`: declare `#lib` in
  package.json's `imports` (the starter does) and import with the file's
  extension: `'#lib/format.ts'`.
- **The address is made up.** The app starts at `http://app.localhost/`, and
  nothing is ever fetched from there. Static files are addressed from the
  root as usual (`<img src="/logo.svg">`).
- **The DOM layer is always there.** `sepal()` loads it, so `dom: true` is
  not needed.
- **`<svelte:head>`** is rewritten: its `<title>` sets `document.title`, which
  is the window's title. Anything else in it is dropped with a warning.
- **SvelteKit's own output.** The adapter writes what SvelteKit builds for a
  single-page app: `index.html`, the chunks of its default split build, the
  stylesheets and the static files, and `app.json`. A route's code is read
  from the app folder when it is first opened.
- **No version polling.** SvelteKit checks for a new version every hour by
  default; `withSepal()` turns that off, as it would wake an idle app.
  Updates come through `sepal/updater`.
- **A link waits a frame.** SvelteKit lets the page repaint before it follows
  a link (a `requestAnimationFrame`, then a `setTimeout(0)`): in Sepal, the
  next frame the host draws and the turn after it. At 75 Hz, opening an issue
  in the Tracker takes 19 ms to its mark (Tauri: 14 ms).
- **No scroll restoration**, and whatever else needs a part of the browser
  that the DOM layer does not have (see "Component libraries").

How it works, and what can break: `sepal()` edits three places in SvelteKit's
own client code as it is bundled (to load the DOM layer first, to mount
SvelteKit's root component with this renderer, and to drop the note that a
click on a link out of the app unloads the page, which it does not here),
and the host loads the page SvelteKit wrote, as a browser would. Those edits follow SvelteKit's source. If a SvelteKit release changes
those lines, the build stops and says so. Tested with 3.4 and 3.5.2, which is why
the peer range stops before 3.6; CI builds the starter against the newest
SvelteKit too (`kit-latest`, allowed to fail), and the range is raised by
hand once that passes.

### Links out of the app

A click on a link to another origin (`<a href="https://svelte.dev/docs">`)
or to a mail address opens it in the default browser or mail app, and the
page stays as it is. It needs `permissions.open`, which `pnpm create sepal`
and `npx sv add sepal` write into `sepal.config.ts`; an app without it
opens nothing, and says so in the terminal once per address (under `dev`
and `start` alike):

```
[js warn] sepal: a click on the link to https://svelte.dev/docs/kit did nothing: opening things in other apps is not allowed: add it to `permissions.open` in sepal.config
```

- Enter on a link that has the focus and a click with a key held (Cmd,
  Ctrl, Shift) do the same: there is no tab or second window to open a
  link in. `target="_blank"` changes nothing either. The middle button
  does nothing.
- A click that a listener cancelled (`preventDefault()`) opens nothing.
- Links inside the app are SvelteKit's. One with `target="_blank"` does
  nothing, and says so.
- `tel:`, `file:` and any other scheme are refused, as `open()` refuses
  them. A `download` link and a `javascript:` one do nothing.
- SvelteKit's `beforeNavigate` callbacks are asked about a link out, as
  in a browser (`willUnload` is true), and one that cancels keeps the
  link from opening.

### Apps without routes

An app with one screen, or a router of its own, uses `sepal()` from
`sepal/vite` alone and starts from `index.html`, whose module script
(`src/main.ts`) mounts the app (`examples/counter`, `examples/shadcn`).
`sepal()` stops the build if it finds `src/routes` without SvelteKit, and
shows the setup above.

## Component libraries: shadcn-svelte

Tested with shadcn-svelte 1.8 (its CLI, the `vega` preset, 16 components).

**The styling system works completely**: the Tailwind v4 theme, its `oklch()`
variables, variants (`tailwind-variants`), Lucide icons and the Inter font all
render as on the web.

| Works | Works with `dom: true` | Does not work yet |
|---|---|---|
| Button, Badge, Card, Alert, Skeleton, Separator, Progress, Label, Input (displaying a value) | Switch, Checkbox, Tabs, Accordion, Dialog, Select, Tooltip, with mouse and keyboard, opening and closing animated | Other Bits UI components: not tried |

The first column is markup and classes. Everything else is built on Bits UI,
which is written for a browser: it reads `window` and `document`, listens on
them, creates elements, moves focus and measures boxes.

### `dom: true`

```ts
// sepal.config.ts
export default defineConfig({ dom: true });
```

This builds the app as a browser bundle (the `browser` export condition) and
loads `sepal/dom` before anything else. That module puts a
small DOM on top of the renderer's own tree: `window`, `document`, selectors
(`querySelector`, `matches`, `closest`), attributes, `classList`, `style`,
`dataset`, tree edits, `Event` and its subclasses, `EventTarget`,
`AbortController`, listeners on `document` and `window`, focus tracking. Every
write goes through the same op buffer as Svelte's, so nothing about how the
host works changes. It is opt-in: an app that does not ask for it gets none of
it, and the rule that the bundle runs on ECMAScript built-ins alone still
holds for the layer itself.

### Measuring the page

Layout happens in the host. A measurement reaches JavaScript in two ways.

**Asked.** `getBoundingClientRect()`, `offsetWidth` and the like call
`__sb_host.measure(id)`, which is a forced layout, as in a browser: the host
applies what the app has written so far, lays the page out and returns the
node's box. Code that changes the page and measures it on the next line
depends on that. An Accordion slides open because Bits UI turns its animation
off, measures the content's full height, and turns it back on, all in one go.
This is the one place where JavaScript reads from the host.

**Told.** The first time a node is measured it is also marked with one op,
`MEASURE`. After each layout the host sends the app the window's size and the
box of every marked node that moved or changed size. `ResizeObserver` and the
`resize` event run on that, at the end of the turn, before the frame is
drawn, and again while the app keeps changing the page in answer (up to 8
times). That is how a Select's list is under its trigger in the first frame
it is visible in.

Inside an event handler the host cannot lay out, because Blitz is in the
middle of the document. A measurement made there is answered from the last
report: correct unless the handler itself changed the page first.

Not there:

- Boxes do not include CSS transforms (a dialog centred with `translate`
  reports where it would be without it).
- `getComputedStyle()` returns an empty style. Floating UI copes: it treats
  everything as unclipped and positions against the window.
- `element.getAnimations()` returns one object for everything animating on
  the element, finished when the last animation or transition is. That is what
  Bits UI waits on before it removes something, so an Accordion slides shut
  and a Dialog fades out. It is not the Web Animations API: nothing can be
  paused, sped up or read. There are no `animationend` events.
- Reopening an Accordion within 0.2 s of closing it can measure a height that
  is part-way through the animation Blitz is still running on it.
- A popup does not follow its anchor while a box scrolls under it, as far as
  is known: Floating UI finds the boxes that scroll through
  `getComputedStyle()`. Not tried since `scroll` events exist.

A page that shows a `Skeleton` never goes idle: its pulse is an animation
that does not end, and Blitz redraws while one is running.

Some things had to be fixed underneath to get this far, and they apply to
any app:

- QuickJS answers `Object.getOwnPropertyDescriptor(proxy, key)` with a data
  descriptor even when the proxy's trap returned a getter and setter. Svelte
  asks that to find the setter of a bound prop that passes through
  `{...rest}` props, so `bind:` stopped at the first wrapper component.
  `shims.js` works around it.
- Blitz hit-tested a box in a line of text (a `<button>` that is not a flex
  or grid item) as if it were shifted by its container's padding. Fixed in
  the patched `blitz-dom`.
- Capture-phase listeners now run in the capture phase.
- An event that hits nothing the app made (the page around `<body>`, or a
  `<body>` with `pointer-events: none`) used to be dropped. With the DOM
  layer it goes to `document` with `<html>` as its target, as in a browser.

### Scrolling

Works with or without `dom: true`, so a list can render only the rows in
view. Blitz scrolls a box when the wheel, trackpad or scrollbar moves it; at
the end of that turn the host tells the app with a `scroll` event on the box
(it does not bubble, as in a browser), so Svelte's own `onscroll` works.
`scrollTop` and `scrollLeft` read where the host last said the box is.
Writing them, `scrollTo()`, `scrollBy()` and `scrollIntoView()` (`block` and
`inline`: `start`, `center`, `end`, `nearest`) are ops, done at the end of the
turn after the page is laid out, so a list can grow and scroll to its new end
in one go. The host clamps to what the box can scroll and reports where it
ended up with a `scroll` event, as a browser does for a script's scroll too. A
write reads back at once, clamped to the range last reported.

With `dom: true`, `clientWidth`, `clientHeight`, `scrollWidth` and
`scrollHeight` come with the forced layout (see "Measuring the page"), or,
inside an event handler, from the last `scroll` event.

Not there: the window's own scroll (`window.scrollY`, `window.scrollTo`), for
an app whose `<body>` is taller than the window; smooth scrolling
(`behavior: 'smooth'`, `scroll-behavior`) jumps; keyboard scrolling (Page
Down, arrows), which Blitz does not do. `scrollIntoView()` moves the boxes
around the node, not the window, and `scrollTop` after it reads the old
position until the end of the turn.

### Keyboard

Works, with or without `dom: true`: Tab and Shift+Tab move the focus, Enter
and Space press the focused button, link or checkbox, typing and the editing
keys change a text input (`bind:value` follows), and `keydown`/`keyup` reach
the app with `key`, `code` and the modifier flags. A focus ring styled with
`:focus-visible` shows for keyboard focus and not after a click.

With `dom: true`, `element.focus()` and `blur()` move the real focus, and
`document.activeElement` follows whoever moved it. That is what Bits UI needs:
a Select takes arrow keys, Enter and Escape, a Dialog moves the focus into
itself, keeps Tab inside, closes on Escape and gives the focus back.

Not there: IME, `:focus-within`, and a focus ring that knows whether a
`focus()` call followed a click (it always shows). Clipboard shortcuts in a
text field exist in Blitz but have not been tried.

### Forms

A `<form>` does what it does on the web, with or without `dom: true`:

```svelte
<form onsubmit={(event) => { event.preventDefault(); save(new FormData(event.currentTarget, event.submitter)); }}>
	<input name="title" />
	<button name="intent" value="save">Save</button>
</form>
```

- **`submit`** goes to the form, cancelable, with the button as
  `event.submitter`: from a click on a submit button (a `<button>` without
  a `type`, `<input type="submit">`), from one outside the form that names
  it with `form="id"`, and from Enter in a field. Enter presses the form's
  first submit button; a form without one is submitted when it has a
  single field. A disabled button submits nothing, and neither does a
  click whose listener called `preventDefault()`.
- **`new FormData(form, submitter)`** reads the form: text fields and
  textareas as typed, hidden fields, checkboxes and radio buttons when
  ticked (`on` without a `value`), the chosen options of a `<select>`
  (every one of a `multiple`), and the submitting button's own name and
  value. A control that is disabled or has no name sends nothing.
- **`reset`** comes from a reset button and from `reset()`. Unless a
  listener cancels it, a control with `defaultValue` or `defaultChecked`
  goes back to that, every other control the user changed goes back to
  what it held before, and `bind:value` follows.

With `dom: true`, and so in every SvelteKit app, a form also has
`requestSubmit(submitter)`, `submit()`, `reset()`, `elements`, `length`,
`method`, `action`, `enctype`, `target` and `noValidate`; a button has
`formAction`, `formMethod`, `formEnctype`, `formTarget` and
`formNoValidate`; a control has `form`, `name` and `type`; and every node
has `cloneNode()`. That is what SvelteKit reads. Its router takes a GET
form and navigates (`<form action="/search">` with a field `q` goes to
`/search?q=…`, and nothing is loaded), and `use:enhance` takes a POST
form. The request `use:enhance` then makes has nowhere to go: an app has
no server yet (see "Server code: the stem").

Not as in a browser:

- **A submit that no listener takes does nothing.** A browser would load
  the form's `action`; an app is not at an address that can be loaded.
  The first time for each form, a warning says so and names the form.
- **Nothing is validated**: `required`, `pattern`, `min`, `max`, `step`,
  `minlength`, `maxlength` and `type="email"` do not stop a submit, and
  there is no `checkValidity()`. A form whose controls have one of those
  attributes is warned about once when it is submitted, unless it has
  `novalidate` (or the button `formnovalidate`).
- **A reset undoes what the user did**, not what the app did. A control
  with `defaultValue` or `defaultChecked` goes back to that. Any other
  goes back to what it held before the user's first edit since the last
  reset, and one that nobody typed in or ticked is left as it is. Svelte
  writes a control's current state as its attribute here (`value={x}`,
  `checked={x}`), so `value` and `checked` cannot be the defaults they are
  in a browser. No `input` event is sent for a reset: `bind:value` is
  told directly, as Svelte tells its own bindings in a browser.
- **The host draws no list for a `<select>`.** `FormData` sends the option
  the app chose: the select's `value` as Svelte writes it, or the options
  marked `selected`. Use a component (Bits UI's Select) for one the user
  can open.
- **A file input sends an empty file.** In a window the host opens a file
  dialog for it and shows the name, but tells the page nothing. Use
  `open()` from `sepal/dialog` and `sepal/fs`.
- `fieldset[disabled]` does not disable what is inside it, an image button
  sends no coordinates, and there is no `formdata` event.

Out of the box none of it compiled, because every shadcn component has
`bind:this={ref}` on its root element and Svelte refuses that for custom
renderers. The preset rewrites element bindings before Svelte sees them
(`packages/sepal/vite/bindings.js`), which applies to any component library.

`examples/shadcn` is a page of the working components. `node probe.mjs` in
that directory compiles and runs each file in `src/probes` and reports
whether it loads; `cargo run --features screenshot --example drive` (in
`crates/host`) clicks through a built app and prints what happened.

## Icons and images

![The icon probe](docs/icons-probe.png)

Icons are ordinary Svelte: inline `<svg>`, or a component library. They take
their colour from `currentColor` and their size from props or classes, so
Tailwind works on them directly.

```svelte
<script lang="ts">
	import { Heart, Settings } from '@lucide/svelte';
</script>

<span class="text-rose-600"><Heart /></span>
<Settings class="size-8 text-slate-500" strokeWidth={1.5} />
<svg class="size-6 text-indigo-600" viewBox="0 0 24 24" fill="currentColor">…</svg>
```

Colours follow later changes too: switch a class on a parent and the icons
inside repaint.

Images load from two places and nowhere else:

```svelte
<script lang="ts">
	import logo from './logo.svg'; // Vite inlines it as a data: URL
</script>

<img src={logo} alt="" />
<img src="photo.png" alt="" />   <!-- a file in the app folder: put it in static/ -->
```

- `data:` URLs, which is what an `import` of an asset becomes.
- Files inside the app directory (`dist`, or `Resources` in a bundle).
  Everything in the project's `static/` directory is copied there by the
  build, as it is. A path that leaves the app directory, through `..` or a
  symlink, is refused.
- Resources never come from the network: `http(s):` URLs do not load. A URL
  that cannot be loaded is reported on stderr and the image stays empty.

CSS `url()` and `@font-face` go through the same loader but have not been
tried yet.

## Updates

A bundled app can update itself, in the way Tauri's updater works: it reads a
small feed, downloads the new version, checks its signature against a key
built into the app, replaces itself and restarts.

**1. Make a key pair, once.**

```sh
sepal signer generate ~/.keys/my-app.key
# prints the public key
```

The file is the private key. Keep it secret and backed up: updates signed
with any other key are refused by every copy of the app already installed.

**2. Tell the app where updates come from**, in `sepal.config.ts`.

```ts
export default defineConfig({
	app: {
		name: 'My App',
		version: '1.0.0',
		updater: {
			url: 'https://github.com/you/my-app/releases/latest/download/latest.json',
			pubkey: '…the public key…'
		}
	}
});
```

**3. Offer the update in the app.**

```svelte
<script lang="ts">
	import { check } from 'sepal/updater';

	async function update() {
		const found = await check();        // null when up to date
		if (!found) return;
		console.log(found.version, found.notes);
		await found.download();             // fetched and verified; nothing replaced yet
		await found.install();              // replaces the app and starts the new version
	}
</script>
```

**4. Release a new version.** Raise `version`, build, and bundle with the key:

```sh
vite build
sepal bundle --sign "Developer ID Application: …" --notarize my-profile \
  --update-key ~/.keys/my-app.key --update-notes "What changed"
```

Next to the `.app` this writes three files. Upload them to the place the feed
URL points at:

```
My App-1.1.0-darwin-arm64.app.tar.gz        the update
My App-1.1.0-darwin-arm64.app.tar.gz.sig    its signature
latest.json                                 the feed
```

In CI, `SEPAL_UPDATER_KEY` can hold the private key instead of
`--update-key`.

What it guarantees:

- An update is installed only if its signature matches the key in the running
  app. A changed archive, or one signed by someone else, is refused and the
  app stays as it is.
- The app never moves to the same or an older version.
- The feed and the archive are fetched over HTTPS only (plain HTTP is accepted
  for `127.0.0.1`, for local testing).
- Bundling refuses a signing key that does not match `updater.pubkey`.

What it does not do yet:

- **Installing is macOS only.** `check()` and `download()` work everywhere;
  `install()` replaces a `.app` bundle.
- **No download progress**, and no partial or delta updates: the whole app is
  downloaded.
- **`install()` rejects in dev** and whenever the app is not running from a
  bundle, or cannot write to where it is installed.
- **A feed for several platforms** is merged when builds of the same version
  write into the same directory; across CI machines you merge the
  `platforms` entries yourself.

`examples/updater` has the full flow with a small UI, and
`scripts/updater-e2e.sh` runs a real update on a Mac: an installed 0.1.0
finds 0.2.0 on a local server, replaces itself and relaunches.

The updater talks to the feed URL and the archive it names, and nothing else.

## Desktop APIs

An app reaches outside its window through the APIs below. All of them are
**off until `permissions` in `sepal.config.ts` allows them**, and the
host enforces that, not JavaScript. A refused call rejects with a message
naming the entry to add.

```ts
permissions: {
	http: ['https://api.example.com'],   // which servers fetch() may talk to
	fs: ['data', 'downloads'],           // which directories the file APIs may use
	dialog: true,
	clipboard: true,
	open: true,
	window: true,
	os: { env: ['EDITOR'] },              // the system's details, and these variables by name
	settings: true,                       // the app's settings store
	process: ['git'],                     // the programs the app may run
	secrets: true,                        // the OS's keychain, for the app's own secrets
	notifications: true                   // the system's notifications
}
```

| API | Import | Permission |
|---|---|---|
| `fetch(url, { method, headers, body })` | a global, nothing to import | `http` |
| `readTextFile`, `writeTextFile`, `readFile`, `writeFile`, `exists`, `mkdir`, `readDir`, `remove`, `dir` | `sepal/fs` | `fs` |
| `open`, `save`, `message`, `confirm` | `sepal/dialog` | `dialog` |
| `readText`, `writeText` | `sepal/clipboard` | `clipboard` |
| `open(linkOrPath)` | `sepal/shell` | `open` |
| `setTitle`, `minimize`, `maximize`, `unmaximize`, `isMaximized`, `setDecorations`, `startDragging`, `close` | `sepal/window` | `window` |
| `info()`: platform, arch, system name and version, locales, host name, dark mode | `sepal/os` | `os` |
| `env(name)`: an environment variable | `sepal/os` | its name in `os.env` |
| `navigator.language`, `navigator.languages`: the user's locales; `navigator.platform` (`MacIntel`, `Linux x86_64`, `Win32`) | a global, nothing to import | none |
| `get`, `set`, `remove`, `all`, `onChange`: the app's settings, any JSON value by key | `sepal/settings` | `settings` |
| `spawn`, `run`, `which`: run a program, take its output as it comes | `sepal/process` | the program in `process` |
| `getSecret`, `setSecret`, `deleteSecret`: tokens and passwords in the OS's keychain | `sepal/secrets` | `secrets` |
| `notify`, `onClick`, `permission`, `requestPermission`: the system's notifications | `sepal/notifications` | `notifications` |
| `quit()` | `sepal/app` | none |
| `invoke(name, args)`: a command written in Rust | `sepal/native` | none for the app's own; a plugin's, its key |
| `on(name, listener)`: events a command or plugin sends from Rust; returns `off()` | `sepal/native` | none for the app's own; a plugin's, its key |

```ts
import { writeTextFile, readTextFile } from 'sepal/fs';
import { open } from 'sepal/dialog';

// The app's own data directory; created on first write.
await writeTextFile('settings.json', JSON.stringify(settings), { dir: 'data' });

const response = await fetch('https://api.example.com/items');
const items = await response.json();

// A file the user picks may be read without being listed in permissions.fs.
const path = await open({ filters: [{ name: 'Text', extensions: ['txt', 'md'] }] });
if (path) console.log(await readTextFile(path));
```

How the permissions work:

- **`http`** entries are origins, optionally with a path prefix
  (`https://example.com/api/`) or a wildcard host (`https://*.example.com`).
  `true` allows any. Redirects are followed, and every hop is checked.
- **`fs`** entries are directory names (`data`, `documents`, `downloads`,
  `desktop`, `home`) or absolute paths; `true` allows any path. `..` and
  symlinks cannot lead out of an allowed directory. A path is absolute, or
  relative to a named directory given as `{ dir }`.
- **`open`** opens `http:`, `https:` and `mailto:` links, and files the app may
  read. Every other kind of link is refused. It is also what a click on a
  link out of the app needs (see "Links out of the app"), and the one
  permission a new project starts with.
- **`os`** is `true` for `info()`, or `{ env: [names] }` for `info()` and
  those environment variables. `true` opens none of them: they often hold
  tokens. The locale needs no key; it is `navigator.language`, as on the
  web, in the page and the server code alike (`en-US` when the system
  names none, as Linux's `LANG=C.UTF-8` does). `arch` is `arm64` or `x64`,
  the names the npm packages and the update feed use.
- **`settings`** is the app's own store: `settings.json` in its data
  directory, written whole (to a temporary file renamed over the old one)
  before `set` resolves, at most 1 MB. The page, the server code and the
  app's Rust share it (`call.settings()` and `setup.settings()` in a
  command or a plugin, with no key), and `onChange` hears what the others
  change, not its own runtime's, like the web's `storage` event. Read it
  through the API: the host keeps it in memory, so an edit to the file
  while the app runs is not seen, and is overwritten by the next change.
  For the same reason two running instances of one app (the dev build
  beside the installed one) overwrite each other's settings, until an app
  can be single-instance. `get` answers from memory; `set` is a flush to
  the disk, about 5 ms on a Mac: on a choice made, not on every key press.
- **`env()` answers from the app's own environment, which differs between
  dev and a bundle.** Run from a terminal, the app inherits the shell's
  variables; a bundle opened from Finder (or the Dock, or at login) gets
  launchd's, without anything exported in `~/.zshrc` or another shell
  profile. A variable set there is found in dev and `null` in the shipped
  app.
- **`process`** lists the programs `sepal/process` may run: names
  (`'git'`) and absolute paths (`'/usr/local/bin/ffmpeg'`), and a call has
  to name one as it is listed. `true` allows any. macOS and Linux.

  ```ts
  import { spawn, run, which } from 'sepal/process';

  const { code, stdout } = await run('git', ['rev-parse', 'HEAD']); // to its end, up to 1 MB of output

  const child = await spawn('git', ['log', '--oneline'], {
  	cwd: repo,
  	onOutput: ({ stdout, stderr }) => show(stdout) // text, as it comes, from the first byte
  });
  const { code, signal } = await child.exit;
  // child.write(text), child.close() (its input), child.kill() (SIGTERM; 'SIGKILL' to insist)

  if (!(await which('git'))) tell_the_user_to_install_git();
  ```

  - **No shell.** The program gets its arguments as they are: nothing
    reads `$HOME`, `*` or `;` in them.
  - **The list limits which programs start, not what they do.** A listed
    program does whatever its arguments ask, and some run others: `git`
    runs hooks, aliases and `core.sshCommand`, `npm run` runs scripts,
    `find -exec` runs anything. Check arguments that come from outside the
    app (a file's content, a URL). A list that names a shell or a script
    runner (`sh`, `bash`, `env`, `xargs`, `python`, `node`, `bun`, `deno`,
    `npx`, …) allows
    everything, as `true` does: the build, `sepal check` and dev warn.
  - **Where a name is found.** A bundle opened from Finder gets
    `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, not the one your shell profile
    sets, so a name is looked for in the app's `PATH` and then in the
    usual install folders: `/etc/paths` and `/etc/paths.d` (macOS),
    Homebrew's and MacPorts', `/usr/local/bin`, `/snap/bin`, then
    `~/.local/bin`, `~/.cargo/bin`, and the shim folders of Volta, mise,
    asdf, Bun, Deno, pnpm, Nix and Linuxbrew. No shell is run to find
    them. The child gets the same folders as its `PATH`, so a listed `npm`
    finds `node`. When a listed program is not found, the call rejects
    and names every folder it looked in; `which(name)` answers the file
    that would run, or `null`, without running it.
  - **nvm is not covered.** Its folders are one per Node version, and
    which is current is the shell's to say. List the absolute path
    (`~/.nvm/versions/node/v22.11.0/bin/node` written out in full), or use
    a version manager that has a shim folder.
  - **Dev warns** at launch about each listed name the bundle would not
    run as dev does: one only your shell's `PATH` has, or one the bundle
    finds as another file (Homebrew's `git` in dev, `/usr/bin/git` in the
    bundle).
  - **Apple's stand-ins.** On macOS `/usr/bin/git`, `python3`, `make`,
    `clang` and some seventy more are one file under many names, which
    runs the real tool from Xcode or the Command Line Tools. On a Mac with
    neither, the file is there but only asks to install them. The host
    tells that without running anything (the file is the same one as
    `/usr/bin/git`, and there is no developer folder: none where
    `xcode-select` points, no Xcode, no Command Line Tools) and passes it
    over: `which('git')` is `null` there, or Homebrew's, and the not-found
    message says the tools are missing and that `xcode-select --install`
    installs them.
  - **Pass `cwd`.** A bundle opened from Finder runs in `/`, dev in the
    project's folder: a program that reads or writes relative paths needs
    its folder given.
  - **Output is text, taken, not pushed.** It is read as UTF-8; a program
    that writes binary data to its output (an image, an archive) comes
    out damaged: have it write to a file and read that. The host keeps up
    to 256 KB of each of the child's streams; past that the child waits,
    as it would on a terminal nobody reads. `onOutput` given to `spawn()`
    hears everything; `child.onOutput()` adds a listener later, for what
    comes from then on. `exit` settles after the last output.
  - **A child belongs to the runtime that started it**, the page or the
    server code, each its own: in an app that stays in the background,
    the window closing ends the page's programs and not the server
    code's. When its runtime goes (a dev reload, the window closing, the
    app quitting) the child is killed, with everything it started: each
    child leads a process group, and the group gets the signal, from
    `kill()` too. A program that leaves its group (a daemon) is not
    reached. A program that should outlive the app is not this API's.
- **`secrets`** is the OS's keychain, for tokens and passwords: strings of
  up to 64 KB, by key. The host keeps them under the app's id and gives a
  call no way to name another: through this API an app reads its own
  secrets and no other app's. What keeps other programs out is the OS's
  keychain, which differs by system (below).

  ```ts
  import { getSecret, setSecret, deleteSecret } from 'sepal/secrets';

  await setSecret('github-token', token);
  const token = await getSecret('github-token'); // string | null
  await deleteSecret('github-token');
  ```

  - **macOS:** the login keychain, as generic passwords whose service is
    the app's id (Keychain Access shows them). macOS asks the user before
    another program reads one.
  - **Linux:** the Secret Service on the session bus (GNOME Keyring,
    KWallet), or inside Flatpak the Secret portal. With neither, the call
    rejects and says so; a secret is never written to a file in the clear.
    The connection to the bus is opened by the first call: an app that
    uses no secrets has none. A Secret Service that was restarted is found
    again by the next call.
  - **On Linux the keyring protects secrets on disk, not from other
    programs.** Outside Flatpak, while the keyring is unlocked (as it is
    for the whole session after login), any program running as the user
    can ask the Secret Service for any item, this app's included. That is
    how the Secret Service works, for every app that uses it.
  - **The OS may ask the user**, and the call waits for the answer: to
    unlock the keychain, and on macOS when a program reads what another
    program stored.
  - **Sign what you ship with a real identity.** On macOS a "program" is
    a code signature. A bundle signed with your identity (`--sign`, or
    `SEPAL_SIGN`) is the same program across versions: an update reads
    and replaces what the version before stored, unasked. A bundle made
    without one is signed ad hoc, a signature that is a hash of that one
    build: every update is another program, and its users are asked for
    their password, once per secret, after every update.
  - **Dev and the shipped app do not share secrets.** Dev keeps its own
    under `<id>.dev`, and so do `sepal run` and `sepal screenshot`, on
    every OS: what the `sepal` command runs from the project is dev's,
    what ships is the app. Only a bundle made by `sepal bundle` (or a
    host you start yourself on a build, `calyx dist`) is `<id>`. The two are different programs to macOS, and with
    one name a write from dev would put the shipped app's own secret
    behind a prompt. Log in again in dev.
  - **In dev nothing asks** while the host stays the same binary: the
    prebuilt calyx, until you upgrade Sepal (dev's bundle holds the host,
    the app's name and its icon, not the page, so a build of the app
    changes nothing macOS looks at; a new name, version or icon does). An
    app with `native/` has its
    host rebuilt by cargo, and each rebuild is another program: macOS asks
    again for each secret the last build stored, and "Always Allow" lasts
    until the next rebuild. Set `SEPAL_SIGN` to a signing identity
    (`security find-identity -v -p codesigning` lists yours) and dev signs
    the host after each build, which makes the builds one program;
    `sepal bundle` signs with the same identity unless `--sign` names
    another. Without an identity the prompts stay: an ad-hoc signature
    cannot say that two builds are the same app.
- **`notifications`** shows the system's notifications: a title, a body,
  and a click on the notification itself.

  ```ts
  import { notify, onClick, permission, requestPermission } from 'sepal/notifications';

  onClick(({ id, data }) => open_issue(data.issue)); // when the app starts
  await notify({ title: 'Build done', body: '3 warnings', data: { issue: 12 } });
  await permission(); // 'granted' | 'denied' | 'default'
  ```

  - **`data` says which notification it was.** Any JSON up to 4 KB, given
    to `notify()` and handed back with the click. The id `notify()`
    returns is only good for the run that showed the notification.
  - **A click nobody hears yet is kept** for the first `onClick`
    listener, the last 16 of them. On macOS a click on a notification in
    Notification Centre starts the app when it is not running: call
    `onClick` when the app starts, and that click is the first it hears,
    with the `data` the earlier run gave it. Otherwise a click goes to the
    runtime that showed the notification (the page or the server code),
    or to every listener once that one has gone.
  - **macOS asks the user**, the first time the app notifies, or when
    `requestPermission()` says. **`notify()` does not settle while that
    prompt is unanswered**, and the prompt can sit in a corner of the
    screen for as long as the user likes: call `requestPermission()` at
    a moment of the app's choosing, and `notify()` afterwards.
    `permission()` is the answer so far, and
    a `notify()` the user has turned off rejects and says so, instead of
    nothing showing. The app has to run from a bundle (dev, `sepal run`
    and `sepal bundle` make one; a bare `calyx dist` is refused), and not
    from a folder under `/tmp`: macOS does not look for apps there, and
    refuses without asking.
  - **Dev is its own app to macOS**: dev's bundle has the id `<id>.dev`,
    as its secrets do, so it is allowed or refused apart from an
    installed copy, and a click on one's notification never starts the
    other. It is listed under the app's name in System Settings,
    Notifications, next to the installed one. Started by macOS (a click
    in Notification Centre after dev quit, a double click in
    `node_modules/.sepal`), dev's bundle runs the last build in the
    project's build directory, without the reload; with that directory
    gone, it shows a page that says what it is.
  - **Linux** uses the desktop's notification server
    (`org.freedesktop.Notifications`), or the portal inside Flatpak, on
    the session bus the host opens at first use. Nothing asks, so
    `permission()` is `granted`; with no server, `notify()` rejects and
    says so. **A click does not start the app on Linux**: the server
    tells the app that showed the notification, and a click after it
    quit is lost.
  - Buttons, sounds and images are not there yet.
- **Any other key stops the app at launch,** naming it, unless a plugin the
  host was built with claims it. A plugin's key is the plugin's name, and
  its value is the plugin's to read.

What to know:

- **`fetch` is the Fetch API**: `Request`, `Response` and `Headers` with
  bodies from strings, bytes, `Blob`s, `FormData` (multipart, files
  included), `URLSearchParams` and `ReadableStream`s; `text()`, `json()`,
  `bytes()`, `arrayBuffer()`, `blob()`, `formData()`; `response.body` as a
  stream that hands over the body as it arrives; `AbortSignal` to stop a
  request; `Response.json`, `redirect` and `error`; `getSetCookie()`. With
  it, in every app, the rest of the web platform that is not ECMAScript:
  `URL`, `URLSearchParams`, `TextEncoder`, `TextDecoder`, `AbortController`,
  the streams (web-streams-polyfill) and `Blob`, `File`, `FormData`
  (formdata-node), and `navigator` with the user's locales. `location`,
  `history` and the DOM need `dom: true`.
- **Dark mode** is CSS's `prefers-color-scheme`, from the window's theme.
  `matchMedia` does not answer it yet; `info().dark` does (on macOS; on
  Linux it waits for the D-Bus stack, and is `null`).
- **Calls made while the app starts** start at once, and their answers
  come on the app's first turn in the window. Only what needs the window
  waits for it: window controls, dialogs and the clipboard.
- **A message or confirm dialog blocks the app** until it is answered.
- **Not run here:** writing to the real clipboard and opening a link in the
  browser (both would have acted on this machine while I worked), and reading
  the clipboard in a real window. `setTitle`, `setDecorations`,
  `startDragging` and `close` are wired to the window but were not observed.
- **Missing:** menus, tray, global shortcuts, multiple windows, window size
  and position. Menus, tray and shortcuts are to be plugins.

`examples/desktop` has a button for each.

## Your own host: `native/`

When an app needs Rust (a command of its own, a plugin), it builds its own
host: calyx with the app's commands and plugins linked in. `native/` is that
Rust crate.

```sh
pnpm sepal native init     # writes native/
pnpm dev                   # vite build --watch: builds native/ too, then opens the window
pnpm sepal native build    # the same build on its own (prints the binary)
pnpm bundle                # vite build && sepal bundle: builds native/ for the release
pnpm sepal native update   # after upgrading sepal: points native/ at the new release
pnpm sepal native clean    # removes the build cache every app on this machine shares
```

- **`native/Cargo.toml`** takes `sepal` from crates.io, pinned to this
  release (`version = "=…"`), and Sepal's five patched crates, which
  cannot be on crates.io under their names, from this release's tag of the
  repository (`[patch.crates-io]`). It also has calyx's profiles, which
  Cargo only reads from this file. **`native/src/main.rs`** is yours:
  `sepal::App::new().command(…).plugin(…).run()`.
  **`native/src/plugins.rs`** is the CLI's: `sepal add` writes it.
- **`native/Cargo.lock`** starts as calyx's own: the versions this
  release's host was built and tested with, not whatever is newest on the
  day of your first build. Cargo completes it then (your crate, `sepal`,
  the patched crates' commit) and keeps it; commit it. `sepal native
  update` puts the new release's in its place and says so: crates only
  your app has (a plugin's, your own) are resolved again by the next
  build, and the lock as it was is in git.
- **Dev** builds with the `dev` profile before the window opens; the first
  build on a machine takes a few minutes (2 min 20 s on the Mac it was measured on), later
  ones seconds. A change in `native/`, or in a crate it has by path, builds
  again and restarts the window on the new binary; JavaScript edits reload as
  before, without cargo. A build that fails keeps the last good host running.
- **`sepal bundle`** builds with `dist`, as calyx is built, and puts the
  notices of everything in that binary, plugins included, in the bundle.
- **Every app on the machine shares one build cache**
  (`~/Library/Caches/sepal/cargo`, `~/.cache/sepal/cargo` on Linux;
  `SEPAL_CARGO_DIR` moves it), so a second app mostly links. Each app's own
  binary is in its `node_modules/.sepal/native`. The cache has a directory
  per Rust compiler, about 5 GB with both profiles (3.9 GB for `dev`, 1.4 GB
  for `dist` on macOS). A Rust update starts a new one, and the next build
  removes any other that no build has used for 30 days. `sepal native
  clean` removes it all.
- **The host and the JavaScript are released together:** a `native/` that
  names another release, in `sepal`'s version or in the tag of the patched
  crates, stops dev and `bundle` until `sepal native update`. A `native/`
  written by 0.3.0-alpha.0 or before names `sepal` by tag as well; the
  update makes it crates.io's. `SEPAL_HOST`, when set, is the host to run,
  and nothing is built.
- It needs Rust 1.95 or later, and Xcode's command line tools on macOS or a C
  compiler and the window's system libraries on Linux; without them, dev says
  what to install. `examples/native` is an app with a command and a plugin of
  its own.

## Plugins

A plugin is a Rust crate an app builds into its own host, and the npm
package its JavaScript imports, in one folder and released together.

```sh
pnpm sepal add watch       # sepal-watch: its package, its crate in native/, its line, its key
pnpm sepal check           # do the plugins, native/ and permissions agree? then svelte-check
pnpm create sepal --plugin my-plugin   # start one of your own
```

- **A plugin's crate comes from crates.io, and so does the app's `sepal`:**
  one `sepal` in the build, the app's exact pin, which the plugin's range
  has to accept. Not in 0.3.0-alpha.0: its `native/` took `sepal` from the
  repository's tag, which to Cargo is another crate than crates.io's, with
  types that do not fit (`expected Plugin, found sepal::command::Plugin`).
  `sepal native update` moves a `native/` written by it. A plugin by path
  works in any release: one in your repository, or one started with `pnpm
  create sepal --plugin`.
- **`sepal add <name>`:** `watch` is Sepal's own (`sepal-watch`); short names
  come from that fixed list only. Any other plugin is added by its package
  name; anything that is not a plugin goes to `sv add` (see "sv, and its
  add-ons"). For a plugin, `sepal add`:
  1. installs the package;
  2. writes `native/` if there is none;
  3. adds the crate to `native/Cargo.toml`;
  4. writes `native/src/plugins.rs` again;
  5. adds the plugin's key to `permissions` in `sepal.config.ts`, with its
     default.
- **A plugin's key** is its name, and its commands run only when the app
  grants it. Its package adds the key to the config's type, so
  `sepal.config.ts` accepts it.
- **A plugin says which sepal it is written for** in its package's peer
  range, which is its crate's requirement too: a caret, one 0.x line of
  sepal (`^0.3.0`). Each new minor of sepal needs a release of the plugin.
  `sepal check` names a plugin whose range does not accept the installed
  sepal, before cargo fails to find one that fits both.
- **The template** names `sepal` that way, from crates.io, with the patched
  crates from the release's tag for its own `cargo test`. It has `init()`
  with one command, a `cargo test` that calls
  it with `App::invoke` (no page needed), and the package side with the
  `"sepal": { "plugin": … }` entry `sepal add` reads.
- **`App::invoke(name, args, permissions)`** runs one command as the page
  would call it, with `permissions` as the manifest has them, and returns
  its answer or its error: a plugin's tests of its commands and refusals,
  with no page or window. Its events go nowhere there.

### Watching files: `sepal-watch`

```ts
import { watch } from 'sepal-watch';
const stop = await watch('notes', { dir: 'documents', recursive: true }, ({ changes, rescan, error }) => {
	for (const { path, kind } of changes) console.log(kind, path); // 'create' | 'modify' | 'remove'
});
```

- **`permissions.watch`** is scoped like `fs`: `true`, or a list of `data`,
  `documents`, `downloads`, `desktop`, `home` and absolute paths, checked the
  same way. A folder the user picked in a dialog may be watched outside that
  list, but the key itself has to be there: `watch: []` means only what the
  user picks.
- **Each path comes once a batch, as what it became.** A save, whether an
  editor writes a temporary file and renames it over the original or deletes
  and writes again, is a `modify`. A temporary file is nothing.
- **Batches:** however many changes come while the app is busy, they cost
  one wake-up and one entry per path. Past 10,000 paths a batch is `{
  rescan: true }`: read the folder again.
- **What a watch costs:** it lists its folder when it starts, about 300
  bytes a path. This repository's checkout, with `node_modules` and cargo's
  `target/`, is 330,000 entries: 2 s and 98 MB. `ignore: ['node_modules',
  'target', '.git']` leaves those out, both listing and reporting: 5,500
  entries, under 200 ms (most of it FSEvents starting) and 2 MB.
- **No polling:** FSEvents on macOS, inotify on Linux, and nothing on a
  timer.
- **Linux's inotify limit** is one watch per folder. When it is reached,
  the error says how to raise it: `sudo sysctl
  fs.inotify.max_user_watches=524288`.

## Server code: the stem

An app can have server code that runs inside it: on a second engine, on a
thread of its own (the stem). The build puts it in `_server/` and says
`server: true` in `app.json`; the stem starts at launch and runs
`_server/index.js`, which hands `serve()` from `sepal/stem` a handler that
takes a `Request` and returns a `Response`.

**`serve()` is experimental.** What puts an app's code on the stem is not
decided: SvelteKit's own server (remote functions, server loads and
actions, endpoints, `hooks.server`), or functions of Sepal's own. Both are
to be tried further, and `serve()` may change shape with the choice. Until
then a SvelteKit build with server files stops, saying they are not
supported yet, and no build writes `_server/` for you. (`examples/stem` is
the tests' fixture: a page and a hand-built `_server/`.)

- **What reaches it:** every request the page makes to its own origin that
  is not a `GET` or `HEAD` of a file in the app folder: other methods,
  paths with no file, `_server/` itself, which the page can neither load
  nor fetch.
- **Responses stream:** the page reads each chunk as the handler's body
  gives it, and the handler's body is read only as fast as the page reads:
  at most 256 KB is on its way at a time. In a `text/event-stream`, a chunk
  that is only comments between events (`: keep-alive`) is dropped by the
  host, so a stream kept open does not wake the page.
- **When it fails:** a handler that throws gives the page a 500, and the
  next request is served as usual. Server code that throws while it loads
  makes every request to the stem fail with what it threw; the page and its
  files go on. Requests carry `Origin: http://app.localhost`, as a browser's
  do.
- **No sockets, no ports:** a request reaches the stem as an in-process
  message in the shape of a `Request`, and its answer comes back in the
  shape of a `Response`.
- **No cookie jar yet:** `Set-Cookie` from the server code is ignored (and,
  as in a browser, hidden from JavaScript). A cookie set in a request
  (`event.cookies`) lasts for that request.
- **What it can do:** what the page can, under the same `permissions`, and
  nothing else. It has the web platform's classes (`fetch`, streams, `URL`,
  `FormData`), `console`, timers, and `AsyncLocalStorage` from
  `node:async_hooks`; no DOM and no other Node builtin. It loads modules
  only from `_server/`. Window, dialog and clipboard calls run on the main
  thread, as the page's do.
- **When it runs:** while nothing arrives, its thread sleeps, waking only
  for its own timers. It stops when the last window closes, even in the
  middle of a script: its JavaScript is interrupted, and closing the
  window waits for it at most half a second. With
  `background: true` in `app` in `sepal.config.ts`, the app keeps running
  with no window, the server code with it, until it calls `quit()` from
  `sepal/app`.
- **It is not secret.** Everything in `_server/` ships inside the app, as
  readable as the page's code. Do not put secrets in server code or in the
  environment it is built with.

## TypeScript

The examples are TypeScript: `src/main.ts`, `<script lang="ts">` and
`vite.config.ts`, checked with `svelte-check`. The module script in
`index.html` names the entry, `.ts` or `.js`; plain JavaScript apps work
unchanged.

The packages ship declarations for `mount`, `unmount`, the desktop APIs and
the Vite presets. Their source stays JavaScript with JSDoc; `tsc` checks it and
generates each package's `types/` on `pnpm install`.

- Svelte strips type annotations itself. TypeScript features that emit code
  (`enum`, parameter properties) in a `.svelte` file need `vitePreprocess`,
  passed as `sepal({ svelte: { preprocess: vitePreprocess() } })`.
- An app's `tsconfig.json` includes the `dom` lib because Svelte's element and
  event types need it. That means `window`, `document` and `fetch` type-check
  but do not exist at runtime.
- TypeScript is held at 6.x: `svelte-check` 4.7 does not accept TypeScript 7.

## Layout

```
packages/sepal/           sepal: the runtime, the preset and the command
  src/renderer.js         createRenderer(): node mirror, op buffer, event bubbling
  src/shims.js            console, timers, queueMicrotask for a bare engine
  src/index.js            mount() and the host's entry points (globalThis.__sb)
  src/protocol.js         opcodes shared with the host
  src/forms.js            what a form does: `submit` and `reset`, and `new FormData(form)`
  src/host-call.js        asking the host for work that takes time
  src/updater.js          check(), download(), install()
  src/web.js              the web platform's globals for every app: fetch.js, url.js, text.js, abort.js, streams, FormData
  src/fetch.js            fetch, Request, Response, Headers (form-data.js: multipart bodies)
  src/stem.js             sepal/stem: serve(), what server code runs on
  src/app.js              sepal/app: quit()
  src/native.js           sepal/native: invoke(), commands written in Rust, and on(), their events
  src/fs.js, dialog.js, clipboard.js, shell.js, window.js, os.js, settings.js, process.js, secrets.js, notifications.js   desktop APIs
  src/dom.js              window, document and element methods, for `dom: true`
  src/url.js, text.js     URL, URLSearchParams, TextEncoder, TextDecoder
  vite/vite.js            sepal/vite: sepal(), the Vite preset (a web build from index.html), and withSepal(), SvelteKit's options
  vite/bindings.js        rewrites `bind:` on elements, which Svelte refuses here
  vite/head.js            rewrites `<svelte:head>`, likewise
  vite/app.js             sepal.config.ts, the manifest, the dev window: shared by both presets
  vite/icon.png           the Sepal icon, for apps without one (a copy of assets/brand/sepal-app-icon-1024.png)
  vite/adapter.js         sepal/adapter: SvelteKit's output as SvelteKit writes it, plus app.json
  vite/page.js            what index.html and stylesheets may load: the app folder only
  vite/sveltekit.js       sepal/sveltekit: sepalKit(), which only says how to move
  vite/native.js          native/: init, the release check, the toolchain check, building it with cargo
  vite/add.js             sepal add and sepal check: plugins into native/, keys into sepal.config.ts
  vite/permissions.d.ts   the config's Permissions, an interface plugins add their keys to (sepal/permissions)
  vite/licenses.js        a host binary's THIRD-PARTY-LICENSES.txt, from cargo metadata
  cli.js                  the sepal command
  test/                   a host written in JS, for testing without Rust, and the preset's tests
packages/create/          create-sepal
  template/               the seed it copies
packages/host/            @ethercorps/calyx
  index.js                finds this machine's binary
packages/calyx-<platform>/  @ethercorps/calyx-<platform>
  bin/calyx               the binary (built, not committed)
scripts/build-host-package.js   builds the host into packages/calyx-<platform>/bin
scripts/check-versions.js       all packages must share one version
scripts/publish.js              publishes the packed tarballs: order, dist-tags
scripts/crate-config.js         the cargo config `cargo package` needs here: the five patched crates, by path
crates/host/              the `sepal` crate; its binary is calyx
  src/main.rs             calyx: sepal::App::new().run()
  src/command.rs          sepal::App, Plugin, Call, Setup: an app's own host, its commands and plugins
  src/events.rs           Events, emit(): events from Rust to the page and the stem
  src/cli.rs              the command line every host takes: the window, --watch, --bundle, …
  src/js.rs               QuickJS embedding
  src/ops.rs              applies op batches to blitz-dom
  src/scroll.rs           scrolls the app asks for, and what it is told when one happens
  src/app.rs              app directory, app.json manifest, icon decoding
  src/bundle.rs           macOS .app bundle: Info.plist, .icns
  src/document.rs         SvelteDocument: implements blitz_dom::Document
  src/net.rs              loads data: URLs and files from the app directory
  src/updater.rs          self-update: feed, download, signature, install; and the build side
  src/api/                desktop APIs and the permission checks: http, fs, dialog, open
  src/stem.rs             the stem: server code on its own thread, and the responses it streams
  src/async-context.js    AsyncLocalStorage, on the value the host carries through promise jobs: the stem's node:async_hooks
  src/timers.rs           wakes the event loop for JS timers
  src/window.rs           window + GPU renderer (blitz-shell, Vello Hybrid)
  src/screenshot.rs       CPU rendering to PNG, no display needed
  src/hud.rs              the performance overlay
  src/testing.rs          query(), click(), text() for headless tests
  tests/counter.rs        end-to-end tests against the example bundle
  tests/manifest.rs       manifest parsing and icon decoding
  tests/bundle.rs         bundle layout, Info.plist, .icns contents
  tests/icons.rs          icon and image pixels, resource loading
  tests/sveltekit.rs      a SvelteKit app, by clicking through examples/sveltekit
  tests/router_dom.rs     SvelteKit's router and Bits UI together, and its forms (examples/router-dom-probe)
  tests/forms.rs          forms without the DOM layer: submit, reset, FormData (examples/forms)
  tests/tracker/          the Tracker, a SvelteKit app, screen by screen
  tests/updater.rs        updates against a local server, tampering, the JS API
  tests/desktop.rs        desktop APIs from JS: fetch, files, permissions
  tests/stem.rs           server code: routing, streams, permissions, sleep, lifetime (examples/stem)
  tests/commands.rs       commands and plugins: from the page and the stem, permission keys, setup and teardown
  tests/events.rs         events from Rust: one wake-up, aimed or to all, bounds and cuts, the listen key
  tests/package.rs        what crates.io gets: the files of each crate's package, and that the build reads no other
crates/blitz-dom/         blitz-dom 0.3.0-beta.4 with nine changes (see PATCH.md)
crates/anyrender_vello_hybrid/   the window's renderer, 0.11.0, with two (see PATCH.md)
examples/counter/         Svelte 5 + Tailwind 4 + TypeScript example
examples/shadcn/          shadcn-svelte components, and a probe for the ones that fail
examples/sveltekit/       a SvelteKit app: links, goto, load, back
examples/forms/           a form with a control of each kind, without the DOM layer
examples/tracker/         the Tracker, a SvelteKit app with shadcn-svelte (the benchmark app)
examples/quakes/          live earthquake feeds on a map, a SvelteKit app made from the starter
examples/stem/            the stem's tests' fixture: a page and a hand-built _server/
examples/native/          an app with its own host: native/ (a command), delay/ (a plugin in a crate of its own), sepal-watch
plugins/watch/            sepal-watch: the crate (notify 8.2, FSEvents and inotify) and its npm package
```

## How it works

```
 Svelte runtime ── renderer.js ──► op buffer ──┐            (JavaScript, QuickJS)
        ▲                                      │ one batch per turn
        │ dispatch(target, type, detail)       ▼
 SvelteDocument ◄── Blitz event driver    apply_batch ──► blitz-dom ──► paint
                                                             (Rust)
```

**Writes are batched.** Svelte calls `createElement`, `insert`, `setText` and so
on. None of those calls leave JS: each appends a few integers to an array. At
the end of a turn the host calls `__sb.take()` once and applies the whole batch
through a single `DocumentMutator`, so Blitz restyles and relayouts once.
Mounting the example (1,000 rows, about 6,000 nodes) is one batch; a counter
click is a batch of 2 ops.

**Reads never cross the boundary.** Svelte walks the tree synchronously
(`getFirstChild`, `getNextSibling`, `getParent`), so each node has a small JS
object with parent and sibling pointers. Unlike a shadow tree that is re-projected
every frame, this mirror is only touched when Svelte touches it.

**Node ids are allocated in JS.** Creating a node needs no return value from the
host, which is what lets creation be batched too.

**Events.** Blitz hit-tests and runs its event driver. For each DOM event the
host checks a set of event types that have listeners; if nobody listens (mouse
moves, typically) JS is not entered at all. Otherwise it calls `__sb.dispatch`
once and the renderer bubbles the event through its own tree, because Svelte
does not delegate or bubble for custom renderers. Handlers run synchronously
inside Blitz's dispatch, so `preventDefault()` works; that is safe because
handlers only write to the op buffer.

**No frame loop.** The event loop waits in the OS. JS timers live in JS; the
host reads the next deadline at the end of each turn and a small thread wakes
the loop when it is due. With no timer pending and no input, nothing runs.

**Memory.** When Svelte drops a subtree, the JS node objects become garbage.
A `FinalizationRegistry` turns that into `DROP` ops and the host frees the Blitz
nodes.

## What was verified, and what was not

Checked on Linux x86-64, in a sandbox with no display:

| | |
|---|---|
| Renderer against Svelte 5.59.1 in an engine with no DOM globals | `pnpm run test:js` |
| Real bundle → QuickJS → blitz-dom 0.3.0-beta.4 → style and layout | `tests/counter.rs` |
| Tailwind 4.3 stylesheet (incl. `oklch()` colours, `@layer`) lays out and paints correctly | layout assertions + `screenshot.png`, which `tests/counter.rs` writes |
| Clicks through Blitz hit testing, bubbling, `{#if}`, keyed `{#each}` reorder | `counter_app` |
| Inline SVG and Lucide icons in hex and Tailwind colours, recolouring after a click, `<img>` from a data: URL, a file and an import | `tests/icons.rs` (pixels) + `docs/icons-probe.png` |
| Resources: only data: URLs and files inside the app directory load; bad URLs do not crash | `tests/icons.rs` |
| SvelteKit's router in the Tracker: links, `goto`, a redirect, nested layouts that stay mounted, `load` with params, errors inside a layout, an unknown address as a 404 | `tests/tracker/` |
| SvelteKit's router with Bits UI: twenty navigations leave no popups or nodes behind, a link inside a Dialog navigates, a click in a Select list picks | `tests/router_dom.rs` |
| `withSepal()`: what it throws on, the app's own options kept, the rewrites appended once; SvelteKit's options without it stop the build, naming it. Server files (`+page.server.*`, `+server.*`, `hooks.server.*`, `*.remote.*`) stop the build; `src/routes` without SvelteKit stops a `sepal()` build | `test/sveltekit.test.js`, `test/adapter.test.js`, `test/preset.test.js` |
| Updater: signatures, feed rules, a bundle replaced from a local server, tampered and foreign-signed updates refused, the JS API | `tests/updater.rs` |
| Updater on a real bundle: 0.1.0 finds 0.2.0, verifies, replaces itself, relaunches; code signature still valid | `scripts/updater-e2e.sh` (macOS) |
| Desktop APIs from JavaScript: fetch (methods, bodies, redirects, errors), files (text, bytes, directories), URL and path scopes, every call refused without permission, a slow request not blocking the UI | `tests/desktop.rs` |
| Desktop APIs on a real Mac: HTTPS fetch to api.github.com, a file in the app data directory, confirm and file-open dialogs appearing, maximise, minimise | example run with `VITE_AUTO=<button>` |
| shadcn-svelte components from its CLI: nine render and react, `bind:this` reaches the element | `tests/shadcn.rs`, `examples/shadcn/probe.mjs` |
| Bits UI components on the DOM layer: Switch and Checkbox (bound value reaches the page), Tabs, Accordion, Dialog (opens over the page, closes on a click outside) | `tests/shadcn.rs`, `test/dom.test.js` |
| Measuring: a script sees what it just changed, an Accordion slides open to its measured height, a Select opens under its trigger in the same turn and picks an item, a Tooltip is centred over what is hovered, `ResizeObserver`, `innerWidth` and `resize` follow the window, an idle turn reports nothing | `tests/shadcn.rs`, `test/dom.test.js` |
| The same Select and Accordion in a real window on macOS, by scripted clicks and the trace: they open and close, a click takes 2 to 4 ms, then no more redraws | `SEPAL_TRACE=1` with `--watch` |
| Exit animations: an Accordion slides shut and is hidden after, a Dialog is still on the page while it fades | `tests/shadcn.rs` |
| Keyboard: Tab, Enter and Space on buttons, typing and editing keys in a bound input, a Select driven by arrows, Enter and Escape, a Dialog that traps Tab and returns the focus, focus ring for keyboard only | `tests/shadcn.rs`, `tests/counter.rs`, `test/dom.test.js` |
| The same keys in a real window on macOS, scripted (`key`, `type` on stdin) and traced | `SEPAL_TRACE=1` with `--watch` |
| Forms: `submit` from a click, from a button outside the form and from Enter, with its submitter; buttons that submit nothing; `FormData` for each kind of control; a reset that reaches the host's own text and ticks, twice in a row, with a bound field following and no `input` event; the two warnings, once per form | `tests/forms.rs` |
| Forms under SvelteKit: a GET form navigates through the router, a cancelled one stays, `use:enhance` takes a POST form, `requestSubmit()` and `reset()` from a script | `tests/router_dom.rs`, `test/dom.test.js` |
| An attribute change restyles descendants and siblings, with and without sibling selectors in play | `tests/restyle.rs` |
| Children that are added, removed or moved are styled, and so is what depends on their position (`:first-child`, `:nth-child()`, `a + b`, `:empty`) | `tests/restyle.rs` |
| `:has()`: follows an attribute, a child that arrives or leaves, and the focus, for a parent, an ancestor, what is under it, and siblings on either side | `tests/restyle.rs` |
| The window's GPU renderer draws what the CPU screenshots show: the same page differs by at most 2/255 per channel | `drive … gpushot:` against `shot:` (needs a GPU; by hand) |
| A SvelteKit app built with `withSepal()` and `sepal()`: a link, `goto`, a parameter with `load`, `$app/state`, back twice, component styles, a static image by root path, `<svelte:head>` titles | `tests/sveltekit.rs`, `test/head.test.js` |
| SvelteKit in dev: an edit rebuilds, `dist/` has the change, the host is told to reload | by hand, with a stand-in host |
| `URL`, `URLSearchParams`, `TextEncoder`, `TextDecoder` agree with Node's on 231 URLs and on text cut at every byte | `test/url.test.js`, `test/text.test.js` |
| A promise rejected with nobody listening is reported as `Uncaught (in promise)`; one that is handled is not | `tests/counter.rs`, on both engines |
| A button in a line of text is clicked where it is drawn | `tests/shadcn.rs` |
| A script that never returns is stopped after 10 s | unit test in `js.rs` |
| Idle turns do nothing; unused event types never enter JS | `idle_turns_do_no_work` |
| Timer wake-ups, and silence when no timer is running | `timers_wake_the_event_loop` |
| Removed nodes are freed on the host after GC | `removed_nodes_are_freed` |

Numbers from the dev-profile build on 2 shared cores, so treat them as
rough: mount of 6,000 nodes about 290 ms (most of it QuickJS running Svelte),
first style and layout 47 ms, click to updated layout 2 ms.

Checked on macOS 27 (Apple M4 Pro, arm64, rustc 1.95):

| | |
|---|---|
| Everything in the table above | `pnpm test` |
| CPU screenshot with macOS system fonts | `--screenshot`, inspected by eye |
| The window opens (Vello Hybrid), 800×600 logical, no errors or panics | `pnpm start` |
| Idle with the timer stopped: 0.0% CPU, 0 idle wake-ups over 8 s, 84 MB | `top -stats cpu,idlew,mem` |
| Manifest → host: title, size and icon parsed; bad icons are errors, not panics | `tests/manifest.rs` |
| The window opens at the size the manifest asks for | window bounds from WindowServer |
| Bundle: `plutil` and `iconutil` accept the plist and `.icns`, `codesign --verify --strict` passes, the app launches from `open`, macOS reports the name "Counter" and shows the icon for the bundle | `pnpm run bundle`, macOS tools |
| A fresh project made by the packed create script and installed from the package tarballs, no `SEPAL_HOST`: type-check, build, render | `pnpm run test:template` |
| Dev runs from a bundle: macOS reports the name "Counter" and its bundle id | `pnpm dev`, `lsappinfo` |
| Developer ID signing: `codesign --verify --strict` passes, hardened runtime flag set, the app launches | `--sign` with a real identity |
| Dev reload: edit → reload in ~130 ms, broken builds keep the old one, Vite and host stop together | `pnpm dev`, read from the host log |

**Not verified:**

- **What the window shows and how it reacts.** On macOS it opens and idles
  correctly, but painting, clicks, wheel scrolling, hover styles, resizing and
  CPU with the timer running have not been confirmed by eye yet.
- **The Dock icon and window title on macOS.** The code runs without errors,
  but nobody has looked at the Dock yet.
- Windows builds, and the window on Linux. That includes the window icon on
  Windows and X11.
- Real key presses. Keyboard tests and the scripted keys start at the
  document; nobody has typed into a window, so how winit and AppKit deliver
  keys (and Backspace, which macOS sends as a command) is unconfirmed. IME has
  not been tried at all.

## Performance

Measured on an M-series Mac, the shadcn rows in a window with
`SEPAL_TRACE=1` (which prints how long each input took and how many
layouts it needed), the counter rows headless with the `drive` example. Time
from the press to the page being ready to paint:

| | |
|---|---|
| Counter: click the button (one text node) | 1 ms |
| Counter: select a row among 1000 | 5 ms |
| Counter: shuffle 1000 rows | 36 ms |
| shadcn: toggle an Accordion | 3 ms |
| shadcn: open a Dialog (199 ops) | 8 ms |
| shadcn: open a Select (291 ops, placed by Floating UI) | 22 ms |
| Start to first layout: counter (3000 nodes) / shadcn page | 0.17 s / 0.10 s |

What the time is spent on, from sampling:

- **JavaScript.** The 1000-row cases are almost entirely Svelte running in
  QuickJS, which interprets and has no JIT. Expect code that loops over
  thousands of items to run several times slower than in a browser.
- **Layouts forced by measuring.** A library that writes a style and measures
  again makes the host lay out each time, as a browser would. Opening the
  Select does that 7 times, 9 ms in all.
- **A frame.** While anything animates, Blitz paints the whole window every
  refresh. Half of that used to be rasterising every glyph again; the
  renderer's glyph atlas is now on (a patch to the vendored
  `anyrender_vello_hybrid`), which cut the time spent painting by half. A
  page with an endless animation, such as a `Skeleton`, still never idles.
- **Navigation.** After every navigation SvelteKit looks at each link on
  the page, to set up preloading, and walks the page for `[autofocus]`: on
  the Tracker's Board, 316 links of 3,500 elements, that is about 4 ms in the
  DOM layer (7.3 µs a link and two walks of under 1 ms).
- **First visits.** A screen drawn for the first time makes thousands of
  nodes, and the renderer keys them by id in Maps. QuickJS-ng 0.16.2 put
  such keys in a few of a Map's buckets; the host carries a patched
  `rquickjs-sys` that spreads them, which takes 21 ms off the turn that
  renders the Tracker's Board (`compare/results/alloc.md`). A first visit
  still costs ~40 ms more than a repeat, for reasons not yet found.
- **Start-up.** Modules load as bytecode, compiled when the app is built:
  the Tracker's page starts 19-20 ms sooner than when QuickJS parsed and
  compiled its 36 modules at every launch (`compare/results/bytecode.md`).
  The system's fonts are listed and the GPU device made on threads while
  the event loop starts, and the page's first turn comes before AppKit
  shows the window: the Tracker's window is on screen 16-17 ms sooner and
  its first frame already has the issues (`compare/results/startup-parallel.md`).
  What remains is mostly macOS's: a bare winit window takes ~150 ms to show.
- **The engine.** QuickJS is an interpreter. The host can be built on V8
  instead (`cargo build --features engine-v8`, experimental): long lists get
  about 3.5 times faster and components about 1.5 times once warm, for a
  binary of 62 MB instead of 24. `HANDOVER.md` has the table.

### The performance overlay

Press **Cmd+Option+P** in the window (Ctrl+Alt+P on Windows and Linux) to
show or hide a box of numbers in the top-right corner. It can also start
shown, with `SEPAL_HUD=1` in the host's environment, and in dev mode
the line `hud` on the host's stdin toggles it. The host draws it; the app
cannot see or restyle it, and clicks go through it.

```
 60 fps   frame 4.2 / 9.1 ms
CPU 12%   GPU (system) 8%
layouts 2/s   QuickJS
mem 142 MB   peak 160 MB
nodes 3120   turn 3.1 ms, 42 ops
```

| | |
|---|---|
| fps | frames painted in the last second. Nothing is painted unless something changed, so an idle app reads 1: the overlay's own refresh. |
| frame | average and longest time the UI thread spent on one frame (layout, paint and handing it to the GPU), in the last second |
| CPU | the process's CPU time over the last second, all threads: 100% is one core |
| GPU (system) | macOS only: how busy the GPU is, as the driver reports it to IOKit. **For the whole machine,** not this app: another app playing video shows up here. macOS has no per-app figure outside Instruments. |
| layouts | layouts the host did between frames, for the app's measurements and scrolls. The layout before each paint is part of "frame". |
| QuickJS / V8 | the JavaScript engine this host was built with |
| mem, peak | macOS: the physical footprint (Activity Monitor's "Memory"), now and the highest since start. Linux: resident memory. Not shown on Windows. |
| nodes | nodes the app has made that the host holds |
| turn | the last turn that changed the page: from the input (or timer) to the page being ready to paint, and the number of ops it applied |

Hidden, the overlay costs nothing. Shown, it wakes the window once a second
to refresh, which is the one repaint it causes. With `SEPAL_TRACE=1`
each refresh is also printed to stderr.

## Limitations

- `transition:`, `animate:` and `<svelte:window>` are rejected by Svelte for
  custom renderers. `<svelte:head>` is too, but the preset rewrites it: its
  `<title>` sets `document.title` and the rest is dropped. So is `bind:` on elements, but the preset
  rewrites it: `bind:this` and `bind:value` (on inputs) work, and other
  element bindings compile and warn that they do nothing.
- Desktop APIs cover fetch, files, dialogs, clipboard, opening links and basic
  window control. See "Desktop APIs" for what is missing.
- Forms are not validated, a submit that no listener takes does nothing
  (each warned about once per form), a `<select>` has no list to open and
  a file input sends nothing. See "Forms".
- Images and other resources load from data: URLs and the app directory only; no network.
- Measurements (`dom: true` only) leave out CSS transforms, and inside an
  event handler are as of the last layout. See "Measuring the page".
- A script that runs for 10 seconds without returning is stopped.
- `Function.prototype.toString` returns the `[native code]` form for app
  code: its modules load as bytecode, without their source text.
- An element is put in the SVG namespace by its name alone. `a`, `title`,
  `style` and `script` are always HTML, also inside an `<svg>`.
- Blitz itself is beta. Its status page lists `position: sticky`, container
  queries, 3D transforms and `overflow: auto` as missing; `backdrop-filter`
  needs its Skia backend.
- `position: sticky` is Sepal's own (its copy of blitz-dom): a box sticks
  inside the nearest box that scrolls or clips, or the window when the page
  itself scrolls, and stays within its containing block; clicks and
  `getBoundingClientRect` follow it, and the scroll box's scrollbar is drawn
  over it. Not for table parts (`<thead>`), inline elements or
  pseudo-elements, and `scrollIntoView` does not allow for a stuck header.
- A scroll box (`overflow: scroll` or `auto`) is a stacking context, which
  in a browser it is not, so that its scrollbar is drawn over everything
  inside it, a `z-index` included. So nothing inside a scroll box rises
  above what lies over the box from outside it: a menu opened inside a
  list, with any `z-index`, goes under a header from outside the list
  that overlaps it. Put menus, popovers and dialogs at the page level, as
  shadcn's Dialog, Select and Tooltip do through their portal; a
  `position: fixed` one is not affected.
- `backdrop-filter` is drawn in a window for a blur only (the first
  function of the list), by Sepal's renderer. A backdrop layer inside a group
  with an opacity below 1, a `filter` or a blend mode, or inside another
  backdrop layer, is not blurred yet; nor is anything in screenshots (the
  CPU renderer), with `SEPAL_DAMAGE=0`, or with `SEPAL_BACKDROP=0`. The blur
  is rounded with `border-radius` when the element has a background colour
  or image; with neither it is a rectangle. Blitz draws no transform as a
  group, so a transformed element's backdrop is blurred, at its scale.
- While a window's corner is dragged on macOS, the last of several frames
  an animation draws in quick succession can fail to reach the screen: with
  the pointer held still in the middle of a drag, the window was a frame
  behind in 3 of 75 tries on the Tracker with a dialog open (a few of its
  fields 2 px off), until the pointer moved again. The end of a drag always
  draws once more.
- One window. Packaging for macOS only; notarisation is implemented but has never been run. Dev reload resets state (no HMR).
- The Svelte custom renderer API shipped in 5.59.0 and is days old. Blitz and
  the renderer crates are pinned to exact versions for the same reason.

## Next steps

1. **Real input in a window.** Key presses have only been sent as scripts, at
   the document; next are presses through winit and AppKit, IME, and
   clipboard shortcuts in text fields.
2. **Other platforms.** Open the window on Linux, which builds and passes its
   tests headless but has never been run with a display. Windows is on hold:
   the host builds and most tests pass (see HANDOVER.md). Then packaging
   beyond a macOS `.app`: a `.dmg`, and Windows and Linux bundles, and a real
   notarisation run.
3. **The native layer.** A JavaScript backend thread (the stem) and native
   plugins (grafts).
4. **More desktop APIs**: notifications, menus, a tray icon, global
   shortcuts, more than one window, a settings store.
5. **Memory while drawing.** An idle Tracker sits at about 100 MB, but after
   scrolling 1,000 rows it holds 305 MB of RAM and 220 MB of GPU memory
   ([compare.md](compare/results/compare.md)); a virtual list, and letting go
   of GPU memory sooner, are the places to start.
6. **Later**: state-preserving HMR, if the full reload turns out not to be
   enough; compiling the bundle with scriptc instead of running QuickJS (only
   `js.rs` should need to change).

## Licence

MIT, see `LICENSE`.

The host binary statically links Stylo and its companion crates (the CSS
engine), which are MPL-2.0. That does not change the licence of this code, but
a distributed binary has to say so and point at their source:
`THIRD-PARTY-LICENSES.txt` in the host package lists every crate in the
binary with its licence and where its source is, followed by the licence
texts. `pnpm run build:host` writes it, and `calyx --bundle` copies it into
each `.app` (`Contents/SharedSupport/`, or the file `--licenses` names). A
signed bundle, which is for others, stops when there is none to copy.
