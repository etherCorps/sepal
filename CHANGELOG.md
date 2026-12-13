# Changelog

## Unreleased

### Links out of the app open

- **A click on a link to another origin or a mail address opens it** in
  the default browser or mail app. Until now it did nothing, without a
  word: the link on the page `sv create` writes, for one. It needs
  `permissions.open`, as `open()` does; without it nothing opens, and the
  terminal says why, once per address. Enter on a focused link and a
  click with a key held do the same as a click.
- **`beforeNavigate` runs for the navigation after a click on a link out
  of the app.** SvelteKit skipped it once, expecting the page to unload:
  an app's question about unsaved changes was not asked. A third edit to
  SvelteKit's client takes that out. A guard that cancels keeps a link out
  from opening.
- **New projects have `open: true`** in `sepal.config.ts`: the add-on
  writes it, with a comment saying what it allows. A project that has a
  `sepal.config` already is not touched, and stays as it was: without the
  key, links open nothing.

### The CLI is built on sv, and Sepal is an sv add-on

- **`npx sv add sepal`** makes a SvelteKit 3 project a Sepal app: the
  add-on is in the `sepal` package (`sepal/sv`). It says what it replaced
  of the project's own, and refuses SvelteKit 2, a `svelte.config.js` and
  options it cannot edit, leaving the project as it was.
- **`pnpm create sepal` creates what `sv create` creates** (minimal,
  TypeScript) and applies that add-on. The starter's own template is gone:
  no Tailwind, About page or logo in a new project. `pnpm create sepal
  my-app --add tailwindcss` brings Tailwind back; `--add` takes sv's
  official add-ons that work in an app. Creating installs sv and nothing
  else (3 MB): the add-on is a copy inside `create-sepal`, so sepal, the
  host and Vite arrive once, with the project's own install. The new
  project's `README.md` is Sepal's: its dev, build and bundle commands.
- **`sepal add <add-on>` runs a pinned sv** (1.9.0) instead of whichever
  `npx sv` finds, refuses the add-ons that cannot work in an app yet
  (playwright, storybook, better-auth, drizzle, paraglide,
  sveltekit-adapter), and keeps `withSepal()` around SvelteKit's options:
  sv's add-ons that edit them replace it otherwise.
- **A `vite.config.ts` without `withSepal()` stops the build with one
  message** instead of three. It is what `npx sv add experimental` leaves.
- **SvelteKit 3.5.** sepal's peer range is `>=3.4 <3.6`.
- `<link rel="icon">` in `<svelte:head>` no longer warns; sv's root layout
  has one.
- sepal has two new optional peers, `sv` and `@sveltejs/sv-utils`, which
  only the add-on uses.

### `backdrop-filter: blur()` in a window

- **Frosted glass is drawn, and apps that use it start paying for it.**
  The window's renderer now draws `backdrop-filter` when it is a blur
  (Tailwind's `backdrop-blur-*`), which Blitz leaves to its Skia backend
  and Sepal drew without, as if the class were not there. An app with
  `backdrop-blur` classes gets the blur on upgrade, and its cost: measured
  on the Tracker at 1200x800 on a 2x display, its New issue dialog
  (`backdrop-blur-xs` on the overlay) opened and closed ten times takes
  44% more GPU time and 17% more CPU (649 -> 932 ms, 2,201 -> 2,584 ms),
  and the app's peak footprint grows 358 -> 434 MB; scrolling a list under
  a `backdrop-blur` header twice the GPU time and 26% more CPU. While a
  full-window overlay is open the blur keeps 32 MB of textures (a 92 px
  header 5 MB), let go when it closes. To draw as before, remove the
  classes; `SEPAL_BACKDROP=0` in the host's environment turns the blur off
  too, for comparing (an app opened from Finder does not see a shell's
  environment).
- What is beneath the element is blurred, mirrored at the window's edges
  as Chrome does, and drawn inside the element, so its opacity fades the
  blur in and out; the blur follows `border-radius` when the element has a
  background. A change beneath it repaints only as far as the blur reaches.
  Every backdrop layer of a frame is drawn (a frosted header under a
  dialog's overlay included), but not one inside an opacity, filter, blend
  mode or another backdrop layer, and nothing in screenshots. Sepal's copy
  of anyrender_vello_hybrid, change 14.

### `position: sticky`

- A sticky box now sticks: inside the nearest ancestor that scrolls or
  clips its overflow, or the window when the page itself scrolls, as far as
  its containing block reaches. It scrolled away with everything else
  before (Blitz lays one out and applies no offset). What is drawn, what a
  click hits and what `getBoundingClientRect` says all follow, and a scroll
  box's scrollbar is drawn over its sticky children, so a header can be
  `sticky top-0 z-10` inside its list instead of an overlay on top of it. Not
  yet: sticky table parts (`<thead>`), inline elements and pseudo-elements,
  and `scrollIntoView` does not allow for a stuck header. Sepal's copy of
  blitz-dom, change 17, until Blitz has its own.

### Scroll boxes and their scrollbars

- A scroll box (`overflow: scroll` or `auto`) is a stacking context, so its
  scrollbar is drawn over what has a `z-index` inside it, and a press on the
  thumb drags it. Before, a `z-10` header or row covered the thumb, took the
  press, and was drawn outside the list once scrolled out of it. Not as in a
  browser: nothing inside a scroll box rises above what lies over the box
  from outside it, whatever its `z-index`; put menus and popovers at the
  page level (shadcn's Dialog, Select and Tooltip do). Sepal's copy of
  blitz-dom, change 18.
- Over a scrollbar's thumb the pointer is over its scroll box: the box under
  the thumb no longer hears the `pointerdown` that starts a drag, and its
  hover and cursor stop at the thumb. Change 19.

### Resizing a window by hand no longer flickers

- While a window's edge or corner is dragged, each frame now reaches the
  screen with the window's new size. Before, the frame for a size came
  before the window had it and was scaled to the old size, so text and
  edges wobbled by a pixel or two and a thin strip of the window's
  background showed at the edges: about a third of the frames of a drag,
  since 0.3.0-alpha.1 at least. Measured on the Tracker, a corner drag shows
  12 such frames of 338 instead of 101, and what is left is macOS scaling
  the whole window, title bar included, for a frame. The drag costs the
  same CPU and GPU time; the window holds one more drawable (15.6 MB at
  1200x800 on a 2x display) during the drag and for two seconds after its
  last frame, and one fewer than before from then on. Sepal's copy of
  wgpu-hal, change 4.
- Of two frames drawn that way into one Core Animation transaction, the
  screen shows the first. So during a drag the host presents at most one
  frame per turn of the event loop (the frame of a resize always, anything
  after it in the next turn), tells an app that measures the new size before
  painting it, not after, so its answer is in that frame, and when the drag
  ends draws once more, on its own. With a dialog open the Tracker drew 413
  frames a drag for the 296 the screen showed; now 280. The last frame of a
  drag is on screen in 15 of 15 drags (7 of 15 before these).
- Still possible in the middle of a drag: the last of several frames an
  animation draws in quick succession can fail to reach the screen until
  the next one. With the pointer held still and a dialog open, the
  Tracker's window was a frame behind (a few of the dialog's fields 2 px
  off) in 3 of 75 stops, until the pointer moved.

### Animated overlays draw cheaper

- **A filter that draws nothing makes no filter layer.** tw-animate-css's
  `enter` and `exit` keyframes write `filter: blur(var(--tw-enter-blur, 0))`,
  so the overlay and the content of every shadcn Dialog, Popover, Select and
  Tooltip were filter layers while they animated in and out: two filter
  passes a frame each, for a blur of 0. The window's renderer now draws such
  a layer without its filter (Sepal's copy of anyrender_vello_hybrid, change
  13); a blur of any radius above 0 is drawn as before, and the element
  keeps its stacking context.

### An animation that ends starts no transition

- **An overlay that animates in stops drawing when its animation ends.**
  Tailwind's `duration-*` sets `transition-duration` and leaves
  `transition-property` at `all`, so when a tw-animate-css animation ended
  (`animate-in duration-100`, as on every shadcn Dialog, Popover, Select and
  Tooltip), the style pass that dropped it started a second, invisible
  transition of `opacity`, `transform` and `filter`, from the animation's
  last frame to the element's own value. The New issue dialog drew for
  100 ms more after each open. A browser starts none: an animation that has
  ended adds nothing to the style a transition starts from. Fixed in Sepal's
  copy of blitz-dom (change 16 in its `PATCH.md`); a change of the
  element's own value in the pass an animation ends still transitions, now
  from the element's value rather than the animation's last frame. Not
  covered: an animation whose last keyframe differs from the element's
  value and that has no fill still transitions from that keyframe.

### Forms

- **A form can be submitted.** A click on a submit button (a `<button>`
  without a `type`, `<input type="submit">`), on one outside the form that
  names it with `form="id"`, and Enter in a field send the form a
  cancelable `submit` event with the button as `event.submitter`. Enter
  presses the form's first submit button; a form without one is submitted
  when it has a single field. A reset button sends `reset` and puts back
  what the user typed and ticked. In every app, with or without the DOM
  layer. Before, no `submit` or `reset` event was ever sent.
- **`new FormData(form, submitter)` reads the form:** text fields,
  textareas, selects (`multiple` too), checkboxes and radio buttons when
  ticked, hidden fields, and the submitting button's own name and value;
  nothing for a control that is disabled or has no name. It returned an
  empty `FormData`.
- **The DOM layer has what SvelteKit's forms read:** `cloneNode()` on
  every node; a form's `requestSubmit()`, `submit()`, `reset()`,
  `elements`, `length`, `method`, `action`, `enctype`, `target` and
  `noValidate`; a button's `formAction`, `formMethod`, `formEnctype`,
  `formTarget` and `formNoValidate`; a control's `form`, `name` and
  `type`; and `SubmitEvent`. SvelteKit's router takes a GET form and
  navigates, and `use:enhance` takes a POST form: both threw on
  `HTMLFormElement.prototype.cloneNode`.
- **A checkbox's `checked` follows the user.** After a click it kept what
  the attribute said, and `value` read `"true"` or `"false"`. A checkbox
  or radio button without a `value` has `on`, `:checked` in a selector
  matches what is ticked now, and a control's `value` follows typing when
  the page has no `input` listener of its own.
- **A reset puts back what the user changed.** A control goes to its
  `defaultValue` or `defaultChecked` when it has one, and otherwise to what
  it held before the user's first edit since the last reset; one that
  nobody edited is left as it is. `bind:value` follows, as in a browser,
  and no `input` event is sent.
- **Two warnings, each once per form.** A form whose controls have
  `required`, `pattern`, `min`, `max`, `step`, `minlength` or `maxlength`
  is submitted as it is: Sepal does not enforce them yet, and says so
  unless the form has `novalidate`. And a submit that no listener takes
  loads nothing, where a browser would load the form's `action`.
- Not there, see the README's "Forms": validation, a list for a
  `<select>`, file inputs.

### Breaking: a node's `type` and `name` are `kind` and `tag`

`BlitzNode`, what an attachment, an action or `bind:this` hands over, had
`type` (`'element'`, `'text'`, …) and `name` (the element's name). An
`<input>` has a `type` and a `name` of its own, which SvelteKit reads, so
the node's are now `kind` and `tag`. Code that read `node.type ===
'element'` or `node.name` has to change. `nodeName` is as before. With the
DOM layer, `type` and `name` are now the DOM's (`'checkbox'`, the `name`
attribute), and `nodeType`, `tagName` and `localName` are as before.

## 0.3.0-alpha.1 (2 Dec 2026)

### An app's host takes `sepal` from crates.io

- **`sepal native init` names crates.io's `sepal`, pinned to the release:**
  `sepal = { version = "=<version>", features = ["screenshot"] }`. Sepal's
  five patched crates still come from the release's tag. A plugin from
  crates.io names the same `sepal`, so **`sepal add watch` works**, as does
  any plugin published there. 0.3.0-alpha.0 took `sepal` from the
  repository's tag, which to Cargo is another crate than crates.io's: a
  build with a plugin from crates.io stopped on `expected Plugin, found
  sepal::command::Plugin`.
- **`sepal native update` moves a `native/` written by 0.3.0-alpha.0 or
  before** to that line, together with the tag of its patched crates. Dev
  and `bundle` ask for it, as after any upgrade of sepal: a `native/` whose
  `sepal` or whose patched crates are another release's does not build.
- **A new `native/` starts on the versions calyx was built with.** `sepal
  native init` writes `native/Cargo.lock` from the host's own lock, which
  the `sepal` package now carries (161 KB). Without one, cargo resolved on
  the day of the first build, to whatever was newest: 26 crates newer than
  calyx's on the day 0.3.0-alpha.0 came out. Cargo completes the file on
  the first build and keeps it. `sepal native update` writes the new
  release's lock over it and says so: crates only the app has are resolved
  again by the next build, and the lock as it was is in git.
- **A plugin started with `pnpm create sepal --plugin` names `sepal` from
  crates.io by a caret,** one 0.x line of it, in its crate and in its
  package's peer range. Its README says what that means: each new minor of
  sepal needs a release of the plugin.
- **Every build of a `native/` printed `error: extra comma in inline
  table`,** pointing at a `Cargo.toml` in cargo's checkout of the
  repository, and went on. It was the plugin template's manifest, whose
  placeholders are not TOML: cargo reads every `Cargo.toml` in a repository
  it takes crates from. The template's has another name there now. An app
  on 0.3.0-alpha.0 keeps the line: its patched crates come from that tag.
- **The release publishes the `sepal` crate itself,** to crates.io before
  the tag and npm, so that the crate exists when the `sepal` package that
  names it does. The first version, 0.3.0-alpha.0, was published by hand.
- **The crate lets docs.rs build its pages.** docs.rs builds a crate
  alone and without the network, so nothing can hand it the patched
  crates, and 0.3.0-alpha.0's attempt to (arguments in the manifest)
  failed there; they are gone. The build script now goes on, with a
  warning, when docs.rs says it is docs.rs (`DOCS_RS`): rustdoc does not
  check function bodies, so the stock crates are enough for the API's
  pages. Any other build without the patched crates stops as before. The
  crate's "Documentation" link stays on the README's section on an app's
  own host until docs.rs has built a page.

## 0.3.0-alpha.0 (1 Dec 2026)

### Breaking: an app is a web build, loaded from index.html

A Sepal build is what a web build is: `dist/index.html`, the ES module
chunks it loads, its stylesheets, fonts and static files, and `app.json`
for the host. The host parses the page, runs its scripts as a browser
does, and loads modules, stylesheets and fonts from the app folder only.
There is no `app.js` any more.

A SvelteKit app uses SvelteKit's own plugin, given its options through
`withSepal()`, with Sepal's adapter, `sepal/adapter`, and `sepal()` after
it. SvelteKit's output is written as SvelteKit writes it, with its
default split build: a route's code is read when it is first opened.
`sepalKit()` is gone; for one release it throws, showing the new setup.

To move a SvelteKit app:

| Before | Now |
|---|---|
| `plugins: [sepalKit()]` from `sepal/sveltekit` | `plugins: [sveltekit(withSepal({ adapter: adapter() })), sepal()]`, with `sveltekit` from `@sveltejs/kit/vite`, `adapter` from `sepal/adapter` and `sepal`, `withSepal` from `sepal/vite` |
| `sepalKit({ kit: { … } })` | the same options in `withSepal({ … })` |
| `sepalKit({ out })` | `adapter({ out })` |
| options set by hand: nothing | `compilerOptions.experimental.customRenderer: 'sepal/renderer'`, `version.pollInterval: 0` and `sepalPreprocess()` from `sepal/vite`, last in `preprocess`; `sepal()` stops the build naming `withSepal()` when one is missing |
| `dist/app.js`, `dist/app.css` | `dist/index.html` and `dist/_app/` |

To move an app without SvelteKit:

| Before | Now |
|---|---|
| the module in `entry` (default `src/main.ts`) | `index.html` next to `vite.config.ts`, with `<script type="module" src="/src/main.ts"></script>`; `sepal()` says so when it is missing |
| `entry` in `sepal.config.ts` | gone |
| `dist/app.js`, `dist/app.css` | `dist/index.html`, `dist/assets/` |

Also:

- **An unknown permission key now stops the app at launch.** A key the
  host does not read used to be ignored, so a typo (`clipbaord: true`)
  quietly meant "not allowed"; now it is an error naming the key, as a
  value of the wrong type already was. If the key is a plugin's, the app
  needs a `native/` build that adds the plugin.
- **`invoke(name, args)` from `sepal/native`** calls a command written in
  Rust, from the page or the stem: the app's own, or a plugin's, gated by
  the plugin's permission key. They come from an app's own host,
  `sepal::App::new().plugin(…).command(…).run()`, which an app with
  `native/` builds (below); the prebuilt calyx has none.
- **`on(name, listener)` from `sepal/native`** hears events a command or
  plugin sends from Rust (`call.events().emit(…)`), in the page or the stem,
  and returns a function that stops listening. A plugin's events need its
  permission key, as its commands do. When events come faster than the app
  takes them, the listener is told how many were dropped, where they were.
- **A module imported again after its import failed no longer aborts the
  app when it ends.** A module graph whose linking failed (an import of a
  name the other module does not export) and was imported again kept
  references QuickJS-ng no longer used, and freeing the engine then
  stopped the process on QuickJS's own check. The same happened when an
  app's server code was stopped within milliseconds of its start.
- **An installed update starts once the old version has ended.**
  `updater.install()` used to start the new version first and then exit;
  now the old one ends as `app.quit()` ends it (its stem stopped, its
  plugins torn down) before the new one starts, so the two never run at
  once.
- **Plugins: `sepal add`, and the first one, `sepal-watch`.** `sepal add
  watch` installs a plugin's package, adds its crate to `native/` and its
  line to `native/src/plugins.rs`, and its key to `sepal.config.ts`; a name
  that is not a plugin goes to `sv add`. `sepal check` says whether the
  plugins, `native/` and `permissions` agree. `pnpm create sepal --plugin
  <name>` starts a plugin of your own. `sepal-watch` watches files and
  folders (`watch(path, { dir, recursive, ignore }, callback)`) under
  `permissions.watch`, scoped like `fs`, with no polling: each path once a
  batch, as what it became, and a save is a `modify`. `ignore:
  ['node_modules', 'target', '.git']` leaves folders and files of those
  names out, unlisted and unreported: this repository's checkout is
  330,000 entries with them and 5,500 without. The config's `Permissions`
  type is now an interface a plugin's package adds its key to
  (`sepal/permissions`).
- **Plugins from crates.io work from the next release, `sepal add watch`
  included.** This release's `native/` takes `sepal` from the repository's
  tag and a plugin from crates.io takes it from crates.io, and to Cargo
  those are two crates whose types do not fit each other. Until then
  `sepal add watch` stops at installing `sepal-watch`, which is not on npm
  yet, and changes nothing. A plugin by path works now: one in your
  repository, or one started with `pnpm create sepal --plugin`.
- **An app can build its own host: `native/`.** `sepal native init` writes
  a Rust crate that builds calyx with the app's own commands and plugins
  (`sepal::App`). With it, `vite build --watch` builds that host first and
  rebuilds it when `native/` (or a crate it has by path) changes, and `sepal
  run`, `screenshot` and `bundle` use it. Every app on a machine shares one
  Cargo build directory, so the first build takes minutes and the next app's
  seconds. It needs Rust 1.95 or later; without it, dev says what to install.
  `sepal native update` moves `native/` to a new release of sepal, which dev
  and `bundle` ask for when it names an older one. The shared cache is about
  5 GB per Rust compiler; a build removes another compiler's after 30 days
  unused, and `sepal native clean` removes it all.
- **Every `.app` carries the third-party notices.** `sepal bundle` put the
  host binary in the bundle without `THIRD-PARTY-LICENSES.txt`, which the
  licences of the crates inside it ask to travel with it (Stylo's, MPL-2.0,
  also asks that its source can be found). It is now in
  `Contents/SharedSupport/`, sealed by the signature with the rest. A
  signed bundle (`--sign`, `--notarize`) stops without it; an unsigned one,
  for this machine, says so and goes on.
- **The `sepal` crate refuses to build without Sepal's patched crates.**
  Built against the stock `blitz-dom`, `anyrender_vello_hybrid`,
  `vello_gpu`, `wgpu-hal` or `rquickjs-sys` from crates.io, it would lose
  their fixes without a word; it now stops, printing the
  `[patch.crates-io]` lines to add, the ones `sepal native init` writes.
  The prebuilt hosts do not change.
- **The `sepal` crate is ready for crates.io**, and `sepal-watch` with it;
  neither is published yet. The crate carries what it compiles in
  (`AsyncLocalStorage` for the stem moved into it from the npm package,
  which never loaded it), a README and the licence, and says the Rust it
  needs (`rust-version`). `App::load` is hidden: it returned a type from a
  hidden module. What is documented (`App`, `Plugin`, `Call`, `Setup`,
  `Events`, `Emitted`, `Settings`) is the API; anything else can change in
  any release.
- **`sepal check` names a plugin written for another sepal.** A plugin's
  package says which sepal it fits in its peer range, a caret (one 0.x
  line), the same as its crate's requirement; an installed plugin whose
  range does not accept the installed sepal is named, with both, before
  cargo fails to find a sepal for both. `sepal-watch`'s peer range was the
  exact version and is a caret now.
- **Building a host needs Rust 1.95**, not 1.91: the keychain's crate on
  Linux (oo7) asks for it, and the `sepal` command now checks for the same
  release on every OS.
- **The prebuilt hosts are smaller, with more in them.** They are built
  with fat LTO in one codegen unit (the new `dist` profile), a quarter
  smaller than the same code built as before and as fast in the headless
  bench. With everything this release adds: darwin-arm64 19.2 MB (it was
  26.2 in 0.2.0-alpha.0), darwin-x64 21.2 MB (27.2), linux-arm64-gnu
  25.0 MB (30.5), linux-x64-gnu 28.5 MB (33.4). Each must stay under
  30,000,000 bytes, and the release stops above that: linux-x64-gnu, the
  largest, is 1.5 MB under it.
- **`calyx app.js app.css` is gone.** `calyx dist` runs an app from its
  folder, and `calyx --bundle` packs one that has an `index.html`. It
  replaces a bundle Sepal made, from this release or an earlier one (dev
  keeps one in `node_modules/.sepal`, for the app's name and icon in the
  Dock), and still never one it did not make.
- **Relative `fetch` URLs resolve against `http://app.localhost/`**, the
  page's address, and the host answers that origin from the app folder:
  `GET` and `HEAD`, a content type by extension, a 404 for a missing file
  or a path that leads out of the folder. No `permissions.http` is needed
  for it, and it never reaches the network. `fetch('not a url')` is now a
  404 instead of an error.
- **A minimum window size:** `window.minWidth` and `window.minHeight` in
  `sepal.config.ts` say how small the window can be made, for a layout
  that cannot work below some size. The window never opens smaller. The
  Tracker sets 720 x 520.
- **The title needs no permission.** `document.title` and
  `<svelte:head><title>` set the window's title without
  `permissions.window`, as a page's title on the web; so does
  `setTitle()` from `sepal/window`. The other window calls still need it.
- **Nothing loads from the network but `fetch`.** A script, stylesheet,
  `modulepreload` or font from `http(s)://` stops the build, with what to
  do instead (Fontsource for fonts); the host refuses them as well. What
  the host leaves out of a page (`on*` attributes, iframes, import maps,
  `document.write`) is warned about at build time.
- **`sepalKit()` throws**, with the new setup in its message.
- **A `<link rel="stylesheet">` the app adds gets a `load` or `error`
  event**, as Vite expects for a chunk's styles. `document.currentScript`
  is the running classic script's element.
- **Sepal's runtime goes first in the modules `index.html` loads**, whatever
  order the app imports in, so that its fixes for QuickJS are in place
  before Svelte's runtime keeps its own copy of what they fix. (`bind:`
  through `{...rest}` props broke when Svelte was imported first.)
- **Selectors that end in a tag do not walk the page** in the DOM layer,
  and URL parses are cached: SvelteKit's split build looks for
  `meta[property=csp-nonce]` several times a navigation.
- **A list scrolled down no longer takes clicks meant for what is above
  it.** Rows scrolled out of the top of a scroll box were still hit where
  they would have been, under the buttons drawn there; in the counter
  example "start timer" stopped working once the list was scrolled a little.
  A box that clips its overflow now clips clicks too (a Blitz patch).
- **A crash when an element came and went within one turn is fixed.** A
  form control, `<style>` or `<title>` that was added and garbage-collected
  before the turn ended (rare on QuickJS, seen on V8) stopped the app with
  "invalid SlotMap key used"; the host now frees such nodes after Blitz has
  finished with them.
- `sepal`'s peer range for `@sveltejs/kit` is now `>=3.4 <3.5`, the
  versions `sepal()`'s edits to SvelteKit's client were tested with, and
  the starter asks for `~3.4.0`. CI builds the starter against the newest
  SvelteKit once a day, when there is one newer than the lockfile's
  (`kit-latest`, allowed to fail); the range goes up once that passes.

### Five more desktop APIs: the system, settings, programs, the keychain, notifications

Each is off until its key is in `permissions`, as the others are, and the
page and the server code both have it. `examples/desktop` has a button for
each.

- **`sepal/os`: `info()` and `env(name)`.** `info()` gives the platform,
  the architecture (`arm64` or `x64`), the system's name and version, the
  user's locales, the host name and whether the system is in dark mode
  (on macOS; `null` on Linux for now), under `permissions.os`. `env(name)`
  reads an environment variable the app lists by name (`os: { env:
  ['EDITOR'] }`); `os: true` opens none of them, since they often hold
  tokens. A bundle opened from Finder has launchd's environment, not the
  shell's: a variable exported in a shell profile is there in dev and
  `null` in the shipped app.
- **`navigator` in every app**, with no permission: `navigator.language`
  and `navigator.languages`, the user's locales (`en-US` when the system
  names none), and `navigator.platform` (`MacIntel`, `Linux x86_64`).
- **`sepal/settings`: `get`, `set`, `remove`, `all`, `onChange`.** The
  app's own store, any JSON value by key, under `permissions.settings`:
  `settings.json` in the app's data directory, at most 1 MB, written whole
  before `set` resolves. The page, the server code and the app's Rust
  (`call.settings()`, `setup.settings()`) share it, and `onChange` hears
  what the others change. Two running instances of one app overwrite each
  other's settings.
- **`sepal/process`: `spawn`, `run`, `which`.** Runs the programs
  `permissions.process` lists, by name or absolute path, with no shell:
  the arguments reach the program as they are. `run` waits for the end and
  gives the output (up to 1 MB); `spawn` gives it as it comes (`onOutput`),
  with `write`, `close`, `kill` and `exit`. Output is text. macOS and
  Linux.
  - A name is looked for in the app's `PATH` and then in the usual install
    folders (Homebrew's, `/usr/local/bin`, `~/.cargo/bin`, the shim
    folders of Volta, mise, asdf and others), because a bundle opened from
    Finder has only the system's `PATH`. Dev warns about a listed name the
    bundle would not find, or would find as another file. nvm is not
    covered.
  - A child is killed, with everything it started, when the page or the
    server code that started it goes.
  - A list that names a shell or a script runner (`sh`, `node`, `npx`, …)
    allows everything, as `true` does: the build, `sepal check` and dev
    warn.
- **`sepal/secrets`: `getSecret`, `setSecret`, `deleteSecret`.** Tokens
  and passwords in the OS's keychain, under `permissions.secrets`: strings
  up to 64 KB, kept under the app's id, with no way to name another
  app's. The login keychain on macOS; on Linux the Secret Service (GNOME
  Keyring, KWallet), or the Secret portal inside Flatpak, and with neither
  the call rejects: a secret is never written to a file in the clear. On
  macOS an item belongs to the code signature that stored it, so sign
  what you ship with a real identity (`--sign`, or `SEPAL_SIGN`): signed
  ad hoc, every update is another program, and its users are asked for
  their password.
- **`sepal/notifications`: `notify`, `onClick`, `permission`,
  `requestPermission`.** The system's notifications, a title and a body,
  under `permissions.notifications`. A click comes back with the `data`
  given to `notify()` (any JSON up to 4 KB); a click nobody hears yet is
  kept for the first `onClick`, and on macOS a click in Notification
  Centre starts the app when it is not running. macOS asks the user the
  first time, or when `requestPermission()` says, and `notify()` does not
  settle while that prompt is unanswered; the app has to run from a
  bundle, which dev, `sepal run` and `sepal bundle` make. On Linux the
  desktop's notification server shows them (the portal inside Flatpak),
  nothing asks, and a click after the app quit is lost. No buttons, sounds
  or images yet.
- **Dev is its own app to the system.** What the `sepal` command runs from
  the project (dev, `sepal run`, `sepal screenshot`) keeps its secrets
  under `<id>.dev`, on every OS, and on macOS dev's bundle has that id: it
  is allowed or refused notifications apart from the installed app, and
  neither reads the other's secrets. Log in again in dev. Dev's bundle is
  signed (ad hoc, or with the identity in `SEPAL_SIGN`) and holds the
  host, the app's name and its icon, not the page, so a new build of the
  app is the same program to macOS.

### Modules load as QuickJS bytecode

After every build, calyx compiles each module of the app folder to
QuickJS bytecode, `x.js.qbc` next to `x.js` (`calyx --compile <dist>`;
the adapter and `sepal()` run it, dev included), and the host loads that
instead of parsing the module. The Tracker's page starts 19 to 20 ms
sooner, uses 23 ms less CPU to settle and 5.5 MB less RAM, and idles at
7.0 ms of CPU in 20 s instead of 11.4 (`compare/results/bytecode.md`).
First visits to a route barely move: there was little to compile.

What changes for apps:

- **`Function.prototype.toString` returns the `[native code]` form for
  app code.** The bytecode has no source text. Error stacks keep their
  file, line and column.
- **The app folder about doubles**: the `.js` files ship as well, for a
  host whose bytecode differs and for V8 hosts, which load only them.
  The Tracker's goes from 972 KB to 1,964 KB.
- **A build takes the compile longer**: 38-41 ms for the Tracker's 45
  modules. Without a calyx for the machine, or with one from before
  `--compile`, the build says so and the app loads its JavaScript.
- **Bytecode is used only when it fits.** Its header names the calyx
  version, the QuickJS-ng version, the target and the module, and the
  size of the `.js` it came from (in dev, its contents too). Anything else,
  a damaged file included, loads the `.js`, and the host says why. It is
  read only from the app folder.
- **`calyx --bundle` compiles again** inside the bundle, with the binary
  it bundles.

### Navigation in SvelteKit apps is faster

After every navigation SvelteKit walks the page for its links, to set up
preloading, and for `[autofocus]`. The DOM layer now resolves a link's
`href` once per attribute and page, builds a selector's test once instead
of matching it from scratch on every element, and makes a `URL`'s
`searchParams` only when it is asked for. SvelteKit's look at each link
went from 16.3 to 7.3 µs; in the Tracker the turn that renders the Board
is 5.5 ms shorter and Issues' 3.2 (`compare/results/nav-cost.md`).

- `searchParams` on the DOM layer's `URL` is no longer an own property of
  each URL, as in browsers and Node: `Object.keys(url)` no longer lists it.

### Screens drawn for the first time are faster

QuickJS-ng 0.16.2 put Map and Set keys that are numbers, objects or
symbols in a few of a table's buckets: node ids 1 to 10,000 fell in 64 of
8,192, and the renderer keys its node maps by id. The host now carries a
patched copy of `rquickjs-sys` (`crates/rquickjs-sys`) whose hash spreads
every key but a string over the buckets. In the Tracker the turn that
renders the Board for the first time is 21 ms shorter, Insights' 6 ms and
Issues' 5 ms (`compare/results/alloc.md`). A Map or Set of 10,000 integer
keys is 27 times faster to fill and search, one of objects 7 times.
Start-up, idle, memory and the host's size do not change.

Upstream fixed it in quickjs-ng #1931, which no release has yet; the
patched copy goes once rquickjs ships one that does.

### Files and `fetch` start while the window opens

A host call made while the app starts used to wait until the window
existed. Now only calls that need the window wait for it: window
controls, dialogs and the clipboard. Reading a file, `fetch`, opening a
link and the updater start as soon as the app asks, while the window is
being created. Their answers reach the app on its first turn in the
window, as before, so a call the app makes only once another has been
answered starts there too. The Tracker reads its fixture that way and
starts as fast as before (`compare/results/early-calls.md`).

### The window opens sooner, with the app's data in its first frame

Start-up no longer does everything on the UI thread, one thing after
another. The system's fonts are listed on a thread while the event loop
is made, and the GPU device and the renderer's pipelines are made on
another; the page's first turn, which delivers the answers to calls made
at start-up, runs as soon as the window exists instead of after macOS has
shown it. In the Tracker the window is on screen 16-17 ms sooner, its
first frame 21-23 ms sooner, and that frame now has the issues in it
(`compare/results/startup-parallel.md`). Idle and memory do not change;
the host is 33 KB larger.

### The stem: a thread for an app's server code (experimental)

The host can now run an app's server code inside the app: `_server/index.js`,
on a second JavaScript engine on its own thread (the stem), started at
launch when `app.json` says `server: true`. The module hands `serve()` from
`sepal/stem` a handler that takes a `Request` and returns a `Response`.
**`serve()` is experimental:** what puts an app's code there (SvelteKit's
own server, or functions of Sepal's own) is not decided, and its shape may
change with that. No build writes `_server/` yet, and a SvelteKit build
with server files still stops, now saying they are not supported yet.

- **Routing is one rule:** a `GET` or `HEAD` of a file in the app folder
  is answered from the folder, as before; in an app with server code,
  every other request to its origin goes to the stem, with
  `Origin: http://app.localhost` as a browser would send it. The page can
  neither load nor fetch `_server/`.
- **In-process, in `Request` and `Response` shape:** no sockets, no ports.
  Responses stream to the page chunk by chunk, and the server code's body
  is read only as fast as the page reads it (at most 256 KB on its way).
  In a `text/event-stream`, keep-alive comments between events are
  dropped, so an open stream does not wake the page; cancelling
  `response.body` cancels the stream at its source.
- **Failures stay contained:** a handler that throws gives the page a 500;
  server code that throws while it loads makes every request fail with
  what it threw, and the app goes on.
- **One manifest:** the server code may do what the app's `permissions`
  allow the page, nothing more, and has the web platform's classes,
  `console`, timers and `AsyncLocalStorage` (`node:async_hooks`), and no
  other Node builtin. Its thread sleeps until something arrives or one of
  its timers is due.
- **Lifetime:** the stem stops when the last window closes; a script still
  running is interrupted, and the window waits for it at most half a
  second. `background: true` in `app` keeps the app and its server code
  running with no window, until `quit()` from the new `sepal/app` (which
  needs no permission).
- **No cookie jar yet:** `Set-Cookie` from the server code is ignored, and
  hidden from the page's JavaScript.
- Cancelling `response.body` now tells the host to let the body go, for
  every `fetch`.

An app with server code starts as fast as one without and idles the same,
with no wake-ups from the stem; it takes 1.2 MB more RAM. The host grows by
149 KB (`compare/results/stem.md`).

### The Fetch API in full, streams and FormData, in every app

Every app now has the web platform's classes that are not ECMAScript, not
only apps with the DOM layer: `URL`, `URLSearchParams`, `TextEncoder`,
`TextDecoder`, `AbortController`, `AbortSignal`, the streams
(`ReadableStream`, `WritableStream`, `TransformStream`, from
web-streams-polyfill) and `Blob`, `File`, `FormData` (from formdata-node).
`fetch` resolves as soon as the headers arrive, and `response.body` hands
over the body as it comes in. `Request` and `Response` read and take every
kind of body (strings, bytes, `Blob`s, `FormData` with files, form
parameters, streams), with `clone()`, `Response.json`, `redirect` and
`error`; `AbortSignal` stops a request; `Headers.getSetCookie()` keeps
each cookie apart, and headers iterate in name order. `btoa` and `atob`
too, on V8, which has neither (QuickJS-ng has both).

- **`FormData`, `Blob` and `File` are there in SvelteKit apps and
  `dom: true` apps too.** They resolve packages with the `browser`
  condition, and formdata-node's browser entry re-exports the browser's
  classes, which the engine does not have: those apps got `undefined` for
  all three. `sepal()` now always takes formdata-node's own.

The app's JavaScript grows by up to 90 KB (the counter; the Tracker by
77 KB), the host by 17 KB. Start-up and idle do not change
(`compare/results/backend-a.md`).

Underneath, for SvelteKit's server code later: a value that follows the
code through `await`, promise callbacks, microtasks, timers and host
calls, on both engines (QuickJS-ng with a backport of quickjs-ng #1920,
V8 natively), and `AsyncLocalStorage` on it.

## 0.2.0-alpha.0 (25 Nov 2026)

### Breaking: SvelteKit is the only router

Sepal's built-in router is gone, and with it `sepal/router`,
`sepal/navigation`, `sepal/state`, `sepal/ambient`, `virtual:sepal/routes`
and the preset's `router` option. Pages in `src/routes` are now always a
SvelteKit app, built with `sepalKit()`. `create-sepal` makes only the
SvelteKit starter, and its `--router` option is gone. An app with
`src/routes` and no `src/main` that still uses `sepal()` stops at build
time and says what to do.

To move an app from the built-in router:

| Before | Now |
|---|---|
| `sepal()` in `vite.config.ts` | `sepalKit()` from `sepal/sveltekit`, with `@sveltejs/kit` 3.4 or later in `devDependencies` |
| nothing | `src/routes/+layout.ts` with `export const ssr = false;`, and SvelteKit's `src/app.html` (copy the starter's) |
| `import { error, redirect } from 'sepal/router'` | `import { error, redirect } from '@sveltejs/kit'` |
| `$app/navigation` and `$app/state` from Sepal (`sepal/navigation`, `sepal/state`) | SvelteKit's own `$app/navigation` and `$app/state`; `page.url` is a real `URL` |
| `back()` and `forward()` from `$app/navigation` | `history.back()` and `history.forward()` |
| `"types": ["sepal/ambient"]` and `paths` in `tsconfig.json` | `"extends": "$app/tsconfig"`, and `svelte-kit sync` before `svelte-check` |
| `$lib/…` | `#lib/…` with the file's extension (`'#lib/format.ts'`), declared in `package.json`: `"imports": { "#lib/*": "./src/lib/*" }` |
| `dom: true` in `sepal.config.ts` | not needed: `sepalKit()` always loads the DOM layer |
| an unknown path showed the root `+error.svelte` | add `src/routes/[...path]/+page.ts` that throws `error(404, …)`; without it `goto` rejects and a link does nothing |
| `router: { entry }`, your own router over `virtual:sepal/routes` | `entry` in `sepal.config.ts` with `sepal()`; there is no generated route table |
| `router: false`, `router: { dir }` | gone: `sepal()` no longer reads `src/routes` |
| `pnpm create sepal --router …` | `pnpm create sepal` |

Apps without routes (`src/main.ts`, `sepal()`) do not change; the `$lib`
alias stays for them.

### Also in this release

- **`requestAnimationFrame` runs on the window's frames.** It was a 16 ms
  timer. Callbacks now run when the window draws its next frame, before it
  lays out and paints, all with that frame's timestamp; a window draws
  frames for them only while one is queued, and none while it is hidden or
  minimised, when they wait. A SvelteKit link, which waits for a frame and
  then a `setTimeout(0)`, follows sooner: opening an issue in the Tracker
  takes 19 ms instead of 35.
- **`performance.now()` is on the same clock as timers and frame
  timestamps**, on both engines. In QuickJS it was a clock of its own.
- **A timer that is already due runs in the next turn**, without waiting
  for the timer thread. From the sixth nested timer on, `setTimeout` and
  `setInterval` wait at least 4 ms, as in browsers: a chain of
  `setTimeout(fn, 0)` no longer runs as fast as the host can turn.
- **Server code stops a SvelteKit build.** `+page.server.*`,
  `+layout.server.*`, `+server.*`, `hooks.server.*` and `*.remote.*` files
  used to build and then never run. They need the backend thread, which
  Sepal does not have yet, and the build now says so.
- **No hourly version check.** SvelteKit 3 polls for a new version every
  hour by default: a wake-up on a timer in an idle app, and a request
  nothing answers. `sepalKit()` sets `version.pollInterval` to 0 unless the
  app sets it.
- **`app.js` runs in strict mode** under `sepalKit()`, as the ES module it
  was built from. As a sloppy script, a minified app could break on V8.
- **SvelteKit's route announcer no longer takes clicks.** It is a 1px box at
  the top left whose text overflows it, and Blitz hit-tests overflowing
  text. After the first navigation it took clicks on whatever was drawn
  under it.
- **The SvelteKit starter starts in a browser too.** The comment in its
  `src/app.html` named SvelteKit's body placeholder, so SvelteKit put its
  start script into the comment. Sepal found it anyway; a browser would not.
- **`sepalKit()` no longer uses `builder.rimraf`**, which SvelteKit 3.4
  deprecates.
- **The Tracker** (`examples/tracker`) is a SvelteKit app, and so is the
  Tauri build in `compare/`, from the same source. Its bundle is 30 KB
  smaller: `tailwind-variants/lite` leaves the class merging to `cn()`.

## 0.1.0-alpha.2 (24 Nov 2026)

- **`fetch` in SvelteKit apps.** `Request`, `Headers` and `Response` are
  globals now, next to `fetch`, which also takes a `Request`. SvelteKit's
  client checks `instanceof Request` on every fetch, so until now every
  `fetch` in a SvelteKit app failed with "Request is not defined".
- **Fonts and other `url()`s in SvelteKit apps.** The adapter merges
  SvelteKit's stylesheets into `app.css`; their relative `url()`s now point
  where the files are, so `@font-face` fonts load.
- **`sepal run` shows the app's name on macOS,** not "calyx": like dev, it
  runs an app with a `name` from a throwaway bundle in `node_modules/.sepal`,
  which is where macOS takes the Dock and app switcher name from.
- **`#lib` in the SvelteKit starter.** SvelteKit 3 replaced `$lib` with
  `#lib`, which a project declares in package.json's `imports`. The
  starter now does, and its `src/lib/index.ts` says how to import it.
- **`calyx --version`** prints its version, the same as the npm packages it
  ships in.
- **Releases come from CI** (`.github/workflows/release.yml`): published with
  npm trusted publishing, so with provenance, tagged `v<version>`, and with a
  GitHub Release that carries these notes and the tarballs.

## 0.1.0-alpha.1

**The host comes in one package per platform.** `@ethercorps/calyx` no longer
carries every platform's binary (50 MB to download, whatever the machine).
Each binary is its own package, and the package manager installs only the one
that fits:

- `@ethercorps/calyx-darwin-arm64`, `@ethercorps/calyx-darwin-x64`,
  `@ethercorps/calyx-linux-x64-gnu`, `@ethercorps/calyx-linux-arm64-gnu`
  (`os`, `cpu` and, on Linux, `libc` set), listed by `@ethercorps/calyx` as
  optional dependencies.
- Versions are pinned exactly from `sepal` down to the binary, and the
  `sepal` command refuses a calyx binary of another version than its own
  unless `SEPAL_HOST` is set.
- A missing platform package is named in the error, with the usual causes:
  optional dependencies turned off, or `node_modules` copied from another OS
  or CPU.
- `find_host()` from `@ethercorps/calyx` returns `{ path, version }` and
  throws when there is no binary, instead of returning `null`.

**Dist-tags.** Until there is a stable release, every prerelease moves
`latest` as well as its own tag (`alpha`), so `pnpm create sepal` and
`pnpm add sepal` get the newest alpha. 0.1.0-alpha.0 stays `latest` only
until this release.

The host binary is unchanged.

## 0.1.0-alpha.0 as Sepal (24 Nov 2026)

**Renamed from svelte-blitz to Sepal.** Published as `sepal`, `create-sepal`
and `@ethercorps/calyx`; the five `@ethercorps/svelte-blitz*` packages, which
first published 0.1.0-alpha.0, are deprecated. There are no aliases. To move
an app across:

| svelte-blitz | Sepal |
|---|---|
| `@ethercorps/svelte-blitz`, `@ethercorps/svelte-blitz-vite`, `@ethercorps/svelte-blitz-cli` | one package, `sepal` |
| `@ethercorps/svelte-blitz/fs`, `/window`, … | `sepal/fs`, `sepal/window`, … |
| `@ethercorps/svelte-blitz-vite` | `sepal/vite` |
| `@ethercorps/svelte-blitz-vite/sveltekit`, `/router`, `/navigation`, `/state`, `/ambient` | `sepal/sveltekit`, `sepal/router`, `sepal/navigation`, `sepal/state`, `sepal/ambient` |
| `svelteBlitz()`, `svelteBlitzKit()` | `sepal()`, `sepalKit()` |
| `app.config.ts` | `sepal.config.ts` |
| `virtual:svelte-blitz/routes` | `virtual:sepal/routes` |
| the `svelte-blitz` command | `sepal` |
| `pnpm create @ethercorps/svelte-blitz` | `pnpm create sepal` |
| `@ethercorps/svelte-blitz-host`, binary `svelte-blitz-host` | `@ethercorps/calyx`, binary `calyx` |
| `SVELTE_BLITZ_*` environment variables | `SEPAL_*` |
| default app id `app.svelte-blitz.<name>` | `app.sepal.<name>` |

An app that sets no `id` gets a new bundle id and data directory with the
default: macOS treats it as a different app, and its old data stays in
`app.svelte-blitz.<name>`. The starters always set an `id`.

Also new: an app with no icon of its own gets the Sepal icon.

## 0.1.0-alpha.0 (23 Nov 2026)

First release, as `@ethercorps/svelte-blitz`, `@ethercorps/svelte-blitz-vite`,
`@ethercorps/svelte-blitz-cli`, `@ethercorps/create-svelte-blitz` and
`@ethercorps/svelte-blitz-host`.
