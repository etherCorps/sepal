# Sepal

Native Svelte apps, drawn by Blitz. Svelte apps in a native window with no
webview and no Node at runtime. Svelte components are compiled with Svelte's
custom renderer API and drive Blitz (a Rust HTML/CSS engine) through a
batched op buffer. JavaScript runs in an embedded QuickJS-ng. Styling is
plain CSS; Tailwind v4 works.

Read `README.md` for the architecture and `HANDOVER.md` for the current work.

## Naming

Anything people type stays plain and starts with `sepal`: the `sepal`
package and its subpaths (`sepal/vite`, `sepal/fs`, …), the `sepal`
command, `create-sepal`, `sepal.config.ts`, `SEPAL_*` variables, `sepal()`,
`sepalPreprocess()` and `sepal/adapter`. `withSepal()` is the one exception:
it wraps SvelteKit's options, and reads as that.
The host packages are the exception, because nobody types
them: `@ethercorps/calyx`, and the `calyx` binary of the `sepal` crate.

The plant words go in docs, the README and CLI messages, only where they
read naturally. Never force them into an API.

| Word | Means |
|---|---|
| calyx | the host, prebuilt or built per app |
| bud | an app |
| stem | the JS backend thread, which runs an app's server code; its folder (`_server/`) keeps a plain name |
| graft | a native plugin; in code it stays `Plugin` and `.plugin()` |
| seed | a starter template |
| bloom | the packaged app that `--bundle` produces |

Keep the standard terms: permissions, sidecar, adapter, Vite plugin. Never
use "root" as a plant word (next to permissions it reads as root access),
nor xylem or phloem (Xilem and Floem are Rust UI frameworks). Names taken
from upstream Blitz (`crates/blitz-dom`, `crates/anyrender_vello_hybrid`,
the `blitz-*` crates, "Blitz" for the engine) stay as they are.

## Brand

The logo kit is in `assets/brand/`: the logo (mark and wordmark) for light
and dark backgrounds, the mark alone, the app icon, `favicon.svg`, and PNGs
for places without SVG. The colour is `#111714`, or white on dark. Use the
files as they are: do not redraw, recolour or re-export them.
`packages/sepal/vite/icon.png` is a byte copy of `sepal-app-icon-1024.png`
(the icon for apps without one; `test/icon.test.js` checks the copy), and
`examples/sveltekit`'s `static/logo.svg` is a copy of the mark.

## Commands

```sh
pnpm install
pnpm run build              # builds every example: dist/index.html, its chunks, app.json
pnpm run test:js            # renderer against a JS mock host (fast, no Rust)
pnpm run test:host          # end-to-end headless tests (QuickJS + blitz-dom)
pnpm run check              # tsc on the package, svelte-check on the examples
pnpm run build:host         # the shipped host (--profile dist) -> packages/calyx-<platform>/bin/calyx, and its THIRD-PARTY-LICENSES.txt
pnpm run test:template      # pack the packages, create a project from the template, build and render it
pnpm release prerelease     # ask for a release: bump everything, file the CHANGELOG, commit (see release.yml)
pnpm test                   # check + all test suites
pnpm run screenshot         # CPU-render examples/counter to screenshot.png
pnpm start                  # open examples/counter in a window (needs a display)
pnpm dev                    # same, with reload on save (debug host + vite build --watch)
pnpm dev:tracker            # the same for examples/tracker. A plain `vite build --watch` in
                            # an example runs packages/calyx-<platform>'s binary, which is stale
                            # until `pnpm run build:host`: new host features are missing
pnpm run bundle             # examples/counter/bundle/Counter.app (release host)
pnpm --filter native dev    # examples/native on its own host: builds native/ with cargo first

pnpm --filter icons build # build another example by workspace name
cargo run --manifest-path crates/host/Cargo.toml --features screenshot -- \
  --screenshot out.png examples/icons/dist 640x360
```

The first Rust build takes several minutes (Stylo, wgpu, Vello). Use the dev
profile while iterating; it is already tuned in `Cargo.toml`.

The shipped host is built with `--profile dist` (`crates/host/Cargo.toml`):
release with fat LTO in one codegen unit, a quarter smaller and as fast,
but two to three times slower to build cold. Plain `--release` keeps thin
LTO. Measure size and speed on `dist`, which is what ships and what
`compare/` runs. Every platform's host must stay under 30,000,000 bytes:
release.yml's host job checks the binary it built (`scripts/host-size.js`)
and stops the release above it. Nothing checks it on pull requests, so look
at the size when a change adds crates or features.

`tests/counter.rs` reads `examples/counter/dist`, so build the bundle before
`cargo test`. The npm scripts do this for you.

## Layout

- `packages/sepal/` — the `sepal` package. `src/` is the runtime: `renderer.js`
  (node mirror, op buffer, event bubbling), `shims.js` (console, timers),
  `index.js` (`mount`, `__sb` entry points), `protocol.js` (opcodes),
  `host-call.js` (async calls to the host), `updater.js` (the update API),
  `web.js` (the web platform's globals for every app: `fetch.js` with
  `form-data.js`, `url.js`, `text.js`, `abort.js`, web-streams-polyfill and
  formdata-node, and `navigator`, from the locales the host hands each
  runtime before its first script, `__sb_host.locales`), `native.js`
  (`invoke()`: commands written in Rust; `on()`: their events, whose
  listeners are in `host-call.js`), `fs.js`, `dialog.js`, `clipboard.js`,
  `shell.js`, `window.js`, `app.js`, `os.js`, `settings.js`, `process.js`, `secrets.js`, `notifications.js` (desktop APIs; public names are camelCase),
  `stem.js` (`sepal/stem`: `serve()`, the runtime the server code runs on, and
  the stem's `__sb`),
  `forms.js` (what a form does, in every app: the `submit` and `reset`
  events and `new FormData(form, submitter)`; `dom.js` puts the DOM's
  names on it),
  `dom.js` (the opt-in DOM layer for web component libraries), `lru.js`
  (the caches keyed by text, selectors, links and URLs, each with a limit:
  an app runs for days). Runs in QuickJS: no Node code belongs here.
- `packages/sepal/vite/` — the build side. `vite.js` (`sepal/vite`:
  `sepal()`, a web build from `index.html`, and next to `sveltekit()` the
  edits to SvelteKit's client, see the `patch` table there before touching
  a SvelteKit version; `withSepal()`, SvelteKit's options for an app;
  `sepalPreprocess()`), `adapter.js` (`sepal/adapter`: SvelteKit's output
  as SvelteKit writes it, plus `app.json`), `page.js` (what a page and its
  stylesheets may load: the app folder only), `app.js` (config file,
  manifest, `compile_bytecode` and the dev window), `licenses.js` (a host
  binary's `THIRD-PARTY-LICENSES.txt`, from `cargo metadata`), `native.js`
  (an app's own host: `native init`, the release check, the toolchain
  check, the cargo build, what dev watches), `add.js` (`sepal add` and
  `sepal check`: a plugin's crate into `native/`, `plugins.rs`, its key
  into `sepal.config.ts`, edited in place with acorn, acorn-typescript and
  magic-string), `permissions.d.ts` (the config's `Permissions`, an
  interface plugins add their keys to through `sepal/permissions`: an alias
  emitted from JSDoc cannot be augmented), `head.js` and `bindings.js` (preprocessors for
  what Svelte refuses), `sveltekit.js` (`sepalKit()`, a stub that throws the
  new setup; goes a release after 0.2.0-alpha.0), `sv.js` (`sepal/sv`:
  Sepal's add-on for sv, Svelte's CLI, which `npx sv add sepal` and
  `create-sepal` run; sv loads it with nothing of sepal's installed, so it
  imports `sv`, `@sveltejs/sv-utils` and Node's modules only, which
  `test/sv.test.js` checks). All of it runs in Node.
  `icon.png` is the Sepal icon for apps without one. Pages in `src/routes`
  are always a SvelteKit app: Sepal has no router of its own.
- `packages/sepal/cli.js` — the `sepal` command. `packages/create/` —
  `create-sepal`: the starter is the project sv creates (`create()`,
  minimal and TypeScript) with Sepal's add-on applied (`add()`, the add-on
  out of `sepal/sv`): sv at one exact version is its dependency, sepal is
  not (the host and Vite's toolchain, 64 MB before a project exists):
  packed, it carries `vite/sv.js`, `vite/addons.js` and what they read of
  sepal's manifest as `./sepal`, copied by `prepack`, removed by `postpack`
  and git-ignored; a checkout has no copy and imports the workspace's
  sepal. It also writes the project's `README.md`, which the add-on never
  does. There is no template of ours. The plugin
  template (`plugin/`, `--plugin`: a crate and its npm package, sepal from
  crates.io by a caret, with the patch lines and calyx's dev profiles, and
  a `cargo test` on `App::invoke`) is copied by the same script. `pnpm
  run test:template` installs the packed `create-sepal`, creates, checks,
  builds and renders the starter, runs the add-on on a project that
  exists (below), and creates a plugin. The plugin's manifest is
  `Cargo.template.toml` here.
- `plugins/watch/` — `sepal-watch`, the first plugin: the crate (notify
  pinned at 8.2.2: 9.0's FSEvents backend wakes twice a second while a watch
  is open) and its npm package (`watch()`), released together, by hand, at
  a version of their own. The crate names sepal by a caret (one 0.x line),
  which `pnpm release` moves when a release leaves it; the package's peer
  range is the same (`workspace:^`).
  `tests/watch.rs` runs it through a dev-dependency of `crates/host`;
  `types.check.ts` checks the key it adds to the config's type.
- `packages/host/` — `@ethercorps/calyx`: no binaries, only `index.js`,
  which finds this machine's (`SEPAL_HOST` first, then the platform package
  resolved from calyx's own location) and throws, naming the package, when it
  is missing. It lists the platform packages as optionalDependencies.
- `packages/calyx-<platform>/` — `@ethercorps/calyx-darwin-arm64`,
  `-darwin-x64`, `-linux-x64-gnu`, `-linux-arm64-gnu`: `bin/calyx`, `LICENSE`
  and `THIRD-PARTY-LICENSES.txt` (which `--bundle` copies into every `.app`,
  in `Contents/SharedSupport/`), with `os`/`cpu`/`libc` so only the
  matching one installs. `scripts/build-host-package.js` fills this
  machine's; the release builds each on its own runner. A stale binary there
  is used by anything that does not set `SEPAL_HOST`; the root scripts set it
  or call cargo directly.
- All seven packages share one version; `scripts/check-versions.js` enforces
  it. Pins are exact all the way down (sepal -> calyx -> platform package),
  and the CLI refuses a calyx binary of another version than sepal's unless
  `SEPAL_HOST` is set (`test/cli.test.js`).
- Releases are CI's: a commit on main whose version is not on npm is
  released by `release.yml` (trusted publishing, no token), after its
  tests: the `sepal` crate to crates.io, the tag, npm, the GitHub Release,
  in that order. `pnpm release` (`scripts/release.js`) asks for one.
  `scripts/publish.js` publishes the packed tarballs: order, waiting for
  tarballs to download, skipping what is already up, dist-tags.
  `check-versions.js` keeps the host crate at the packages' version, which
  `calyx --version` prints, in its manifest and in the two tracked
  lockfiles that name it (its own and `examples/native`'s).
- `crates/host/` — the Rust host: crate `sepal`, binary `calyx`. Its API is
  `sepal::App` (`command.rs`: `App`, `Plugin`, `Call`, `Setup`, and the
  registry of commands; `events.rs`: `Events`, `emit()`), an app's own host with its commands and plugins;
  `main.rs` is one line, `sepal::App::new().run()`, and `cli.rs` is the
  command line every host takes (every mode: the window, `--watch`,
  `--screenshot`, `--bundle`, `--compile`, …). The other modules are `pub`
  for the tests but `#[doc(hidden)]`. `app.rs` (`AppDir`: an app folder,
  loaded: page, `app.json` manifest, icon, its commands), `bundle.rs` (macOS `.app`), `bytecode.rs` (modules
  compiled to `.qbc`: the header, and when the loader may use one), `net.rs` (resource loading:
  data: URLs and the app directory only), `updater.rs` (self-update and the
  build side of it), `api/` (desktop APIs and their permission checks), `stem.rs` (the stem:
  an app's server code on its own thread, its channel, the responses it streams;
  `async-context.js`, `AsyncLocalStorage`, is compiled in next to it),
  `js.rs` (the engine: `js/quickjs.rs`,
  or `js/v8_engine.rs` with `--features engine-v8`), `ops.rs` (apply batches), `scroll.rs` (scroll ops and reports),
  `document.rs` (`SvelteDocument`), `timers.rs`, `window.rs`, `screenshot.rs`,
  `testing.rs`, `hud.rs` (the performance overlay).
- `examples/counter/` — the tested example. `examples/icons/` — icon probe.
  `examples/shadcn/` — the DOM layer under a real component library.
  `examples/sveltekit/` — a SvelteKit app (`sveltekit(withSepal(…))`, `sepal()`).
  `examples/bind-rest/` — `bind:` through `{...rest}` with Svelte imported
  before Sepal (`tests/bind_rest.rs`).
  `examples/router-dom-probe/` — SvelteKit's router and Bits UI together,
  and its forms (`/forms`: a GET form, `use:enhance`).
  `examples/forms/` — a form with a control of each kind and no DOM layer
  (`tests/forms.rs`).
  `examples/native/` — an app with its own host: `native/` (written by
  `sepal native init` with `SEPAL_CRATES`, so by path), its command, and
  `delay/`, a plugin in a crate of its own (`tests/native.rs`, through a
  dev-dependency of `crates/host`).
  `examples/stem/` — a page and a hand-built `_server/index.js`, built by a
  second Vite config (`vite.server.config.ts`): the fixture of `tests/stem.rs`,
  not a pattern for apps. Only SvelteKit apps have a stem.
  `examples/tracker/` — the benchmark app, a SvelteKit app (docs/tracker-plan.md,
  `compare/`). `examples/quakes/` — a SvelteKit app made
  with `pnpm create sepal`: live USGS feeds over `fetch`,
  a d3-geo world map, shadcn-svelte. It needs the network, so no test runs
  it; `drive … real:4` does.

## Invariants — do not break these

0. **Host calls only queue.** `__sb_host.call` (used by `host_call()` in JS)
   pushes a request and returns; the host starts the work at the end of the
   turn, on a thread, and answers through `__sb.resolve` on a later turn. It
   must never do work, or touch the document, inside the call itself. The
   stem's calls are the same, answered on its channel; the ones that need
   the window run in the document's turn (`MainCall`).
1. **Writes are batched.** Renderer methods only append integers to the op
   buffer. Nothing calls into Rust while Svelte renders. The host pulls one
   batch per turn with `__sb.take()`.
2. **Reads never cross the boundary.** `getParent`, `getFirstChild`,
   `getNextSibling` are answered from the JS mirror. Do not add a host call to
   answer a read. **One exception, added on 22 Nov 2026 when Shivam asked for the
   Accordion to slide open, which cannot be done without it:**
   `__sb_host.measure(id)`, a forced layout as in a browser. It applies the
   pending batch, lays out and returns the node's box (and its client and
   scroll sizes), because component
   libraries change the page and measure it on the next line. It is refused
   while Blitz dispatches an event (the `RefCell` around `Page` is borrowed),
   and JS then answers from the boxes the host last *reported*
   (`SvelteDocument::report_layout` -> `__sb.layout`). Do not add a second
   exception.
3. **Node ids are allocated in JS** and never reused. Fragments have id 0 and
   never exist on the host. **One exception, added on 25 Nov 2026 when apps
   became web builds loaded from `index.html`:** the nodes the host parses
   from the page are numbered by the host, `1..n` in document order, and
   handed to JavaScript once, as `__sb_page`, before any script runs
   (`page.rs`, `page.js`). `renderer.js` builds its mirror from them and
   allocates from `n + 1`. That is the only time the host tells JavaScript
   about nodes; from then on the mirror is JavaScript's own (invariant 2).
   Do not add a second exception.
4. **`protocol.js` and `ops.rs` must stay in sync.** A new opcode needs: the
   constant in both files, the arity in `test/mock-host.js`, a case in
   `apply_batch`, and a test.
5. **`SvelteDocument::settle()` is the only place the tree is mutated** after
   startup, apart from the forced layout of invariant 2, which goes through
   the same `apply_batch`. Event handlers run synchronously inside Blitz's dispatch and are
   only safe because they write to the op buffer, not the document. The
   performance overlay's nodes (`hud.rs`) are the host's own; they too
   change only inside `settle`.
6. **Read `next_timer()` last in a turn.** Effects that run during microtasks
   can start or stop timers.
7. **No frame loop, no polling.** The event loop waits in the OS. Anything that
   wakes it on a fixed interval is a regression. `idle_turns_do_no_work` and
   `timers_wake_the_event_loop` guard this. Dev reload obeys it too: the
   host blocks on stdin, it does not watch files. A frame is drawn only when
   the page changed, a CSS animation runs, or a `requestAnimationFrame`
   callback waits for one. Layout is reported at the
   end of a turn that changed the page and after a frame the shell drew
   anyway, never on a timer. Scroll positions likewise: at the end of the
   turn that moved them. **Two exceptions:** the performance overlay, while
   it is shown, refreshes once a second through a one-shot deadline that each
   refresh sets again (`hud.rs`). Hidden, it has no nodes and sets none;
   `the_overlay_wakes_the_loop_only_while_shown` guards that. And two seconds
   after the last frame presented, one wake-up lets the renderer drop the kept
   frame, the depth buffer and a live resize's third drawable
   (`window.rs`, `IDLE_RELEASE`): once per burst of
   frames, never again until something draws. The stem's thread obeys it
   too: it blocks on its channel, at most until its next timer
   (`the_stem_sleeps_until_something_arrives`).
8. **`apply_batch` must never panic.** Batches come from app code. Unknown
   nodes and opcodes are logged and skipped. Blitz indexes node storage
   directly (`doc.nodes[id]`), so check `get_node(id).is_some()` first.

## Things that will bite you

- **QuickJS frees module-level values that no live function references.** V8
  keeps the whole scope alive, so Node tests will not catch this. Anything that
  must outlive the components (the `FinalizationRegistry`, the root node) is
  pinned through `keep_alive` on `globalThis.__sb`. A registry that is itself
  collected silently never fires.
- **The bundle must run with ECMAScript built-ins only.** No `window`,
  `document`, `fetch`, or Node globals. `test/mock-host.js` runs it in a bare
  `vm` context for this reason. QuickJS-ng does provide `performance`,
  `queueMicrotask`, `WeakRef`, `FinalizationRegistry`; it does not provide
  `console` or timers (see `shims.js`). Its `performance.now()` is on real
  time, so `shims.js` replaces the object: `performance.now()`, timers and
  frame timestamps all read the host's clock (`__sb_host.now`), on both
  engines. Animation code compares a frame's timestamp with
  `performance.now()`; two clocks make animations jump, and headless tests
  stop being deterministic.
- **`bind:` on elements is rewritten by the preset** (`packages/sepal/vite/bindings.js`)
  because Svelte refuses it for custom renderers: `bind:this` and `bind:value`
  become attachments, anything else compiles and warns. Attachments and
  actions get a `BlitzNode`, which has `addEventListener`/`removeEventListener`,
  `scrollTop`/`scrollLeft`, `scrollTo`/`scrollBy`/`scrollIntoView` and little
  else of the DOM.
- **Libraries that assume a browser fail at run time, not at compile time.**
  `dom: true` in `sepal.config.ts` loads `packages/sepal/src/dom.js`, a DOM on
  top of the renderer's tree, which is enough for Bits UI's Switch, Checkbox,
  Tabs, Accordion, Dialog, Select and Tooltip. It measures through a forced
  layout (invariant 2), except inside an event handler, where it gets the
  last reported box. The same call says for how long the node is still
  animating, which is all `getAnimations()` knows: enough for Bits UI to wait
  for an exit animation. `getComputedStyle()` is blank and there are no
  `animationend` events.
- **A measurement lays the page out only if something changed since the
  last layout** (`Page::laid_out_at`). Anything that can change the page must
  clear it: `Page::apply` does for ops that can show (`ApplyStats::visible`),
  `base_mut()` and `handle_ui_event` do wholesale. Forget one and scripts
  measure a stale page; clear it too eagerly and opening a Select costs 150
  layouts instead of 7.
- **Window builds and test builds have different features.** Every test, the
  `drive` example and the packaged binary use `--features screenshot`; `pnpm
  dev`, `dev:tracker` and a plain `cargo build` do not. blitz-shell takes
  blitz-paint with no features, so SVG and scrollbar painting come from the
  host's own `blitz-paint` dependency, which `window` must enable too. When it
  did not, windows drew no inline SVG at all while every test and screenshot
  passed. A window-only problem: check `cargo tree -e features -i <crate>`
  without `screenshot` before suspecting the code.
- **Two engines, one `JsEngine`.** QuickJS is the default. `--features
  engine-v8` builds the host on V8 instead; the whole test suite passes on
  both (`cargo test --features "screenshot engine-v8"`). Anything added to
  one wrapper has to be added to the other. V8 specifics that cost time to
  find: microtasks are set to explicit (or they run inside Blitz's dispatch),
  the isolate is only entered while in use (V8 insists isolates are left in
  reverse order, and a dev reload does the opposite), finalizers need the
  platform's message loop pumped, and a script can only be stopped from
  another thread.
- **Modules load as QuickJS bytecode** (`bytecode.rs`). After every build
  the adapter and `sepal()` run `calyx --compile` (`compile_bytecode` in
  `vite/app.js`) with `find_host()`'s binary, which writes `x.js.qbc` next to
  every module, without source text: `Function.prototype.toString` gives the
  `[native code]` form for app code, and error stacks keep file and line.
  The QuickJS loader takes a `.qbc` only when its header names this calyx
  version, QuickJS-ng version and target, the module's URL, and the `.js`'s
  size (a stat on every launch; its hash in dev); anything else, a cut file
  included, loads the `.js` and says why. **Never read bytecode from
  anywhere but the app folder**, and never from a cache: QuickJS does not
  check bytecode, and a planted file runs anything. `--bundle` compiles
  again inside the bundle with its own binary. V8 ignores `.qbc`
  (`set_modules`' bytecode argument). The examples' builds use
  `packages/calyx-<platform>`'s binary, so until `pnpm run build:host` they
  warn that it is "a calyx from before `--compile`" and ship JavaScript
  only; `tests/bytecode.rs` compiles its own copies, the Tracker included.
- **Where time goes** (measured 22 Nov 2026, see README "Performance"): turns
  are bound by JavaScript in QuickJS, an interpreter, not by Blitz. Do not
  optimise Rust before `SEPAL_TRACE=1` says layouts are the cost.
- **What GPU time costs** (measured 23 Nov 2026, driver's `accumulatedGPUTime`
  per process, the number Activity Monitor shows): at the clocks an idle app
  runs at, mostly a fixed cost per command buffer (~0.15 ms), little per pass
  and almost nothing per pixel; a 64x64 and a 2400x1600 render pass cost the
  same. wgpu submits about five command buffers a frame. Fewer frames and
  fewer submissions are what lower it, not smaller draws.
- **Where memory goes in a window** (measured 23 Nov 2026 with `footprint`):
  while frames are drawn, ~120 MB of "graphics" is Apple's GPU driver, paid
  by any Metal process on its first render pass; its first blit or compute
  work would add ~80 MB more, which the `wgpu-hal` patch avoids. macOS
  reclaims it 1-2 s after the last frame, so a memory figure means nothing
  without how long ago the last frame was. What is ours: the atlas pages,
  layer textures, a depth buffer (15 MB; without it a full repaint is ~2.5 ms
  slower) and two window surfaces (~15 MB each at 1200x800 on a 2x display).
  Two seconds after the last frame, the kept frame and the depth buffer
  are let go (`release_if_idle`, on one wake-up per burst of frames).
  On the CPU side ~36 MB of live malloc (`MallocStackLogging=1` and
  `malloc_history -allBySize` on the debug build): 12 MB QuickJS's heap, the
  rest spread thin. An unbundled host also holds its Dock icon decoded (16 MB
  "CG Image"); a bundle does not.
- **`:has()` only exists because of patch 8.** Upstream drops such rules
  while parsing. If Tailwind's `has-*` or `group-has-*` stop working after a
  Blitz update, that patch was lost.
- **Detached nodes are freed only when JavaScript collects their objects**
  (the `FinalizationRegistry` sends `DROP`). Svelte's nodes form cycles, so
  that takes a cycle collection, which an idle app never triggers: leaving a
  page of 5000 rows once kept 200k nodes and ~900 MB. The host counts what
  `REMOVE` detaches and, past `GC_AFTER_DETACHED`, collects once, a second
  later (`collect_detached` in `document.rs`). The pause is real (~250 ms
  for 200k nodes in QuickJS); fewer nodes per row is the cheaper cure.
- **Timers and frame callbacks run one per call** (`__sb.timers()` and
  `__sb.frame()` return whether they ran one) and the host runs microtasks
  in between, because libraries rely on one `requestAnimationFrame`
  callback seeing what the previous one caused. A timer already due when a
  turn ends wakes the loop at once, from the UI thread
  (`TimerWaker::set_deadline`), not through the timer thread. From the
  sixth nested timer on, a timer waits at least 4 ms, as HTML says: a
  `setTimeout(0)` chain wakes the loop about 250 times a second, not as
  fast as turns go.
- **`requestAnimationFrame` runs on the host's frames.** A turn ends by
  asking `__sb.frame_pending()`; yes sets `TurnStats::frame`, and the window
  asks for a frame. `window.rs` calls `SvelteDocument::begin_frame` on
  `RedrawRequested`, before the shell lays out and paints: every callback
  gets that frame's time, and one queued inside a callback runs in the next
  frame. Timers do not run in that turn, so a `setTimeout(0)` queued in a
  frame callback runs after the frame is painted, as in a browser. Hidden or
  minimised (`WindowEvent::Occluded`, `set_visible`), no frame is asked for
  and the callbacks wait. A callback loop that changes nothing on screen is
  paced at 60 Hz by `defer_redraw`. Headless, each 20 ms step of `doc.wait`
  is a turn and then a frame.
- **The document lives in `Rc<RefCell<Page>>`** (`document.rs`). Never hold a
  borrow of it while JavaScript runs, or a measurement silently falls back to
  old boxes. `handle_ui_event` holds one on purpose: that is what stops a
  layout in the middle of Blitz's dispatch.
- **Blitz keeps styling a node with an animation in the pass that cancels
  it,** and starts animations on `display: none` elements. The forced layout
  restyles the measured node once more for that reason.
- **Never lay out a document that has no size yet.** Blitz works out
  percentage transforms once; at 0 × 0 they stay wrong (`measuring()` in
  `document.rs` guards this).
- **Two places lay out in a window:** the shell before painting, and
  `settle()` when the app measures. They must agree on the animation time;
  `window.rs` points the shell's clock at `document::animation_clock()`.
- **Scrolling is reported, not read.** Blitz scrolls boxes itself (wheel,
  scrollbar). `JsEventHandler` notes which, without entering JS, and
  `report_scrolls` sends one `scroll` event per box at the end of the turn,
  whether or not anyone listens: its detail is where the renderer keeps
  `scrollTop`. Writes are `SCROLL`/`SCROLL_INTO_VIEW` ops, applied after the
  batch once the page is laid out (the range depends on what the batch
  added). Blitz's `get_client_bounding_rect` moves a scroll box by its own
  offset; `scroll::client_rect` undoes that for boxes the app sees. The
  viewport's scroll is not reported, and smooth scrolling is not done.
  Trackpad deltas reach blitz-shell in physical pixels and it applies them
  as CSS px; `window::logical_wheel` divides by the scale factor first.
- **Event target id 0** means "outside everything the app made". Only the
  DOM layer listens to it (`host_hooks.outside`). Key presses arrive there
  when nothing has the focus.
- **Focus has two owners that must agree.** The host moves it (a press, Tab)
  and says so with focus events; JavaScript moves it with `focus()`, which
  delivers its own events at once and tells the host with the `FOCUS` op. The
  host sends no events for a `FOCUS` op, or listeners would hear them twice.
- **On macOS Backspace is not a key press to Blitz** but a command from the
  system (`AppleStandardKeybinding("deleteBackward:")`). `doc.press` in
  `testing.rs` sends both, as a real keyboard does.
- **`preventDefault()` on `pointerup` must not cancel the click** (it does
  not in a browser, it does in Blitz). `JsEventHandler` drops it.
- **`BlitzNode`'s own fields must not take DOM names.** The node id is
  `node_id` because `id` is the HTML attribute; a collision corrupts the op
  stream without an error. What a node is and an element's name are `kind`
  and `tag`, because an `<input>` has a `type` and a `name`, which
  SvelteKit's forms read. `value` and `checked` are the exception: they
  are the DOM's, kept by the host's `input` events.
- **The host knows nothing of submitting.** Blitz's own form submission
  ends in its navigation provider, which is the dummy one. `forms.js`
  does it in JavaScript, after an event's listeners have run and none
  cancelled it (`host_hooks.acted`, called from `deliver`): a click on a
  submit or reset button, the host's or a script's, and Enter from the
  keyboard (a `BlitzEvent`; a script's `KeyboardEvent` submits nothing, as
  in a browser). For that, to keep `value` and `checked` true, and for
  links (below), three event types are always listened for: `input`,
  `click` and `keydown` enter JavaScript in every app, whether or not it
  listens. They are the user's events, not a timer (invariant 7). A
  fourth costs every app an entry into JavaScript per event: a
  `pointerup` listener for middle clicks on links was taken out for that
  (Shivam, 13 Dec 2026).
- **A link out of the app is followed in JavaScript too** (`follow` in
  `forms.js`, from the same `host_hooks.acted`): Blitz's own default for a
  click on `<a href>` ends in the same dummy navigation provider. An
  `http:`, `https:` or `mailto:` address on another origin becomes the
  host call `open()` makes (`open.open`, `permissions.open`), and a
  refusal is a `console.warn`, once per address, since nobody awaits it.
  Enter on a focused link is a click already (`activated_by` in
  `document.rs`). The middle button does nothing: Blitz sends no `click`
  for it, and a browser sends `auxclick`, which an app's click handlers
  must not hear. Addresses on the app's origin are never followed:
  SvelteKit's router cancelled that click. For a link out SvelteKit asks
  the `beforeNavigate` callbacks and, in a browser, notes `is_navigating`
  for the unload that follows; nothing unloads here, so the third edit in
  `patch` (`vite/vite.js`) takes the note out, or the next navigation
  skips the callbacks. A callback that cancels makes SvelteKit cancel the
  click, and then nothing is opened.
  **Tests click links only in apps without `permissions.open`** (the
  forms example, the router probe), so the call is refused and nothing
  opens on the machine that runs them; never grant it to a fixture.
- **A checkbox's `input` event says `"true"` or `"false"` as its value**
  (Blitz's), and a radio button's always `"true"`. `dispatch` turns that
  into `checked`, and unticks the rest of a radio group as Blitz did:
  every checkbox and radio button of that name in the page, whatever its
  form, with no event for any of them.
- **A control's `value` and `checked` attributes are not its defaults.**
  Svelte writes a control's current state as those attributes
  (`value={x}`, `checked={x}`), and the host keeps what the user typed or
  ticked under the same ones. So a reset cannot go back to them, as the
  DOM's does (`restore` in `renderer.js`): it goes to `defaultValue` or
  `defaultChecked`, which Svelte hands a custom renderer as attributes,
  and without one it undoes the user's edits, from what the control held
  before its first `input` event since the last reset. It writes the
  attribute again even when it is the value the mirror already has. A
  control with neither that nobody edited is not touched.
- **A reset sends no `input` event.** Every `oninput` would run (dirty
  flags, autosave). Svelte's own way in a browser is a reset handler per
  binding, called a tick after the form's `reset`; its `bind:` is refused
  for a custom renderer, so none of that code is in an app. What
  `bindings.js` writes for `bind:value` leaves `__on_reset` on the node,
  and `reset` in `forms.js` calls it a microtask later.
- **`test/mock-host.js` deletes the context's `console`.** V8 puts one of
  its own in every context, which prints nowhere; with it there, `shims.js`
  installed none and no test saw what the app logged.
- **A file input opens Blitz's file dialog in a window** (blitz-dom's
  `file-input`, a default feature) and shows the name, and the page is
  told nothing: no event, no path. `FormData` sends an empty file for it.
- **QuickJS gets `Object.getOwnPropertyDescriptor(proxy, key)` wrong** for
  accessors. `shims.js` wraps `Proxy` to fix it; Svelte's `bind:` through
  `{...rest}` props depends on that. V8 does not have the bug, so only the
  Rust tests see it.
- **A cycle in the tree hangs Blitz.** `insert_one` throws and `apply_batch`
  refuses the op. A script that runs for 10 s is stopped (`js.rs`), so a hang
  in JS ends with an error instead of a frozen window.
- **Svelte features unavailable to custom renderers:**
  `transition:`/`animate:`/`in:`/`out:`, `<svelte:window|body|document>`
  (`<svelte:head>` too, but `packages/sepal/vite/head.js` rewrites it),
  `css: 'injected'`, hydration, event delegation. Svelte does not bubble events
  for custom renderers; `dispatch()` in `renderer.js` does.
- **A `.svelte` file without a rune compiles in legacy mode**, where
  `<Component>` tags are resolved once and never switch. Package components
  that render other components dynamically need `<svelte:options runes />`.
- **Inline SVG is drawn without the page's CSS.** `fill="var(--land)"` in an
  SVG attribute resolves to nothing, and the shape comes out black. Give SVG
  attributes literal colours (`examples/quakes/src/lib/geo.ts`, `PALETTE`).
- **SvelteKit 3 has no `$lib`.** It is `#lib`, declared in package.json's
  `imports` (the SvelteKit starter does), and imports through it need the
  file's extension: `'#lib/format.ts'`, `'#lib/components/ui/card/index.ts'`.
  Components from the shadcn CLI or a SvelteKit 2 app import `$lib/…` and
  have to be changed. `sepal()` still aliases `$lib`, for apps without routes.
- **No `location` or `history` in QuickJS.** The DOM layer provides them
  (`dom: true`, and every SvelteKit app); code that runs without it must not
  reach for them. `URL`, `URLSearchParams`, `TextEncoder`, `AbortController`,
  the streams, `FormData` and the Fetch API are every app's (`web.js`); its
  `Event` and `EventTarget` are not, so that the DOM layer's stay its own.
- **A value follows the code through promise jobs**: `__sb_host.continuation()`
  and `set_continuation(value)`, from rquickjs-sys's second patch (QuickJS-ng
  #1920) on QuickJS and from V8's continuation-preserved embedder data on V8.
  A reaction runs with the value of where it was registered, a job with the
  value of where it was queued. The engines do not track timers and frame
  callbacks: `shims.js` captures the value when they are scheduled. Anything
  else the host calls back into JavaScript from (event dispatch, answers)
  runs with what was set outside any job. `async-context.js` builds
  `AsyncLocalStorage` on it; `tests/continuation.rs` has a test per rule.
- **The app's code runs in strict mode, and must stay that way.** It is
  ES modules, and the host loads them as modules, which are always strict.
  Only the page's inline classic scripts are sloppy, as in a browser (they
  are SvelteKit's few lines of start-up). Run as a sloppy script, the
  minified Tracker once broke on V8 only (a renderer method missing on
  Insights), and QuickJS hid it.
- **`version.pollInterval` is 0 in a SvelteKit app, and must stay so.**
  `withSepal()` sets it and throws on more; `sepal()` and the adapter stop a
  build without it.
  SvelteKit 3 polls for a new app version every hour by default: a wake-up
  on a timer, which breaks invariant 7, and a request to `app.localhost`
  that nothing answers. Updates come through `sepal/updater`.
- **SvelteKit follows a link a frame later.** Its click handler waits a
  `requestAnimationFrame`, then a `setTimeout(0)`, before it navigates: the
  next frame the host draws, and the turn after it. Headless, a link click
  needs `doc.wait(0.04)` after it settles (the frame comes in the first
  step, the timer in the second); the Tracker's and router_dom's `click()`
  do that. `goto` does not wait.
- **A box that clips its overflow clips clicks too** (blitz-dom patch 14):
  outside an `overflow: scroll`/`hidden`/`auto` box's padding box nothing
  inside it is hit, as nothing inside it is drawn there. Upstream hit
  content scrolled out of a list under the buttons above it. A test that
  clicks something out of view (a row far down a list) has to scroll it in
  first, as a user would: `SvelteDocument::scroll_into_view`, which the
  Tracker's `click()` calls when its target is not under the pointer.
  SvelteKit's route announcer (`#svelte-announcer`, a 1px `overflow:
  hidden` box whose text overflows it) took clicks at the top left before
  this; `sepal/adapter` still gives it `pointer-events: none`.
- **An unknown address needs a route in a SvelteKit app.** SvelteKit
  answers it with a page load from the server; an app has none, so `goto`
  rejects (`navigation_route_missing`) and a link changes nothing on
  screen. A catch-all `src/routes/[...path]/+page.ts` that throws a 404
  shows the error page (the Tracker has one).
- **An error page in a SvelteKit app waits for a host call.** On any page
  with status 400 or more, SvelteKit runs `updated.check()`: a `fetch` of
  `/_app/version.json`, which the host answers from the app folder on a
  thread, in real time.
  Headless, wait for an error page with `until` (`until_shown` in
  `tests/tracker/main.rs`), not `doc.wait`: under load the answer comes
  after the virtual time has passed. The same holds for anything else that
  waits on a host call.
- **sv's add-ons replace what `sveltekit()` is given when it is not an
  object written there** (sv-utils' `svelteConfig.edit`, sv 1.9.0): on
  `sveltekit(withSepal({ … }))` that is `withSepal()` and the app's options
  inside it, gone without a word (`sv add experimental` does it; so do
  `sveltekit-adapter`, `drizzle` and any community add-on that uses the
  helper). Three things stand against it. Sepal's own add-on runs after
  the official ones of the same run. `sepal add` writes the config as
  `sveltekit({ … })` for sv and puts `withSepal()` back after it, also when
  sv fails, and restores its copy when it cannot (`forward` in
  `vite/add.js`). And a config without `withSepal()` stops the build with
  one message that says so (`kit_setup_problems`), which is what someone
  gets who ran `npx sv add` directly.
- **sv is pinned in two places and a range in a third.** `create-sepal`
  depends on one exact sv, and `sepal add` runs `npx sv@<the same>` (`SV`
  in `vite/add.js`; `add.test.js` keeps them and sepal's devDependency
  equal). sepal's peer range on sv is a caret, because `npx sv add sepal`
  runs on whatever sv someone has; the nightly job runs the add-on on the
  newest (`SEPAL_SV`). The pin moves once per Sepal release, as its own
  job just before one, not when sv releases: the compatibility list and
  `sepal add`'s unwrapping are tried again on the new sv (HANDOVER, the
  release steps).
- **Server code stops a SvelteKit build** (`server_files` in
  `adapter.js`): `+page.server.*`, `+layout.server.*`, `+server.*`,
  `hooks.server.*`, `*.remote.*`, saying they are not supported yet. The
  stem is there (`stem.rs`); whether SvelteKit's server runs on it is the
  open decision below.
- **What puts an app's code on the stem is open** (Shivam, 29 Nov 2026):
  (A) SvelteKit's own server, or (B) Sepal's own `*.stem.ts` functions.
  Neither is built; both are to be tried further (HANDOVER.md, "The stem's
  API: open"; `compare/results/sk-server-spike.md` on branch
  `sk-server-spike`, kept as it is). Until then `serve()` (`sepal/stem`) is
  experimental and SvelteKit's server files stop the build.
- **Stopping the stem never holds the main thread.** `Stem::stop` sets the
  engine's `Interrupt` (a flag QuickJS's interrupt handler checks;
  `terminate_execution` on V8), sends `Stop`, and waits at most
  `STOP_WAIT` (500 ms); a thread still stuck is logged and left behind.
  `stopping_interrupts_a_handler_that_never_returns` guards it.
- **A streamed body has a window.** At most `CREDIT_BYTES` (256 KB) of a
  response is on its way to the page; past it the server code's
  `stem.chunk` call is held until the reader has taken enough
  (`stem::Window`), and only then is the stem woken (`Message::Credit`), so
  a body that never fills the window costs no wake-ups. The idle test
  (`the_stem_sleeps_until_something_arrives`) counts them.
- **There is no cookie jar.** `Set-Cookie` from the stem is dropped
  (`http::stem_response`), so `event.cookies` lasts one request. A jar
  comes when an app needs one.
- **`_server/` does not exist for the page.** `AppFolder` has two views:
  the page's, everything but `_server/` (a 404, like a missing file), and
  the stem's (`server_code()`), `_server/` and nothing else. `calyx
  --compile` reads each module through the view of the runtime that will
  load it (`Folders` in `js/quickjs.rs`); through the page's, it found no
  server code to compile.
- **A bundle's imports run before its own code.** So `node:async_hooks`
  is the host's (`stem.rs` includes `async-context.js` and serves it as
  that module), not something `sepal/stem` sets up: the server bundle's
  `import { AsyncLocalStorage } from 'node:async_hooks'` is hoisted above
  everything `sepal/stem` does.
- **Build server code for Node's conditions, not `webworker`.** With
  `ssr.target: 'webworker'`, Vite takes formdata-node's browser entry,
  which re-exports the browser's `FormData` and `Blob`; the stem has none,
  and every request with a body failed on `instanceof undefined`.
- **Requests to the stem are sent at the end of the turn that made them**
  (`http::to_stem`, from `Api::call`), not from the thread that waits for
  the answer. That keeps them in the order of the page's calls, after any
  storage change made before them (`storage.change`, `Message::Storage`).
  Nothing shares a store with the stem yet; that order is the rule for
  when one does (`localStorage`, `document.cookie`).
- **The stem runs on real time, headless too.** Tests wait for it in real
  time while the page's virtual time moves in steps (`run` in
  `tests/stem.rs`); a `doc.wait` alone moves no clock the stem reads.
- **Resolve condition.** Svelte's custom-renderer build is selected with the
  `svelte-custom-renderer` export condition (set in `vite.js`). Without it
  `svelte/renderer` resolves to a stub that throws.
- **Versions are pinned on purpose.** Blitz crates are `=0.3.0-beta.4`, winit is
  a beta, and the Svelte renderer API first shipped in 5.59.0. Check the real
  signatures in `node_modules/svelte/types/index.d.ts` (module
  `svelte/renderer`) and in `~/.cargo/registry/src/*/blitz-dom-*/src` rather
  than assuming. `anyrender_vello_hybrid 0.11` and `anyrender_vello_cpu 0.18`
  are the releases that match blitz's `anyrender 0.14`.
- **`crates/anyrender_vello_hybrid` is a patched copy too** (the window's
  renderer): glyph atlas on, `render_to_rgba` for drawing without a
  window, layer textures up to the device's limit (a full-window layer on
  a 5K display is over vello_gpu's default 4096), atlas pages of 1024 instead
  of 4096 (64 MB each), and images larger than a page in textures of their own
  (vello_gpu panics on them), no filter layer for a filter that draws
  nothing (`blur(0)`, which tw-animate-css's keyframes leave on whatever
  they animate; the element keeps its stacking context), damage tracking: each frame's drawing
  commands are diffed with the last frame's and only the changed region is
  repainted, over the last frame kept in a texture of its own
  (`SEPAL_DAMAGE=0` turns it off, `SEPAL_TRACE=1` prints each
  frame's damage), and `backdrop-filter: blur()`, drawn by composition
  from the recorded frame: what is painted before the layer, kept in a
  texture the size of the layer grown by the blur's reach, blurred into
  another and drawn inside the layer (`SEPAL_BACKDROP=0` draws none;
  `SEPAL_DAMAGE=0` none either). A frame with nothing to draw presents nothing, so nothing
  paces the next one; the host puts that redraw off to the next 60 Hz frame
  (`defer_redraw` in `window.rs`). Never sleep in the renderer for it: input
  waits behind the sleep. See its `PATCH.md`. Same rules as below.
- **`crates/vello_gpu` is a patched copy as well**: its layer textures shrink
  again once a large layer (a Dialog's backdrop) is gone, and a scene can be
  drawn at an offset (`set_root_offset`, for damage tracking). See its
  `PATCH.md`. Same rules as below.
- **`crates/rquickjs-sys` is a patched copy as well**: QuickJS-ng 0.16.2's
  Map and Set hash put numbers, objects and symbols in a few buckets, and
  the renderer keys its node maps by id; `map_hash_key` now mixes every key
  but a string. `tests/maps.rs` checks Map, Set and WeakMap semantics on
  both engines. A module linked again after its link failed (a missing
  import, or the stem's stop interrupting its loading) kept references it
  no longer used, and freeing the runtime then aborted on QuickJS's
  assertion, which is on in shipped builds: change 3 releases them
  (`tests/linking.rs`). `build.rs` reruns only on environment changes:
  after editing the C, `touch build.rs`. It goes once rquickjs ships a
  QuickJS-ng with all three changes. See its `PATCH.md`. Same rules as below.
- **`crates/wgpu-hal` is a patched copy as well**: on Apple GPUs, buffer
  clears and uploads run in render passes instead of blit encoders, because the
  first blit or compute work in a process costs ~80 MB of driver memory. A new
  use of blits (a copy kind `render_copy.rs` does not cover, a compute pass)
  brings it back; check with `footprint` while frames are drawn. While the
  user resizes a window by hand, frames are presented inside its Core
  Animation transaction (`presentsWithTransaction`, on only for the drag,
  with a third drawable: with two, `nextDrawable` blocked for a second;
  the drawable goes at the idle release), so
  the frame and the window's new size reach the screen together; on their
  own, the window flickered. Of two frames presented that way into one
  transaction the screen shows the first, so during a drag the host
  (`window.rs`) presents at most one per run-loop turn (`hold_redraw`: a
  later redraw is asked for again from `about_to_wait`; never the frame of
  a resize, which stretched the window), tells the app a new size before
  painting it (`before_resized_frame`), and draws one frame in full,
  presented on its own, when AppKit says the drag ended
  (`watch_live_resize`). `SEPAL_TRACE=1` prints where each redraw came from. See its `PATCH.md`. Same rules as below.
- **`crates/blitz-dom` is a patched copy**, wired in with `[patch.crates-io]`.
  It differs from crates.io 0.3.0-beta.4 in nineteen places, all marked
  `sepal patch` (as are the changes in the other patched copies) and
  described in `crates/blitz-dom/PATCH.md`. Do not
  edit anything else there, and do not run `cargo fmt` on it.
- **The `sepal` crate and `sepal-watch` are on crates.io** (HANDOVER,
  step 7): sepal is published by release.yml's `crates` job, sepal-watch by
  hand, at its own version. What goes is
  `include` in each `Cargo.toml`, and the build may read nothing else: a
  file compiled in (`include_str!`) lives inside the crate, as `src/page.js`
  and `src/async-context.js` do, never in `packages/`. `tests/package.rs`
  checks both on every pull request: `cargo package --list` against
  `include`, and every `include_str!`, `include_bytes!` and `env!` in a
  packaged file. The real check, `cargo package` with its verify build, is
  a second build of the host and runs in release.yml's test job only; by
  hand it needs the five patches as cargo config
  (`node scripts/crate-config.js > patches.toml`, `--config patches.toml`)
  and a `--target-dir` of its own, and for sepal-watch
  `--config 'patch.crates-io.sepal.path="…/crates/host"'` until its sepal
  is on crates.io. Whatever is `pub` and not `#[doc(hidden)]` is promised
  to plugin authors: hide what is for the tests. `rust-version` and `RUST`
  in `vite/native.js` are one number, the newest any dependency asks for.
  **A version is spent once crates.io has it:** it can be yanked, never
  replaced. docs.rs builds without the network, so nothing can hand it
  the patched copies: do not add `[package.metadata.docs.rs]` arguments
  again. `build.rs` lets it through instead (below).
- **No `Cargo.toml` in this repository may be anything cargo cannot
  read.** An app's `native/` takes the patched crates from the repository
  by tag, and cargo reads every `Cargo.toml` it finds in that checkout,
  looking for them: the plugin template's, with `__NAME__` placeholders,
  printed `error: extra comma in inline table` in every build of every
  app on 0.3.0-alpha.0. It is `packages/create/plugin/Cargo.template.toml`
  now, renamed by the create script (`template.test.js` checks).
- **A build without the patched copies stops on purpose.** Each of the five
  patched crates has a marker: `links = "sepal-<crate>"` and a build script
  that prints `cargo:patched=<revision>` ("The marker" in its PATCH.md).
  `crates/host/build.rs` (`PATCHED`) checks all five, and a build against
  a stock crate, or another release's copy, fails there, printing the
  `[patch.crates-io]` lines to add. Change anything in a patched crate's
  patches (add, drop or edit a change, or carry them over to a new
  upstream version) and raise its revision by one in both places, in the
  same commit. It is not a count: an edited change keeps the count. The
  host depends on `rquickjs-sys`, `vello_gpu` and `wgpu-hal` directly for
  this alone: `links` metadata reaches direct dependents only. **One
  door: with `DOCS_RS` set, the check warns and goes on,** for docs.rs,
  whose rustdoc needs only the API (it does not check function bodies,
  and every call that needs a patched copy is in one). A real build
  through that door does not compile. Keep it that way: an item's
  signature must not need a patched copy, or docs.rs stops.
- **Tailwind colours reach Blitz as `lab()`**, not sRGB. Anything that turns a
  computed colour into a string for another parser has to convert first.
- **Two things use the network:** the updater (`updater.rs`, HTTPS only) and
  `fetch` (`api/http.rs`, only to URLs in `permissions.http`, every redirect
  hop checked). Resources (`net.rs`) never touch the network; keep it that way.
- **Everything the page loads comes from the app folder**: modules (both
  engines' loaders) and their bytecode, stylesheets, fonts and images, through `net.rs`, which
  maps `http://app.localhost/` to the folder (canonical paths: no way out
  through `..` or a symlink). A script, stylesheet, `modulepreload` or font
  from `http(s)://` stops the build (`vite/page.js`, for `sepal()` and the
  adapter alike), and the host refuses it as well. `fetch` to the app's own
  origin is answered from the folder too, without `permissions.http`, and
  never reaches the network: a `GET` or `HEAD` of a file, and, in an app
  with `server: true`, everything else by the stem.
- **Desktop APIs are default-deny.** A new one needs: a permission in
  `api::Permissions`, the check in the host (never in JS), a refusal message
  built with `denied()`, and a line in the "refused without permission" test.
  `app.quit` is the exception, and needs none: an app can always end
  itself, and one running in the background has no other way to.
- **Commands are `native.<name>` host calls** (`invoke()` in `sepal/native`,
  `src/command.rs`), the same from the page and the stem: on a worker
  thread, or a main-thread command in the document's turn, held until the
  window exists like the window's calls, and caught if it panics. A
  plugin's commands run only when its key (its name) is granted; an app's
  own need none. Plugins may not take a built-in key or a reserved one
  (`RESERVED`, the keys of the prebuilt additions to come). Setups run in
  `run()` before any JavaScript, teardowns after the event loop and the
  stem stop, on `app.quit()` and `updater.install` alike. An installed
  update starts after all that, as `App::run`'s last step
  (`relaunch_installed`), never next to the old version.
- **Events from Rust are queued per runtime, never polled** (`events.rs`).
  `call.events()` reaches the runtime that made the call, `setup.events()`
  every runtime that listens; a runtime gets a name's events only once
  `on()` has told the host (`events.listen`, which needs a plugin's key for
  its events), so an event nobody hears costs nothing. A runtime is woken
  when its queue stops being empty (the page through the answers' waker,
  the stem with `Message::Events`), takes at most `PER_TURN` (64) a turn
  and wakes itself again for the rest. At most `LIMIT` (1 MB) of a name's
  JSON waits per runtime; past it events are dropped and counted, and the
  listeners get `listener(undefined, { dropped })` where they would have
  been. `emit` never blocks: OS callback threads and main-thread commands
  call it.
- **The settings are one store per `App`** (`settings.rs`, in
  `Commands`, like the hub): the page, the stem and Rust
  (`Call::settings`, `Setup::settings`) share it, and so does everything
  an `App` loads, a dev reload included. The file is `settings.json` in
  the data directory, set by `cli.rs` from the app's id; the first place
  given wins, so tests call `keep_settings_in` first, and must: a test
  never writes to the real data directory. A change is written (temporary
  file named by the pid, `sync_all`, rename) and broadcast with the
  store's `changing` lock held, so file, memory and `settings.change`
  agree on the order; the runtime that made it does not hear it
  (`Hub::broadcast`'s `except`). The values have a lock of their own,
  never held across the write: a `get` must not wait for the disk
  (`sync_all` is a full flush on macOS, ~5 ms), and behind one lock it
  waited for every pending `set`. Two instances of one app overwrite each
  other's settings until single-instance exists.
- **A child process is its runtime's, not the `Api`'s** (`api/process.rs`,
  unix only). The page and the stem share the `Api`, and in a
  `background: true` app the stem keeps it alive after the window closed:
  tied to it, the page's child was never killed. A child ends when its
  runtime's `Sink` is dropped (`Sink::when_gone`, one per runtime with
  children; it runs on a thread of its own, since the last reference may
  be one an `emit` held with locks taken), and `with_plugins` kills what
  is left after the teardowns (`close`). The hook holds the `Children`
  strongly: the last runtime's end comes after the `Api` and its
  `Commands` are gone. A child is reaped only after both its
  pipes ended, by the thread that read stdout, with its state locked: the
  zombie keeps the pid until then, so `kill(-pid)` cannot reach a
  stranger's group. Output is signalled once and taken (`process.output`,
  `process.read`), as `sepal-watch` does; a full buffer (`BUFFER`) stops
  the pipe's thread on a condvar, which is not polling. A name is found
  in the app's `PATH` and then the usual install folders (`folders`),
  never by running a shell; Apple's stand-ins in `/usr/bin` are passed
  over when no developer tools are installed (`asks_to_install`).
- **Secrets are the OS's keychain** (`api/secrets.rs`): security-framework
  on macOS, oo7 on Linux (the Secret portal inside Flatpak, the Secret
  Service outside it) over zbus. The session bus is opened by the first
  call that needs it (`api::session_bus`), never at launch, and
  notifications are to share it; calls run with `async_io::block_on` on
  their worker thread, and there is no tokio. On macOS an item belongs to
  the code signature that made it: another build is prompted before it
  reads one (a blocking system dialog), and `SecItemDelete` refuses
  another build's item (-25244) even when both are signed with one
  identity, so `delete` falls back to the older `SecKeychainItemDelete`.
  Dev keeps its secrets under `<id>.dev` (`secrets::service`), apart from
  the shipped app's, and so does everything else the `sepal` command runs
  from the project (`sepal run`, `sepal screenshot`: they pass `--dev`,
  `mode` in `cli.rs`), on every OS: what the CLI runs from the project is
  dev's, what ships is the app. **Dev's throwaway bundle holds no page**
  (`--bundle … --dev`, from `dev_window` and `sepal run`;
  `bundle_dev` in `bundle.rs`; its id is `<id>.dev`, and its Info.plist
  names the build directory, `SepalDevApp`, which it runs as dev when
  macOS starts it without arguments): signed with the page inside, even ad
  hoc, every build of the app was another program to macOS, prompted
  again by the keychain. It has to be signed all the same: macOS will not
  ask about notifications for an unsigned bundle. Without the page its
  signature is the same until the host, the app's name, its version or
  its icon changes; with `SEPAL_SIGN` it is signed with that identity
  instead, and so is an app's own host after each cargo build
  (`sign_dev_host` in `vite/native.js`). On Linux the kept
  keyring and bus are dropped when a call finds them gone, and the call
  made once more on new ones.
  **Tests never touch the keychain**: `secrets_round_trip_in_a_real_keychain`
  runs only with `SEPAL_TEST_KEYCHAIN=1` (the Linux container with a
  keyring daemon, or by hand).
- **A notification's click is held when nobody hears it**
  (`api/notifications.rs`, `Clicks`, in `Commands`): it goes to the
  runtime that showed the notification, else to every listener, else it
  waits (the last 16) for the first `events.listen` of
  `notifications.click`, which `Api::listen` hands them to. On macOS a
  click can start the app, so `window::run` sets the centre's delegate
  before the event loop runs (`at_launch`, only with the key, 0.09 ms),
  and the `data` rides in the notification's `userInfo`. macOS refuses,
  without asking the user, an app whose bundle is unsigned or lies under
  `/tmp` ("Failed to find or validate client" in usernoted's log), and
  asking for the centre from a bare binary throws: `center()` checks for
  a bundle first. On Linux a thread (`sepal-notifications`) waits for the
  server's signals on the shared session bus, started by the first
  `notify`. **Tests show no notification**: a valid `notify` is only
  made under `SEPAL_TEST_NOTIFICATIONS`, against a test server.
- **An unknown permission key stops the app** (`Permissions::parse_claiming`),
  so every load in `cli.rs` goes through `AppDir::load` with the app's
  commands, claiming the plugins' keys: in a window, from inside a bundle,
  for `--bundle`. `AppDir::from_dir` claims none, and is for tests.
- **Host calls that need the window are held during startup** until the
  window polls the document (`SvelteDocument::for_window`, `needs_window`):
  window controls, dialogs and the clipboard. Before that there is no window
  and no running event loop: window calls would be lost and rfd dialogs
  panic. Every other call (files, `fetch`, `open`, the updater) starts at
  the end of the turn that made it; its answer waits in the channel for the
  next turn, which before the window is its first poll. A call made only
  after another's answer therefore waits for that poll too. That first poll
  is the host's, right after the window is made (`Host::can_create_surfaces`,
  with a waker of its own): blitz-shell's own waits for `ResumeReady`, which
  comes only after AppKit's pass to show the window.
- **Start-up runs on three threads.** `window::start_fonts` reads the
  user's locales (once per process, kept in `os::locales`: every
  runtime's `navigator` needs them before its first script) and lists the
  system's fonts (and asks for the Han fallback list) on a thread from
  `main`, while `run` makes the event loop; `VelloHybridWindowRenderer::prepare`
  (anyrender patch 12) makes the GPU device and the pipelines on another.
  Both are joined before they are needed and leave nothing running. The
  event loop is made before the document now, so the page's JavaScript
  runs after it. Headless documents (`for_app`) list fonts as before.
- **An app with `native/` runs its own host** (`vite/native.js`): dev,
  `sepal run`, `screenshot` and `bundle` build it with cargo and set
  `SEPAL_HOST` to it. A `SEPAL_HOST` already set wins and nothing is built,
  so the root `pnpm dev` (which sets it) never builds an example's
  `native/`. Every app shares one Cargo build directory
  (`CARGO_BUILD_BUILD_DIR`, `cargo_dir()`), each its binary in its own
  `node_modules/.sepal/native`: one shared target directory would let two
  apps overwrite each other's `target/debug/<name>`. The build directory is
  one subdirectory per compiler (`rustc-<release>-<commit>`, from `rustc
  -vV` run in `native/`, about 5 GB each), stamped by each build; a build
  removes the other compilers' that are unused for 30 days, and `sepal
  native clean` removes the cache. `SEPAL_CRATES=<repo>/crates`
  makes `native init` write path lines, for this repository's examples;
  otherwise `sepal` is crates.io's, pinned (`version = "=<sepal's
  version>"`), and the five patched crates come from the tag
  `v<version>`. Another release in either stops dev and `bundle` (`sepal
  native update`, which also moves a `sepal` line by tag, as releases up
  to 0.3.0-alpha.0 wrote it, to crates.io's: a plugin from crates.io names
  crates.io's sepal, and the same crate by tag is another crate to Cargo).
  **`native/Cargo.lock` starts as the host's own** (`seed_lock`): the
  `sepal` package carries `crates/host/Cargo.lock` as `vite/Cargo.lock`,
  copied in by `prepack` and removed by `postpack` (git-ignored; a
  checkout has none, and `init` then writes no lock). Cargo takes it as
  what to prefer and completes it. `native update` writes it over the
  app's when the release moved, and says so.
- **A file watch decides what a path became when JavaScript takes it,**
  against what the watch knows is there (`Known` in `plugins/watch`), not
  from the order of the OS's events. FSEvents' flags carry history: a write
  to a file made seconds earlier comes as created, and notify splits a
  path's flags in a fixed order. Events only mark paths touched; one
  `watch.changed` is sent per batch, counted as sent only on
  `Emitted::Sent`, and `watch.take` empties the batch. No notify debouncer
  and no polling watcher: they run on timers.
- **Tests must not open dialogs, write the clipboard or open links.** They
  would act on the machine of whoever runs them.
- **App settings live in `sepal.config.ts`**, loaded by the preset with
  Vite's `loadConfigFromFile`. `vite.config.ts` only lists plugins.
- **Never unpack an update before `verify()`.** `install_archive` trusts its
  input; `Updater::download` is what earns that trust.
- **Blitz CSS gaps** (per its status page): `position: sticky`, container
  queries, 3D transforms, `overflow: auto` (use `overflow: scroll`),
  `backdrop-filter` outside the Skia backend. Sepal's window renderer draws
  `backdrop-filter: blur()` itself (anyrender_vello_hybrid change 14); CPU
  screenshots do not. `position: sticky` is Sepal's too (blitz-dom change 17,
  `sticky.rs`): the offset is added to a box's `final_layout.location` after
  every layout and on every scroll write, against the nearest box that clips
  its overflow or the viewport. Not table parts, inline boxes or
  pseudo-elements; the change goes when Blitz merges its own. A scroll box
  (`overflow: scroll` or `auto`) is a stacking context (change 18), so its
  overlay scrollbar is drawn over a z-indexed box inside it, and a press on
  the thumb is the scroll box's (change 19). Not as in CSS: nothing inside a
  scroll box rises above what lies over the box from outside it, whatever
  its `z-index`; overlays belong at the page level (`tests/sticky.rs`).

## Looking at a real window without eyes

- `SEPAL_TRACE=1` makes the host print UI-thread timings to stderr:
  every click, every repaint, every change the app made to the page (with the
  number of ops, and how many layouts it took and for how long), and any
  other step that took longer than 8 ms.
- `cargo run --features screenshot --example drive -- <app dir> click:SEL
  time:0.3 text:SEL shot:out.png` (in `crates/host`) drives a built app
  headless and prints each step. See the top of `examples/drive.rs`.
  `gpushot:out.png` draws with the window's GPU renderer instead of the CPU
  one (needs a GPU; the two agree to within 2/255 when the glyph atlas is
  off, and differ only on glyph edges when it is on).
- `SEPAL_GLYPH_CACHE=0` turns the glyph atlas off in a window, to
  find out whether odd-looking text is the atlas's doing.
- In `--watch` mode stdin also accepts `move <x> <y>` and `click <x> <y>`
  (logical pixels). They enter through the same function OS events do, so a
  script can drive a real window and read the trace. This does not go through
  AppKit: it cannot show a problem in how macOS delivers events.
  `key <name>` (`key Escape`) and `type <text>` press keys; those start one
  step later, at the document, because winit cannot build a key event.
- Timing a step headless, put `drive`'s `gc:` before it: a cycle
  collection, so that none lands in one run and not the next (a Board visit
  varies from 78 to 117 ms without it). Time with `Date.now()` in an
  `eval:`: `performance.now()` stands still headless.
- `drive`'s `time:` moves virtual time and returns at once, so a `fetch`
  over the network is still on its way. `real:SECONDS` lets real time pass
  while the host's answers come in: `drive <app> real:4 text:SEL`.
- Positions for those commands come from `drive … rect:SEL` at the window's
  size. They go stale whenever the page's content changes.
- The performance overlay (Cmd+Option+P, Ctrl+Alt+P elsewhere; `hud` on
  stdin in `--watch` mode; `SEPAL_HUD=1` to start with it shown)
  shows fps, frame time, memory, CPU, system GPU load and the app's last
  turn. With `SEPAL_TRACE=1` each refresh is also printed as a
  `[trace] hud:` line, so a script can read the numbers. Its nodes hang off
  `<html>` after `<body>`, so `body > *` never finds them; `drive … hud:on`
  shows it headless. Its own refresh is a repaint: an idle app reads 1 fps.

## Testing approach

- **Start-up is measured with direct launches, not harness sessions.** A
  claim about window, first frame or `mounted` times comes from a probe
  host (temporary `[probe]` lines: wall time, the UI thread's CPU) and 10
  launches per build, alternating, straight from the bundled binary.
  Harness sessions (`compare/harness`) are for navigation, idle and RAM:
  their 3-run start-up figures have moved by 10-20 ms between builds and
  not reproduced (`html-1`, `alloc-1`, `be-1`).

- Every behaviour change gets a headless test in `crates/host/tests/`. Use the
  helpers in `testing.rs` (`layout`, `query`, `click`, `text`, `rect`, `attr`);
  they go through real hit testing and Blitz's event driver.
- For anything visual, render with `screenshot::render_rgba` and assert on
  pixels, then look at the PNG yourself before trusting the assertion.
- Headless time stands still, for scripts (`performance.now()`, timers,
  `requestAnimationFrame`) and animations alike. A CSS transition, a timer
  chain or a frame callback only moves when the test calls `doc.wait(seconds)`; without it you assert on the first frame of
  an animation. Do not `thread::sleep` to let a timer come due: it will not.
  Only a document made with `for_window` runs on real time
  (`timers_wake_the_event_loop`). The two clocks were separate once, and
  macOS CI, four times slower, let timers overtake the animations they
  waited for.
- `doc.rect()` and `doc.click(node)` ignore CSS transforms; hit testing does
  not. For a translated element, use `click_at`.
- Renderer-only changes: extend `packages/sepal/test/mock-host.test.js`.
  DOM layer changes: `packages/sepal/test/dom.test.js`, and `tests/shadcn.rs`.
  Forms: `tests/forms.rs` (no DOM layer), `tests/router_dom.rs` (SvelteKit's
  router and `use:enhance`) and `dom.test.js`, on both engines.
- Preset changes: `packages/sepal/test/`. Changes to SvelteKit's setup
  (`withSepal()`, the adapter, `patch`): also
  `tests/sveltekit.rs`, `tests/router_dom.rs` and the Tracker's tests
  (`tests/tracker/`), on both engines.
- Linux CI needs no display for any of the tests.
- **CI minutes are limited.** `ci.yml` runs on pull requests (not drafts)
  and on main only, Linux tests and the V8 host tests, and skips changes
  to Markdown, `docs/` and `compare/results/`. macOS runs only in
  release.yml, so run `pnpm test` here before every push. Push when the
  work is ready for review; earlier, open the pull request as a draft.
  `kit-latest` runs daily, and only builds when SvelteKit has a newer
  release than the lockfile's; Windows runs by hand
  (`gh workflow run ci.yml -f job=windows`). Ask before starting a release
  dry run, a manual workflow or a re-run.
- CI runs Node 22, the oldest the packages support; this Mac has 26. A test
  that compares against Node's own behaviour (`url.test.js`) has to hold on
  both: Node's `URL` changed between them in a few corners. Run such a test
  with `~/.local/share/fnm/node-versions/v22*/installation/bin/node` before
  pushing.

## Verified vs. not

Verified headless on Linux x86-64: mount, Tailwind v4 styling and layout, clicks
through hit testing, bubbling, `{#if}`, keyed `{#each}`, timers, idle behaviour,
host-side freeing after GC, CPU screenshots.

Verified on macOS arm64: all of the above through `pnpm test`, and that the
window opens and idles at 0% CPU with no wake-ups.

Keyboard and text input are verified headless (Tab, Enter and Space on
buttons, typing and editing keys in an input, arrows and Escape in Bits UI
components) and by scripted keys in a macOS window. Those scripted keys start
at the document: nothing has checked how winit and AppKit deliver real key
presses.

**Never run:** Windows builds, the window on Linux, IME, clipboard shortcuts
in a text field. On macOS, painting, clicks, wheel scrolling, hover and resize
in the window have not been confirmed by eye yet.

## Conventions

- Package source: JavaScript, tabs, single quotes, `snake_case` for internals
  (matching Svelte's own source), JSDoc types. `tsc` type-checks it
  (`checkJs`, `strict`) and emits `.d.ts` into each package's `types/`
  (generated by `prepare`, git-ignored). Do not convert the source to `.ts`.
- `packages/sepal`'s `tsconfig.json` (the runtime) has no `dom` lib on
  purpose: it turns `window`/`document` use in code that runs in QuickJS
  into a type error. Node-side files (the presets, the CLI) are checked
  separately by `tsconfig.node.json`.
- Examples are TypeScript (`main.ts`, `lang="ts"`, `vite.config.ts`).
- TypeScript stays on 6.x until `svelte-check` supports 7.
- Rust: `cargo fmt`, no warnings, errors as `Result<_, String>` at the edges.
- Comments say why, not what.

## Rules for this repo

- Do not run `npm publish` or `cargo publish`, push tags, or create GitHub
  releases without an explicit go-ahead from Shivam in the current session.
- Do not bump the pinned Blitz, winit or anyrender versions as a side effect of
  another change. If a task needs a bump, do it as its own commit and re-run
  everything.
- If a Blitz bug blocks a task, prefer a small `[patch.crates-io]` fork plus an
  upstream issue or PR over working around it in the renderer.
