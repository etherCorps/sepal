# Handover: icons and first package release

Written 22 Nov 2026 for whoever picks this up in Claude Code. `CLAUDE.md` has the
standing rules and `README.md` the architecture; this file is the work.

**Renamed to Sepal on 24 Nov 2026.** The names below are the current ones;
what was published before the rename, and under which names, is in
`CHANGELOG.md`.

## Links out of the app (13 Dec 2026, branch `outside-links`)

Its own PR after #43, before 0.3.0 (Shivam, 13 Dec 2026). Until it, a click
on a link to another origin did nothing and said nothing: SvelteKit leaves
such a click to the browser, Sepal's JavaScript had no default for links,
and Blitz's own ends in its dummy navigation provider. The page `sv
create` writes has one (`svelte.dev/docs/kit`).

**Decided:** gated by the existing `permissions.open`, no new key. The
add-on writes `open: true` into the `sepal.config` it creates, with one
comment line; a project whose config exists is not edited, and an app
without the key opens nothing. Enter and a click with a key held do what
a click does. The middle button does nothing, as before (below).

**Built:**

- `follow` in `src/forms.js`, called from `host_hooks.acted` for a
  `click`: the nearest `a` or `area`
  with an `href`, resolved against `location.href` (or
  `http://app.localhost/` without the DOM layer). Another origin, or
  `mailto:`: `host_call('open.open', …)`, the call `open()` makes, so the
  scheme check and the opener are the host's as they were. The app's own
  origin: nothing, and a warning if `target` asks for another window.
  `javascript:` and `download`: nothing. A refusal or a failure is a
  `console.warn`, once per address (an `lru` of 64).
- **The middle button: built, and taken out** (Shivam, 13 Dec 2026). It
  was a `pointerup` listener in every app, taken as a click when
  `button === 1`: an entry into JavaScript on every button release in
  every app, unmeasured, and on the web the middle button fires
  `auxclick`, not `click`, so an app's click handlers should not run for
  it. A middle click on a link does nothing, as before this branch.
  **Later, if wanted:** the host can turn a middle-button release on a
  link into an open itself, the way it turns Enter on a focused link
  into a click (`activated_by` in `document.rs`), with no listener in
  JavaScript: it knows the node under the pointer and its `href`, and the
  permission check is the host's anyway.
- Enter on a focused link needed nothing: the host already makes it a
  click (`activated_by` in `document.rs`). Now tested.
- The add-on's config template (`vite/sv.js`): `open: true,` first in
  `permissions`, with its comment.

**Tests** (QuickJS and V8): `tests/forms.rs`, three tests on new links in
`examples/forms` (no DOM layer): what is asked of the host and what is
said, for a click, Enter after Tab, a click with Meta held,
`target="_blank"`, `mailto:`, `tel:`, a cancelled click, links
inside the app, `javascript:`, `download`. `tests/router_dom.rs`: a link
out of a SvelteKit app, the router working after it, and the two
`beforeNavigate` tests below. `sv.test.js`: the permission
and its comment in both projects' config, and a config that took it out
is left alone by a second run. The template test: the starter's manifest
has `{"open":true}` and nothing else. **No test opens anything:** the
fixtures have no `permissions.open`, so the host refuses, and the tests
read the request and the refusal.

**In a real window** (13 Dec 2026, macOS arm64, an app from `create-sepal`
on this branch, dev's bundle with `--watch`, the click sent on stdin at
the link's position): without the permission the terminal printed
`[js warn] sepal: a click on the link to https://svelte.dev/docs/kit did
nothing: opening things in other apps is not allowed: add it to
`permissions.open` in sepal.config`; with it, nothing was printed, which means the
system's `open` took the address and exited 0 (a failure is a warning
too). **Not seen:** the browser itself. The screen was locked during the
run. Shivam's look is still owed: create an app, click the link.

**Under `start`:** the warning prints there as under `dev`. Every
`console.warn` is the host's `eprintln!` (`[js warn]`), and `sepal run`
starts the host with its stderr inherited. From the code; the real-window
run above was dev's.

**`beforeNavigate` after a link out: fixed with a third edit to
SvelteKit's client** (Shivam, 13 Dec 2026; its own commit). The case: an
app guards unsaved changes in `beforeNavigate`. The user clicks a link out
of the app, comes back, and clicks a link inside it: the guard did not
run. For a click on another origin SvelteKit asks the guard (with
`willUnload: true`) and, when it does not cancel, sets its private
`is_navigating`, so that the `beforeunload` that follows in a browser does
not ask the guard twice. Here nothing unloads; the flag stayed set until a
navigation had finished, and `_before_navigate` skips the callbacks while
it is set. It was so before this branch too.

- **The edit:** the fourth entry of `patch` in `vite/vite.js`, the second
  for `client.js` (a file can have several now; each is looked for, and a
  missing one stops the build naming it). It finds the four lines `if
  (_before_navigate({ url, type: 'link', event })) {`, SvelteKit's two
  comment lines and `is_navigating = true;`, and leaves the `if` with a
  comment. So `sepal()` edits **three places** in SvelteKit's client now:
  the entry (`entry.js`, or `bundle.js` for one bundle), the root
  component's mount, and this. The same lines are in 3.4.0 and 3.5.2.
- **What else reads the flag** (kit 3.5.2, all of `client.js`): the
  `beforeunload` listener, which is what it was set for and which an app
  never gets (nothing in `packages/sepal/src` sends that event);
  `_before_navigate`, the bug; and `init_snapshots`, which hands out no
  snapshot index while it is set, so it too was wrong until a navigation
  finished. Nothing on the path needs it set. The same branch serves
  `data-sveltekit-reload` links inside the app, which reload nothing here
  either.
- **Tests:** `before_navigate_runs_for_the_navigation_after_a_link_out`
  is an ordinary test now, and
  `a_guard_that_cancels_keeps_a_link_out_from_opening` is new: SvelteKit
  cancels the click when a callback cancels, so nothing is asked of the
  host (`tests/router_dom.rs`, both engines; the probe's layout has the
  guard and a button for "unsaved"). `preset.test.js` runs the edits on
  the installed `client.js`: one `is_navigating = true` fewer, and a
  `client.js` with either anchor changed stops with that edit's message.
- **The nightly job** (`kit-latest`) builds the starter on the newest
  SvelteKit through `test:template`; that build bundles `client.js`
  through these edits, so a release that changes the four lines fails
  there, as for the other anchors. Not run on Actions with this edit
  yet: it reaches main with this branch.

**Known, left:** `data-sveltekit-reload` links inside the app still do
nothing.

## The CLI on sv (from 12 Dec 2026, branch `sv-addon`)

Tracker item `sk-sv-addon`: the `sepal` command builds on `sv`, Svelte's
CLI, and Sepal is an sv add-on (`npx sv add sepal`). After it: 0.3.0.

**Decided (Shivam, 25 and 27 Nov, 12 Dec):**

- sv is pinned exactly where Sepal runs it: 1.9.0, in `create-sepal`'s
  dependencies and in `sepal add` (`npx sv@1.9.0`, `SV` in `vite/add.js`).
  `add.test.js` keeps those and sepal's own devDependency the same.
- The add-on ships inside `sepal`, as its `./sv` export (sv looks for that
  first), with `sv ^1.9.0` and `@sveltejs/sv-utils ^1.2.0` as optional
  peers: `npx sv add sepal` runs whatever sv someone has. No separate
  package.
- `sveltekit(withSepal({ … }))` stays as it is (25 Nov). What sv does to
  it is guarded, below, not designed around.
- `sepal check` keeps running the project's own `svelte-check` and Sepal's
  checks. `sv check` only wraps `svelte-check`, and would be a download.
- The compatibility run (which official add-ons work in an app) is not in
  per-PR CI: locally, and when the sv pin changes, with the results in the
  list.
- No `demo` option on the add-on. `packages/create/template/` goes once
  `create-sepal` on sv passes.

**sv 1.9.0, as found:**

- `sv create --template minimal --types ts` writes a SvelteKit 3 project:
  `@sveltejs/kit ^3.2.0`, `#lib` in package.json's `imports`, the options
  inside `sveltekit({ … })` in `vite.config.ts`, no `svelte.config.js`.
- A community add-on is an npm package with `sv` among its peers (sv
  refuses one without), whose `./sv` export, or else its root, has the
  add-on as default export. sv unpacks the tarball inside its own
  `node_modules` and imports it there, with nothing installed for it: the
  add-on can import `sv` and `@sveltejs/sv-utils`, which sv ships, and
  nothing of its own package's dependencies.
- `sv` exports `create()` and `add()`. `add()` does not stop at what an
  add-on's `setup` calls unsupported; only the command does. Sepal's
  add-on checks again in `run`.
- **sv-utils' `svelteConfig.edit` replaces an argument of `sveltekit()`
  that is not an object literal by `{}`**, without a word. On a Sepal app,
  `sv add experimental` turned `sveltekit(withSepal({ adapter: adapter() }))`
  into `sveltekit({ compilerOptions: { experimental: { async: true } } })`.
  In 1.9.0 the add-ons that use it are `experimental`, `sveltekit-adapter`
  and `drizzle`; tailwindcss, eslint and mdsvex do not touch the options.
  The same happens without Sepal to `sveltekit(options)` with a variable.
  An issue for sveltejs/cli is drafted for Shivam to file (in the pull
  request).

**Built:**

1. **SvelteKit 3.5** (its own commit): sepal's peer range is `>=3.4 <3.6`.
   On 3.5.2 the starter from tarballs checks, builds, renders and
   navigates, and `tests/sveltekit.rs`, `tests/router_dom.rs` and the
   Tracker's tests pass on both engines. The examples are on 3.5.
2. **The add-on** (`packages/sepal/vite/sv.js`, `sepal/sv`). It:
   - wraps the options `sveltekit()` is given in `withSepal()` and adds
     `sepal()`;
   - points the project's adapter import at `sepal/adapter`, under the
     name it has there, and removes the old adapter's package;
   - adds the sepal dependency, `sepal.config.ts` (or `.js`), `ssr = false`
     in the root layout file, the scripts, the `.gitignore` lines;
   - moves a SvelteKit or Svelte range that lets in versions outside
     sepal's peer ranges into them (`~3.5.0` for `>=3.4 <3.6`), and says so
     with the reason, as it says anything else of the project's own it
     replaces (an adapter's options, a `dev` script);
   - refuses, with the project as it was: options that are not an object
     written in the Vite config, a `svelte.config.js`, SvelteKit 2.
   - runs after every official add-on of the same run (`runsAfter`), so
     they find the options as they expect.
3. **A config without `withSepal()` stops the build with one message**
   (`kit_setup_problems`): it was three, about what `withSepal()` adds.
   That is what a direct `npx sv add experimental` leaves. Dev is
   `vite build --watch`, the same stop.
4. **`sepal add <add-on>`** takes `withSepal()` off for sv and puts it
   back after, also when sv fails (`unwrap`, `wrap`, `forward` in
   `vite/add.js`, in place with acorn). When it cannot go back, the config
   is restored from the copy and the error says so. sv's real
   `experimental` goes through it in `add.test.js`.
5. **`<link rel="icon">` in `<svelte:head>` is dropped without a warning**
   (`head.js`): `sv create` writes one into the root layout. Other links
   warn as before.

**Tests:** `test/sv.test.js` (the add-on through sv's `add()` on what `sv
create` writes and on `test/sv-existing/`, a project someone already had:
adapter-static under a name of its own with options, an option of its own,
a `vite.config.js`); the template test loads the add-on out of the packed
sepal from inside a copy of sv's folder, builds and renders both projects
and runs it a second time, which changes nothing. `SEPAL_SV=<version>`
runs that on another sv; the nightly job does, on the newest.

**The nightly job, run once by hand after #42 merged** (12 Dec 2026, run
48976532338, on main at d95507d): sv 1.10.0 was out, the lockfile's is
1.9.0, so its sv step ran: `SEPAL_KIT=3.5.2 SEPAL_SV=1.10.0 pnpm run
test:template` passed, the add-on on what sv 1.10.0 creates and on the
existing project, both built (no render there: the job builds no host).
The pin is still 1.9.0, and moves once per Sepal release, just before it
("Before a pre-release is cut: the sv pin", in the release steps): the
compatibility run again (7, below), and `sepal add`'s unwrapping tried on
the new sv's add-ons. sv 1.10.0 (sv-utils 1.2.1) still replaces a
`sveltekit()` argument that is not an object written there: the repro
without Sepal, run again on it on 13 Dec 2026, gives the same file and
the same "You're all set!". The issue draft in #42's description names
both versions.

**Open check, before this item is done:** the template test's load is a
stand-in (the packed sepal unpacked next to a copy of sv, sv-utils beside
it as npm and pnpm both place it). A real `npx sv add sepal` needs sepal
on npm: run it against the next published pre-release, on a fresh `sv
create` and on an existing project, with npm and with pnpm. No version in
the command: sv asks the registry for `sepal/latest` (sv 1.9.0,
`parseNpmSpecifier`), and until sepal has a stable release every
pre-release moves `latest` as well as its own tag (`dist_tags` in
`scripts/publish.js`; 12 Dec 2026: `latest` and `alpha` are both
0.3.0-alpha.1). Once a stable release exists, a pre-release is `npx sv add
sepal@alpha`.

6. **`create-sepal` on sv.** `create()` (minimal, TypeScript), then
   `add()` with the add-ons given to `--add` and Sepal's, imported from
   `sepal/sv`. `packages/create/template/` is gone. Its `static/logo.svg`
   did not feed the app icon (`static/icon.png` does, else sepal's).
   **What create installs first, measured:** 46 packages, 64 MB on disk on
   darwin-arm64 with a warm store: the host 19 MB, Vite's toolchain 29 MB
   (rolldown's and lightningcss's binaries, which sepal's peers bring when
   peers are installed automatically, pnpm's default), svelte 4 MB, sv and
   sv-utils 3 MB. The project's own install takes all but sv from the
   store. **Fixed after it (branch `create-own-addon`, Shivam's yes on 12
   Dec 2026):** `create-sepal`'s `prepack` copies `vite/sv.js`,
   `vite/addons.js` and what the add-on reads of sepal's manifest
   (`version`, `homepage`, `peerDependencies`, with `type: module`) into
   `packages/create/sepal/`, `postpack` removes it, and it is git-ignored.
   sepal is a devDependency of `create-sepal` now: `index.js` imports the
   copy when there is one and the workspace's `sepal/sv` in a checkout.
   The template test compares the packed copies with the files the packed
   sepal ships, byte for byte, and fails when creating installs sepal, the
   host, Vite or Svelte. **Measured after: 3 packages (`create-sepal`, sv,
   sv-utils), 3 MB on disk.** `create-sepal` also writes the new project's
   `README.md` (the commands, `sepal.config.ts`, `sepal add`) over sv's;
   the add-on never does, on a project that exists the README is its
   owner's (the template test checks both).
7. **The compatibility list** (`vite/addons.js`): `WORKS`, `NOT_YET` with
   the reasons, `TRIED_WITH`. `create-sepal --add` and `sepal add` read it.
   The run is by hand: `SEPAL_ADDONS=<names> pnpm run test:template`
   creates a project per add-on, checks, builds and renders it
   (`SEPAL_KEEP=<dir>` keeps the screenshots). On sv 1.9.0, 12 Dec 2026,
   all nine tried passed that. Listed, each used once for what it is for:
   tailwindcss, mdsvex, enhanced-img, prettier, eslint, vitest (unit tests
   only), ai-tools. Left out: devtools and experimental, which were not
   used for anything in an app. `sv.test.js` fails when the pin leaves
   `TRIED_WITH`.

**Not done, known:**

- `create-sepal --add` gives each add-on its defaults. sv's
  `name=option:value` is only understood by `sepal add`, which hands it
  to sv.
- With eslint and vitest together, `lint` finds one error in the test
  file sv's vitest add-on writes (`no-floating-promises`). It is sv's.

## position: sticky, in Sepal's blitz-dom (8 Dec 2026)

Branch `sticky`. Blitz main has no sticky positioning (DioxusLabs/blitz#887
and #960 are open and touch blitz-paint and stylo_taffy, which are not
vendored here), but the pinned versions do most of it: Taffy 0.15 lays a
sticky box out in flow without its insets, blitz-dom paints it as
positioned, and blitz-paint draws a scroll box's scrollbar after its
content. blitz-dom change 17 (`sticky.rs`) adds the offset to
`final_layout.location` after every layout and on every scroll write,
against the nearest box that clips its overflow or the viewport; paint and
hit testing follow unpatched, client rectangles through
`physical_unrounded_geometry`. The test
pointer now adds the page's scroll to page coordinates, as blitz-shell does.

**Checked in a window on 11 Dec** (`compare/results/sticky.md`), the
Tracker's frosted header as a sticky child of the list
(`compare/harness/sticky-header.patch`, `compare/builds/make-sticky.sh`):
it stays at the top and still blurs the rows under it, it draws exactly what
the overlay drew, and scenario 9 is the overlay's within noise. With the
header's `z-10` the list's scrollbar thumb was drawn under it and a press
there went to the header (scenario 25: the list scrolled in 0 of 5 runs):
Blitz lifted a z-indexed box out of a scroll box into the enclosing
stacking context, painted and hit-tested after the box's scrollbar.
**Shivam's decision (12 Dec): every scroll box (`overflow: scroll` or
`auto`) is a stacking context** (blitz-dom change 18), whether or not it
overflows, and over a shown thumb the pointer is over its scroll box
(change 19: the box under the thumb heard the drag's `pointerdown`). The
cost, in README's Limitations: nothing inside a scroll box rises above what
lies over it from outside; overlays belong at the page level.
Change 17's offset is no longer rounded: after a thumb's drag (a fractional
scroll) a stuck box sat up to half a pixel off the edge. `tests/sticky.rs`
has nine tests. Scenario 25 again (12 Dec, rebased on #40): the drag on the
thumb over the `z-10` header scrolled the list in 5 of 5 runs and the
header heard nothing; scenario 21's shots are the 11 Dec ones pixel for
pixel.
Not covered by the change: sticky table parts, inline boxes
and pseudo-elements, `scrollIntoView` under a stuck header.

## backdrop-filter, drawn by composition (3 Dec 2026, branch `backdrop-filter`, PR #38)

Approach X below, in four steps, each stopped for Shivam's look:
1. Kept textures and a full-window blur, against a CPU reference.
2. Re-blurring only what changed.
3. Drawn in the window: textures the size of each layer grown by the reach,
   every eligible layer, damage grown by the reach, `SEPAL_BACKDROP=0`.
4. Measured (`compare/results/backdrop-filter.md`): scenario 12 before and
   after, typing in the open dialog, scrolling the issue list under a frosted
   header (`compare/harness/frosted-header.patch`, bench only), and a live
   resize, each with memory.

All four are done (anyrender_vello_hybrid change 14, its `PATCH.md`), and
after them: textures kept across a resize while the layer fits, the blur
rounded with `border-radius`, and where its memory goes (at rest only the
kept textures; while drawing, vello_gpu's two intermediate textures per
blur, dropped by the next frame, and what the Metal driver keeps 1-3 s).
Not done, reported: those intermediates are made and dropped every frame
while something under a blur changes (scrolling under a header), and what
is under a header is drawn twice a frame (about 1.0 of the 1.6 ms the blur
adds to a frame); both in `compare/results/backdrop-filter.md`.

**Live resize flickered, in every build since 0.3.0-alpha.1 at least**
(scenarios 13-15 in `compare/harness/run.mjs`, judged frame by frame by
`compare/harness/resize_frames.swift`): 25-50% of a corner drag's frames
showed the next size's frame scaled to the window's current size. Fixed on
branches `resize-flicker` and `one-frame-per-size` (4-8 Dec, wgpu-hal change 4): frames are presented
inside the window's Core Animation transaction while it is dragged, with a
third drawable, which the idle release lets go of (a lower drawable count
frees nothing; a change of drawable size does). Bad frames 101 -> 12 of
338, the rest the window server scaling the whole window for a frame; the
drag costs the same (`compare/results/live-resize.md`).

Presented that way, of two frames in one Core Animation transaction the
screen shows the first (`compare/harness/present_probe.swift`: 0 of 40
last frames shown, 2 frames a turn; 0 of 50 for a frame drawn from
`drawRect` after a resize, which AppKit asks for after every step of a
drag). So during a drag the host (`window.rs`) presents at most one frame
per run-loop turn (`hold_redraw`; a resize's own frame is never held and
starts the count again: held, it stretched the window), tells the app the
new size before it paints (`before_resized_frame`: one frame per size), and
draws once more when the drag ends (`watch_live_resize`). With a dialog
open 280 frames drawn for 294 shown (413 for 296 before), 215-228 sizes a
drag (178-190); the last frame on screen in 15 of 15 drags.
`SEPAL_TRACE=1` says where each redraw came from and which were held.

**Open:** in the middle of a drag the last frame of an animation can still
be lost, 3 of 75 stops with a dialog open (scenarios 17 and 24): frames a
few milliseconds apart in consecutive turns. `CATransaction.flush()` after
each present ended it (0 of 60) but scenario 13's bad frames were higher
with it in three pairs of three (3/15/6 against 2/5/5), so it was not kept
(sessions `one-frame-flush-13`, `-24`). Also open, with or without the fix:
Malloc Small grows 2-6 MB with every drag.

## The dialog's filter layers: sized, fixed, and backdrop-filter scoped (3 Dec 2026)

Branch `blur-sizing`, PR #37: a sizing run, then the fix Shivam asked for
after it (anyrender_vello_hybrid change 13: a filter that draws nothing,
such as `blur(0)`, makes no filter layer), and a scope for backdrop-filter.
**Next: backdrop-filter by approach X** (below). **Parked (Shivam, 3 Dec):**
the damage rule behind one full repaint per close (a clip layer's push and
pop count as damage over its whole clip; "The dialog that kept drawing").

**Sizing run** (`compare/results/blur-sizing.md`, session `blur-1`):

- **Setup:** one host for both builds (main with the GPU probe). The "after"
  Tracker has tw-animate-css's `enter` and `exit` keyframes without their
  `filter: blur(var(--tw-enter-blur, 0))` line
  (`compare/harness/no-blur-keyframes.patch`, not applied).
- **GPU time per animation frame:** 5.60 (4.69-5.69) -> 3.58 (2.92-3.74) ms
  on opening, 5.37 (4.45-5.59) -> 3.54 (2.92-3.56) on Escape. The ranges do
  not overlap.
- **Command buffers per frame:** 18.3 -> 13.0. All 3.6 filter passes go, and
  1.8 clears with them.
- **Cost:** 0.51-0.56 ms per filter pass, its clears and uploads included.
- **Scenario totals:** GPU 949 -> 687 ms; peak footprint 395 -> 360 MB.
- **The fix:** change 13 drops an identity filter before it makes a layer.
  Measured against main (`compare/results/identity-filters.md`, session
  `identity-1`): a dialog animation frame 5.0 -> 2.9-3.0 ms of GPU (ranges
  apart), scenario 12 960 -> 676 ms, peak footprint 395 -> 359 MB.

**Backdrop-filter, scoped (no code):**

- **Upstream.** Nobody draws it in the sparse-strips renderers: not vello
  0.4.0, not vello main on 3 Dec, not anyrender 0.15.1, not
  anyrender_vello_hybrid 0.11.0 (the newest).
  - linebender/vello#1491 ("Features for Blitz") has "Backdrop filters"
    unchecked.
  - Blitz draws them only with its Skia backend (DioxusLabs/blitz#901 is a
    clipping bug there).
  - There is nothing to backport.
- **Where it goes today.** `VelloHybridScenePainter::push_layer`
  (`crates/anyrender_vello_hybrid/src/scene.rs`) takes `_backdrop_filter`
  and passes on only `filter`. vello_common 0.3.0's `push_layer` has no
  parameter for one. blitz-paint already hands it down.
- **Two ways to build it:**
  - **X, composition in `anyrender_vello_hybrid` only.** Draw the commands
    painted before the backdrop layer into a kept texture of their own. At
    the layer, draw that texture as an image inside a blur filter layer
    clipped to the layer's shape, then the layer's content.
    - Uses what vello_gpu already has: blur filter layers, external-texture
      images, rendering into a texture.
    - One patched crate. About 5-8 days.
    - First version: backdrop layers whose ancestors are only clips (the
      page's overlays). Others draw unblurred, as today.
  - **Y, a backdrop layer kind in vello itself.** A layer whose input is its
    parent's content so far.
    - Three patched crates: vello_common, newly vendored (a sixth patched
      crate, with its marker and patch lines), vello_gpu's scheduler, and
      `anyrender_vello_hybrid`.
    - About 3-4 weeks; the scheduler is the unknown. Better done upstream.
  - **Either way, tests:** CPU screenshots (`anyrender_vello_cpu`, from
    crates.io) would not draw it, so pixel checks need the GPU (local only).
- **What `BACKDROP_FILTERS_DRAWN` turns back on:**
  - **Damage:** `is_filter_layer` makes the overlay a filter layer. Any
    change touching it grows to the whole layer, which for `fixed inset-0`
    is the window: every frame while the dialog is open becomes a full
    repaint. That includes changes painted above the overlay (typing in the
    dialog), which cannot change its backdrop.
  - **Grouping:** `grouping_only` stops drawing the overlay as a clip, so it
    becomes a layer for as long as the dialog is open.
  - **Layer texture:** the overlay holds a window-sized layer texture
    (15.4 MB at 2400 x 1600) while the dialog is open.
- **The two design aims:**
  - **Damage grows by the blur's reach (about 24 device px for
    `backdrop-blur-xs`), not to the whole layer, and only for changes
    painted before the layer.**
    - Feasible with X: the kept texture underneath is complete, so the
      blur's input for the region and its reach is there.
    - With Y, a partial frame draws only the region, which is short of the
      input at its edges. It would need rendering confined to a sub-rect
      (vello#1737, open).
  - **No blur pass when nothing underneath changed.**
    - Feasible with X: the kept texture underneath has its own diff. When
      that is empty, a kept blurred texture is drawn as an image, at the
      cost of 15.4 MB more.
    - Not with Y, which renders every frame from scratch.
- **Prediction for scenario 12 with `backdrop-blur-xs` drawn.**
  - Per frame that blurs:
    - `blur(4px)` is σ = 8 device px: 6 passes, plus a copy of what is
      underneath (counted as one more pass).
    - At the measured cost per pass, that is 3.6-3.9 ms. It is likely high:
      four of the six passes run at 1/4 or 1/16 of the area.
  - Per cycle on main, 21.2 frames have the overlay up: 16.8 animation
    frames and 4.4 that repaint the button's strip.
  - GPU for the scenario, 949 ms today:

    | Case | GPU, ms | Change |
    |---|---|---|
    | Flag on, damage as it is (every overlay frame a full repaint and a blur) | 1,765-1,830 | +86-93% |
    | Damage by reach | 1,650-1,720 | +74-81% |
    | Damage by reach, `blur(0)` dropped too | 1,390-1,455 | |

    The no-blur-when-unchanged aim saves almost nothing in this scenario.
    Something under the overlay changes in nearly every frame: the button's
    hover fade from the click, its focus ring from Escape. It pays when the
    dialog stays open and the user types in it.
  - Memory:
    - With Y, the overlay's blur regions (about the 35 MB the sizing run
      measured) would be held for as long as the dialog is open, not 100 ms.
      Peak 395 -> 410-425 MB, or about 395 MB with `blur(0)` dropped.
    - With X, add the two kept textures (31 MB): peak about 455 MB, or about
      425 MB with `blur(0)` dropped.

**Asked after the scope (3 Dec): re-blur only what changed underneath.**

- **Feasible, with a margin.** vello_gpu's blur reads anything outside its
  input as transparent: 6 px of transparent padding, and the shader ignores
  `edge_mode` ("currently ignored" in `filter.wesl`). A blur over part of
  the window is therefore right only where its kernel never reaches that
  padding.
  - **The reach** for `backdrop-blur-xs`: σ = 8 device px is two
    downscales, a 13-tap kernel at 1/4 resolution, and two upscales, about
    2 + 4 + 24 + 6 + 3 = 39 px.
  - **A change C underneath** re-blurs the output C + 40 px, from the input
    C + 80 px, with origins on a multiple of 4 px (2 to the number of
    downscales) so the downscaled grid is the full blur's. vello places
    filter layers on 4 px tiles, which covers up to two downscales; a
    larger blur needs our own alignment.
  - Inside that output, the result is the full-window blur's: same input,
    same grid, same 8-bit intermediates, so no seam where it meets the
    kept pixels. A GPU test should check that, full against partial.
  - Blur into a scratch texture, then draw its inner part into the kept
    blurred texture; whether a clip around a vello filter layer also clips
    its input is not known.
  - **Window edges:** with edge modes ignored, the blur fades to transparent
    at the window's edges, where Chrome mirrors the backdrop. With X, the
    kept texture underneath can be drawn with a reflecting extend past the
    edge, with no shader change.
- **The overlay's own opacity** needs no re-blur: the kept blurred texture
  is drawn under the overlay's colour and the layer's alpha applies.
- **Scenario 12 does change something underneath** in nearly every overlay
  frame. The New issue button sits under the overlay: its hover fade runs
  150 ms from the click (its 512 x 80 strip is the only damage at 107-150
  ms, with the overlay up), and after Escape its focus ring, then its hover,
  fade in. So most overlay frames re-blur that strip plus 40 px (about
  600 x 160 px), not nothing.
- **Prediction** (GPU from the driver, on top of change 13's 687 ms in
  `blur-1`). Per cycle:
  - The opening frame: draw everything underneath once (1.7 ms, a full
    repaint without filter layers), and blur the whole window once
    (7 passes, 3.6-3.9 ms).
  - Each of the other 15.8 animation frames: draw the kept blurred texture
    as an image (0.2-0.5 ms, not measured), update the strip underneath
    (0.3 ms), and re-blur the strip (6 small passes and a copy, about
    0.7 ms, at the 0.1 ms per small command buffer measured in strip
    frames): 1.2-1.5 ms.
  - Each of the 4.4 strip frames: 1.0-1.1 ms.
  - About 29-34 ms per cycle, so scenario 12 comes to **950-1,000 ms**,
    the same as main before change 13 (949).
  - For comparison: if nothing changed underneath during the animations,
    805-855 ms; re-blurring the whole window each time, 1,390-1,455 ms.
  - Memory: the two kept textures (31 MB) while the dialog is open, plus
    the first full blur's regions (about 35 MB) until vello_gpu's shrink
    (its change 1) lets them go. Peak about 425 MB, against 360 MB after
    change 13.

## The dialog that kept drawing (3 Dec 2026)

Branch `dialog-draws`, tracker item `dialog-draws-too-long` (session
`raf-1`, scenario 12): the New issue dialog drew for about 280 ms after its
100 ms animation, on each open and each Escape.

**Cause.** Stylo, not Bits UI and not the app. When tw-animate-css's
`enter` ends, the next style pass drops it, and Stylo's Servo path takes
the element's old style as the before-change style. That style still holds
the animation's last frame (opacity 0.9977, `scale(0.99989)`, `blur(0)`).
Tailwind's `duration-100` sets `transition-duration` and leaves
`transition-property` at `all`, so the overlay and the content each started
a 100 ms transition, from 107 to 207 ms after the click. The rest of the
280 ms is real: the shadcn Button's `transition-all` (Tailwind's default
150 ms) fades its hover colour on open, and its focus ring, then its hover
colour, after Escape.

**Fix.** blitz-dom change 16 (`crates/blitz-dom/PATCH.md`, tests in
`crates/host/tests/animations.rs`). Not fixed upstream on 3 Dec. The issue
for servo/stylo is drafted at the end of the PR's description, not filed:
Shivam reads it first. Servo's own driver was read, not run.

**Measured** (`compare/results/dialog-draws.md`, session `dialog-1`, with
the GPU probe in `compare/harness/gpu-probe.patch`):

- From 107 to 207 ms after opening: 7.7 frames and 44 ms of GPU a cycle
  before, 4.3 frames and 3.8 ms after.
- Over ten cycles: frames 408 -> 367, GPU 1,330 -> 951 ms, CPU
  2,585 -> 2,227 ms.
- While the overlay is up, the button's fade repaints a 512 x 80 px strip
  (1% of the window).

**What is left** (88% of the GPU time per cycle) is the 16-17 frames of the
enter and exit animations:

- They are full repaints by right (the overlay's opacity covers the
  window), at about 5.1 ms each.
- Each submits 18-19 command buffers, 3.6 of them filter passes. Those come
  from tw-animate-css's `filter: blur(var(--tw-enter-blur, 0))`, a 0 px blur
  drawn as a filter layer.

**Also found:** one full repaint per close comes from the damage code
widening a change that alters no pixel. Bits UI's scroll lock takes
`overflow: hidden` off `<body>`. `visible_bounds` gives the removed clip
layer's push and pop the whole clip, which is the window, so the repaint
goes over `MAX_SHARE`. It costs 1.7 ms of GPU against 0.3 ms for a strip.
That is the next job, not this one.

## Forms (2 Dec 2026)

Branch `forms`, tracker item `dom-form-submit`. Forms can be submitted from
the page. After it, in this order: the dialog that keeps drawing, the CLI
on `sv`, then 0.3.0.

**What reads forms** (SvelteKit 3.4.0's client, Bits UI 2.21.0):

- The router's `submit` listener (`client.js`): `event.defaultPrevented`,
  `HTMLFormElement.prototype.cloneNode.call(event.target)` and the copy's
  `target`, `method` and `action`; `event.submitter` and its `formTarget`,
  `formMethod`, `hasAttribute('formaction')` and `formAction`; the form's
  `data-sveltekit-*` attributes; `new FormData(form, submitter)` into
  `new URLSearchParams(...)`; `preventDefault()` and `stopPropagation()`.
  It takes GET forms to its own origin and nothing else.
- `use:enhance` (`app/forms/client.js`): `HTMLElement.prototype.cloneNode`
  for `method`, `action` and `enctype`; the submitter's `formMethod`,
  `formAction` and `formEnctype` behind `hasAttribute`; `new FormData(form,
  submitter)`; `instanceof File` on its values (dev);
  `HTMLFormElement.prototype.reset.call(form)` after a success; and
  `HTMLFormElement.prototype.addEventListener.call(form, 'submit', …)`.
- Remote `form()` (`remote-functions/form.svelte.js`): the same on submit,
  plus the submitter's `type`, `getAttribute('name')` and `value`; `input`
  and `focusout` listeners on the form that read the target's `name`,
  `type`, `tagName`, `value`, `checked`, `files` and `multiple`,
  `querySelectorAll('[name="…"]')` and `option:checked`; a `reset`
  listener that reads `new FormData(form)` a tick later; `isConnected`;
  and `querySelector('button:not([type]), [type="submit"],
  [type="image"]')` for the default button.
- Bits UI: `HiddenInput` (under Checkbox, Switch, RadioGroup, RatingGroup,
  Select, Combobox and the date and time fields) is an `<input>` with
  `name`, `value`, `checked`, `required`, `disabled` and `form`; a Checkbox
  with `type="submit"` calls `(input.form ?? input.closest('form'))
  .requestSubmit()` on Enter. The calendar's month and year pickers are
  native `<select>`s. Nothing calls `checkValidity()` or reads `validity`.

**Where it is.** `packages/sepal/src/forms.js`, loaded by every app: the
`submit` and `reset` events, the entry list, `FormData` made from a form.
`dom.js` puts the DOM's names on it. `renderer.js` keeps `checked` true,
remembers what each control held before the user's first edit, and calls
`host_hooks.acted` after an event nobody cancelled. No Rust changed, and
no patched crate.

**Decisions, as Shivam settled them on 2 Dec:**

- **In JavaScript, not in the host.** Blitz has its own form submission,
  which ends in its navigation provider with a URL and a body: no form, no
  submitter, and its implicit submission ignores the default button. A
  script's `button.click()` and `requestSubmit()` have to submit too, and
  never pass the host. So the host's part stays what it was: it sends the
  click and the key.
- **In every app, not only with the DOM layer** (accepted). `<form
  onsubmit>` and `new FormData(event.currentTarget)` are plain Svelte, and
  an `onsubmit` that never fires and a `FormData` that comes back empty
  say nothing about why. What an app without the DOM layer does not get
  is the form's methods and properties. It costs every app 5.4 KB of its
  minified bundle (a page with one field: 145,047 to 150,483 bytes).
- **`input`, `click` and `keydown` are always listened for** (accepted on
  2 Dec at the 4.6 µs measured below). Without `input` a field's `value` was only true when
  the page listened itself. One key press in a text field, from the host
  getting the key to the end of the turn the app handled it in (Blitz's
  edit, the dispatches, the app's listener, its ops applied; no layout),
  release build, QuickJS, headless, 2,000 presses, twice each:

  | | before | after |
  |---|---|---|
  | a page that listens to nothing | 2.5 µs (the key never entered JavaScript) | 7.3 µs |
  | a field with `bind:value` | 19.0 µs | 23.5 µs |

  So 4.6 µs a key press, from two more calls into JavaScript on the first
  page (`keydown`, `input`) and one on the second.
- **`BlitzNode.type` and `.name` became `kind` and `tag`** (accepted; a
  breaking change, in the CHANGELOG as one). SvelteKit reads
  `element.type` and `element.name`, and got `'element'` and `'input'`.
- **A reset undoes the user's edits; it does not go back to `value` and
  `checked`** (accepted). Tried the DOM's rule first: under remote
  `form()` a ticked checkbox stayed ticked after a successful submit,
  because Svelte had written `checked` as the attribute when the state
  followed the click. What it goes back to is taken when the user first
  edits a control and dropped by the reset, so the next edit takes it
  anew: edit, reset, edit, reset returns to what was there after the
  first reset, the app's writes in between included
  (`each_reset_starts_from_what_was_there_after_the_last`). A submit does
  not move it, as in a browser a submit moves no default; a successful
  one under `use:enhance` or remote `form()` is followed by SvelteKit's
  own `reset()`, which does. It cannot be dropped at the submit itself:
  that reset comes after, and would find nothing to put back. So an app
  that takes a submit itself and never resets goes back, on a later
  reset, to what was there before the first edit, not to what it
  submitted; left as it is (Shivam, 2 Dec): a browser does the same.
  A control with `defaultValue` or `defaultChecked` goes to that
  instead (kept, 2 Dec).
- **A reset sends no `input` event** (the first build sent one that did
  not bubble, to each control it put back; not accepted, and gone). Every
  `oninput` on the control would have run. What was asked, and found:
  - *Do bindings under the custom renderer go through Svelte's reset
    code?* No. `bind:` on an element is a compile error with
    `customRenderer` (`2-analyze/visitors/BindDirective.js`), so
    `bind_value` and `listen_to_event_and_reset_event` are never in an
    app. The only other caller of `add_form_reset_listener`,
    `remove_input_defaults`, returns unless it is hydrating. And the
    handler's key, `FORM_RESET_HANDLER`, is a `Symbol` private to Svelte.
  - *Can reset feed it?* There is nothing of Svelte's to feed, but its
    shape fits: what `bindings.js` writes for `bind:value` now leaves a
    handler on the node (`__on_reset`), and `reset` in `forms.js` calls
    each control's a microtask later. The same in an app with and without
    the DOM layer. `defaultValue` and `defaultChecked` do reach a custom
    renderer, as attributes of those names (`set_element_default_value`
    in Svelte's `operations.js`), so a reset goes to them when a control
    has one.
  - *Was `derived_inert` on the spike this event?* No. It came from the
    first version of the fixture added for the trial, where the remote
    query was only called inside `{#await getNotes()}`. It printed before
    the event existed, prints with the event's code removed, and prints
    in a run where no reset had put anything back yet (the second click
    on Send). Its stack is Svelte's batch `flush` → `is_dirty` →
    `update_derived` → `execute_derived`: an effect checking a derived
    whose own effect is gone. With the query at the component's top
    level (`const notes = getNotes()`, `notes.current`) it does not
    print.

**The two questions, answered by Shivam on 2 Dec, both built:**

1. Constraint validation: none for now, and no `checkValidity`. A form
   whose controls have `required`, `pattern`, `min`, `max`, `step`,
   `minlength` or `maxlength` is warned about once when it is submitted,
   unless it has `novalidate` (or the button `formnovalidate`, with which
   a browser does not validate either). Real validation is its own job,
   once the host can show a message and style `:invalid`.
2. A submit that no listener takes: a warning once per form, in every
   build, GET and POST alike, naming the form. `form.submit()` from a
   script is the same case. Nothing is loaded.

**On `sk-server-spike`** (a local branch `spike-forms-trial` on top of it,
with this work's runtime files and a remote form added to
`examples/sk-server`; not merged, not pushed), QuickJS and V8 alike:

- The form action from the page, the row the spike's report has as "no:
  fix 6": a click on Send posts through `use:enhance`, the action runs on
  the stem, and `form.got` shows on the page.
- A remote `form()` with a valibot schema, a text field and a checkbox
  through `fields.x.as(…)`: a short text comes back with its issue under
  the field; a valid one runs, its `result` shows, the query it refreshes
  updates on the page, and the form resets; an edit and a `reset()` after
  that go back to the empty form; Enter in the field submits.
- It found two bugs here, both fixed: a checkbox without a `value` read
  `undefined` where the DOM says `on`, so SvelteKit's `input` listener
  took the tick for false and Svelte unticked the box; and the reset
  above.
- The spike is 80 commits behind main: put this work's `dom.js` on it as a
  patch, not as the file. Main's has no `navigator` (it moved to
  `web.js`), and without one SvelteKit's router stops while it starts.

**Found on the way:** `test/mock-host.js` ran apps with V8's own `console`,
which a `vm` context has and which prints nowhere, so `shims.js` installed
none and "no errors logged" in the two mock-host tests could not fail. The
mock deletes it now; both tests pass with what the apps log in view.

**Left out, and why:**

- Validation: decided against for now (question 1 above).
- `defaultValue` and `defaultChecked` as properties: a reset reads the
  attributes; nothing was seen to read the properties.
- A list for `<select>`: Blitz draws none, so only the app can choose.
  `FormData` reads the choice; a reset leaves it alone.
- File inputs: Blitz opens its own file dialog in a window and tells the
  page nothing. Making them real means an event with the paths and a
  `File` over `sepal/fs`, with a permission decision of its own.
- `fieldset[disabled]`, the `formdata` event, image buttons' coordinates,
  `form.elements` by name, `<label>` activating a submit button, and
  `option:checked` (nothing can change a `<select>`).
- A copy from `cloneNode()` holds what the attributes say, not what the
  user typed since.
- Setting `input.value` or `checked` as a property still only changes
  JavaScript's side; it is how the layer was before.

## The stem's API: open (29 Nov 2026)

**Decision (Shivam, 29 Nov):** the stem's app-facing API stays open. Two
options are kept, for more testing later; neither is built now:

- **(A) SvelteKit's own server on the stem.** SvelteKit's files decide what
  runs there (`.remote.ts`, `+page.server.ts`, `+layout.server.ts`,
  `+server.ts`, `hooks.server`); the adapter writes SvelteKit's server
  build into `_server/` and an entry that hands its `respond` to `serve()`.
  The spike (`compare/results/sk-server-spike.md`, on branch
  `sk-server-spike`, kept as it is: not merged, not deleted) ran every
  remote function kind, a server load and action, an endpoint and
  `hooks.server` on both engines, with ten fixes, none inside SvelteKit.
  A query with a small argument costs 0.35 ms end to end, against 0.13 ms
  for a plain stem handler; SvelteKit's server takes 2.4 ms to load on the
  stem's thread and 0.6 MB more than a plain stem.
- **(B) Sepal's own `*.stem.ts` functions.** Functions in `*.stem.ts` files
  run on the stem; the page imports them and gets stubs that call them
  over the stem's in-process channel. For any app, SvelteKit or not, with
  no request path of SvelteKit's in between, and an API of Sepal's own to
  keep.

What both build on is PR #18 (branch `stem`): the thread, routing, streamed
responses with a window, `background: true` with `app.quit()`, and
`serve(handler)` from `sepal/stem`, experimental until this is decided.
SvelteKit's server files stop the build in the meantime. The PR C plan
below (SvelteKit's server code on the stem, the Tracker on a remote query)
is cancelled, as is the rework of PR #18 that would have wired SvelteKit in.

**The tests that would decide it**, each run both ways:

1. One real data layer, the Tracker's issues, written as remote functions
   (A) and as `*.stem.ts` functions (B).
2. A call per key press, and calls during a drag: does either show in the
   frame time?
3. Results of 1-10 MB: time, memory, and whether the page stalls.
4. Background work after the last window closes (`background: true`):
   timers, `fetch`, writing files.
5. Idle and memory over hours, with live queries open.
6. How often SvelteKit 3.5 and later change remote functions (A rides
   their changes; B does not).
7. Libraries, once SQLite and crypto exist on the stem (better-auth needs
   Web Crypto, `node:crypto` and cookies: spike item 9).

## The backend thread (phase 2, from 28 Nov 2026)

SvelteKit's server code, run in the app on a second QuickJS runtime on its
own thread: the stem. Designed and approved on 28 Nov; three PRs.

**29 Nov, Shivam:** SvelteKit's own files decide what runs on the stem:
`.remote.ts` (remote functions), `+page.server.ts` and `+layout.server.ts`
(loads and form actions), `+server.ts` (endpoints) and `hooks.server`.
Everything else runs in the UI; there are no `*.backend.ts` files, and apps
without SvelteKit have no stem. No cookie jar for now: `Set-Cookie` from the
stem is ignored, and `event.cookies` works within one request; the jar
comes when an app needs it. Requests and responses between the UI and the
stem are in-process messages in `Request` and `Response` shape: no sockets,
no ports. The rest of the 28 Nov design stands.

**A (branch `backend`): async context and the web module.** Useful on its own.

- rquickjs-sys's second patch: quickjs-ng PR #1920 at `372e423` (open and
  unreviewed upstream), a value carried through promise jobs. QuickJS-ng
  0.16.2's promise hooks fire nothing around reactions (#1740), so they
  cannot. V8 has the same as continuation-preserved embedder data.
  `__sb_host.continuation` and `set_continuation`; timers and frame
  callbacks capture it in `shims.js`; `async-context.js` is
  `AsyncLocalStorage`, which SvelteKit needs: it runs every remote function,
  load and action as `with_request_store(store, () => fn())` and clears its
  synchronous store at the first `await` (`get_request_store()` in every
  remote function's implementation).
- `web.js`: the web platform's classes for every app and the stem. Ours
  where ours is small and fits (URL 10.7 KB of bytecode, text 2.6 KB,
  `AbortController`, the Fetch API); web-streams-polyfill (82 KB, 0.32 ms
  from bytecode) and formdata-node (9.4 KB, 0.03 ms) where a spec-complete
  one costs little. Measured against whatwg-url (369 KB, 15 ms from source),
  whatwg-fetch (no streams), formdata-polyfill (85 KB) and llrt's modules
  (native, QuickJS only, tokio inside: not taken).
- `fetch` resolves at the headers and streams its body (`http.read`).

**Later, a size option:** load the streams and FormData code on first use.
web-streams-polyfill and formdata-node are 77-90 KB of an app's JavaScript
(96 KB of bytecode in the Tracker) that an app which never uses them still
loads. It has to be synchronous (`new ReadableStream()` and
`response.body` cannot await an `import()`): each class a getter on
`globalThis` that has the host evaluate the precompiled code at once
(bytecode on QuickJS) and puts the real class in its place, with `typeof`,
`instanceof` and subclassing as if it had always been there. That needs a
new host function evaluating app-folder code synchronously, on both
engines. Start-up does not need it (`compare/results/backend-a.md`: no
difference once measured properly).

**B (branch `stem`): the stem.** Built as designed; numbers in
`compare/results/stem.md`. After review (29 Nov): `Stop` interrupts the
stem's JavaScript (`Interrupt`: QuickJS's interrupt handler, V8's
`terminate_execution`) and waits for it at most 500 ms, then leaves a
stuck thread behind with a message; a streamed body has a 256 KB window
(`stem::Window`); page requests carry `Origin: http://app.localhost`; an
entry that throws while it loads makes every request fail with what it
threw. `serve()` is marked experimental.

- `stem.rs`: a thread with its own `JsEngine`, blocked on its channel
  (`Message`: requests, answers to its host calls, storage changes,
  cancelled responses, `Stop`), with `recv_timeout` until its next timer on
  the host clock. It runs `_server/index.js`, which calls `serve(handler)`
  from `sepal/stem` (`stem.js`, the stem's `__sb`).
- One `Api`, one manifest. Its other calls go through `Api::call` as the
  page's do; window, dialog, clipboard and updater calls go to the
  document as `MainCall`s, run in its turn (woken through the proxy's
  waker), and answer on the stem's channel. With no window left, they are
  refused.
- `AppFolder` has the page's view (no `_server/`: a 404) and the stem's
  (`server_code()`: only `_server/`). `node:async_hooks` is the host's
  (`async-context.js` compiled in); any other `node:` import is refused.
  `calyx --compile` compiles `_server/` through the stem's view.
- Routing (`http::to_stem`): a `GET` or `HEAD` of a file is the file;
  anything else on the origin goes to the stem, sent at the end of the
  turn that made the call, so the stem sees calls in order. Storage
  changes (`storage.change`, no public store yet) ride the same channel
  ahead of later requests.
- Responses stream: `stem.head`, `stem.chunk` (one answer at a time),
  `stem.end` / `stem.fail`; the page reads them through `http.read`. In an
  event stream, a chunk of comments at an event boundary is dropped.
  `http.cancel` (`ReadableStream.cancel()`) cancels the stem's stream,
  even while a read waits.
- No cookie jar: `Set-Cookie` from the stem is dropped, so the page's
  JavaScript never sees it and no later request carries it. (A jar was
  built on this branch and taken out again on 29 Nov; it is in the
  branch's history, `c82fa49`, if an app needs one.)
- Lifetime: the document holds the stem, so it stops with the last
  window. `background: true`: the window's `Host` holds it too and does
  not exit on the last window; `app.quit()` (`sepal/app`, no permission)
  ends the app, from the page or the stem.
- `examples/stem` is the fixture: a page and a hand-built `_server/`
  (a second Vite config), not a pattern for apps.
- Left for later: one web-module file shared by both bundles (each bundle
  has its copy of `web.js` today; sharing a chunk across the client and
  server builds is PR C's to decide). A network body cancelled while a
  read of it waits is dropped when that read returns, not at once.

**C: SvelteKit's server code on it.** Cancelled on 29 Nov: see "The
stem's API: open" above; kept here as the plan option A would follow. `sepal()` sets `ssr.noExternal` (the
bundle is then self-contained: 42 files, 466 KB for the Tracker, loading
in ~1.5 ms from bytecode); the adapter writes `dist/_server`, an entry, and
`server: true`, and the server-file check goes. **Server code is not
secret**: everything in `_server`, `$env/static/private` included, ships
inside the app; the adapter lists the private env values it compiles in
and warns, and the README says not to put secrets there.
`$env/dynamic/private` gets only what the manifest lists. Dev restarts only
the stem when only server chunks changed. `examples/sveltekit` gets a
remote function, a `+page.server` load with a form action, a `+server`
endpoint and `hooks.server`. Done when the Tracker loads its data through a
remote `query` and its idle numbers hold; the session also measures RAM
with and without server code, and what one call costs end to end through
SvelteKit's request path (a remote query with a small argument and
result).

## Start-up in parallel (28 Nov 2026, branch `startup-parallel`)

Before this, everything on the way to the first frame ran on the UI thread
in turn. Four changes, each measured alone (`compare/results/startup-parallel.md`):

1. The system's fonts are listed on a thread from `main`
   (`window::start_fonts`) while `run` makes the event loop; the document
   gets the list (`for_window_with_fonts`). Window visible 253 -> 228 ms.
2. That thread also asks for the Han fallback list, the one font call of the
   first layout that takes time (4.3 ms): fontique adds Han to every
   fallback query. Families, files and matching total ~1 ms.
3. The GPU device and the pipelines are made on a thread
   (`VelloHybridWindowRenderer::prepare`, anyrender patch 12); the surface
   is still made on the UI thread. 217 -> 197 ms.
4. The host polls the document as soon as the window exists, with a waker
   of its own; blitz-shell's first poll waited for `ResumeReady`, after
   AppKit's pass to show the window. The issues are on the page 37 ms
   before the window is visible. A first form called `complete_resume`
   early and painted 2-3 dropped frames before the window was shown; the
   final one leaves the first paint to blitz-shell.

Against main (session `startup-1`): window on screen -16 to -17 ms, first
frame -21 to -23, issues -70 to -72, and the first frame has the issues
(3 of 3 against 0 of 3). "The page started" no longer compares: the fonts
moved out of it.

Left as they are:

- **The first layout's ~14 ms that is not font work.** `construct` takes
  18-22 ms of the first style and layout's 20-24; fonts are ~5 of it
  (now ~1), the 192 inline layouts under 0.12 ms each. The rest was not
  traced.
- **blitz-shell renders before the window is shown**: its `complete_resume`
  paints on `ResumeReady`, and redraws render once the renderer is active,
  while macOS may not have shown the window yet; those frames are dropped
  (the surface is occluded). 1 (0-2) such render a launch, on main too.
  A fix for Blitz would be not to paint while the window is occluded or
  not yet shown.
- **What remains is mostly macOS's.** A bare winit window, same probes,
  bundled, nothing drawn, is visible ~150 ms from exec; event loop,
  launch and window creation are winit and AppKit, 80-95 ms on the UI
  thread whatever the app does. The page's JavaScript (~28 ms) is still on the
  UI thread.

## Early host calls (27 Nov 2026, branch `early-calls`)

A document made for a window held every host call until the window's
first poll. Now only `window.*`, `dialog.*` and `clipboard.*` wait
(`needs_window` in `document.rs`); the rest start at the end of the turn
that made them. Answers use the same channel and wake; one that arrives
before the event loop runs waits for the next turn, which before the window
is its first poll.

On the Tracker it changes nothing measurable (session `early-1`,
`compare/results/early-calls.md`): in bench mode it reads `bench.json`
and only then `fixture.json`, and that second call is made in answer to
the first, so it still starts at the first poll. The issues are never in
the first frame painted, on either build: the fixture lands 1-12 ms after
it. Getting them there needs the fixture read started before the first
poll: the app asking for both files at once, or the host running another
turn between the page's start and the window's first poll (not done).

## Prerendering the first screen: looked at, put off (27 Nov 2026)

The idea: show the app's first screen from HTML before any JavaScript
runs, then swap in the live UI in one batch. Not done, because the window
does not wait for JavaScript: the page, the app's chrome mounted, is
ready ~160 ms before macOS shows the window, and the first frame painted
already shows it. Everything on the way runs on the UI thread, one after
the other (ms from exec, bench Tracker): Blitz's `BaseDocument::new` 10-37,
the page and its JavaScript 37-65, winit's event loop 65-87, `run_app` to
`can_create_surfaces` 87-114, window creation 114-161, GPU device and
renderer 161-169, then ~60 ms in AppKit until the window is visible (a
50 ms sleep after creating the window delayed it by 50 ms: page work
cannot overlap it). Either way below helps only if the host opens the
window before the page's JavaScript runs, and then saves about those
28 ms.

**A, prerendering through SvelteKit** (tried on the Tracker, `ssr = true`,
`prerender = 'auto'`):

- Svelte compiles a custom-renderer component to an empty function for the
  server (`transform-server.js`: "no meaningful server representation"),
  so the pages came out empty. It needs a server compile without
  `customRenderer`: `withSepal()` can pass vite-plugin-svelte a
  `dynamicCompileOptions` that drops it when `generate` is `'server'`
  (SvelteKit 3 forwards options it does not use).
- Apps guard what runs at module top level with `browser`: Sepal's modules
  import in Node (`host-call.js` reads `globalThis.__sb_host ?? {}`), but a
  call fails there, and the Tracker reads files from `store.svelte.ts` and
  `bench.ts` at load. `ssr` has to be `true` (the starter's is `false`).
- The adapter writes the start address's prerendered page as `index.html`
  (following `/`'s redirect), keeps the fallback shell for other addresses,
  and wraps the markup in a marker.
- `bind:` values would be missing from prerendered inputs: the rewrite
  makes them attachments, which do not run on the server.
- The handover works with no new edit to SvelteKit's `client.js`: `kit.start`
  hydrates only when given `data`, so the adapter drops the start script's
  hydration payload and SvelteKit mounts fresh (`navigate({ type: 'enter' })`).
  `mount` appends to the target; the renderer removes the marker just
  before its first insert there, in the same batch and so the same `settle()`.
- It shows chrome only, never the user's data.

**B, a launch snapshot** (the page's HTML saved when the app quits or
hides, painted at the next launch): shows more (the last screen, data
included) and works without SvelteKit, but writes screen content to disk
(opt-in, the data directory), is stale, and shows the last screen when a
deep link opens another.

With either, input before the swap must be dropped by the host: queued
behind the JavaScript, it would be hit-tested against the live tree.

## First visits: QuickJS-ng's Map hash (27 Nov 2026, branch `alloc`)

The job was the ~50 ms a screen's first visit cost over a repeat (below).
About half of it was QuickJS-ng 0.16.2's Map and Set hash: a number key
hashed as `(low word ^ high word) * 3163` of its double, an object or
symbol as its address times 3163, and the bucket was the low bits, which
hardly change from key to key. Node ids 1 to 10,000 fell in 64 of 8,192
buckets, and the renderer keys `elements` and `by_tag` by id.

- `crates/rquickjs-sys` is rquickjs-sys 0.14.0 as on crates.io, with one
  change for this (`PATCH.md`, change 1; change 2 came on 28 Nov): every key but a string goes through murmur3's
  finalizer, the seed mixed in first. `tests/maps.rs` checks that equal
  keys stay one key (1 and 1.0, 0 and -0, every NaN) and the rest stay
  apart, on both engines.
- **It is temporary.** Upstream fixed it in quickjs-ng PR #1931 (merged
  22 Nov, in no release yet; issue #1815). Once rquickjs ships a
  QuickJS-ng with it, remove the `[patch.crates-io]` line and the folder,
  and bump rquickjs as its own commit.
- In a window (session `alloc-1`, `compare/results/alloc.md`) the Board's
  render turn is 21 ms shorter, Insights' 6, Issues' 5. Start-up, idle,
  RAM and the host's size are unchanged.

Tried and not taken: mimalloc as the host's allocator, QuickJS on Rust's
allocator, and reserving Blitz's node storage moved the first visit by
no more than run-to-run noise. An array of nodes instead of the
`elements` Map was not taken either: the hash fix covers it, and every
other Map keyed by numbers or objects too.

**What remains: ~40 ms**, the Board's first visit (113-123 ms headless)
over a repeat (73-76). Counters added to QuickJS for the purpose found the
same work within 9% (objects, mallocs, shapes) and no other weak hash
table (shapes and property tables take the top bits, atoms average one
probe a lookup). Two automatic collections run on the first visit and
none on the repeat, but turning them off saves only 3-6 ms. The rest is
the same operations costing more the first time. A next step would be
Instruments' CPU counters (cache and TLB misses), first visit against
repeat. It is its own job.

## Navigation costs (27 Nov 2026, branch `nav-cost`)

After every navigation SvelteKit walks the whole page twice: `a`, to set
up link preloading (each link's `href`, a `new URL` of it, five
`getAttribute`s on every ancestor), and `[autofocus]`. Three changes in
the DOM layer, each its own commit:

- A link's `href` is resolved once per attribute value and page address
  (`resolve_href` in `dom.js`): 4.9 to 0.47 µs a link.
- A selector's test is built once (`test_for` in `dom.js`): one tag, one
  attribute that must be there, one id or one class gets a test of its
  own, any other compound is matched directly. `querySelectorAll('a')` on
  the Board went from 1,775 to 800 µs, `[autofocus]` from 2,475 to 750.
- `url.js`: `searchParams` is made on first use, and the raw query and the
  no-authority flag are private fields: `new URL` from 4.27 to 0.87 µs.
  `searchParams` is no longer an own property, as in Node.

SvelteKit's loop went from 16.3 to 7.28 µs a link. In a window (session
`nav-1`, `compare/results/nav-cost.md`) the Board's render turn is 5.5 ms
shorter and Issues' 3.2. Insights' mark is 7.6 ms later with the same
render turn: the click's `requestAnimationFrame` waits for the next vsync,
and where the click lands in a 13 ms frame moves the mark. `drive` has a
`gc:` step for timing headless: without it, a Board visit varied from 78 to
117 ms, with it from 80 to 87.

Found on the way, and not changed:

- **A first visit pays for growth.** The Board's first visit costs ~50 ms
  over a repeat, on the old main too, spread evenly over its 300 cards.
  Making and dropping 20,000 of the renderer's nodes beforehand takes nearly
  all of it away (5-6 ms remains); plain objects, `Map`s or `WeakRef`s alone
  take 4-16 ms of it.
  Not `cn()`, Svelte's templates, Bits UI, the data, QuickJS's collector or
  its warm-up. Which part of the growth costs is the next job; startup's
  first screen probably pays the same.
- The split build's first visits trail a single bundle by 1-1.5 ms, and
  not on the Board: no turn waits for a route's stylesheet, and the chunk
  is read in the turn that renders it.
- With the growth taken out of both, the Board's first visit is ~14 ms
  behind the old main, ~9 of it the two walks before these changes; ~5 ms
  is not accounted for.
- The ancestor walk (4.1 µs a link) is SvelteKit's own calls.
- The caches keyed by text are least-recently-used, with limits
  (`lru.js`; their sizes in `__sb.stats().caches`): selectors and their
  tests 256 each, links 1,024, URLs 2,048. A desktop app runs for days, and
  Bits UI and app code build selectors and URLs with generated ids. Moving
  an entry on a hit costs ~0.2 µs, ~0.1 ms a Board navigation.

## Modules load as QuickJS bytecode (26 Nov 2026, branch `bytecode`)

`calyx --compile <dist>` compiles every module of the app folder with the
host binary itself and writes `x.js.qbc` next to each `x.js`: bytecode
without source text, with debug info. The adapter and `sepal()` run it
after every build, dev included (`compile_bytecode` in `vite/app.js`); a
machine without a calyx that can compile builds JavaScript only, with a
warning. `--bundle` compiles again inside the bundle with its own binary.
The QuickJS loader takes the bytecode when its header (`bytecode.rs`)
names this calyx, QuickJS-ng version and target triple, the module's URL,
and the `.js`'s size, checked on every launch, and its hash in dev;
otherwise it loads the `.js` and says why. It is read only through
`AppFolder`. V8 ignores `.qbc`. The `.js` files ship too, for now.

Why the header carries the target: QuickJS-ng writes native-endian, and
nothing in a module's bytecode depends on the word size, so the four
targets should agree, but only arm64 macOS has been seen to, and a wrong
guess is memory corruption, not an error. `JS_ReadObject` checks a format
byte and a checksum, which catch accidents and nothing else.

Measured (session `bc-1`, `compare/results/bytecode.md`, 1,000 issues):
the page starts 19-20 ms sooner, CPU to settled is 23 ms lower, RAM 5 s
after load 5.5 MB lower, idle CPU over 20 s 11.4 against 7.0 ms. First
visits move by 1-4 ms: a route's own chunk is small, and what is left of
its first visit is rendering (the Board's chunk is `nodes/6`, 6 KB, not
the 36 KB that `preload-fix.md` put down as the Board's: that is
Insights'). Those gaps go to the link-scan job. The app folder doubles
(972 to 1,964 KB, 60 to 105 files); a build takes 0.06 s longer, 38-41 ms
of it compiling 45 modules.

Left for later:

- **Dropping the `.js` from a bundle**, which runs only its own bytecode:
  530 KB for the Tracker. The `.js` is the fallback for an app folder run
  by another calyx, and what V8 loads.
- **The host's own script** (`page.js` and the page's nodes) stays
  JavaScript: 0.30 ms a launch.
- A one-off: a bench build of the Tracker once had 22 `.js` files of the
  build before it in `dist`. Three rebuilds, the same sequence included,
  were clean. If it shows up again, check whether `.svelte-kit/output`
  kept chunks from an earlier build.

## Apps are web builds, loaded from index.html (26 Nov 2026, branch `html-entry`)

A build is what a web build is: `dist/index.html`, its ES module chunks,
stylesheets, fonts and static files, and `app.json`. The host parses the
page into the document (html5ever, through blitz-html's tree builder), runs
its inline classic scripts and then its module scripts as a browser does,
and loads modules, stylesheets, fonts and images from the app folder only,
on both engines. `http://app.localhost/` is the page's address; a `fetch`
to it is answered from the folder. A SvelteKit app is
`sveltekit(withSepal({ adapter: adapter() }))` and `sepal()` after it, with
SvelteKit's default split build written as SvelteKit writes it;
`sepalKit()` is a stub that throws the new setup, for one release. The
CHANGELOG has the migration tables and the behaviour changes.

Measured (1,000 issues, interleaved sessions; `compare/results/`:
`html-entry.md` for `html-1`, `single-bundle.md` for `html-2`,
`preload-fix.md` for `html-3`): start-up is the same within a few ms, files
read to show the first screen went from 9 to 46, and RAM 5 s after load is
~5 MB lower than with one bundle. Navigation in the split build was 5-12 ms
slower than one bundle, most of it Vite's preload helper looking for
`meta[property=csp-nonce]` with `querySelector` (a walk of the whole page)
several times a navigation, and parsing two URLs per dependency. The DOM
layer now answers a selector that ends in a tag from an index of elements
by tag, and caches URL parses (f225c91): repeat visits are level with one
bundle. What is left is a route's first visit, when its chunks are read and
compiled (Board +10 ms, an issue +3.7). The split build stays the default:
Shivam chose it for the faster start and the lower RAM, and the first
visits are bytecode's job (they were not, it turned out: see "Modules load as QuickJS bytecode"). The release host grew 0.5-0.9 MB per platform
(html5ever and the module loaders); linux-arm64 is now just over
30,000,000 bytes, linux-x64 was over before.

Left for later, each its own job:

1. ~~**Bytecode**~~: done, branch `bytecode` (above); it did not close
   the first-visit gaps, which were not compiling. Then **prerendering**
   and **the server build** (the backend thread), which the adapter
   refuses today.
2. **The host's size on Linux**, under the 30 MB budget.
3. ~~**SvelteKit's link scan**~~: done, branch `nav-cost` (above): 16.3 to
   7.3 µs a link. The 4.7 ms the Board was still behind main without it
   was the `[autofocus]` walk.
4. ~~**Blitz hit testing clipped to `overflow: hidden`**~~: done, blitz-dom
   patch 14, for every box that clips its overflow (a scroll box too: the
   counter's buttons stopped taking clicks once its list was scrolled).
   `sepal/adapter`'s `pointer-events: none` on the route announcer can go.

## Native layer: backend, OS APIs and per-app host builds (24 Nov 2026)

Names follow the 24 Nov rename: the project is Sepal, the crate is `sepal`, and
the prebuilt host is calyx (binary `calyx`; npm `@ethercorps/calyx`, which since
0.1.0-alpha.1 installs one of four `@ethercorps/calyx-<platform>` packages).
The prompt to start it is at the end of this section.

**Order of the bigger plan (decided 24 Nov):** phase 1 is SvelteKit as the
only router (done on branch `sveltekit-only`, see "SvelteKit as the only
router" below), phase 2 is the backend thread, and this native layer is
phase 3. There is no launch date; the major needs come first.

The question: Electron apps have Node, Electrobun apps have Bun, Tauri apps
have Rust. What does a Sepal app write its "backend" in, and how does it
reach the OS beyond what the host ships today (`fetch`, files, dialogs,
clipboard, open, window, updater)?

### Decisions (Shivam, 24 Nov 2026)

- **One permissions manifest for everything:** the UI, the JS backend (see
  "Later") and native plugins. Default-deny, as today. Each plugin declares the
  key that gates it, and the app grants that key in `permissions` in
  `sepal.config.ts`.
- **The Tauri way for native code.** An app that needs more than the prebuilt
  host gets a `native/` Cargo crate and builds its own host from source, with
  its plugins and commands linked in.
- **No plugins loaded at runtime over a C ABI.** This was considered and
  rejected, for four reasons:
  - a plugin crash takes the app down with it
  - the C interface would have to stay stable forever
  - every plugin carries its own copy of Rust's standard library
  - plugins that start their own threads would undo the idle-CPU numbers
- **The prebuilt host (calyx, the four platform packages) stays** for apps
  without `native/`, and those apps never need Rust or cargo. It gets a few
  more commonly used APIs (below). Everything else becomes a plugin.
- **The patches stay patches.** All five patched crates remain in this repo:
  `crates/blitz-dom` and `crates/anyrender_vello_hybrid` (Blitz's),
  `crates/vello_gpu` and `crates/wgpu-hal` (the GPU memory fixes), and
  `crates/rquickjs-sys` (QuickJS-ng's Map and Set hash, added 27 Nov, and
  a value carried through promise jobs, 28 Nov). Apps
  get them through `[patch.crates-io]` lines that the CLI writes into
  `native/Cargo.toml`, the same five lines `crates/host/Cargo.toml` has.
  `crates/rquickjs-sys` is temporary: it goes, with its patch line, once
  rquickjs ships a QuickJS-ng release that has both quickjs-ng PR #1931 and
  PR #1920 (its `PATCH.md`).
- **The JS engine stays** (decided 22 Nov). With per-app builds, V8 becomes a
  per-app choice: `features = ["engine-v8"]` in `native/Cargo.toml`. The
  prebuilt host stays on QuickJS.

### Decided later on 24 Nov (these were the open decisions)

- **What joins the prebuilt calyx:** process, a settings store (JSON in the
  data directory), OS info, environment and locale (`sys-locale`), secrets
  (`keyring` 3) and notifications. Secrets and notifications share one D-Bus
  stack on Linux. Tray and menus, global shortcuts, autostart, SQLite and file
  watching stay plugins (tray and menus need GTK on Linux).
- **calyx size budget: 30 MB.** At 0.1.0-alpha.1 calyx is 25.4 MB on
  darwin-arm64 (25,437,456 bytes), 26.3 MB on darwin-x64, 29.3 MB on
  linux-arm64-gnu and 32.3 MB on linux-x64-gnu. Measured on 24 Nov: secrets
  built as a standalone Linux library came to 1.0 MB, about 300 KB of it the
  standard library and serde_json the host already has. The whole set is
  estimated at 1 to 1.5 MB.
- **The backend thread's lifetime is chosen per app:** `background: true` in
  `sepal.config.ts` keeps it running after the last window closes (tray
  apps); by default it stops and the app quits.
- **The `sepal` crate goes on crates.io for now.** Switching to git only may
  come later. Plugin crates go to crates.io too, because crates.io refuses
  crates with git-only dependencies. The crate depends on
  `blitz-dom =0.3.0-beta.4`, and each app's patch lines replace that.
  release.yml tags every release `v<version>` from 0.1.0-alpha.2 on (see
  "Automatic releases"); earlier versions have no tag.
- **Dev mode:** dev runs the same chunked output as a release, loaded by the
  host the same way. No Vite dev server and no HMR.

### Why the patches need care now

Cargo applies `[patch]` only in the workspace being built. Until now that was
always `crates/host`, so the patches always applied.

With per-app builds, the top level is the app's `native/` crate. Without the
patch lines, it compiles against the stock crates and quietly loses what each
`PATCH.md` lists: the nineteen changes to `blitz-dom`, the thirteen to
`anyrender_vello_hybrid` (the glyph atlas, damage tracking), the GPU
memory fixes in `vello_gpu` (two) and `wgpu-hal` (three; without them the
first blit costs about 80 MB of driver memory), and the Map and Set hash in
`rquickjs-sys` (three: without the first the Board's first visit is about 25 ms
slower, without the second `AsyncLocalStorage` loses its value at the first
`await`, without the third a module linked again after a failed link aborts
the app when it ends).
Step 1 makes that impossible.

### Order of work

Do these in order. Each ends with something Shivam can check.

#### 1. Make an unpatched build fail

Add a marker to each of the five patched crates, `pub const SEPAL_PATCHED: u32`,
set to the number of changes its `PATCH.md` lists: 15 in `blitz-dom`, 12 in
`anyrender_vello_hybrid`, 2 in `vello_gpu`, 3 in `wgpu-hal`, 2 in
`rquickjs-sys` (in `src/lib.rs`: its changes are in C). Refer to all five
from the host. A build against a stock crate then fails to compile, with an
error that names the missing `[patch.crates-io]` line.

Document the marker in each `PATCH.md`, as a `sepal patch` like the others.
When a patched crate is upgraded or a change is added, the marker changes
along with the patches.

**Check:** removing the patch lines from `crates/host/Cargo.toml` fails the
build with that message.

**Done (29 Nov, branch `patch-guard`).** Not a `const`: rustc's "cannot
find value" names no patch line. Each patched crate has
`links = "sepal-<crate>"` and a build script printing `cargo:patched=N`,
N the revision of its patches, raised whenever anything in them changes
(a count of changes would miss an edited one); `crates/host/build.rs`
reads `DEP_SEPAL_<CRATE>_PATCHED` for all five (the three the host only
reaches through others are direct dependencies for this, with no features
of their own) and stops a build that lacks one, or has another revision,
printing the `[patch.crates-io]` lines with the git URL and this release's
tag. The three new build scripts take ~0.5 s each to compile, in parallel
with crates that take far longer; the release host is the same size to the
byte (18,801,168).

For step 7: `cargo package`'s verify build does not apply the workspace's
`[patch.crates-io]` (the packaged manifest has none), so it compiled the
stock crates, and the guard stopped it. It would have failed anyway: the
host calls APIs only the patched copies have. Given the five patches as
cargo config instead (`--config 'patch.crates-io.blitz-dom.path="…"'`, or a
`.cargo/config.toml` in CI), `cargo package` passes, guard included: that
is how `cargo publish` should run, with no `--no-verify`. Give it a
`--target-dir` of its own: the verify build shares the workspace's, with the
same hash for the build script, and the workspace's build went on running
the packaged copy's build script (from before an edit) until
`cargo clean -p sepal`. Also for step 7:
the stem (PR #18) compiled `packages/sepal/src/async-context.js` in with
`include_str!`, a file outside the crate, which `cargo package` cannot
include; it moved into the crate (`src/async-context.js`, step 7).

#### 2. The host as a library

`crates/host`, already the `sepal` crate with the `calyx` binary, becomes a
library plus a thin binary. `lib.rs` already exists and `main.rs` already uses
`sepal::app::App`. What's missing is a public builder:

```rust
sepal::App::new()
    .plugin(sepal_watch::init())
    .command("tracker.import", import_repo)
    .run();
```

- **`command(name, fn)`:** takes `fn(T) -> Result<U, String>`, where
  `T: Deserialize` and `U: Serialize`.
  - By default it runs on a worker thread, the same way `Api::call` returns
    `Work` today (`Plan::Later` in `host_work`).
  - A main-thread variant (`Plan::Now`, like `window_call`) is for anything
    that needs the window or AppKit.
- **`Plugin`:** a name, the permission key that gates it, its commands, and
  setup and teardown hooks.
  - The built-ins (`fs`, `http`, `dialog`, `open`, `window`, `clipboard`,
    `updater`) stay as they are.
  - Plugin calls are routed after the built-ins in `host_work`.
- **`Permissions` becomes extensible,** so plugin keys are read from the
  manifest too. An unknown key is an error unless a registered plugin claims
  it. This is the rule `Permissions::parse` already follows: a typo must not
  turn into "allowed" or "not allowed".
- **The prebuilt binary** is `App::new().run()` plus the built-ins chosen
  above.
- Commands and events must reach both JS runtimes (UI and backend thread),
  since the backend thread lands before this work.

**Check:** the prebuilt release binary stays the same size, within a few KB.
All host tests pass on both engines.

##### Design (29 Nov, branch `host-library`), for Shivam's review

This is the API the `sepal` crate publishes in step 7. Not built yet; the
three questions at the end wait for Shivam.

**The public types,** at the crate root:

```rust
pub struct App;    // the builder
impl App {
    pub fn new() -> Self;
    pub fn plugin(self, plugin: Plugin) -> Self;
    /// An app's own command, on a worker thread.
    pub fn command<T: DeserializeOwned, U: Serialize>(
        self, name: &str,
        run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
    ) -> Self;
    /// The same, run on the main thread in the document's turn: for what
    /// needs the window or AppKit. Keep it quick: the page waits.
    pub fn main_thread_command<T, U>(self, name: &str, run: impl Fn(&Call, T) -> …) -> Self;
    /// Everything `calyx` does today, with these commands and plugins.
    pub fn run(self) -> std::process::ExitCode;
}

pub struct Plugin;
impl Plugin {
    /// `name` is the plugin's namespace and its permission key.
    pub fn new(name: &'static str) -> Self;
    pub fn command<T, U>(self, name: &str, run: …) -> Self;             // `<plugin>.<name>`
    pub fn main_thread_command<T, U>(self, name: &str, run: …) -> Self;
    pub fn setup(self, run: impl FnOnce(&Setup) -> Result<(), String> + 'static) -> Self;
    pub fn teardown(self, run: impl FnOnce() + 'static) -> Self;
}

/// What a command gets besides its argument (question 3).
pub struct Call;
impl Call {
    pub fn from_stem(&self) -> bool;
    /// The plugin's entry in `permissions`, as written; `None` for an app's
    /// own command.
    pub fn permission(&self) -> Option<&serde_json::Value>;
}

pub struct Setup;
impl Setup {
    pub fn permission(&self) -> Option<&serde_json::Value>;
}
```

- Commands are closures, so a plugin keeps its state in what they capture
  (an `Arc` made in its `init()`); there is no state registry. All of them
  are `Send + Sync`, main-thread ones included: the registry is shared with
  the stem's thread, which has to know where each command runs.
- `Call` and `Setup` have methods, not public fields, so step 3 can add
  `events()` to both without breaking anything.

**Setup and teardown.**
- `setup` runs once per process, in `run()`, on the main thread: after the
  manifest is read, before the document and the stem start, so before any
  JavaScript. Plugins run it in the order they were added. It gets the
  plugin's permission value, to check it; an `Err` stops the app with its
  message, as a bad manifest does. In step 3 it also gets an event handle,
  for what outlives a call (a tray icon, a watcher).
- `teardown` runs once, in reverse order, after the event loop has ended
  (the last window closed, `app.quit()`, or `updater.install`) and the
  stem has stopped. It gets nothing. It does not run when the process
  crashes.
- Neither runs for `--bundle`, `--compile`, `--version` or
  `--updater-keygen`. A dev reload restarts the page and the stem, not the
  plugins: their state outlives it.
- Invariant 7 binds them: a plugin never starts a thread that wakes on an
  interval.

**From JavaScript,** the same in the page and in the stem:

```js
import { invoke } from 'sepal/native';
const repo = await invoke('tracker.import', { url });
```

- `invoke(name, args)` is `host_call('native.' + name, args)`. Every command
  is under the host call group `native`, so no command can collide with a
  built-in, today's or step 6's. A plugin's npm package wraps it
  (`watch(path)` calls `invoke('watch.start', …)`).
- **From the page:** `host_work` sends `native.*` to the registry. A
  worker command is `Plan::Later`, through `Api::call`; a main-thread
  command is `Plan::Now`, and before the window exists it waits like the
  window's calls (`needs_window`).
- **From the stem:** `handle_calls` sends a main-thread command to the
  document as a `MainCall` (`on_main_thread` asks the registry), and runs a
  worker command through its `Api`, answering on its channel, as it does
  for `fs`. `call.from_stem()` is true.
- **Refusals:** "this host has no command named tracker.import" (the
  prebuilt calyx adds: an app's own commands need a `native/` build);
  "tracker.import: bad arguments: …" from serde. A panic in a command still
  answers, as `api::spawn` does today; a main-thread command is caught
  the same way, so it cannot take the window down.

**Namespaces.**
- A plugin's name is its namespace and its permission key:
  `Plugin::new("watch").command("start", …)` is `watch.start`, gated by
  `permissions.watch`. Names are lowercase letters, digits and `-`.
- A plugin may not take a built-in permission key (`http`, `fs`, `dialog`,
  `clipboard`, `open`, `window`) or one step 6 will add (`process`,
  `settings`, `os`, `secrets`, `notifications`: reserved now, so that step 6
  breaks no app).
- An app's own commands take any name whose first segment is not a
  plugin's (`tracker.import`).
- Two commands of one name, an app command in a plugin's namespace, or two
  plugins of one name stop `run()` with an error, before anything starts.

**Permissions.**
- `Permissions` gets `plugins: BTreeMap<String, Value>`, the entries of the
  keys the registered plugins claim, as written.
  `Permissions::parse(block, claimed)` reads the built-in keys as today and
  keeps a claimed key's value. Any other key is an error: "app.json:
  `permissions.watch` is not a permission this host knows (built in: …;
  from plugins: …)".
- **That is new.** Today only a wrong type is an error, and an unknown key
  is ignored, so a typo in a key quietly means "not allowed". After this,
  an app with a stray key stops at launch, on the prebuilt calyx too (where
  a plugin's key without a `native/` build is the likeliest one).
- A plugin's command runs only when its key is granted: anything but
  absent or `false`. Otherwise it is refused with `denied("watch.start",
  "watch")`: "… is not allowed: add it to `permissions.watch` in
  sepal.config". What the value means (a list of folders, an object) is the
  plugin's: `call.permission()` hands it over, and its `setup` can reject a
  value it cannot read.
- `run()` loads the app with the plugins' keys. Plain `App::from_dir`
  (tests, `--bundle`) claims none.
- The config's TypeScript type (`Permissions` in `vite/vite.js`) is closed.
  Step 5, with the first plugin's npm package, opens it as an interface
  that plugin packages augment. Not in this step.

**What moves.**
- **`main.rs` (355 lines) → `src/cli.rs`:** the argument parsing and every
  mode (the window, `--watch`, `--screenshot`, `--bundle` with signing and
  notarising, `--compile`, `--updater-keygen`, `--version`, the launch from
  inside a bundle). A per-app binary needs them all: the CLI runs `--watch`,
  `--compile` and `--bundle` with whatever binary `SEPAL_HOST` names, and
  `--bundle` copies `current_exe()`.
- **`main.rs` becomes one line,** `fn main() -> ExitCode {
  sepal::App::new().run() }`: that is the prebuilt calyx, built-ins
  included.
- **New `src/command.rs`:** `App`, `Plugin`, `Call`, `Setup`, and the
  registry. The registry maps each name to an erased
  `Arc<dyn Fn(&Call, Value) -> Result<String, String> + Send + Sync>`, with
  the thread it runs on and the plugin that owns it.
- **`Api`** holds the registry, so the page and the stem see the same
  commands. `Api::call` is told who is calling (page or stem) and routes
  `native.*`.
- **`SvelteDocument`:** `host_work` and `needs_window` know main-thread
  commands. The window's constructors get the registry from
  `window::run`. `for_app` stays as it is, with no commands. Tests, and
  plugin authors in their own crates, get a headless document with
  commands from `App::document(dir)`.
- **`stem.rs`:** `on_main_thread` asks the registry.
- **Renamed:** today's `sepal::app::App` (a loaded app folder: page,
  manifest, paths) becomes `sepal::app::AppDir`, so that `sepal::App` is
  only the builder. A mechanical rename in about 25 files, most of them
  tests.
- **`lib.rs`:** `pub use command::{App, Call, Plugin, Setup}`. The other
  modules stay `pub`, because the tests and `examples/drive.rs` use them,
  but are `#[doc(hidden)]`: the builder is the documented API that step 7
  publishes.
- **Cargo:** `serde = "1"` becomes a direct dependency, because the bounds
  name its traits. It is already in the tree through `serde_json`, so
  there are no new crates.
- **Size:** the code is the same code moved, plus a small registry. The
  generics are only compiled into a binary that registers commands, which
  calyx does not.

**Tests:** in a new `tests/commands.rs`, on both engines:
- an app command called from the page and from the stem (`from_stem()`
  reports which);
- a main-thread command, held until the window exists;
- a plugin command refused without its key, and run with it, seeing the
  value;
- an unknown permission key stopping the load;
- the name collisions stopping `run()`;
- bad arguments, and a command that panics;
- `idle_turns_do_no_work` with a plugin registered.

**Left out:** events (step 3), async commands, TypeScript types generated
from Rust, which window called, and permission keys for an app's own
commands (questions 1 to 3).

**Questions for Shivam,** each with the recommendation:
1. **Does an app's own command need a permission key?** Recommended: no;
   plugin commands always do. An app's commands are its author's own code,
   linked into its own binary, and the author would grant the key anyway.
   The manifest guards the OS from what the app's JavaScript may do, and
   an app command already is that decision.
2. **Async commands now, or sync only?** Recommended: sync only. Each
   worker command already runs on a thread of its own (`api::spawn`), so it
   can block, and its answer wakes the loop as a host call's does. Async
   needs an executor. Tokio would be a new dependency, megabytes in size,
   with threads of its own: against the size check and invariant 7. The
   ceiling is a thread for each call in flight: fine for dozens, not
   thousands. Revisit when a plugin needs many waits at once (a socket
   server), as a `command_async` on a runtime the app brings.
3. **What does a command get besides its argument?** Recommended: `&Call`
   now, with `from_stem()` and `permission()`. Step 3 adds `call.events()`,
   and `Setup::events()` for listeners that outlive a call. There is no
   window id while there is one window; `call.window()` comes with the
   second one. Main-thread commands get the same `&Call` and no window
   handle yet: they reach AppKit themselves, and a handle comes when a
   plugin needs one.

**Answers (Shivam, 29 Nov):** 1. no key for an app's own commands; 2. sync
only for now; 3. `&Call` with `from_stem()` and `permission()`, as above.
Yes to the `AppDir` rename and to the unknown-key rule, with three
changes: every load inside `run()` claims the plugins' keys (the launch
from inside a bundle and `--bundle` included); teardowns run on the
updater's relaunch too; the unknown-key error says a plugin's key needs a
`native/` build that adds the plugin.

**Done (29 Nov, branch `host-library`).** As designed, with these
differences:
- **Every load in `run()` claims the plugins' keys:** `AppDir::load(dir,
  commands)` in `cli.rs` for the window, `--watch` and its reloads,
  `--screenshot`, the launch from inside a bundle, and both reads of
  `--bundle` (`bundle_macos` takes the commands). Only tests use
  `AppDir::from_dir`, which claims none.
- **The commands travel on `AppDir`** (`commands: Arc<Commands>`), so
  `window::run`, the dev reload and the document's constructors needed no
  new parameters.
- **`App::load(dir)`** instead of `App::document(dir)`: it returns the
  `AppDir`, so a test can change the manifest before it makes the
  document.
- **The updater relaunches last:** `updater.install` installs, records
  the bundle and ends the app through `app.quit()`'s hook; the event loop
  ends, the stem stops, the teardowns run, and only then does `App::run`
  start the new version (`open -n`), its very last step. Two versions on
  one data folder at once would break once `localStorage` saves on close
  and single-instance exist. A relaunch that fails then is printed; the
  update is installed either way. Without an event loop (headless) it
  relaunches and exits at once, as before.
- **Found here, fixed on branch `stem-early-stop`:** stopping a stem
  within milliseconds of its start aborted the process in
  `JS_FreeRuntime`. The stop interrupted the linking of `_server/`, the
  stem imported its entry again, and QuickJS-ng's second link of the same
  modules kept references the first had taken (rquickjs-sys change 3,
  `PATCH.md`). A link that fails on a missing import does the same.

**Size:** the release host (`--profile dist`, darwin-arm64) is 18,950,096
bytes, 16 more than main at `a3c8d56` (18,950,080). In code it is about
6.8 KB more (`__text` +5,064 bytes, the rest unwind tables and strings),
which still fits in the same 16 KB page of `__TEXT`; on Linux, with 4 KB
pages, expect the file to grow by about that much. The first build was
+16,544 bytes (`__text` +12,040): the registration checks ran in `run()`,
with a sort, and `with_plugins` was generic, inlined once for each mode.
Now each check runs when something is registered, so calyx, which
registers nothing, has no code for them, and `with_plugins` takes a boxed
body.

**Tests:** `tests/commands.rs`, 10 tests: those in the design, plus a
bundle that grants a plugin's key and the load a bundled launch does, the
setups and teardowns around `--screenshot`, and a host with no commands. `pnpm test` passes (193 host tests), and so does the V8
suite (185).

#### 3. Events from Rust to JS

- Add `emit(name, json)`, callable from any thread. It delivers to JS listeners
  registered with `on(name, fn)` in `sepal`, in whichever runtime listens.
- Wake the event loop the way call answers do today (the `answers` channel plus
  the waker), never by polling.
- Tray clicks, shortcuts and file watching all need this.

**Check:** `idle_turns_do_no_work` still passes. An event sent from another
thread, with no window activity, reaches JS with one wake-up.

##### Design (30 Nov, branch `events`)

This adds to the API the `sepal` crate publishes in step 7. Shivam's
answers to the four questions are at the end; three of them changed the
design, and it is written here as changed.

**From Rust:** a handle, `Events`, from `Call` and `Setup`. Both methods are
new, so step 2's API stays as it is.

```rust
/// Sends events to JavaScript. Cheap to clone, `Send + Sync`: a command
/// moves one into the thread it starts (a watcher's), a setup keeps one.
#[derive(Clone)]
pub struct Events;
impl Events {
    /// Send `value` as the event `name` (a plugin's handle prefixes its own
    /// name: `change` is `watch.change`). From any thread; never blocks.
    pub fn emit(&self, name: &str, value: &impl Serialize) -> Emitted;
    /// The runtime this handle is aimed at has gone (question 4).
    pub fn is_closed(&self) -> bool;
}

#[non_exhaustive]
pub enum Emitted {
    /// Queued for at least one runtime that listens for `name`.
    Sent,
    /// No runtime listens for `name` (yet, or any more): dropped.
    Unheard,
    /// Its queue is full in every runtime that listens for it: dropped,
    /// and counted for JavaScript (question 3).
    Full,
    /// The runtime this handle is aimed at has gone: dropped (question 4).
    Gone,
}

impl Call  { pub fn events(&self) -> Events; }   // aimed at the caller (question 1)
impl Setup { pub fn events(&self) -> Events; }   // every runtime that listens
```

- `value` becomes JSON on the emitting thread, so the main thread never
  serialises a watcher's events. A value that is not JSON (a map with
  non-string keys) is logged and dropped, as `Unheard` is.
- An app's own command's handle sends the name as given.
- **Listening needs the key.** `events.listen` for a name in a plugin's
  namespace (`watch.change`) is refused unless `permissions.watch` is
  granted, with the message a refused command gets: "the event
  watch.change is not allowed: add it to `permissions.watch` in
  sepal.config". An app's own events need none.

**From JavaScript,** next to `invoke` in `sepal/native`, the same in the
page and in the stem:

```js
import { invoke, on } from 'sepal/native';
const off = on('watch.change', (change) => { … });
await invoke('watch.start', { path });
off(); // removes this listener
```

- `on(name, fn)` keeps its listeners in `host-call.js`, which both runtimes
  already share (`__sb.resolve` is there). The first listener for a name
  tells the host with a host call, `events.listen` (`{ name, listening:
  true }`); removing the last one sends `listening: false`. Host calls are
  processed in order at the end of the turn, so `on(…)` then
  `invoke('watch.start')` in the same turn cannot miss an event.
- The listener gets the value, parsed. Each event is a task of its own: the
  host delivers one per call into JavaScript and runs microtasks in between,
  as it does for timers. A listener that throws is reported like any
  callback, and the others still run. A refused `events.listen` removes the
  name's listeners and prints the refusal (`console.error`).
- **What the hub cut** reaches the same listeners, in order, as a call with
  no value: `listener(undefined, { dropped: 12 })`, where the 12 events
  would have been. JSON has no `undefined`, so no event looks like it.
- `events.*` is a group of its own, not under `native.`, so no command name
  can collide with it.

**How an event gets there, never by polling.**
- **The hub,** `Arc<Hub>`, is in `Commands`, so every `AppDir::load` shares
  it and it outlives a dev reload, as the plugins do. It holds a weak
  reference to each runtime's **sink**: a queue of `(name, json)`, the names
  that runtime listens for, and how to wake it.
- **The page's sink** is made by `SvelteDocument::new` and woken through the
  same `waker` that call answers use (`answers` plus `waker` in
  `document.rs`). `turn()` delivers the queue right after the answers,
  one call to `__sb.event` per event (`js.deliver`, which both engines
  have). Before the window's first poll there is no
  waker yet; events wait in the queue for the first turn, as answers do.
  Window calls are held at start-up (`needs_window`); events are not.
- **The stem's sink** is made by `Stem::start` and woken with one
  `Message::Events` on its channel. Its loop, which blocks in `recv`,
  drains the queue and delivers to the stem's `__sb.event`. The stem
  answers its own `events.listen` calls, on its thread, since the sink is
  its own.
- **One wake-up per burst:** `emit` wakes a runtime only when its queue goes
  from empty to not empty. A thousand events while the page is busy cost one
  wake-up.
- **A long queue takes several turns:** a turn delivers at most 64 events,
  and wakes the runtime again for the rest, so a burst does not hold up a
  frame (or, in the stem, the requests behind it).
- **The bound is per name, per runtime:** at most 1 MB of a name's event
  JSON waits in a runtime's queue. A flooding watcher fills its own name's
  share and cannot push out another plugin's events (a tray click). An
  event past it is dropped and counted; the count waits in the queue as a
  marker where the events would have been, and later drops before the next
  event that gets in add to it. The order is kept per name, and across
  names as they were sent.
- `emit` takes a lock on the hub (the list of sinks) and one on the sink.
  It never waits on JavaScript and never blocks a caller: an OS callback
  thread (FSEvents) or a main-thread command can call it.
- Nothing has a timer, so invariant 7 holds: an idle app with listeners and
  a plugin's handle has nothing that wakes it.

**Tests,** in a new `tests/events.rs`, on both engines:
- an event from another thread, with no window activity, reaches the page
  with exactly one wake-up (a counting waker, as
  `timers_wake_the_event_loop` has) and reaches the stem with exactly one
  (`Status::wakes`);
- `call.events()` is aimed at the caller: started from the stem, the page's
  listener hears nothing; `setup.events()` reaches both;
- `Unheard` before `on`, `Sent` after, `Unheard` again after `off()`;
- a burst past the bound: `Full`, another name still `Sent`, the page
  gets the events up to the bound, at most 64 a turn, then
  `{ dropped: n }` with the number `emit` reported `Full`, then what was
  sent once there was room, in order;
- a refused `events.listen`, with the message, and `Unheard` after it;
- `Gone` and `is_closed()` once the document that called is dropped;
- `idle_turns_do_no_work` with a listener and a plugin holding a handle.

**Size:** the hub and the sinks are in calyx too (it has no plugins, but it
is the same `run()`), a few KB. Measured on the dist build when built.

**Questions for Shivam,** each with the recommendation:

1. **Every runtime that listens, or the one that called?** Recommended:
   `call.events()` is aimed at the runtime that made the call, and
   `setup.events()` goes to every runtime that listens. What a command
   starts (a watcher) belongs to its caller: if the page and the stem both
   watch, each hears its own changes and not the other's, without the
   plugin putting ids in every event. Something with no caller (a tray
   click, a global shortcut) comes from `setup` and goes to whoever listens.
   Aiming also answers question 4, because the handle knows its runtime. A
   command that wants to tell everyone keeps the handle its plugin's
   `setup` got (an `Arc<OnceLock<Events>>` its commands share).
2. **An event nobody listens for, or one sent before the page exists?**
   Recommended: dropped, never queued, and `emit` says so (`Unheard`). The
   host knows which names each runtime listens for, so an event nobody hears
   costs no wake-up and no memory. A setup runs before any JavaScript, so
   anything it sends then is unheard by definition. What a page needs at
   start is state, not an event: a plugin gives it with a command
   (`invoke('tray.state')`), which also works after a reload. A queue for
   the not-yet-listening would need a size and an age limit, and would
   replay old events into a page that has moved on.
3. **What bounds a burst?** Recommended: each runtime's queue holds at most
   1 MB of event JSON (the stem's stream window is 256 KB a response; this
   is a whole runtime's). An event that finds the queue at or over the
   bound is dropped and `emit` returns `Full`, so the plugin knows and can
   coalesce or send one "rescan" later, as inotify's overflow does; the host
   prints one line per burst it cut. `emit` never blocks instead: the
   sender may be an OS callback thread or the main thread. Delivery takes
   the whole queue in one turn; if a burst of that size ever makes a turn
   too long, a later change can cap a turn at part of it and wake again.
4. **How does a plugin learn its page or stem has gone?** Recommended:
   `emit` returns `Gone` from a handle aimed at a runtime that has gone (a
   dev reload replaced the page and the stem, the window closed while the
   stem runs on, or the stem stopped), and `is_closed()` says the same
   without sending. A watcher drops itself at its next change. Nothing
   changes in step 2's API: `Events` and both `events()` methods are new.
   The catch: a watcher that sees no change keeps its OS watch until it does
   or the app quits (teardown). That only happens in dev, across reloads,
   because a page goes away for good only when the app ends. If a plugin
   needs to let go at once, `Events::on_close(fn)` can come later, run on
   the main thread when the runtime goes.

**Answers (Shivam, 30 Nov):** 1. aimed: `call.events()` reaches the runtime
that made the call, `setup.events()` every runtime that listens. 2.
dropped: an event nobody listens for is never queued, and `emit` returns
`Unheard`. 3. the 1 MB bound and a non-blocking `emit`, with three changes,
written into the design above: the bound is per name, per runtime, so a
flood cannot push out another plugin's events; the hub, not the plugin,
tells JavaScript what it cut, in order, once there is room (a plugin told
`Full` could only resend on a timer, which invariant 7 rules out:
inotify's overflow, reported in-band); and a long queue is delivered over
several turns. 4. `Gone` and `is_closed()` now, `on_close` later. Plus a
rule: listening for a plugin's events needs its key.

**Done (30 Nov, branch `events`).** As designed above, with these notes:
- **`src/events.rs`:** `Hub`, `Sink`, `Events`, `Emitted`, `LIMIT` (1 MB)
  and `PER_TURN` (64). A runtime's queue is one list in the order events
  were sent, with each name's bytes and its open cut counted beside it, so
  the order holds across names too. The cut is an entry in that list,
  counted up by the drops that follow it until an event of its name gets
  in again.
- **`App::plugin_events(plugin)`,** `#[doc(hidden)]`: the handle a setup
  gets, for tests, which run no setups.
- **`off()` drops the listener at once.** Events already queued for it
  still arrive and find no listener; the host stops queueing that name at
  the end of the turn.
- **`events.listen` arguments are read through `serde_json::Value`:** a
  `#[derive(Deserialize)]` for them cost calyx about 10 KB.
- **Size:** the release host (`--profile dist`, darwin-arm64) is
  18,966,672 bytes, 16,560 more than main at `3b21b29`
  (18,950,112): one more 16 KB page of `__TEXT`, for 14,336 bytes of code
  (`Api::listen`, `Sink::take`, the sinks' set-up in the document and the
  stem, a hash map and a deque of new types). The first build was
  +33,136 bytes, the derive above and a second hash table for the names
  listened for, now a field of each name's share.
- **Tests:** `tests/events.rs`, 8 tests, on both engines: the page woken
  once by an event from another thread (it first waits for the fixture's
  own `fetch` at mount, which under load can answer after the first
  poll), the stem woken once, aimed and to every runtime, `Unheard` and
  `Sent` around `on` and `off()`, a burst (per-name bound, the cut in
  order, 64 a turn), the refused listen, `Gone`, and idle turns with
  listeners.

#### 4. `native/` in the CLI

- **`sepal native init`** writes `native/Cargo.toml`, depending on the `sepal`
  crate from crates.io, with the five `[patch.crates-io]` lines pinned to this
  release's git tag, and `native/src/main.rs`.
- **`sepal add <plugin>`** adds four things: the crate, the npm package,
  the `.plugin()` line and the `permissions` entry.
- **When `native/Cargo.toml` exists,** dev and `--bundle` build it with cargo
  and hand the binary over through `SEPAL_HOST`. `find_host` in
  `packages/host/index.js` already takes that variable first, and the CLI
  skips its version check for it, as a per-app build needs. Apps without
  `native/` don't change.
- **One shared `CARGO_TARGET_DIR` per machine,** in the OS cache directory.
  Stylo, wgpu and Vello then compile once, and later apps mostly just relink.
- **JS edits still reload without cargo.** Only changes under `native/`
  trigger a rebuild. Dev uses the dev profile, which is already tuned.
- **Missing toolchain:** print one clear message with the install steps:
  rustup, plus Xcode Command Line Tools on macOS or a C compiler on Linux.
  Windows is on hold.
- **Licences:** a per-app binary needs its own `THIRD-PARTY-LICENSES.txt`,
  because Stylo is MPL-2.0. (Done first, on branch `licences`: the
  generator is `packages/sepal/vite/licenses.js`, and `--bundle` puts the
  file in `Contents/SharedSupport/`, calyx's own from beside its binary or
  the one `--licenses` names.) `--bundle` runs `scripts/third-party-licenses.js`
  against `native/Cargo.toml`. Today that script always reads
  `crates/host/Cargo.toml` and writes into this machine's
  `packages/calyx-<platform>/`; both paths become arguments.

**Check:** `examples/native`, with one command plus the file-watching plugin,
builds and runs through the CLI. Record two times: the cold build, and the build of a
second app with the same versions on the shared target directory.

##### Design (30 Nov, branch `native-cli`)

This sets what app authors type and what their `native/` folder holds.
Shivam's answers to the five questions are at the end; his three changes are
written into the design here.

**What an author types:**

```sh
pnpm sepal native init     # writes native/
pnpm dev                   # vite build --watch: builds native/ too, then opens the window
pnpm sepal native build    # the same build, on its own: errors, CI (prints the binary's path)
pnpm sepal native update   # after upgrading sepal: points native/ at this release
pnpm bundle                # vite build && sepal bundle: builds native/ with `dist`
```

An app without `native/` changes in nothing.

**`sepal native init`** stops if `native/` exists. It writes three files.
The crate name comes from the app's `id` in `sepal.config.ts` (`app.sepal.tracker`
becomes `app-sepal-tracker`; without an `id`, from package.json's `name`).

`native/Cargo.toml`:

```toml
# This app's own host: everything calyx does, plus the commands and plugins in
# src/. `pnpm dev` and `sepal bundle` build it; `sepal native build` on its own.
[package]
name = "app-sepal-tracker"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
sepal = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1", features = ["screenshot"] }

# Sepal's patched crates, from the same release (see each one's PATCH.md).
# Keep them: without them sepal stops the build and says what is missing.
[patch.crates-io]
blitz-dom = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }
anyrender_vello_hybrid = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }
vello_gpu = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }
wgpu-hal = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }
rquickjs-sys = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }

# Cargo reads profiles from this file only, so these are calyx's own.
[profile.dev]
opt-level = 1
[profile.dev.package."*"]
opt-level = 2
[profile.release]
lto = "thin"
strip = true
[profile.dist]
inherits = "release"
lto = "fat"
codegen-units = 1
```

- **The tag is the CLI's own version** (`v` + sepal's package version). The
  release workflow tags every release, and the patch guard (step 1) stops a
  build whose patch lines name another release's copies. `features =
  ["screenshot"]` is what calyx ships with, so `sepal screenshot` and
  `drive` work on an app's own host too.
- **The profiles have to be in this file:** Cargo ignores a dependency's
  profiles, and without them a dev build of Stylo is unoptimised and the
  bundle is not the size calyx is.
- **Until step 7 publishes the crate,** `sepal` comes from the same tag as
  the patches (question 4). Afterwards init writes `sepal = { version =
  "=0.x.y", features = ["screenshot"] }` and keeps the patch lines on the tag.

`native/src/main.rs`, the app's own; init never touches it again:

```rust
//! This app's own host. JavaScript calls a command with `invoke('hello',
//! 'world')` from `sepal/native`; see https://github.com/etherCorps/sepal.
mod plugins;

fn main() -> std::process::ExitCode {
    plugins::add(sepal::App::new())
        .command("hello", |_call: &sepal::Call, name: String| Ok(format!("Hello, {name}!")))
        .run()
}
```

`native/src/plugins.rs`, the CLI's: it says so on its first line, and step 5's
`sepal add` rewrites it from the plugins the app has. Until then:

```rust
// Written by `sepal add`: it lists the app's plugins, and is written again
// when one is added or removed. Edits here are lost.
pub fn add(app: sepal::App) -> sepal::App {
    app
}
```

**Building** (`packages/sepal/vite/native.js`, used by the Vite plugin and
the CLI alike):
- **Found by** `<project>/native/Cargo.toml`, the project being Vite's root
  in dev and the working directory for `sepal run`, `screenshot` and
  `bundle`. A `SEPAL_HOST` already set wins: then nothing is built.
- **Built with** `cargo build --manifest-path native/Cargo.toml --profile
  <dev|dist> --target-dir node_modules/.sepal/native`, with
  `CARGO_BUILD_BUILD_DIR` set to the shared directory. That is Cargo's split,
  stable since 1.91: intermediate artifacts (every dependency) go to the
  shared build directory, and the app's own binary to its own target
  directory. Two apps never overwrite each other's binary, which they would
  in one shared target directory (`target/debug/<name>`).
- **Handed over** by setting `SEPAL_HOST` to that binary in the process
  (the Vite plugin's, or the CLI's) before anything asks `find_host()`, so
  the dev window, `sepal run`, `screenshot` and `bundle` use it unchanged,
  without the version check, as the plan says.
- **Bytecode stays as it is:** `--compile` reads no manifest, and a calyx
  of the same version writes the header the app's own host accepts
  (version, QuickJS-ng, target). `--bundle` compiles again inside the bundle
  with the app's own binary, as it does today.
- **The shared directory** is `~/Library/Caches/sepal/cargo` on macOS and
  `$XDG_CACHE_HOME/sepal/cargo` (default `~/.cache/sepal/cargo`) on Linux;
  `SEPAL_CARGO_DIR` moves it. Cargo locks it while it builds, so two apps
  building at once take turns.

**Dev:**
- `vite build --watch` builds the JavaScript as now, and the native build
  runs beside it (question 1). The window opens once both are done.
- **A change in `native/` or in any crate it has by path** starts `cargo
  build`. The crates come from `cargo metadata` (every package without a
  registry or git source), so a plugin crate kept elsewhere in the app's
  repository rebuilds too; it is read again when one of their
  `Cargo.toml`s changes. Each is watched with `fs.watch(dir, { recursive:
  true })`, which the OS tells (FSEvents, inotify), so nothing polls. Paths
  under a `target/` directory are ignored. Changes within 100 ms are one
  build. If the binary changed, the window restarts on it
  (the host's stdin is closed, it quits, the new one starts and loads the
  app as it was built last). The page starts over; there is no way to keep
  its state across two processes.
- **A JavaScript edit** reloads the page through the host's stdin, as
  today. Cargo does not run.
- **Another release's tag stops dev and `bundle`.** Before building, the
  `sepal` line and the patch lines in `native/Cargo.toml` must name
  `v<sepal's version>`. The npm packages and the host are released
  together, and a host from another release running this one's JavaScript
  is a pair nobody tests. The message gives the fix, one command: `pnpm
  sepal native update` rewrites the tag in the lines init wrote and touches
  nothing else. Path lines (`SEPAL_CRATES`) are not checked.

**`sepal bundle`** builds `dist` (question 3), writes the licence file
(below), and runs `--bundle` with the app's own binary.

**Missing toolchain.** Before the first build, `cargo --version` (and on
macOS `xcode-select -p`, on Linux `cc --version`). If something is missing,
one message:

```
sepal: this app has native/ (its own host, in Rust), and building it needs Rust 1.91 or later,
which this machine does not have. To install it:

  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh     (https://rustup.rs)
  xcode-select --install                                             (macOS: the linker)

Then run this again. An app without native/ runs on the prebuilt calyx and needs none of this.
```

On Linux the second line is the system libraries the build needs, the ones
`.github/actions/setup` installs. Without them the author gets a -sys
crate's pkg-config error instead. They are checked with `pkg-config
--exists` (fontconfig, wayland-client, xkbcommon, x11, xcursor, xi,
xrandr) and `cc --version`:

```
  sudo apt install build-essential pkg-config libfontconfig1-dev libwayland-dev libxkbcommon-dev \
    libx11-dev libxcursor-dev libxi-dev libxrandr-dev                (Debian, Ubuntu)
  sudo dnf install gcc pkgconf-pkg-config fontconfig-devel wayland-devel libxkbcommon-devel \
    libX11-devel libXcursor-devel libXi-devel libXrandr-devel         (Fedora)
```

A Rust older than 1.91 gets `rustup update` instead. Windows is on hold.

**Licences** (done first, on branch `licences`: no bundle carried the
notices before, the prebuilt calyx's included):
- The generator is `packages/sepal/vite/licenses.js`, in the package,
  since an app has no `scripts/`.
- `--bundle` puts the notices in `Contents/SharedSupport/`, outside the app
  folder (`Contents/Resources`): the file `--licenses` names, or the one next
  to the binary (calyx's, from its platform package).
- `sepal bundle` writes the file for `native/Cargo.toml`, with the plugins'
  crates included, and passes it as `--licenses <file>`.

**`sepal add` and `sepal check`, later:** one CLI with the sv-style shape.
- `sepal add <name>…` resolves each name to an add-on. An add-on is an npm
  package that describes itself (a `sepal` key in its package.json).
- A plugin is an add-on with a crate, its `init()` call and its permission
  key. Adding one installs the package, runs `sepal native init` if there is
  no `native/`, `cargo add`s the crate, rewrites `plugins.rs` from every
  plugin add-on the app has, and adds the key to `sepal.config.ts`.
- An add-on without a crate (styling, a component library) does only the
  JavaScript part, as `sv add` does. Taking sv's add-on API as it is, once
  it is stable, keeps the two compatible.
- `sepal check` runs `svelte-check` and Sepal's own checks:
  - `native/`'s tag is sepal's version;
  - every plugin's key is in `permissions`, and every key in `permissions`
    is a plugin's or built in;
  - `plugins.rs` matches the plugin add-ons installed.
- Because `plugins.rs` is the CLI's file and `main.rs` is the author's,
  `sepal add` never edits Rust someone wrote.

**The check's example, `examples/native`:**
- A page with a button. The app's own command, `hello`, answers it.
- A small plugin in a crate of its own, `examples/native/delay/`: one
  command, `delay.after({ ms, value })`, that sends `delay.done` back
  through `call.events()` once, `ms` later. A one-shot thread is all it
  needs, so it has nothing on an interval (invariant 7). It is gated by
  `permissions.delay`.
- `native/Cargo.toml` uses path dependencies on `crates/host` and the five
  patched crates, as an app can't. `SEPAL_CRATES=<repo>/crates` makes `sepal
  native init` write those for this repo's own examples and tests.
- **Measured:**
  - a cold build: the shared build directory empty, through `pnpm dev` and
    `sepal bundle`;
  - a second app's build with the same versions: a copy of the starter,
    with `native/` from init.
- **Tested:**
  - `packages/sepal/test/native.test.js`: what init writes (the tag, the
    crate name, refusing an existing `native/`), the toolchain messages
    (with a `PATH` that has no cargo), and the build arguments;
  - a Rust test runs the example's command and the plugin's event, as
    `tests/commands.rs` does.

**Questions for Shivam,** each with the recommendation, as they were asked:
1. **What does dev show while cargo builds, and during a cold build of
   minutes?** Recommended: the terminal, and no window until the app's own
   host exists. Dev prints one line first: "building native/ (dev profile)".
   When the shared directory is empty, the line also says the first build on
   this machine compiles Blitz, Stylo and wgpu, and takes several minutes
   once. Then cargo's own progress, on the same terminal, and the time when
   it is done. Vite's JavaScript build runs meanwhile. Opening the prebuilt
   calyx first would not work: an app whose `permissions` grant a plugin's
   key stops at launch there, and its commands would be missing.
2. **Does a cargo error stop dev, or keep the last good host?** Recommended:
   keep the last good host, and never stop dev for it.
   - **Once running:** a failed rebuild prints cargo's error, the window
     stays on the last good host, JavaScript edits still reload, and the next
     save under `native/` tries again.
   - **At the start, with nothing built yet:** no window; the error is
     printed, and dev keeps watching both the JavaScript and `native/`.
3. **Which profile does `--bundle` build, and what does the shared
   directory cache?** Recommended: `dist`, what calyx ships, so a bundle
   gets calyx's size, the budget and the speed `compare/` measures. The
   cost is a slower bundle: fat LTO relinks the whole program each time,
   about a minute and a half here. The shared directory caches two
   profiles, `dev` and `dist`, with one feature set (calyx's `window` and
   `screenshot`), so every dependency is built at most twice per Rust
   version on a machine. Tests and other features are not built there.
   Old versions pile up as apps upgrade; `sepal native clean` (deleting the
   directory) can come when someone needs it.
4. **Until step 7, where does `sepal` itself come from?** Recommended: the
   same tag as the patches (git), so `native init` works from the next
   release on, before the crate is on crates.io. Cargo fetches the repository
   once per tag (14 MB with its history) and caches it.
5. **Where do plugins go in `native/`?** Recommended: `plugins.rs`, written
   by the CLI and never by hand, called from `main.rs`, as above. The other
   way, `sepal add` inserting `.plugin()` lines into `main.rs`, means
   editing Rust someone wrote, which breaks on the first unusual `main`.

**Answers (Shivam, 30 Nov):** all five as recommended: the terminal only
while cargo builds; keep the last good host on a cargo error; `dist` for
`--bundle`, with only `dev` and `dist` cached; `sepal` from the same tag as
the patch lines until step 7; the CLI-owned `plugins.rs`. Three changes,
written in above:
- the Linux toolchain message lists the system libraries the build needs;
- another release's tag stops dev and `bundle`, and `sepal native update`
  fixes it;
- dev watches every path dependency of `native/Cargo.toml`, not only
  `native/`.

The licence file came first, in a PR of its own.

**Done (30 Nov, branch `native-cli`, on top of `licences`).** As designed
above, with these notes:
- **`packages/sepal/vite/native.js`** has init, the release check and its
  update, the toolchain check, the build and what dev watches.
  `cli.js` has `sepal native init | build [--profile dev|dist] | update`,
  and `run`, `screenshot` (`dev`) and `bundle` (`dist`) build first.
  `vite/app.js`'s `dev_window` keeps the host built, and restarts it by
  closing its stdin.
- **The binary's path comes from cargo** (`--message-format=json-render-diagnostics`,
  the `compiler-artifact` of `native/Cargo.toml`), so a renamed `[[bin]]`
  still works; diagnostics print as cargo prints them.
- **The config's type is still closed:** `permissions: { delay: true }` in
  `examples/native/sepal.config.ts` is an error to an editor. That file is
  outside svelte-check's `include`, as every example's config is. Step 5
  opens the type for plugin packages to add their keys.
- **`crates/host` has `examples/native/delay` as a dev-dependency**, for
  `tests/native.rs` (the example's page, command and plugin, on both
  engines). It is not linked into calyx, and the licence list counts
  ordinary dependencies only.
- **Measured** on this Mac (Apple silicon), with every crate already
  downloaded, through the CLI:

  | build | wall | CPU | notes |
  |---|---:|---:|---|
  | `examples/native`, cold, `dev` (`sepal native build`) | 139.5 s | 1,103 s | shared directory 3.9 GB after |
  | `examples/native`, cold, `dist` (`sepal bundle`) | 136.9 s | 404 s | 5.3 GB after; fat LTO in one unit is mostly one core |
  | a second app, same versions, `dev` | 4.2 s | 1.3 s | only its own crate compiled |
  | a second app, same versions, `dist` | 84.8 s | 83.8 s | its crate and the whole-program relink |
  | a change to `main.rs` in dev | 0.5 s | | then the window restarts |

  The bundle's binary is 18,905,936 bytes with the plugin, against 18.97
  MB for calyx.
- **Checked by hand through the CLI** (`examples/native`):
  - `sepal screenshot` runs the app's own host; the prebuilt calyx refuses
    the app, naming `permissions.delay`.
  - `pnpm dev` opens the window on the app's own host. A Rust edit rebuilds
    in 0.5 s and restarts it (a new pid). A broken edit prints cargo's error
    and keeps the window on the last good host, and fixing it restarts it. A
    JavaScript edit reloads without cargo, on the same pid.
  - `sepal bundle` gives a `Native.app` whose notices list `sepal-delay`,
    and whose signature verifies.
- **The cache is kept per compiler** (Shivam, 30 Nov: cargo keys its
  artifacts by rustc version, so every toolchain update added about 5 GB
  and nothing removed the old ones). Each compiler gets a subdirectory
  (`rustc-1.95.0-59807616e`, from `rustc -vV` run in `native/`, so a
  rust-toolchain file there counts). Each build touches a stamp in its own
  and removes the other compilers' that no build has used for 30 days. A
  `CARGO_BUILD_BUILD_DIR` the user set is left alone. `sepal native clean`
  removes the whole cache.
- **Run on Linux on 1 Dec** (an ubuntu:22.04 container, arm64, Rust
  1.95; a copy of the counter example, by path with `SEPAL_CRATES`):
  `sepal native init` wrote the three files; without cargo on `PATH` the
  toolchain message named Rust and rustup, and with no system libraries
  for pkg-config to find it listed the `apt` and `dnf` lines; `sepal
  screenshot` built the host with cargo in 123 s and drew the page (looked
  at); a second run rebuilt nothing (0.5 s); `sepal check` passed. Not
  run there: dev's window, `bundle` (macOS only).
- **Not run:** an app outside this repository, whose lines name a
  git tag, which needs a release with steps 2 to 4 in it; `pnpm create
  sepal` followed by `native init` (the starter is unchanged).
- **Tests:** `packages/sepal/test/native.test.js` (what init writes, by tag
  and by path; the release check and `update`; the toolchain message; one
  rebuild per burst of changes, none for `target/`) and
  `crates/host/tests/native.rs`.

#### 5. First plugin end to end: file watching

Secrets moved into calyx (decided 24 Nov), so file watching is the plugin that
proves the `native/` path. SQLite could take its place instead.

- **A crate (for example `sepal-watch`)** on `notify`: FSEvents on macOS,
  inotify on Linux.
- **An npm package** with `watch(path, { recursive })`, delivering changes
  through the Rust-to-JS events of step 3. Both packages live in this repo.
- **Gated by its own permission key,** scoped like `fs`.
- **A plugin template** whose `Cargo.toml` carries the patch lines, so plugin
  authors can run their own tests.
- The first publish of each package is by hand; then add trusted publishing.

**Check:**

- A headless test covers the permission refusal and the argument handling.
- A change on disk reaches JS with one wake-up and no polling.
- `idle_turns_do_no_work` passes with a watcher open.

##### Design (30 Nov, branch `watch`)

The first plugin, and what every plugin after it builds on: the add-on
format, `sepal add`, the plugin template, and plugin keys in the config's
type. Shivam's answers to the five questions are at the end, and the design
is written here as they changed it. Nothing is published: each package's
first publish is by hand, later.

**Where it lives:** `plugins/watch/`, one folder holding both packages. The
crate `sepal-watch` (`Cargo.toml`, `src/`) and the npm package `sepal-watch`
(`package.json`, `index.js`, `index.d.ts`) are released together, at the
same version. pnpm's workspace gains `plugins/*`, and `examples/native`
gains a watcher.

**The crate:**

```rust
pub fn init() -> sepal::Plugin;   // Plugin::new("watch") with three commands
```

- `watch.start({ path, dir?, recursive })` returns `{ id }`. It checks the
  path like `fs` does (below), starts a notify watcher on it, and keeps it
  under `id`, along with the handle `call.events()` gave, which is aimed at
  the runtime that called.
- `watch.take({ id })` returns the changes since the last take (below).
- `watch.stop({ id })` drops the watcher.
- **A watcher goes away** with `watch.stop`, when a delivery finds its runtime
  gone (`Emitted::Gone`, or `events.is_closed()`), or at the plugin's
  teardown.
- **notify `=8.2`** with its default backends, FSEvents on macOS and inotify
  on Linux. Never `PollWatcher`; `macos_kqueue` stays off. No debouncer
  crate: `notify-debouncer-mini` and `-full` flush on a timer thread.
- **Pinned below 9 on purpose:** notify 9.0's FSEvents backend runs its run
  loop in 0.5 s slices to re-check a stop flag (`RUNLOOP_STOP_RECHECK_SECONDS`
  in `fsevent.rs`). That wakes the process twice a second for as long as a
  watch is open, which breaks invariant 7. 8.2.2 blocks in `CFRunLoop::run()`
  until FSEvents has something. Its inotify loop blocks in `poll(…, None)` in
  both versions. Worth an upstream issue; going to 9 waits for a fix.

**Coalescing, from the events themselves, with no timer:**
- Each watch keeps a map of pending changes, from path to kind, filled by
  notify's callback.
- **A batch is signalled once:** a change into a map that is not
  signalled yet sends one event, `watch.changed` with `{ id }`, through the
  hub. It counts as signalled only when `emit` returns `Sent`.
  - `Unheard` or `Full` leaves it unsignalled, so the next change tries
    again; one lost signal would otherwise leave a watch that never signals
    again.
  - `Gone` stops the watch: its runtime has gone.
  - Changes into a signalled map only update it.
- **The listener takes the batch** with `invoke('watch.take', { id })`,
  which empties the map and clears the signal. The next change signals
  again.
- **What JavaScript is shown:** while it is busy, any number of OS events
  cost one wake-up and one map entry per path. Nothing is flushed on a
  clock: the map is emptied by the taker, at the taker's pace.
- **Merged per path** to the change JavaScript would see if it looked now,
  so that a save never reaches the app as a delete or a new file:
  - create then modify is `create`; modify then modify is `modify`;
  - create then remove is nothing;
  - remove then create is `modify` (editors that delete and write again);
    anything then remove is `remove`.
- **A rename** reports each of its paths by what is there now, since FSEvents
  does not say which side of a rename a path was: a path that exists is
  `modify` (its contents are new), and one that is gone is `remove`.
  - **A rename over an existing file,** which is how most editors save (write
    `.x.swp` or `x~`, then rename it over `x`), reports `x` as `modify`. The
    temporary file is created and then renamed away, which merges to nothing.
    So a save is one `modify` of `x`.
  - A file renamed into a folder where nothing had that name is reported as
    `modify` too, not `create`: the OS does not say whether something was
    there. An app keeping a list treats a `modify` of a path it does not know
    as one that appeared.
- **The bound** is 10,000 paths in a map. Past it the map is replaced by one
  `{ rescan: true }`, the take says so, and the package tells the callback
  to re-read the folder. This is inotify's overflow (`IN_Q_OVERFLOW`) and
  FSEvents' `MustScanSubDirs`, both of which are reported the same way.

**The permission key `watch`, scoped like `fs`:**
- The same values: `true`, or a list of `data`, `documents`, `downloads`,
  `desktop`, `home` and absolute paths. A path is absolute, or relative to
  a named folder with `dir`, as for `fs`.
- The same checks: canonical paths, no `..` and no symlink out of an
  allowed folder, refused with `denied()`.
- **For plugins, the sepal crate makes `fs`'s check public:**
  `call.allowed_path(path, dir) -> Result<PathBuf, String>`. It reads the
  calling plugin's own key the way `fs` is read, with the app's id for
  `data`, and gives `fs`'s refusal under that key ("using /x is not
  allowed: add it to `permissions.watch` in sepal.config"). `fs` itself
  goes through the same code, so the two cannot drift.
- **A folder the user picked in a dialog** may be watched outside the key's
  folders, as `fs` lets it be read: picking it is the consent. The key
  itself must still be granted, as for any plugin's command (step 2). So
  `watch: []` means "only what the user picks". The docs say so.

**At Linux's inotify limit** (`fs.inotify.max_user_watches`, one watch per
directory of a recursive tree; the default is 8,192 on older kernels, more
on newer ones):
- **When `watch.start` hits it** (notify's `ErrorKind::MaxFilesWatch`), the
  command fails, and the watches it had already added are released. The
  message says how to raise the limit: `sudo sysctl
  fs.inotify.max_user_watches=524288`, and a line in `/etc/sysctl.d/` to
  keep it.
- **When it is hit later,** by a directory created inside a recursive
  watch, the watch goes on with what it has. The next take reports `{
  error }` with the same message, once.
- Never a fallback to polling.

**The npm package:**

```ts
import { watch } from 'sepal-watch';
const stop = await watch('notes', { dir: 'documents', recursive: true }, (changes) => {
	// [{ path: '/Users/me/Documents/notes/a.md', kind: 'modify' }, …], or { rescan: true }, or { error }
});
stop();
```

- It is `on('watch.changed', …)` plus `invoke('watch.start' | 'take' |
  'stop')`. One listener serves every watch, and it routes by `id`.
- The callback gets a batch, not one change at a time.
- Paths are absolute and canonical, as `fs` gives them.

**Plugin keys in the config's type:**
- `Permissions` becomes an interface, in a hand-written
  `packages/sepal/vite/permissions.d.ts` that `prepare` copies into
  `types/`. A JSDoc `@typedef` can only make a type alias, and an alias
  cannot be added to.
- A plugin package adds its key:

  ```ts
  declare module 'sepal/vite' { interface Permissions { watch?: boolean | string[] } }
  ```

- `permissions: { watch: ['documents'] }` then type-checks wherever the
  package is installed. A key no installed package declares is still an
  error in the editor, as the host's own check is at launch.

**The add-on format:** an npm package that describes itself in its
`package.json`:

```json
"sepal": {
  "plugin": {
    "crate": "sepal-watch",
    "init": "sepal_watch::init()",
    "permission": { "key": "watch", "default": ["documents"] }
  }
}
```

- The crate's version is the package's own: they are released together.
- An add-on without a crate has no `plugin`: it is JavaScript only.

**`sepal add <name>…`:**
- **Names:** short names come from a fixed list of first-party plugins in
  the CLI (`watch` is `sepal-watch`), never from whatever `sepal-<name>`
  exists on npm. Otherwise anyone who published one would be installed by
  `sepal add <name>` as if it were ours, crate and all. Anything else is a
  package name, given in full (`sepal add @someone/sepal-tray`).
- **For a plugin add-on:**
  1. Install the package with the project's package manager (from its
     lockfile, or `npm_config_user_agent`).
  2. Run `sepal native init` if there is no `native/`.
  3. Add the crate at the package's version: `cargo add
     sepal-watch@=<version> --manifest-path native/Cargo.toml`.
  4. Write `native/src/plugins.rs` again from every plugin add-on in the
     project's dependencies, so removing one is the same step.
  5. Add `watch: ['documents']`, the add-on's default, to `permissions` in
     `sepal.config.ts`.
  6. Print what it did, and that the next `pnpm dev` builds it.
- **Editing `sepal.config.ts`:** it is parsed with Svelte's own parser stack
  (acorn with `@sveltejs/acorn-typescript`) and the key is inserted at its
  place with `magic-string`. Nothing is reprinted. All three become sepal's
  own dependencies, at the ranges svelte 5.59 declares (`acorn ^8.18.0`,
  `@sveltejs/acorn-typescript ^1.0.13`, `magic-string ^0.30.11`), rather
  than relying on svelte's being hoisted. They resolve to the copies already
  installed. When the file is not `defineConfig({ … })` with an object
  literal, it prints the line to add instead.
- **For an add-on without a crate:** `sv add <name>`, unchanged, so sv's
  add-ons work on a Sepal app (a SvelteKit app) as they are.
- **`sepal check`:** `svelte-check`, plus Sepal's own checks:
  - `native/`'s tag matches sepal's version;
  - `plugins.rs` matches the plugin add-ons installed;
  - every plugin's key is in the config, and every key in the config is built in or a plugin's.

**The plugin template:** `pnpm create sepal --plugin <name>` writes a folder
like `plugins/watch/`:
- **`Cargo.toml`:** `sepal` from the tag, and the five patch lines. They
  only take effect when the plugin's own crate is the one being built,
  which is when its author runs `cargo test`. An app's `native/` has its
  own.
- **`src/lib.rs`:** `init()` with one command.
- **`tests/plugin.rs`:** loads a tiny app folder with `App::new().plugin(init())`
  and checks the command, its refusal without the key, and an event,
  headless, as `tests/commands.rs` does.
- **`package.json`:** the `sepal` key above. Plus `index.js`, wrapping
  `invoke`/`on`, and `index.d.ts`, adding the key to `Permissions`.
- **`README.md`:** how to test it, and how an app adds it.

**Tests, and the step's check:**
- **Headless, in `plugins/watch/tests/` and `crates/host/tests/`:**
  - refused without the key, and outside the allowed folders;
  - bad arguments;
  - a change on disk reaches the page with exactly one wake-up (a counting
    waker, as step 3's tests have);
  - many writes to one file while the page is busy come to one map entry
    and one event;
  - create-then-remove comes to nothing;
  - `rescan` past the bound;
  - `idle_turns_do_no_work` with a watcher open.
- **With the window:** the process's idle wake-ups with a watcher open,
  counted from outside, against the same app without one. That is what
  catches a backend that wakes on its own, as notify 9 does.
- **JavaScript:** `sepal add` on a copy of `examples/native`, in a scratch
  directory, writes what it should: the dependency, `plugins.rs` and the
  key; and with an unusual config, the line to add instead.

**Questions for Shivam,** each with the recommendation, as they were asked:
1. **Push every change, or signal and let JavaScript take a batch?**
   Recommended: signal and take, as above. It coalesces with no timer and
   no change to the hub, a busy page costs one wake-up, and memory is
   bounded by the number of distinct paths. The other way pushes each
   change through the hub and needs a new hub feature, replacing an event
   still queued under the same key (`emit_keyed`). It has one hop less
   (lower latency when idle), but it is API in `sepal` for one plugin's
   sake.
2. **May a folder the user picked in a dialog be watched without the
   key?** Recommended: yes, as `fs` lets it be read. Picking it is the
   consent, and an editor that opens a project folder needs nothing in
   `permissions` for it. `call.allowed_path` would count the picks, as
   `fs` does.
3. **Names:** recommended `sepal-watch` for both the crate and the npm
   package, unscoped, as everything people type starts with `sepal`. `sepal
   add watch` finds it by the short name; plugins by others are added by
   their full name.
4. **`sepal add` for an add-on without a crate:** recommended to hand it to
   `sv add`, so sv's add-ons (Tailwind, Drizzle, …) work on a Sepal app, a
   SvelteKit app, as they are. A Sepal add-on is then only one that has
   something for `native/`, and the CLI keeps no second add-on system.
   Taking sv's add-on API for Sepal plugins too, once it is stable, can
   come later.
5. **Where the plugin template comes from:** recommended `pnpm create
   sepal --plugin <name>`, the same `create-sepal` as for apps, with a
   second template, rather than a separate package or a `sepal plugin init`
   that would need an app around it.

**Answers (Shivam, 30 Nov):** all five as recommended, with changes written
in above:
1. signal and take, but a batch is signalled only on `Sent` (`Unheard` and
   `Full` retry on the next change, `Gone` stops the watch);
2. a picked folder outside the key's scope, with the key still granted
   (`watch: []` is picks only);
3. `sepal-watch`, with short names from a fixed first-party list, never
   from npm;
4. `sv add` for add-ons without a crate;
5. `pnpm create sepal --plugin <name>`.

Also: remove then create is `modify`, so a save is never a delete or a new
file; the parser and the editor are sepal's own dependencies; and the
upstream issue for notify 9 is drafted for Shivam to file (in the PR).

**Done (30 Nov, branch `watch`).** As designed above, with these changes:
- **What a path became is decided against what the watch knows, not from
  the order of events.** FSEvents' flags carry history, which a probe
  showed:
  - a plain append to a file made 4 s earlier came as created;
  - a file renamed over got a created flag too;
  - notify splits each FSEvent's flags in a fixed order.

  No merge by event kind could tell a new file from a save on macOS. So
  each watch lists what is under its folder when it starts (about a
  hundred bytes a path), and events only mark paths as touched (`Pending`).
  At `take`, each touched path is settled (`Known::settle`):
  - known and there: `modify`;
  - known and gone: `remove` (and what was inside it);
  - new and there: `create`;
  - new and gone: nothing.

  It is the same on both platforms, and it gives the answered semantics:
  - a save, renamed over or deleted and written again, is `modify`;
  - an editor's temporary file is nothing;
  - a file renamed in is `create` (the design had `modify` there).

  Watchers that ship on FSEvents, Parcel's and chokidar's among them,
  keep such a tree for the same reason.
- **Plugins add their key to `sepal/permissions`, not `sepal/vite`.**
  `tsc` emits `sepal/vite`'s `Permissions` from JSDoc as a type alias, and
  an alias cannot be augmented (TS2300). The interface's own module can,
  and `sepal/vite` uses it. Both forms were tried. `sepal/permissions`
  is a types-only export of `vite/permissions.d.ts`, copied into `types/`
  by `prepare`. `plugins/watch/types.check.ts` checks that `watch` type-
  checks with the package and `tray` does not.
- **`App::invoke(name, args, permissions)`,** new and public: one command
  run as the page would call it, without a page. It is for a plugin's own
  tests; the template's use it. Events need a document.
- **`Call::allowed_path(path, dir)`** is `fs`'s check (`api::fs::allowed`,
  `path_argument`, `Folders`), which `fs` now goes through too. For an app's
  own command, with no key, any path is allowed. `Scope::from_value` reads a
  plugin's key as `fs`'s.
- **`watch.take` answers `{ changes, rescan, error }`,** and the package's
  callback gets that batch.
- **`sepal add`, for a name that is not first-party,** asks the registry
  (`npm view <name> sepal`) whether it is a plugin, and only then installs
  it; otherwise it runs `sv add`. A plugin whose package is not under
  `node_modules` (this workspace's) is added by path, one from npm at its
  version.
- **The plugin template's `Cargo.toml` has calyx's dev profiles too,** so a
  plugin's `cargo test` shares an app's build cache. With a warm cache, the
  template's own test built and ran in 21 s.
- **`SEPAL_CRATES` paths are made from real paths** (`create-sepal` and
  `native init`): Cargo resolves from the real path, and on macOS `/tmp` is
  `/private/tmp`.
- **Measured:**
  - One watcher open and nothing happening, on a process that only watches
    (`/tmp/stemwork/wakes`, the kernel's per-process counters): notify
    8.2.2 had 0 context switches in 20 s; notify 9.0.0 had 219, with 40
    interrupt wake-ups.
  - With the window: the same binary on `examples/native` (watcher open)
    and on `examples/counter` (none), three 15 s samples each, about 78 and
    80 context switches. The watcher adds nothing measurable.
  - The window itself idles at about 5 context switches a second (7 to 12
    interrupt wake-ups in 20 s), with or without a watcher. Worth a look
    of its own, against invariant 7's "no wake-ups".
  - A file written into the data folder updated the page in the window: one
    turn, one op.
- **Tests:**
  - `crates/host/tests/watch.rs`, 9 tests, on both engines: the key and its
    scope, `[]` as picks only, the arguments, one wake-up for a change,
    the merging (busy writes, came and went, an editor's save, a removal),
    `rescan` past 10,000 paths, idle turns with a watcher open, a watch
    gone with its page, `App::invoke`, a change between watching and
    listing, and `ignore`;
  - `plugins/watch/watch.test.js`: the package's early signal and drop
    notice;
  - `packages/sepal/test/add.test.js`: the config edit in its shapes,
    `plugins.rs`, what `add` runs for ours, for others and for a fresh
    install, and `check`;
  - the template made with `SEPAL_CRATES` and its own `cargo test`.
- **Fixed on review (Shivam, 30 Nov):**
  - **The OS's watch starts before the listing.** Listed first, a change
    between the two was in neither and never reported. Now the worst case
    is a new file reported as `modify`. `a_change_between_watching_and_listing_is_not_lost`
    writes a file through a hidden hook between the two steps
    (`BETWEEN_WATCH_AND_LIST`), and fails with the old order.
  - **`index.js` takes once after `watch.start` answers.** A signal that
    came before the answer found no callback, and with the Rust side
    counting it as signalled, the watch never signalled again.
  - **`index.js` takes every watch on a drop notice,** `listener(undefined,
    { dropped })`, which used to throw on `({ id })`.

    `plugins/watch/watch.test.js` checks both of these against a stand-in
    host, and fails on the old `index.js`.
- **Measured, then `ignore`:** a recursive `watch.start` on this checkout
  (330,000 entries with `node_modules` and the cargo targets) took 1.9 to
  2.3 s and 98 MB. That is about 300 bytes a path, not the hundred
  estimated. `ignore: ['node_modules', 'target', '.git']` leaves names out
  of the listing and the reports. With it, 5,487 entries took 177 ms
  (0.7 to 1.3 s on a cold disk) and 2 MB. An empty folder alone takes 164
  ms: that is FSEvents starting its stream. On Linux, notify's recursive
  inotify watch still adds a watch in ignored folders: `ignore` saves the
  listing and the reports there, not inotify watches.
- **`examples/native`** has the watcher, added with `sepal add watch`. It
  watches its data folder (`watch: ['data']`, `fs: ['data']` to make it):
  `Documents` would bring macOS's privacy prompt.
- **Not run:** Linux, so neither the inotify limit's message nor inotify's
  events (the semantics do not depend on them); `sepal add` installing from
  npm (nothing is published); a picked folder (tests must not open dialogs).

#### 6. The prebuilt additions

Add process, the settings store, OS info and locale, secrets and notifications
to calyx, each one separately. Measure the release size before and after each,
and stay within the 30 MB budget. Secrets and notifications share one D-Bus
stack on Linux, designed portal-first for Flatpak. `permissions.process` warns
when it allows a shell (`osascript`, `sh`, `powershell`).

##### Design (30 Nov), with Shivam's answers

Five APIs that calyx itself gains, each with its own permission key: the keys
`RESERVED` has held since step 2 (`process`, `settings`, `os`, `secrets`,
`notifications`), so no plugin has taken them. Shivam answered the seven
questions on 30 Nov, all as recommended, and changed five things (marked
**Changed**).

**Built one PR each, in this order,** each a draft, reported before the next
starts:
1. `os`;
2. `settings`;
3. `process`;
4. `secrets` and its D-Bus stack;
5. `notifications`, which shares that stack.

Each PR records the release host's size before and after, on darwin-arm64
here and on linux-x64-gnu (the largest, 25.4 MB of the 30 MB budget) from
the release workflow's host job when it next runs. Each new API follows the
desktop-API rule (CLAUDE.md):
- a key in `api::Permissions`;
- the check in the host;
- a refusal built with `denied()`;
- a line in the "refused without permission" test.

Each key moves from `RESERVED` to `BUILT_IN` as its API lands, in the host
and in `sepal check`'s list (`vite/add.js`), and gets its type in
`vite/permissions.d.ts`.

**What all five share:**
- **Runtimes:** the page and the stem alike, through the same `Api`, as the
  existing desktop APIs. A call is the host call `<group>.<action>`, on a
  worker thread, never doing work inside the call itself (invariant 0).
  The one main-thread part is a notification on macOS, whose clicks come
  through `UNUserNotificationCenter`'s delegate.
- **Events:** step 3's hub. A built-in's events are aimed at the runtime
  that called (`Api::events_of`), and broadcast where noted below. Their
  names are their group's: `process.*`, `settings.*`, `notifications.*`.
- **Module names follow today's:** `sepal/os`, `sepal/settings`,
  `sepal/process`, `sepal/secrets`, `sepal/notifications`. Public names are
  camelCase.

---

**`os`: OS info, locale, environment** (`sepal/os`)

```ts
import { info, env } from 'sepal/os';
await info();        // { platform: 'macos', arch: 'aarch64', name: 'macOS', version: '15.3', locale: 'en-IN', locales: [...], hostname, dark }
await env('EDITOR'); // string | null
```

- **Key:** `os: true` gives `info()`. `env(name)` needs the name in a list,
  `os: { env: ['EDITOR', 'LANG'] }`, which gives `info()` too.
  Environment variables often hold tokens, so `true` does not open them
  (question 4).
- **Values:** `platform` and `arch` are Rust's (`macos`, `linux`,
  `windows`; `aarch64`, `x86_64`). `name` and `version` are the system's:
  `macOS` and `15.3` from `sysctl kern.osproductversion`; on Linux
  `/etc/os-release`'s `NAME` and `VERSION_ID`. `hostname` from
  `gethostname`. `dark` from the user's appearance setting
  (`AppleInterfaceStyle` on macOS; on Linux the settings portal's
  `org.freedesktop.appearance color-scheme` once the D-Bus stack is there,
  `null` until then).
- **Changed: the web's own APIs, for every app, without a key.** The
  locale is `navigator.language` and `navigator.languages` in the page and
  the stem, as on the web (and in Node, which has had `navigator` since
  21). `web.js` installs `navigator`, from the locales the host hands each
  runtime before its first script (`__sb_host.locales`). Dark mode is CSS's
  `prefers-color-scheme` already: blitz-shell sets the document's colour
  scheme from the window's theme, and again on `ThemeChanged` (not yet
  checked by eye in a window).
  `matchMedia('(prefers-color-scheme: dark)')` will answer from the same
  place once `matchMedia` works; today the DOM layer's says `false` to
  everything.
- **Change events:** none at first. `dark` and the locale can change while
  the app runs; `os.change` can come when an app needs it.
- **Pulls in:** `sys-locale` (small; decided on 24 Nov). The rest is `libc`
  and the `objc2` crates the host has.
- **Size:** about 40 KB.

**`settings`: a store of the app's settings** (`sepal/settings`, and Rust)

```ts
import { get, set, remove, all, onChange } from 'sepal/settings';
await set('theme', 'dark');   // any JSON value
await get('theme');           // 'dark' | undefined
const off = onChange((key, value) => …);   // value undefined: removed
```

- **Storage:** `settings.json` in the app's data directory (the `fs`
  `data` folder), written whole and atomically on each change (a
  temporary file renamed over it), at most 1 MB. Read at the first use,
  then kept in memory by the host, one store per app, shared by the page,
  the stem and Rust, so their reads agree. Writes are serialised: the file
  always holds the last one.
- **Key:** `settings: true` for JavaScript (question 3).
- **Changed: Rust uses the same store** (decided 24 Nov). This is what
  sets it apart from `localStorage` when that comes: `localStorage` is the
  page's, by the web's rules; `settings` is the app's, readable and
  writable by its commands and plugins as well.

  ```rust
  // In a command, or a plugin's setup:
  let settings = call.settings();             // setup.settings()
  let theme: Option<String> = settings.get("theme")?;
  settings.set("theme", &"light")?;
  settings.remove("theme")?;
  let everything: serde_json::Map<String, Value> = settings.all();
  ```

  Rust needs no key: code compiled into the host is the app's own, and a
  plugin's Rust could write the file anyway. A setting changed from Rust
  reaches every runtime that listens. A Rust `on_change` comes when a
  plugin needs one (a shortcut plugin following its setting).
- **Events:** `settings.change`, `{ key, value }`. A write from JavaScript
  goes to every listening runtime except the one that wrote, as the web's
  `storage` event; a write from Rust to every listening runtime.
- **Pulls in:** nothing new.
- **Size:** about 20 KB.

**`process`: running programs** (`sepal/process`)

```ts
import { spawn, run, which } from 'sepal/process';
const child = await spawn('git', ['status', '--porcelain'], { cwd, env });
child.onOutput(({ stdout, stderr }) => …);  // text, as it comes
child.write('input');  child.close();  child.kill();
const { code, signal } = await child.exit;
const { code, stdout, stderr } = await run('git', ['rev-parse', 'HEAD']); // waits, up to 1 MB of output
await which('git'); // '/opt/homebrew/bin/git', or null
```

- **Never through a shell:** a program and its arguments, as an array, run
  directly. An argument is never parsed as shell syntax.
- **Key:** `process` is `true` (any program) or a list of program names
  and absolute paths, `['git', '/usr/local/bin/ffmpeg']`. The program
  asked for has to be one of them, as written, and is resolved before it
  runs.
- **Finding a name** (Shivam, 1 Dec). A bundle opened from Finder gets
  `PATH=/usr/bin:/bin:/usr/sbin:/sbin` from launchd, not the shell
  profile's, so a program from Homebrew or `~/.local/bin` is found in dev
  and missing in the shipped app. A name is therefore looked for in the
  usual install folders as well, and nothing is executed to find them (no
  login shell: it runs the user's shell config at every launch, which can
  take seconds, prompt, or fail). The first folder that has the name as an
  executable file wins, in this order:
  1. the app's own `PATH`;
  2. the system's: on macOS what `path_helper` gives a login shell, read
     as files (`/etc/paths`, then `/etc/paths.d/*` in name order), then
     `/opt/homebrew/bin`, `/opt/homebrew/sbin`, `/opt/local/bin`; on Linux
     `/usr/local/bin` and `/snap/bin`;
  3. the user's: `~/.local/bin`, `~/.cargo/bin`, then the shim folders,
     `~/.volta/bin`, mise's (`~/.local/share/mise/shims`), asdf's
     (`~/.asdf/shims`), `~/.bun/bin`, `~/.deno/bin`, pnpm's home
     (`~/Library/pnpm` on macOS, `~/.local/share/pnpm` on Linux),
     `~/.nix-profile/bin`, the Nix system profile
     (`/nix/var/nix/profiles/default/bin`, `/run/current-system/sw/bin`)
     and Linuxbrew (`/home/linuxbrew/.linuxbrew/bin`, `~/.linuxbrew/bin`).

  The system's own folders come first, through the app's `PATH`, so a
  file dropped into a user folder cannot take the place of `/usr/bin/git`.
  - **The child gets the same list as its `PATH`** (unless `env` gives
    one), so a listed `npm` finds `node` through its `#!/usr/bin/env node`.
  - **nvm is not covered:** its folders are per version
    (`~/.nvm/versions/node/v22.1.0/bin`), and which one is current is the
    shell's to say. The docs say so, and to list the absolute path, or to
    use a version manager with shims.
  - **Not found**, the call rejects, naming where it looked:
    "`git` is in permissions.process but was not found. Looked in:
    /usr/bin, /bin, … , ~/.cargo/bin, … . A bundle opened from Finder does
    not get the PATH your shell profile sets: install the program in one
    of these folders, or list its absolute path."
  - **Dev warns at launch** for each listed name the bundle would not run
    as dev does: the same lookup with the launcher's `PATH` in place of
    the shell's (`/usr/bin:/bin:/usr/sbin:/sbin` on macOS,
    `/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin` on
    Linux) finds no file, or another file than dev's (compared as real
    paths: a Homebrew `git` in dev, `/usr/bin/git` in the bundle).
  - **`which(name)`** in `sepal/process`: the path that would run, or
    `null`. For listed names only; any other is refused as `spawn` is.
- **Changed: what the list limits, in the docs.** The list limits which
  programs start, not what they do. A listed program does whatever its
  arguments ask of it, and some run others: `git` runs hooks, aliases and
  `core.sshCommand`, `npm run` runs scripts, `find -exec` runs anything.
  Arguments from outside the app (a file's content, a URL) are the app's
  to check.
- **The shell warning:** a list that names a shell or a script runner can
  run anything, and so can `true`. The shells and runners are `sh`, `bash`,
  `zsh`, `fish`, `dash`, `ksh`, `csh`, `tcsh`, `osascript`, `powershell`,
  `pwsh`, `cmd`, `env`, `xargs`, `python`, `perl`, `ruby` and `node`. When
  the key allows one, three places warn, naming it:
  - the build (`sepal()` and the adapter, when they write `app.json`);
  - `sepal check`;
  - the host at launch, in dev.

  A warning, not a refusal (question 2).
- **Output, taken, not pushed** (question 1): the same signal-and-take as
  `sepal-watch` (step 5).
  - Each process's output collects in a buffer of up to 256 KB (the
    stem's window size), and the first bytes into an empty buffer send one
    `process.output` signal, aimed at the runtime that spawned it.
  - JavaScript takes the buffer (`process.read`).
  - **A full buffer stops reading the pipe,** so the child blocks on its
    next write, as it would writing to a terminal nobody reads. Nothing is
    dropped and memory stays bounded.
  - `process.exit` comes once, after the last output.
- **Lifetime.** A child is the runtime's that spawned it.
  - **Changed: its whole process group goes with it.** Each child starts
    in a process group of its own (`setpgid`, `process_group(0)`), and
    when its runtime goes (a dev reload, the window closing) the host
    sends `SIGKILL` to the group: `npm run` and a script's own children go
    too, not only the child. The same at quit, after the teardowns.
    `child.kill()` sends `SIGTERM` to the group (`kill('SIGKILL')` to send
    that).
  - A grandchild that leaves the group itself (`setsid`, a daemon) is not
    the host's to find, and survives.
  - A process that should outlive the app is not this API's.
- **Pulls in:** nothing new (`std::process`, and `libc` for the group). One
  thread per pipe while a child runs, blocked in `read`, which is not
  polling.
- **Size:** about 40 KB.

**`secrets`: the OS's keychain** (`sepal/secrets`)

```ts
import { getSecret, setSecret, deleteSecret } from 'sepal/secrets';
await setSecret('github-token', token);
await getSecret('github-token');   // string | null
```

- **Key:** `secrets: true`. The app's secrets are its own: the service
  name is the app's id, and no app can name another's. Values are strings,
  up to 64 KB.
- **macOS:** the login keychain, as a generic password under the app's
  id, through Security.framework: `keyring` 3 with only its `apple-native`
  backend, or `security-framework`, which `keyring` uses underneath,
  whichever measures smaller (question 5).
- **Linux, portal-first:**
  - **Inside Flatpak** (`/.flatpak-info`): the Secret portal
    (`org.freedesktop.portal.Secret`), whose key encrypts a file in the app's
    data directory.
  - **Otherwise:** the Secret Service (`org.freedesktop.secrets`: GNOME
    Keyring, KWallet).
  - **Neither there:** an error that says so, never a plaintext fallback.

  `keyring` 3 has no portal backend, so on Linux this is `oo7`, which does
  both, over zbus (question 5).
- **The shared D-Bus stack:** `zbus`, pure Rust: no libdbus, no C library to
  build against.
  - **Changed: opened at the first use.** One session-bus connection,
    opened by the first secrets or notifications call and shared by both,
    so an app that uses neither has no connection and no extra thread.
  - zbus runs its own thread, blocked on the socket until the bus has
    something, which is not polling. The calls are made with `block_on` on
    the worker thread that already runs each host call: no async runtime
    in calyx.
  - **Checked in the PR:** idle wake-ups counted with the connection open,
    as for the watcher.
- **Events:** none.
- **Size:** on macOS about 200 KB. On Linux, measured on 24 Nov as 1.0 MB
  for a standalone `keyring` library, 300 KB of which the host already has;
  `oo7` with zbus is expected to be about the same, 0.7 to 1 MB new.

**`notifications`** (`sepal/notifications`)

```ts
import { notify, onClick, permission, requestPermission } from 'sepal/notifications';
await permission();          // 'granted' | 'denied' | 'default', the web's names
await requestPermission();   // asks, where the OS asks; answers as permission()
const id = await notify({ title: 'Build done', body: '3 warnings', data: { build: 42 } });
const off = onClick(({ id, data }) => …);
```

- **Key:** `notifications: true`.
- **macOS:** `UNUserNotificationCenter`.
  - It needs the app to run from a bundle. A bundle, and dev's throwaway
    one in `node_modules/.sepal`, has one; a bare `calyx dist` is refused,
    saying so.
  - **Changed: the permission is the app's to see.** The first
    notification makes macOS ask the user. `permission()` reads the
    answer (`getNotificationSettings`: authorised, denied, or not asked
    yet), and `requestPermission()` asks at a moment the app chooses. A
    `notify` that is denied rejects, saying the user turned this app's
    notifications off in System Settings, instead of nothing showing.
  - A click reaches the delegate on the main thread; it becomes
    `notifications.click`, `{ id }`.
- **Linux, portal-first:**
  - **Inside Flatpak:** the Notification portal (`AddNotification`, its
    `ActionInvoked` signal).
  - **Otherwise:** `org.freedesktop.Notifications` (`Notify`, and its
    `ActionInvoked` and `NotificationClosed` signals).
  - `permission()` is `granted`: neither asks the user. A server that is
    not there rejects `notify`, saying so.

  Both use the D-Bus connection secrets uses, opened at the first use. A
  signal arrives on the bus's socket, so nothing polls.
- **Where a click goes:** to the runtime that showed it, or to every
  listening runtime when that one has gone, so a click after a dev reload
  still lands (question 6).
- **A click nobody hears yet is held** (Shivam's question, 1 Dec). On
  macOS a click on a notification in Notification Center starts the app
  when it is not running, and the click reaches the delegate while the
  app launches: no runtime showed that notification, and no script has
  called `onClick` yet, so as an event it would be dropped as unheard.
  - The host keeps a click that no runtime took, the last 16 of them,
    and gives them, in order, to the first runtime that listens for
    `notifications.click`. So an app calls `onClick` when it starts and
    hears the click that started it, as its first one. Nothing waits on
    a timer: a held click moves when `events.listen` arrives.
  - For that the delegate is there before the app finishes launching:
    the window's start-up sets it, when the app has the key and runs
    from a bundle. An app without the key loads none of it.
  - **Which notification it was:** `notify()` takes `data`, any JSON up
    to 4 KB, and a click carries it back with the id, `{ id, data }`.
    The id is only good for the run that showed it; `data` is what the
    app routes on (`{ issue: 12 }`). On macOS it rides in the
    notification's `userInfo`, which the system keeps and hands to the
    app it starts.
  - **Linux does not start the app.** `org.freedesktop.Notifications`
    tells the connection that showed the notification, and that is gone
    with the app; the click is lost, and the docs say so. (The portal can
    start a Flatpak app through D-Bus activation, which needs the app
    installed as one: with the Flatpak work, not here.) Within a run,
    held clicks work the same on both.
- **Only title and body at first,** with a click on the notification
  itself. Buttons (actions), sounds and images come later (question 7):
  buttons work differently on each system (macOS registers categories
  ahead of time; the portal takes them per notification).
- **Pulls in:** on macOS `objc2-user-notifications` (in the `objc2`
  family the host already uses); on Linux, the zbus it shares.
- **Size:** about 100 KB on macOS, and 100 to 200 KB more on Linux.

**The total:** about 0.4 MB on macOS. On Linux, 1.0 to 1.5 MB, within the
24 Nov estimate: linux-x64-gnu would go from 25.4 to about 26.9 MB, under
30.

**Tests:** each API gets its refusal line in the "refused without
permission" test, and a test of its own:
- `os`: values present and of the right shape; `env` only by name;
  `navigator.language` in the page and the stem;
- `settings`: a write from the page read and heard in the stem, a write
  from Rust heard in both, the atomic file, the 1 MB bound;
- `process`: a program's output in order through a full buffer, nothing
  lost (a child writing 10 MB), the list and the warning, `kill`, a
  child's own children killed with its runtime, idle turns with a child
  alive;
- `secrets` and `notifications`: on macOS by hand, since tests must not
  touch the user's keychain or show notifications (as with dialogs). On
  Linux, with `dbus-run-session`, `gnome-keyring-daemon` and a notification
  daemon in the CI job, if they install cheaply; otherwise by hand.

**Answers (Shivam, 30 Nov):**
1. `process` output is taken, as `sepal-watch` does.
2. Shells are warned about, not refused.
3. `settings` needs its key.
4. `os: true` opens what `info()` lists; environment variables only by
   name.
5. `oo7` on Linux (`keyring` has no portal); on macOS, whichever measures
   smaller.
6. A click goes to the runtime that showed the notification, or to every
   listener if that one has gone.
7. Notification buttons later.

##### 6.1 `os` (30 Nov, branch `os`)

Built as designed:
- **`sepal/os`:** `info()` and `env(name)`, the host calls `os.info` and
  `os.env` (`api/os.rs`), on a worker thread. `os` moved from `RESERVED`
  to `BUILT_IN`.
- **The key:** `Permissions::os` (`true`, or an object) and
  `Permissions::os_env` (the names), read strictly: `os: ['HOME']`,
  `os: { env: true }` and an unknown field are errors. `env` refuses a
  name not listed with `permissions.os.env` in the message.
- **`navigator`, for every app:** the host evaluates `__sb_host.locales =
  [...]; __sb_host.platform = ...` in each runtime before its first
  script, and `web.js` installs `navigator` (`language`, `languages`,
  `platform`, `userAgent`, `onLine`) from it. The DOM layer's own
  `navigator`, with `en-US` written in, is gone.
- **Fixed on review:** sys-locale turns Linux's `LANG=C.UTF-8` or `POSIX`
  into `C` or `POSIX`, no language tag, and finds nothing with no variable
  set; `locales()` drops those and falls back to `en-US`, so
  `navigator.languages`, `info().locales` and `info().locale` agree (the
  Linux cases run in a child process, `linux_locales_from_the_environment`).
  `arch` is `arm64` or `x64`, as the packages and the feed name it
  (`updater::arch`). `navigator.platform` says what a browser does
  (`MacIntel`, `Linux x86_64`, `Linux aarch64`, `Win32`), for libraries
  that choose between Cmd and Ctrl. The docs say that `env()` answers from
  the app's own environment, which a bundle opened from Finder gets from
  launchd, without the shell profile's exports.
- **`dark`:** `AppleInterfaceStyle` through `NSUserDefaults` on macOS (a
  window build's `objc2-foundation`, one feature more); `null` on Linux
  until the D-Bus stack.
- **Measured:** `sys-locale`'s first call in a process costs 2.5 to 6 ms
  headless (CoreFoundation reads the preferences; hundreds of ms on a
  loaded machine), and 50 to 200 µs in a window, where AppKit has read them
  already. The stem reads them after its early-stop check, so a stem
  stopped at once does not wait for it: before that change
  `stopping_right_after_start_interrupts_an_entry_that_never_returns`
  failed under load (the stop took 392 ms), and after it passed every run.
- **Start-up, probed** (`[probe]` lines in a worktree copy, the counter
  bundled with each dist host, 10 launches each, alternating; the
  probes were never in the tree): the locale read adds 0.71 ms on the UI
  thread when the document is made (engine made to ready: 0.13 ms on main,
  0.84 ms here), in every round. To the first frame: +2.0 ms (median,
  245.3 against 247.3 ms) with the order alternating, +3.5 ms with main
  always launched first. The rest of that difference falls before any of
  this branch's code runs, in making the event loop (+1.3 ms, ranges
  40-49 against 42-48 ms), and the other stages agree within 0.5 ms. The
  read could move to the font thread, which runs while the event loop is
  made; not done for 0.7 ms.
- **Done on 1 Dec (branch `settings`, its own commit):** the locales are
  read once per process and kept (`os::locales`, a `OnceLock`), and a
  window reads them on the font thread, which `start_fonts` starts from
  `main` and `run` joins before the document, so before the engine. The
  document and the stem then take the kept list; headless paths read at
  their first use, as before. Probed the same way (10 launches each,
  alternating, this commit against the one before it): engine made to
  ready 0.86 ms before, 0.16 ms after (0.16-0.17 in every launch), and
  the font thread still ends before the event loop is made (the join
  waits 0.01 ms, median, both ways). First frame 243.77 against 243.78
  ms from exec: no difference to see, as 0.7 ms in 244 would be. A
  change of language is seen at the next launch.
- **Size:** the release host on darwin-arm64 went from 18,983,200 to
  18,983,344 bytes (+144). The code grew by about 9 KB (`__text` +8,384,
  `__cstring` +388, `__const` +216), which the `__TEXT` segment's padding
  to its 16 KB pages absorbed. linux-x64-gnu is measured when the release
  workflow's host job next runs.
- **Tests:** the refusal lines (`os`, `os.env`) in desktop.rs and the
  stem's; `the_system_and_the_environment_variables_listed`;
  `the_stem_has_navigator`; the strict reading of the key;
  `linux_locales_from_the_environment` (Linux only: a child process with
  `LANG`, `LC_ALL` and `LANGUAGE` set).

##### 6.2 `settings` (30 Nov, branch `settings`)

Built as designed, with one difference: `Settings::all()` returns a
`Result`, as `get` does, since reading the file can fail.
- **The store** (`src/settings.rs`): one per `App`, in `Commands` next
  to the hub, so the page, the stem, Rust and a dev reload share it. The
  file is `settings.json` in the data directory; `cli.rs` gives it from
  the app's id when the app starts, and nothing is read until the first
  use. A change is refused past 1 MB; otherwise it is written (a
  temporary file, `sync_all`, renamed over) and only then put in memory
  and broadcast, all under the store's lock. A change to the value it
  already has writes nothing and sends nothing. A file that is not a JSON
  object is an error, and is left as it is: it may be the user's to
  recover.
- **JavaScript:** `settings.get`, `set`, `remove`, `all` under
  `permissions.settings`, on a worker thread. `get` answers `{ value }` or
  `{}`, so a stored `null` and a missing key differ; `set(key,
  undefined)` removes, as JSON drops it. `onChange((key, value))` is
  `on('settings.change')`; listening needs the key as well. On a drop
  notice it is called with `key` null: read `all()` again.
- **Rust:** `Call::settings()` and `Setup::settings()`, a `Settings`
  handle (`get::<T>`, `set`, `remove`, `all`), with no key. A change
  from Rust reaches every runtime that listens, the caller's included;
  one from a runtime reaches the others (`Hub::broadcast` with
  `except`).
- **Tests never touch the real data directory:** `Commands::keep_settings_in`
  and `App::keep_settings_in` (hidden) give the file first, and the first
  place given wins.
- **Size:** the release host on darwin-arm64 went from 18,983,376 (`os`'s
  head) to 19,032,992 bytes (+49,616: the `__TEXT` segment grew by three
  16 KB pages). The code is about 35 KB of it (`__text` +33,108,
  `__cstring` +1,144, `__const` +592), over the 20 KB estimated: serde's
  generic code for the store's `get::<T>` and `set`, and the pretty
  printer the file is written with. linux-x64-gnu at the next release.
- **Tests:** the refusal lines (page and stem), and the listening one;
  `the_settings_are_a_file_the_apps_rust_shares` (the file, the atomic
  write, a stored `null`, removal, the 1 MB bound, a fresh store reading
  the file, a broken file left alone);
  `settings_changes_reach_the_other_runtimes` (page to stem, stem to page,
  Rust to both, a removal, neither hearing its own);
  `setups_run_before_the_app_and_teardowns_after` (a setup's write).
- **After review (1 Dec):** a `get` no longer waits for the disk. One
  lock was held across the write and its `sync_all` (`F_FULLFSYNC` on
  macOS, 5.4 ms a `set` on this Mac), and std's mutex is not fair: a
  `get` issued during 100 sets in a row waited for all that were left,
  211 to 534 ms over five rounds. Now changes take turns on `changing`
  and the values' lock is held for a look or a swap only: the same `get`
  takes 2-3 µs, and the 100 sets take what they did (518-544 ms against
  522-552). `a_get_does_not_wait_for_a_write` holds a write on a FIFO to
  check it. The temporary file is `settings.json.<pid>.tmp`, so two
  instances of one app do not write into each other's; they still
  overwrite each other's settings (each keeps the values in memory),
  until single-instance exists. Docs say both, and that `set` is a flush.

##### 6.3 `process` (1 Dec, branch `process`)

Built as designed, with name resolution as decided on 1 Dec (above).
macOS and Linux (`cfg(unix)`); elsewhere the calls do not exist yet.
- **The key:** `permissions.process` is a `Scope`; an entry that is
  neither a name nor an absolute path stops the app. A call has to name a
  program as it is listed (`'git'` listed does not allow `/usr/bin/git`),
  checked before a thread starts; finding it is the thread's.
- **Finding a name** (`process::folders`, `find`): the app's `PATH`
  (absolute entries, each once), `/etc/paths` and `/etc/paths.d/*` read
  as files on macOS, the install folders, then the user's and the shim
  folders, in the order above. The child's `PATH` is that list unless
  `env` gives one. Not found, the call rejects with every folder it
  looked in (`~` for the home), the app's own `PATH` marked.
- **Dev's warnings** (`process::warnings`, from `cli.rs` under
  `--watch`): `true`, each shell or runner (by name, without folder and
  version: `/usr/bin/python3.12` is `python`), and each name the same
  lookup with the launcher's `PATH` finds nowhere or as another real
  file. The build and `sepal check` warn about `true` and the shells
  (`process_warnings` in `vite/app.js`, through `manifest()`'s
  `warnings`); the lookup is dev's alone, since it is about this machine.
- **Children** (`process::Children`, in `Commands` like the hub): each
  child leads a process group (`process_group(0)`). stdout and stderr
  each have a thread blocked in `read`, filling a buffer of at most
  256 KB (plus the 64 KB chunk that filled it) and then waiting on a
  condvar until `process.read` takes it. Bytes into an empty buffer send
  one `process.output` to the runtime that spawned it, counted only when
  queued. The stdout thread joins stderr's, waits for the child without
  reaping it (`waitid` with `WNOWAIT`), then reaps it with the state
  locked and signals once more: `read` answers `exit` (`code`, `signal`)
  with the last output, and forgets the child. Text is UTF-8, a character
  cut by a read kept for the next.
- **Lifetime:** a child is its runtime's (changed on 1 Dec, below). When
  the runtime's `Sink` is dropped (a dev reload, the window closing, the
  stem stopping) its children's groups get `SIGKILL`; `with_plugins`
  does the same for every child left, after the teardowns. `kill()` signals the group (`SIGTERM`, or `SIGKILL`,
  `SIGINT`, `SIGHUP`, `SIGQUIT`). The pid stays the child's until both
  pipes ended and it is reaped, so a signal never reaches a group that
  took the number later. What a child left running in its group after it
  exited and closed its pipes is not tracked.
- **Found while building:** a `write` the child never reads waits on its
  worker thread; with the `Arc<Api>` in that closure the `Api` was never
  dropped and the child never killed
  (`a_child_that_never_reads_its_input_goes_too`).
- **After review (1 Dec):**
  - **A page's children end with the page.** They were the `Api`'s,
    which the page and the stem share: in a `background: true` app the
    window closed, the stem kept the `Api`, and the page's child waited
    on a full buffer until quit. Now a child is its runtime's:
    `Sink::when_gone` runs when the runtime's sink is dropped and kills
    that runtime's children (`Children::abandon`, by the sink's
    address). An `emit` that answers `Gone` kills the child too, as asked,
    but it is not what does the work: a child waiting on a full buffer
    emits nothing, and neither does a silent one.
    `a_pages_programs_end_with_the_page_while_the_stem_stays` has a
    child, its own child, and a `yes` that fills its buffer, against a
    program of the stem's that goes on.
  - **Apple's stand-ins** are passed over when no developer tools are
    installed (`asks_to_install`): the same file as `/usr/bin/git` (the
    stand-ins are hard links of one file, 78 names on macOS 27), and no
    developer folder (`/var/db/xcode_select_link`'s target, Xcode's, the
    Command Line Tools'). Nothing is run. `which()` then answers `null`
    or the next folder's, and the not-found message says so. Not checked
    on a Mac without the tools: this one has Xcode.
  - `spawn()` takes `onOutput`, added before the first read; `run()` uses
    it. `bun`, `deno` and `npx` are warned about. Docs: output is text, a
    bundle's working folder is `/`.
- **JavaScript** (`sepal/process`): `spawn` (a `Child`: `pid`,
  `onOutput`, `write`, `close`, `kill`, `exit`), `run` (to the end, 1 MB,
  the child killed past it) and `which`. One read at a time per child; a
  signal during a read means another. Output taken while there is no
  `onOutput` listener is dropped, so it is added right after `spawn()`
  resolves.
- **Not done:** a host that is killed outright (`SIGKILL`, a crash)
  leaves its children running; nothing on macOS ends them without a
  watcher process. Windows.
- **Not done:** a silent child of a runtime whose sink is never dropped
  (a stem left stuck) lasts until quit.
- **Size:** the release host on darwin-arm64 went from 19,033,008
  (`settings`' head) to 19,082,736 bytes (+49,728, three 16 KB pages of
  `__TEXT`): `__text` +48,932, `__cstring` +1,564, `__const` +880. Over
  the 40 KB estimated. With the review's changes 19,099,280
  (+66,272 in all, a fourth page).
- **Tests:** `tests/process.rs` (arguments as given, exit codes, `cwd`
  and `env`, the list as written, `which`, the not-found message, the
  child's `PATH`, input, `kill`; 10.9 MB in order through the buffer, no
  read over 320 KB; `run`'s 1 MB; a child's own child killed with the
  runtime and by `kill()`; a blocked write; idle turns with a child
  alive), `the_stems_programs_end_with_it`, the refusal lines (page,
  stem, listening), the strict key, and in `process.rs` the cut
  character, the shells, the folders' order and dev's warnings against
  two folder trees. `add.test.js` has the build's warnings. The dev
  warning was also seen in a real `--watch` launch.

##### 6.4 `secrets` (1 Dec, branch `secrets`)

Built as designed: `getSecret`, `setSecret`, `deleteSecret` under
`permissions.secrets`, strings up to 64 KB, kept under the app's id.
- **macOS:** `security-framework` 3 without its default features, the
  generic-password calls (service: the app's id, account: the key).
  `keyring` was not measured: its Apple backend is a wrapper around the
  same crate, and what the crate itself adds is 1.5 KB.
- **Linux:** `oo7` 0.7 with `async-std` (which is async-io, not
  async-std; no tokio) and `native_crypto`. Inside Flatpak
  (`/.flatpak-info`) `Keyring::sandboxed()`, the Secret portal's file;
  otherwise `Keyring::host_with_connection` on the host's own session
  bus. Items carry the attributes `app` (the id) and `key`. The
  collection is unlocked before each call, which is where a locked
  keyring asks the user. No bus, or no Secret Service on it, is an error
  that says so.
- **The session bus** (`api::session_bus`): one `zbus::Connection`,
  opened by the first call that needs it and kept; notifications are to
  use the same. Calls run under `async_io::block_on` on their worker
  thread.
- **Idle wake-ups on Linux, counted** (the container; `drive` idling for
  20 s after a `setSecret` and a `getSecret`; context switches per thread
  from `/proc/<pid>/task/*/status`): the two threads the connection
  adds, zbus's `zruntime` and `async-io`, woke 0 times. (`drive`'s own
  thread wakes 43 times a second with or without, its 20 ms loop.)
- **macOS, checked by hand** (two builds of a probe that calls the same
  crate, on macOS 27; a prompt shows as a call that does not return):
  - The keychain knows a program by its code signature. A cargo build is
    signed ad hoc by the linker, which is a hash of the binary: **a
    rebuilt host is another program, and is prompted** before it reads
    what the build before stored. A fixed ad-hoc identifier
    (`codesign -s - -i`) changes nothing.
  - **The same binary is the same program** wherever it is: from another
    path, and inside a bundle that is not signed as a whole, whatever its
    `Info.plist` and resources.
  - **Corrected on 1 Dec:** the first report said dev's bundle is not
    signed again. It was: `--bundle` signs every bundle as a whole, ad
    hoc without an identity, and that signature covers the page's files.
    So each dev start after a change to the app was another program,
    prompted again, on the prebuilt calyx too (checked: one binary, the
    bundle signed ad hoc, one resource changed: prompted; nothing
    changed: not). Dev's bundle is now left unsigned (below).
  - **Two builds signed with one identity** (an Apple Development
    certificate, the same identifier) read and replace each other's
    items unasked: a signed bundle's updates are not prompted.
  - **Dev and the signed bundle are prompted** for each other's items,
    both ways.
  - **Found: `SecItemDelete` refuses an item another build made**
    (-25244, "invalid attempt to change the owner"), even between two
    builds signed with one identity, and even for the same binary run
    from another path, though both read and replace it. An updated app
    could not have deleted its own secret. `delete` falls back to
    `SecKeychainItemDelete`, which deletes what the app may read; checked
    with the probe, both cases.
- **After review (1 Dec), built:**
  - **Dev keeps its items under `<id>.dev`** (`secrets::service`, from
    `AppDir::dev`, which `--watch` sets): dev and the shipped app do not
    share secrets, and a write from dev never puts the shipped app's own
    secret behind a prompt. The keychain test checks the two are apart.
  - **Dev's throwaway bundle is not signed** (`calyx --bundle … --unsigned`,
    from `dev_window` and `sepal run`; **replaced in 6.5 by `--dev`**, a
    signed bundle without the page, since macOS refuses notifications
    from an unsigned one). The program the keychain sees is
    then the host binary: the prebuilt calyx is the same from one build
    of the app to the next, and nothing asks until a Sepal upgrade.
    Checked with the probe (an unsigned bundle, the page changed: not
    prompted) and by starting the host from such a bundle.
    `devs_bundle_is_not_signed`.
  - **An app's own host is signed in dev when `SEPAL_SIGN` names an
    identity** (`sign_dev_host` in `vite/native.js`, after each cargo
    build that linked a new binary: only a binary with the linker's
    signature is signed, so an unchanged host is not touched and not
    restarted). The identifier is the binary's name, so the builds have
    one designated requirement. Checked with the probe: two builds
    signed that way, in an unsigned bundle whose page changed, read and
    delete each other's items unasked. `sepal bundle` signs with
    `SEPAL_SIGN` too unless `--sign` is given: there was no other place
    an app's identity was configured. Without an identity the prompts
    stay; the docs say why.
  - **Two bundles of one id built without an identity** (signed ad hoc
    as `--bundle` does, the second standing in for an update): the
    second is prompted for the first's secret, at another path and in
    the first's place alike. (Five trials prompted; one, run right
    after a prompt was killed, did not, and did not reproduce.) The docs
    say to sign what ships with a real identity, or users are asked
    after every update.
  - **Linux: a Secret Service that was restarted is found again.** A
    call that fails because the bus, the service, its session or its
    collection has gone drops the kept keyring and the kept bus, and is
    made once more on new ones; a prompt the user turned down is not
    retried. In the container, with `gnome-keyring-daemon --replace` in
    the middle of the test: the next `getSecret` answers. Without the
    change it failed with `NoSession`.
  - **Docs:** on Linux, outside Flatpak, any program running as the user
    reads the items of an unlocked keyring: the keyring protects secrets
    on disk, not from other programs. "No app can name another's" now
    says what it is: the host's own API gives no way to, and the rest is
    the OS's keychain.
  - Still true, and not changed: in dev every app runs on one calyx
    binary, so the macOS keychain does not keep one dev app from
    another's dev items; only the host's id does.
- **Size:** darwin-arm64 19,099,280 to 19,100,768 bytes (+1,488;
  `__text` +6,604, inside the padding). linux-arm64-gnu, built in an
  ubuntu:22.04 container as the release does: 22,858,904 to 24,908,704
  bytes (**+2,049,800**; `.text` +1,657,528), twice the 0.7 to 1 MB
  estimated, and 5.1 MB under the 30 MB limit with notifications to
  come on the same zbus. A build with the session bus and without oo7 is
  23,560,480 (+0.70 MB), which looked like "zbus 0.70, oo7 1.35"; by
  symbol it is not so (below): most of what oo7 adds is zbus code that
  only a caller of its proxies brings in.
- **By crate** (linux-arm64, `cargo bloat --crates` on the dist host,
  main against this branch; `.text` grew by 1,658,768 of the file's
  2,049,800, the rest is read-only data and unwind tables):

  | Crate | `.text` | Needed by |
  |---|---:|---|
  | zbus | 705,176 | both paths |
  | std (generic code instantiated for these crates; 125 KB of it names zbus, 30 KB oo7) | 353,244 | both |
  | oo7: `dbus` 110,312, `keyring` 18,156, `secret`/`crypto`/rest 8,476 | 136,944 | the Secret Service |
  | oo7: `file` | 41,388 | the portal's file only |
  | zruntime, zgvariant, zbus_utils | 132,676 | both |
  | async_io, async_task | 48,768 | both |
  | serde_core | 42,544 | both |
  | sepal (the host's own) | 33,232 | both |
  | ashpd | 30,172 | the portal only |
  | num_bigint_dig (the session's key exchange) | 29,632 | the Secret Service |
  | blocking (the file's I/O) | 21,656 | the portal's file only |
  | tracing (zbus's feature, which oo7 turns on) | 15,012 | neither |
  | cipher, aes, sha2 | 28,532 | both (the session, and the file) |
  | the rest, each under 4 KB | 26,880 | |

  **What only the portal's file needs is about 95 KB** (`oo7::file`,
  ashpd, blocking, and pbkdf2/md-5/hmac in the rest). The Secret Service
  alone would still cost about 1.55 MB of `.text`: the weight is zbus and
  the code generated around its calls, not the portal.
- **The budget is linux-x64's**, the largest host, measured in an
  ubuntu:22.04 amd64 container (emulated on this Mac; the release builds
  on ubuntu-22.04): main 26,086,032, with secrets **28,432,800**
  (+2,346,768), 1.57 MB under the 30,000,000 limit. Notifications on
  Linux are calls and two signals on the zbus that is now there:
  estimated +0.1 to 0.25 MB, so **about 28.6 MB after notifications**,
  1.3 to 1.5 MB under. That is what is left for everything after step 6
  on linux-x64.
- **Tests:** refusal lines (page and stem), the checks that need no
  keychain (`secrets_are_checked_before_the_keychain`), and
  `secrets_round_trip_in_a_real_keychain`, which does nothing without
  `SEPAL_TEST_KEYCHAIN=1`: run by hand on macOS (the login keychain,
  under an id of its own, removed after) and in the container under
  `dbus-run-session` with `gnome-keyring-daemon`; without a bus it gets
  the error. The whole host suite passes in the container (240). CI does
  not run the keychain test: its job has no keyring daemon. After the
  review's changes: `pnpm test` 242 and V8 234 on macOS, the keychain
  test by hand on macOS and with the restart in the container.
- **Not run:** KWallet; the Secret portal (no Flatpak build of an app
  exists); a locked keyring's prompt; the tests on linux-x64 (only its
  build).

##### 6.5 `notifications` (1 Dec, branch `notifications`)

Built as designed, with the answer to the click that starts the app
(above): `notify({ title, body, data })`, `onClick(({ id, data }))`,
`permission()`, `requestPermission()`, under `permissions.notifications`.
- **Clicks** (`api/notifications.rs`, `Clicks`, one per `App` in
  `Commands`): to the runtime that showed the notification; that one
  gone, to every runtime that listens; nobody, held (the last 16) and
  given to the first `events.listen` of `notifications.click`. The host
  remembers the last 256 notifications' runtime and `data`.
- **macOS:** `objc2-user-notifications` 0.3 and `block2`, both of the
  family the host has. The delegate is set in `window::run` before the
  event loop runs, for an app with the key (0.09 ms; 1.4 ms the first
  time on this Mac). It shows notifications while the app is in front
  too. `data` is in `userInfo`, as JSON under one key. The calls wait for
  the centre's completion blocks on their worker thread.
- **Linux:** `Notify` on `org.freedesktop.Notifications` through the
  shared session bus, with the click as the `default` action; a thread,
  `sepal-notifications`, started by the first `notify`, waits for
  `ActionInvoked` and `NotificationClosed` on that connection, and is
  started again on a new connection when the bus went. Inside Flatpak,
  `AddNotification` on the portal and its `ActionInvoked`.
- **Found on macOS, by hand** (a probe app calling the API; macOS 27):
  - **A bundle under `/tmp` is refused without the user being asked**
    (`UNErrorDomain` 1; usernoted logs "Failed to find or validate
    client"), however it is signed and launched. From the project's
    `node_modules/.sepal`, where dev keeps its bundle, macOS asked.
  - **An unsigned bundle is refused the same way.** Signed ad hoc as a
    whole, or with an identity, and run directly as dev runs it, it is
    known to macOS. So #30's unsigned dev bundle could not notify.
  - **Dev's bundle is therefore signed again, and holds no page**
    (`--dev` in place of `--unsigned`; `bundle_dev`): the host,
    `Info.plist` and the icon, with a stub `app.json` and page as Sepal's
    mark. Its
    signature is the same from one build of the app to the next
    (`devs_bundle_is_the_same_program_whatever_the_page` compares the
    code-directory hashes), which is what the keychain needed, and it is
    signed, which is what notifications need. With `SEPAL_SIGN` it is
    signed with that identity, plainly: no hardened runtime, no
    timestamp.
  - **Dev's bundle has the id `<id>.dev`** (review of #31), as dev's
    keychain items have. With the app's id, dev and an installed copy
    shared one notification permission and macOS could start either for
    a click. Nothing in the host reads the bundle's id: the data
    directory, the settings and the secrets' name come from `app.json`.
    What does follow the bundle's id is macOS's own: the notification
    permission, and, signed with an identity, the keychain's idea of the
    program (the identifier is part of the requirement an item's access
    list keeps). **Identity follows the bundle, not the command** (Shivam,
    1 Dec 2026): anything running from the throwaway bundle is
    `<id>.dev` for secrets as well as notifications, `sepal run`
    included; only a bundle made by `sepal bundle` is `<id>`. **Made
    the same on every OS the same day**: what the CLI runs from the
    project is dev's, what ships is the app. The `sepal` command says so
    with `--dev` (`sepal run`, `sepal screenshot`; `mode` in `cli.rs`),
    as `--watch` says it for dev, so Linux and an app with no name, which
    have no bundle, follow the rule too. The host no longer looks at the
    bundle it runs from for this (`runs_from_dev` is gone); dev's bundle
    started by macOS with no arguments is still dev's.
  - **Started by macOS, dev's bundle runs the last build**: its
    Info.plist names the build directory (`SepalDevApp`, the canonical
    path, the same at every build, so the signature holds), and a launch
    without arguments loads it as dev, without the reload
    (`bundle::dev_app`, `cli.rs`). So a click in Notification Centre
    after dev quit starts the app as dev left it, and `onClick` hears it.
    With the directory gone, the bundle's own page says it is dev's
    bundle and where the build was.
  - An error from `requestAuthorization` is passed on ("macOS did not
    ask the user about this app's notifications: …") instead of reading
    as the user's refusal.
- **Seen on macOS, by hand with Shivam** (1 Dec 2026, macOS 27,
  `examples/desktop`, which has the buttons for it; both bundles signed
  ad hoc):
  - Dev (`com.example.desktop-apis.dev`): the prompt came on the first
    `notify()`; refused, `notify()` rejected with "the user has turned
    this app's notifications off". Allowed in System Settings,
    `permission()` said `granted` without a restart, a notification
    showed, and a click on it while the app ran reached `onClick` with
    its `{ id, data }`.
  - Dev had quit, and a click on an entry in Notification Centre started
    dev's bundle (no arguments), which ran the last build; `onClick`
    heard that click with the `data` the earlier run gave.
  - Turned off in System Settings: `permission()` said `denied` and
    `notify()` rejected with the message.
  - A bundle made by `sepal bundle` (`com.example.desktop-apis`) was
    asked on its own (`default`, then `granted`); after it quit, a click
    in Notification Centre started it, and `onClick` got the click with
    its data.
  - Not looked at: the banner's title, body and icon were not read back,
    and a bundle signed with an identity was not tried.
- **Linux, in the container** against a test server on a session bus
  (a Python `org.freedesktop.Notifications` that takes `Notify` and
  clicks the last one when told): the notification arrives with the
  app's name, title, body and the `default` action; its click comes back
  as `{ id, data }`; a click with no listener is held and is the next
  listener's first; with no server `notify` rejects, saying so.
- **Idle wake-ups, with a notification shown** (the container, `drive`
  idling 20 s after `notify`, per thread from `/proc`): `zruntime`,
  `async-io` and `sepal-notifications` 0 each. One click woke `zruntime`
  and `sepal-notifications` once each.
- **Size:** darwin-arm64 19,100,768 to 19,150,464 (+49,696).
  linux-arm64 24,912,800 to 24,994,848 (+82,048). **linux-x64, the one
  the limit is about: 28,432,800 to 28,534,768 (+101,968)**, 1,465,232
  under 30,000,000, inside the estimate. Step 6 as a whole took linux-x64
  from 26,086,032 (after `process`) to 28,534,768.
- **Tests:** `a_click_finds_a_listener_or_waits_for_one` (the routing,
  with sinks and no system), `notifications_are_checked_before_the_system`
  (arguments, the 4 KB of `data`, and on macOS the bundle a test binary
  is not), the refusal lines (page, stem, listening), and
  `notifications_on_a_session_bus`, which does nothing without
  `SEPAL_TEST_NOTIFICATIONS`. No test shows a notification.
- **Not run:** everything on macOS past the permission prompt (above);
  a real notification server (GNOME's, KDE's, dunst); the portal.

#### 7. Publish the `sepal` crate

Publish to crates.io (claim the name early; it was free on 24 Nov), then add it
to the CI release with crates.io trusted publishing. Check that `cargo publish`
passes with the vendored Blitz crates replaced by their crates.io versions plus
the patch lines.

**Design (1 Dec 2026, branch `crate`), decided the same day: Shivam's
answers are at the end ("Decided"), and the text before them is brought
into line with them. Nothing is published: the first publish of each
crate is Shivam's, by hand.** PR A, the preparation, is #32 (this
branch); PR B waits for that first publish. What was tried is marked as
tried.

##### What the crate holds

- **One file is read from outside `crates/host` by the build:**
  `packages/sepal/src/async-context.js`, which `stem.rs` compiles in with
  `include_str!`. Checked: every `include_str!`, `include_bytes!` and
  `env!` in `src/`, `build.rs` and `examples/`. The other `include_str!`
  is `src/page.js`, inside already. Nothing else reaches out: `build.rs`
  reads only environment variables, and the tests (which read
  `examples/*/dist`, `packages/`, `plugins/`) are not part of the package
  (below).
- **Nothing in JavaScript imports `async-context.js`.** `sepal/stem`'s
  bundle imports `node:async_hooks`, which the host answers with this
  file; the npm package shipped it and never loaded it. So it does not
  need two homes: **decided, it moves to
  `crates/host/src/async-context.js`** next to `page.js`, with
  `tests/continuation.rs` reading it there. No copy, and no test that two
  copies match.
- **Two files the crate should carry and has not got:** `LICENSE` (MIT
  asks for the text to travel; the repository's is at the root) and a
  `README.md` of its own for crates.io's page: what the crate is, that
  it is built through `sepal native init` and not `cargo install`, the
  patch lines, a link to the repository's README. The repository's README
  is 60 KB about the whole project and is not it. `LICENSE` is a copy,
  as each calyx package has one, with a test that it matches the root's.
- **The file list is an `include`,** not what git tracks:

  ```toml
  include = ["/src", "/build.rs", "/examples/drive.rs", "/README.md", "/LICENSE"]
  ```

  Without it the package takes `tests/` (41 files, 512 KB), which cannot
  run from the package: they read the examples' builds and the plugins.
  `examples/drive.rs` stays: it needs nothing outside, and is the tool
  CLAUDE.md sends people to. Cargo adds `Cargo.toml`, `Cargo.toml.orig`,
  `Cargo.lock` (the crate has a binary) and `.cargo_vcs_info.json`.
- **Tried, in a scratch copy** (`/tmp`, the six crates and the plugin,
  the file moved, the `include` above): **42 files, 676.8 KiB,
  190.6 KiB compressed** (`sepal-0.2.0-alpha.0.crate`, 195,220 bytes with
  a placeholder README): 35 files under `src/`, `build.rs`,
  `examples/drive.rs`, `README.md`, `LICENSE`, and Cargo's three
  (`.cargo_vcs_info.json` makes 43 from a clean checkout). The
  largest is `Cargo.lock` (159 KB), then `src/document.rs` (55 KB).
  Cargo warns once per test file that it is "not included in the
  published package" (27 lines); harmless, and the price of keeping the
  tests where they are.
- **What Cargo changes in the manifest it packages:** `[patch.crates-io]`
  is removed (so the published crate names the stock `blitz-dom
  =0.3.0-beta.4` and the rest, and the builder's patch lines replace
  them), and the two dev-dependencies, which are by path with no version
  (`sepal-delay`, `sepal-watch`), are dropped. That is what lets
  `sepal-watch` depend on `sepal` without a cycle on crates.io. The
  profiles stay in the file and mean nothing to a dependent.
- **`cargo install sepal` does not work, and says why:** it builds the
  `calyx` binary against the stock crates, and the guard stops it with
  the patch lines, which `cargo install` has nowhere to put. calyx ships
  through npm. The crate's README says so. (`cargo install sepal --config
  …` with five git patches does work; not something to document.)

##### `cargo package`, verify build and guard included

As #20 found: the packaged manifest has no `[patch.crates-io]`, so the
verify build needs the five patches from cargo config, and a target
directory of its own (in the workspace's, the workspace's build went on
running the packaged copy's build script).

- **A config file, not five `--config` flags:**

  ```toml
  # patches.toml, written per checkout: the paths are absolute
  [patch.crates-io.blitz-dom]
  path = "/…/crates/blitz-dom"
  # … anyrender_vello_hybrid, vello_gpu, wgpu-hal, rquickjs-sys
  ```

  ```sh
  cargo package --manifest-path crates/host/Cargo.toml \
    --config /tmp/patches.toml --target-dir /tmp/sepal-package
  ```

  Not a `.cargo/config.toml` in the repository: it would apply to every
  build here, on top of the manifest's own patch lines, and Cargo's
  config paths are relative to the directory above `.cargo`, which the
  verify build (in `target/package/…`) does not share.
- **Tried in the scratch copy, on this Mac: it passes.** "Packaged 42
  files", "Verifying sepal v0.2.0-alpha.0", `Finished dev profile` in
  1 min 36 s (cold target directory, crates already downloaded), guard
  included: `build.rs` ran against the five patched copies and was
  satisfied.
- **Without the config file it stops at the guard**, as it should:
  "sepal needs Sepal's patched copies of the crates it patches: this
  build has the stock blitz-dom, rquickjs-sys, anyrender_vello_hybrid,
  vello_gpu, wgpu-hal from crates.io", the five lines to add, then
  `error: failed to verify package tarball`.
- **`cargo publish` takes the same two flags** and runs the same verify.
- **Found by the trial: sepal built without `window` on macOS had two
  dead-code warnings** (`Clicks::clicked` and `Shown`'s fields in
  `api/notifications.rs`: nothing shows a notification there, so nothing
  is clicked). That is how every plugin builds it. Fixed on this branch.
- **For CI (decided, and not what was first proposed here):** no full
  `cargo package` on pull requests. Its verify build is a second host
  build in every PR. Pull requests get two cheap checks instead
  (`crates/host/tests/package.rs`, for both crates): `cargo package
  --list` against what `include` names, and that no `include_str!`,
  `include_bytes!` or `env!` in a packaged file reaches outside the
  package. They find a file that moved out of `include` and a new
  `include_str!` across the crate's edge. The full verify, guard
  included, runs in release.yml's test job, before anything is
  published.

##### The public API

What is documented today (`cargo doc`): `App`, `Plugin`, `Call`, `Setup`,
`Events`, `Emitted`, `Settings`. Everything else is `pub` for the host's
tests and `#[doc(hidden)]`.

**Promised** (a change after the first publish is a breaking one):

| Item | Methods |
|---|---|
| `App` | `new`, `plugin`, `command`, `main_thread_command`, `run`, `invoke` |
| `Plugin` | `new`, `command`, `main_thread_command`, `setup`, `teardown` |
| `Call` | `from_stem`, `permission`, `events`, `settings`, `allowed_path` |
| `Setup` | `permission`, `events`, `settings` |
| `Events` | `emit`, `is_closed` |
| `Emitted` | `Sent`, `Unheard`, `Full`, `Gone`; `#[non_exhaustive]` already |
| `Settings` | `get`, `set`, `remove`, `all` |
| features | `window` (default), `screenshot`, `engine-v8` |
| the command line | what `App::run` takes: the `sepal` command depends on it, release by release, and the versions are pinned to each other; not promised to anyone else |

`serde`, `serde_json` (`Value` in `invoke`, `permission`, `Settings::all`)
are public dependencies at 1.x. Errors are `String`, at every edge, and
stay so: they cross to JavaScript as a message, and an error type would
be a second thing to keep stable for no caller.

**Hidden, not promised** (crate docs to say it in one sentence: "anything
not on this page can change in any release"):

- `App::run_args`, `App::keep_settings_in`, `App::plugin_events`,
  `Commands` and `Commands::keep_settings_in`: hidden already.
- `SvelteDocument`, `TurnStats`, and the modules `api`, `app`, `bundle`,
  `bytecode`, `document`, `js`, `net`, `ops`, `scroll`, `stem`, `testing`,
  `updater`, `screenshot`, `window`: hidden already. The host's own
  tests, `drive`, `tests/watch.rs` and `tests/native.rs` use them.

**What I would change before it is public:**

1. **Hide `App::load`.** It is documented and returns `AppDir`, a type
   from a hidden module: the docs show a method whose result has no page.
   Its users are the host's tests of plugins (`tests/watch.rs`,
   `tests/native.rs`), which need `SvelteDocument` too, hidden as well.
   `App::invoke`'s doc stops pointing at it. A plugin author's promised
   test surface is then `App::invoke` alone, which is what the plugin
   template's `cargo test` uses. Testing a plugin's events needs a
   document, and stays unpromised until someone outside needs it: making
   `SvelteDocument` public API means promising `testing.rs`.
2. **`Events::is_closed` → keep.** Named as std's channels name it.
3. **`Call::from_stem` → keep**, though "stem" is a plant word in an API:
   it matches `sepal/stem`, which people do type.
4. **`rust-version = "1.91"`** in the manifest, the minimum the CLI's
   toolchain check already asks for (`RUST` in `vite/native.js`), so that
   an older cargo says so and not a syntax error. One number in two
   places; a test compares them.
5. **`description`** now reads "Runs a Svelte app compiled for the Sepal
   renderer in a native window": fine. Add `keywords`, `categories`
   (`gui`), `homepage`, `documentation` (below).
6. **Nothing to rename.** `App`, `Plugin`, `Call`, `Setup` are what the
   README, the template and two plugins already use.
7. **Not recommended: a `testing`/`internals` feature** to put the hidden
   modules behind. It would enforce what `doc(hidden)` only says, but
   every `cargo test` line here, in CI and in the plugin template would
   carry the feature, and features are additive: any crate in a build
   turning it on opens them for all. The sentence in the docs is the
   usual contract (decided: the sentence).

##### Versions

- **The crate's version is npm's**, as now: `check-versions.js` holds
  `Cargo.toml` and `Cargo.lock` to the packages' version and
  `scripts/release.js` bumps them together. Unchanged.
- **`sepal native init` writes, once the crate is on crates.io:**

  ```toml
  [dependencies]
  sepal = { version = "=0.2.0-alpha.1", features = ["screenshot"] }

  [patch.crates-io]
  blitz-dom = { git = "https://github.com/etherCorps/sepal", tag = "v0.2.0-alpha.1" }
  # … the other four, the same tag
  ```

  - **`=` and the full pre-release.** Cargo matches a pre-release only
    when the requirement names one, and `"0.2.0-alpha.1"` (a caret) would
    then take `alpha.2` and `0.2.0` as they appear, while the patch lines
    still name `alpha.1`'s tag: the guard would stop the build (a patched
    crate's revision differs), or worse, pass with copies one release
    old when no revision changed. The exact pin keeps crate and patches
    one release, which is the pair the guard checks and the pair the CLI
    is pinned to through npm.
  - **The patch lines keep the tag.** The patched copies are never on
    crates.io under those names (they are other people's crates), so
    they come from the repository at `v<version>`. The tag is pushed by
    release.yml in the same run that publishes.
  - **`tag_problem` and `sepal native update` learn the version line**:
    today they look for `git = "…sepal", tag = "v…"`; `sepal = { version
    = "=…" }` is checked and rewritten with them. A `native/` written
    before step 7 has `sepal` by git and tag; it keeps working (the tag
    exists, the guard is satisfied) and `sepal native update` moves it
    to the version line.
  - **`SEPAL_CRATES`** (this repository's examples) writes paths, as now.
- **The plugin template** (`create-sepal --plugin`) writes `sepal = {
  version = "0.2.0-alpha.1", default-features = false }`: a caret, see
  sepal-watch below, and its own patch lines by tag for its `cargo test`.
  **Its README says what the caret means: a plugin fits one 0.x line of
  sepal, so each sepal minor needs a release of the plugin.** Both come
  in PR B: until then the template names sepal by tag, and a plugin made
  from it fits one release.
- **A plugin's npm peer on `sepal` is its crate's range.** sepal-watch's
  was `workspace:*`, which pnpm publishes as the exact version; it is
  `workspace:^`, published as `^<version>`. The template writes
  `^__VERSION__` already.
- **`sepal check` reads that peer.** An installed plugin whose range does
  not accept the installed sepal is named, with both, so the app's author
  sees that and not Cargo's resolver error ("failed to select a version
  for `sepal`"). It reads the npm package and not the crate because the
  two ranges are the same by the rule above, and the package is on disk.

##### docs.rs

docs.rs builds the packaged crate alone: no patch lines, so `build.rs`
stops it, and without the guard `rustdoc` would stop on the calls only
the patched copies have (`blitz-dom` and `rquickjs-sys` are used with no
feature to turn them off).

- **Decided: no GitHub Pages for now.** `documentation` in `Cargo.toml`
  points at the README's section on an app's own host
  (`https://github.com/etherCorps/sepal#your-own-host-native`):
  crates.io's "Documentation" link goes where the manifest says. If the
  attempt below fails, docs.rs's own page for the crate will say the
  build failed, with a log that ends in the guard's message; the crate's
  README says where the docs are. Building them in our CI (`cargo doc
  --no-deps --features screenshot`: 5 s after a build, 380 KB, seven
  items) and publishing to GitHub Pages was the recommendation and is
  put off; Pages is a repository setting only Shivam can turn on. The
  three rustdoc warnings that build showed (two unclosed `<name>` and
  `<dist>` in doc text, one link to a private constant) are fixed in
  PR A all the same: `cargo doc` is what an app's author runs.
- **Kept, worth one try, costs nothing if it fails:** docs.rs reads
  `[package.metadata.docs.rs]`, and its `cargo-args` are passed to cargo.
  `cargo-args = ["--config", "patch.crates-io.blitz-dom.git=…", …]` with
  the five git patches at the tag would give a real docs.rs page.
  **Not verified and I doubt it:** docs.rs fetches dependencies before
  the build and builds without the network; whether the fetch sees
  `cargo-args` I could not find out without publishing. If it does not,
  the result is the same failed page as without it.
- **Not recommended: `#[cfg(docsrs)]` around the patched calls** so that
  the stock crates type-check. It puts a second, never-run variant of
  the host's core into the source to please one builder.
- **The attempt failed, and cannot be made to work (1 Dec 2026,
  0.3.0-alpha.0, build 5590775, 7 s).** docs.rs ran `cargo rustdoc --lib
  … --features screenshot … --offline …` with the ten `--config`
  arguments at the end, and cargo stopped on the first patch: "failed to
  load source for dependency `anyrender_vello_hybrid` … can't checkout
  from 'https://github.com/etherCorps/sepal': you are in the offline mode
  (--offline)". `cargo-args` reach the build only, which runs in a
  sandbox without the network; the step that does fetch runs before it,
  without them, and no metadata key adds arguments to it. A git source
  can therefore never arrive. A path source would need the five patched
  crates inside the package, and `cargo package` leaves out any folder
  that has a `Cargo.toml` of its own (and it would be megabytes). So the
  `[package.metadata.docs.rs]` table is gone from the manifest, with the
  tag `pnpm release` moved in it and `check-versions.js` held to the
  version. The crate's README says docs.rs has no page; the
  "Documentation" link on crates.io goes to the README's section, as
  before. The same log showed cargo's new lint on `homepage` equal to
  `repository`; the line is removed.
- **Another way to a docs.rs page exists, tried here, not built: let the
  guard pass on docs.rs.** docs.rs sets `DOCS_RS=1`. With four lines in
  `build.rs` that return before the error when it is set, `cargo doc
  --lib --features screenshot --no-deps` on the published 0.3.0-alpha.0
  package, against the stock crates, passes (1 min 8 s on this Mac,
  stable 1.95) and writes the seven items: rustdoc does not type-check
  function bodies, and the calls only the patched copies have are all in
  bodies. So the earlier line here, "without the guard `rustdoc` would
  stop on the calls only the patched copies have", was wrong. What it
  costs: the guard has a door (a real build with `DOCS_RS` set and some
  stock crate gets past it; all five stock does not compile), and one
  more thing only a publish can try, in docs.rs's Linux sandbox.
  **Decided by Shivam on 1 Dec: yes, with a cargo warning when it
  passes; `documentation` stays on the README until a docs.rs page
  really builds.** Built in PR B ("The seeded lock and the docs.rs door,
  as built").
  **2 Dec: 0.3.0-alpha.1's page built** (Shivam). `documentation` is
  `https://docs.rs/sepal` from the next release on, and the crate's README
  links it.

##### sepal-watch

- **Its dependency on sepal gets a version next to the path:**

  ```toml
  sepal = { path = "../../crates/host", version = "0.2.0-alpha.1", default-features = false }
  ```

  Cargo uses the path here and writes only the version into the package.
  **A caret, not `=`:** an app's `native/` pins sepal exactly, and Cargo
  allows one `sepal` 0.2 in a build; a plugin pinned to another exact
  version would make the app unbuildable, while a caret lets the app's
  pin choose. The price: `^0.2.0-alpha.1` claims every later 0.2, alphas
  included, and an alpha may break the plugin API (decided: the caret).
- **Order: sepal, then sepal-watch.** crates.io checks that a dependency
  exists at publish, and `cargo publish` waits until the index has the
  new crate (it has since 1.66), so the second command can follow the
  first directly. `sepal`'s dev-dependency on `sepal-watch` is by path
  only and is dropped from the package: no cycle.
- **Its `cargo package` needs:** `publish = false` removed; an `include`
  (`/src`, `/README.md`, `/LICENSE`: the folder also holds the npm
  package's `index.js`, `package.json`, tests); a README and LICENSE
  copy as for sepal; and for the verify build the same config file, plus
  `patch.crates-io.sepal.path` when it is packaged before sepal is on
  crates.io (a local trial; the real publish needs none, sepal is there
  by then). It builds sepal without `window`, so only two patched crates
  are in its tree and the guard checks those two. **Tried in the scratch
  copy: it passes** ("Packaged 6 files, 110.7 KiB (31.1 KiB
  compressed)", verified in 33 s on top of sepal's target directory);
  the packaged manifest names `sepal` by version alone. Cargo warns
  that three of the five patches "were not used in the crate graph"
  (the window's), which is true and harmless.
- **Its version** is its own (0.1.0, crate and npm package together,
  outside the seven packages' one version): a plugin is released when it
  changes. **Decided: by hand, at its own version.** `publish.js` and
  release.yml know only `packages/`. Its npm package's first publish is
  also by hand, and `sepal add watch` runs `cargo add
  sepal-watch@=<npm version>`, so the two go out together.
- **`pnpm release` keeps its requirement on sepal accepting the new
  version** (`scripts/release.js`). Cargo refuses a path dependency whose
  version is outside the requirement, so a release that leaves the range
  (0.2.x to 0.3.0, or to a pre-release of another patch: a caret takes a
  pre-release only of its own `major.minor.patch`) would not build here.
  The script then moves the requirement to the new version, in the same
  commit, and says that sepal-watch needs a release because of it: the
  one on crates.io does not fit the new sepal until then.

##### release.yml: the publishing step (in the file since PR B; not run on Actions yet)

crates.io trusted publishing: the workflow asks crates.io for a token
that lasts the job (`rust-lang/crates-io-auth-action`), in exchange for
GitHub's OIDC token; no secret is stored. It cannot create a crate: the
first publish of each is by hand, and the trusted publisher is added to
the crate afterwards (crates.io, the crate's Settings, Trusted
Publishing: owner `etherCorps`, repository `sepal`, workflow
`release.yml`, environment `crates`).

**Verified once, published without building again.** The verify build is
a full build of the host (minutes, and Linux needs the host job's system
libraries). So release.yml's test job, on Linux, where those libraries
are installed already, runs `cargo package` (verify and guard, the
config file, its own target directory), and the publish job, which has
no toolchain set up beyond cargo, runs `cargo publish --no-verify` on
the same commit (decided). The earlier note here said "no
`--no-verify`": that holds for the check, which still runs in every
release before anything is published; it is not run twice.

In the `test` job, on Linux, after the tests (PR A):

```yaml
      - name: The crates package and build as crates.io will have them
        if: runner.os == 'Linux'
        run: |
          node scripts/crate-config.js > "$RUNNER_TEMP/patches.toml"
          cargo package --manifest-path crates/host/Cargo.toml \
            --config "$RUNNER_TEMP/patches.toml" --target-dir "$RUNNER_TEMP/package"
          cargo package --manifest-path plugins/watch/Cargo.toml \
            --config "$RUNNER_TEMP/patches.toml" --config "patch.crates-io.sepal.path=\"$PWD/crates/host\"" \
            --target-dir "$RUNNER_TEMP/package"
```

(`scripts/crate-config.js` prints the five `[patch.crates-io]` path
lines for this checkout, absolute; ten lines. The job's timeout went
from 30 to 45 minutes for the second build.)

A job of its own, before npm's, so that the crate exists when the npm
package that names it does:

```yaml
  crates:
    name: publish to crates.io
    needs: [version, pack]
    if: needs.version.outputs.publish == 'true'
    runs-on: ubuntu-latest
    timeout-minutes: 15
    environment: crates
    permissions:
      id-token: write
    steps:
      - uses: actions/checkout@v5
      - uses: rust-lang/crates-io-auth-action@v1
        id: auth
      - name: Publish sepal
        env:
          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}
          VERSION: ${{ needs.version.outputs.version }}
        run: |
          # A run again after a failure further on: what is up is skipped.
          if curl -fsS -o /dev/null -A "sepal-release" "https://crates.io/api/v1/crates/sepal/$VERSION"; then
            echo "sepal $VERSION is on crates.io already."
          else
            cargo publish --manifest-path crates/host/Cargo.toml --no-verify
          fi
```

and `publish` (the tag, npm, the GitHub Release) gains `needs: [version,
pack, crates]`. A dry run (`workflow_dispatch`) skips the job, as it
skips `publish`. sepal-watch is not in it: it has its own version and
is published when it changes, by hand until that is worth a workflow.

**As built (PR B), the job differs from the sketch in its first step.**
"Is this version on crates.io yet?" asks
`https://crates.io/api/v1/crates/sepal/<version>` and reads the status:
404 publishes; 200 downloads the `.crate`, reads the commit in its
`.cargo_vcs_info.json` and goes on without publishing when it is this
run's commit, and stops when it is another ("the version is spent,
release the next one"); anything else stops, where the sketch would have
gone on to a `cargo publish` that could only fail. The token is asked for
only when there is something to publish. Run here against the real
registry, as the step's own script taken out of the YAML: 0.3.0-alpha.0
with the tag's commit ("on crates.io already, from this commit"), the
same with another commit (stops, exit 1), 9.9.9 (publishes).
`rust-lang/crates-io-auth-action@v1` is a branch of that repository and
its output is `token`.

**Order in a release (decided): crates.io, tag, npm, GitHub Release.**
Nobody is sent to a crate version before its npm package exists (the
CLI writes the version it is), so a release that stops after crates.io
and is run again harms nobody; the other order would leave an npm
`sepal` whose `native init` names a crate that is not there. The tag
moves before npm (PR A, in the `publish` job: after the job's
preparations, before `publish.js`): by the time anyone can install the
new `sepal`, its patches can be fetched. A run that stops between the
two leaves a tag without a release, which running it again completes.

**A version is spent once crates.io has it.** crates.io keeps a version
for ever: it can be yanked, never replaced. A release that fails after
the `crates` job is finished by running that same run again, on the
same commit (what is up is skipped; the tag step refuses another
commit). It is never fixed by a new commit at the same version: the
crate would be one commit and the npm packages another. A fix after
crates.io has the version is the next version. Worth doing in PR B: the
job's "is on crates.io already" branch can check that it was published
from this commit (the `.crate`'s `.cargo_vcs_info.json` has the sha) and
stop when it was not.

##### The first publish, by hand

**Done by Shivam on 1 Dec 2026:** crates.io has `sepal` 0.3.0-alpha.0 and
`sepal-watch` 0.1.0, both published from the tag (`.cargo_vcs_info.json`
in `sepal`'s `.crate` names 8bcd023, the tag's commit); the trusted
publisher is on `sepal` (owner `etherCorps`, repository `sepal`, workflow
`release.yml`, environment `crates`) and the GitHub environment `crates`
exists. sepal-watch's npm package is not published, as planned: it goes
with PR B's release (the commands are below, and again under "The next
release").

After the preparation PR is merged and a release has been made from it
(so that the tag `v<version>` exists and holds this manifest; the
release is 0.3.0-alpha.0, "Before the release" below), on a clean
checkout of that tag:

```sh
git fetch origin --tags && git switch --detach v<version> && git status --short   # nothing
cargo login                       # a token from crates.io/settings/tokens, scope publish-new + publish-update

# The five patches, for the verify builds.
node scripts/crate-config.js > /tmp/sepal-patches.toml

# sepal: look first, then publish. Verify and guard run in both.
cargo publish --dry-run --manifest-path crates/host/Cargo.toml \
  --config /tmp/sepal-patches.toml --target-dir /tmp/sepal-package
cargo publish --manifest-path crates/host/Cargo.toml \
  --config /tmp/sepal-patches.toml --target-dir /tmp/sepal-package

# sepal-watch, once sepal is up (cargo waits for the index itself).
cargo publish --dry-run --manifest-path plugins/watch/Cargo.toml \
  --config /tmp/sepal-patches.toml --target-dir /tmp/sepal-package
cargo publish --manifest-path plugins/watch/Cargo.toml \
  --config /tmp/sepal-patches.toml --target-dir /tmp/sepal-package

cargo logout
```

**sepal-watch's crate is published here, with sepal. Its npm package is
not: it waits for PR B's release.** `sepal add watch` installs the npm
package first, and a 0.3.0-alpha.0 app cannot build the crate (two
sepals, below). So:

- **With the package not on npm,** `sepal add watch` in 0.3.0-alpha.0
  fails at once, "pnpm could not install sepal-watch" after the package
  manager's "not found", and changes nothing in the project.
- **With the package up,** it would install it, write `native/`, add the
  crate, the `.plugin()` line and the key, and say it added the plugin;
  the next build would then fail in cargo with a type error
  (`sepal::Plugin` is not `sepal::Plugin`), in a project that has been
  edited.

When PR B's release is out, from a clean checkout of the tag the crate
was published from, not of main: the package is then the crate's commit,
and `workspace:^` becomes the crate's own range.

```sh
git switch --detach v0.3.0-alpha.0 && git status --short   # nothing
pnpm install --frozen-lockfile
cd plugins/watch && pnpm pack          # pnpm, not npm: it writes `workspace:^` as the range
tar -xzOf sepal-watch-0.1.0.tgz package/package.json | grep -A1 peerDependencies   # "sepal": "^0.3.0-alpha.0"
npm publish sepal-watch-0.1.0.tgz --access public
rm sepal-watch-0.1.0.tgz
```

Then 0.3.0-alpha.0 of `sepal` is deprecated on npm (the command is under
"The next release, and sepal-watch's npm package").

(`sepal add watch` runs `cargo add sepal-watch@=<the npm version>`, so
the package is 0.1.0 as the crate is. Both fit PR B's release as long as
it is still in the 0.3 line. If sepal-watch changes before then, crate
and package go out again together, at 0.1.1.)

Then on crates.io: add the trusted publisher to `sepal` (the crate's
Settings, Trusted Publishing, Add, GitHub: owner `etherCorps`, repository
`sepal`, workflow `release.yml`, environment `crates`), and turn on
"require trusted publishing" once a release has gone through it.
sepal-watch needs none while it is released by hand. And the
environment the `crates` job will name, like `npm`, which has no rules:

```sh
gh api -X PUT repos/etherCorps/sepal/environments/crates
```

**A version on crates.io is for ever:** it can be yanked, not replaced
or deleted, and the name `sepal` is taken by the first publish
(it was free on 24 Nov; `sepal` and `sepal-watch` both still answered 404 on crates.io on 1 Dec).

**The chicken and the egg of the first release:** release.yml publishes
npm for a version; the hand publish needs that version's tag. So the
first crate version is one release.yml has already released to npm
without the `crates` job (the job lands in the PR after the first hand
publish), and `native init` switches from the git line to the version
line in that same later PR. Between the two, `native/` works as today,
by tag.

**Between the two, a plugin from crates.io does not work** (found on
1 Dec, before the release, reasoned from Cargo's rules; run after the
publish, "PR B, as built" below: two `sepal`s in the lock and E0308 in
`plugins.rs`). 0.3.0-alpha.0's `native init` names
`sepal` by git and tag, and its `[patch.crates-io]` holds the five
patched crates only. A plugin from crates.io names `sepal` from
crates.io. A package's source is part of what it is to Cargo, so the
build has two `sepal`s, the app's and the plugin's, and
`.plugin(sepal_watch::init())` hands one's `Plugin` to the other's
`App`: mismatched types. PR B's version line makes both crates.io's. A
plugin by path, or one made from the template (which names the same tag
as the app), is one source and works. Not taken: a `sepal = { git, tag
}` line in `native init`'s `[patch.crates-io]`, which would make the
plugin's sepal the app's; it would fix one pre-release and PR B would
remove it again. The CHANGELOG, the README and sepal-watch's README say
that plugins from crates.io work from the next release.

##### Order of work once the questions are answered

1. **PR A, preparation (#32, this branch):** `async-context.js` moved,
   `LICENSE`, the crate's README, `include`, `rust-version`, metadata
   and the docs.rs attempt, `App::load` hidden and the sentence in the
   crate docs, the three rustdoc warnings, `publish = false` removed
   from both crates, `scripts/crate-config.js`, the two package checks
   on pull requests and the full verify in release.yml's test job, the
   tag before npm, sepal-watch's version line, README, `LICENSE` and
   `workspace:^` peer, `sepal check`'s line about a plugin's range,
   `pnpm release` keeping sepal-watch's requirement. Nothing visible to
   apps but that `sepal check` line.
2. A release from it, an ordinary one (Shivam's call, as any release):
   0.3.0-alpha.0, after the CHANGELOG PR ("Before the release").
3. Shivam publishes the crates `sepal` and `sepal-watch` at that
   release's tag, by hand ("The first publish, by hand"), adds the
   trusted publisher and makes the `crates` environment. Not
   sepal-watch's npm package. **Done, 1 Dec.**
4. **PR B, after that publish (built on 1 Dec, "PR B, as built"; the
   lock question is answered there and waits for Shivam):** `native init`,
   `tag_problem`, `native update` and the plugin template on the version
   line, with the template README's sentence about one 0.x line; the
   `crates` job with `cargo publish --no-verify`, and `publish` waiting
   for it. With it, added on 1 Dec:
   - **`pnpm release` also moves `examples/native/native/Cargo.lock`,**
     the one tracked lock besides the host's that names `sepal`'s
     version, so that a release leaves no stray diff the next time that
     example is built.
   - **The outside-app check for real, against the tag:** an app outside
     this repository, `native init` as released, a full build (not
     `cargo check`), the window opened, and the same in the Linux
     container. What was run before the release is `cargo check` on
     macOS with `rev` in place of the tag ("Before the release").
   - **A question to answer there, with a recommendation: should `native
     init` seed `native/Cargo.lock` from the host's?** An app's `native/`
     has no lock of its own, so cargo resolves it on the day it is first
     built: the check before the release got 26 crates newer than the
     ones calyx was built and tested with. To say: what seeding costs,
     and what `sepal native update` does with the lock.
5. With PR B's release: sepal-watch's npm package, by hand, and then
   `npm deprecate` on `sepal@0.3.0-alpha.0` (the commands under "The next
   release, and sepal-watch's npm package"). From then `sepal add watch`
   works.

##### PR A, as built (1 Dec 2026, #32)

- **`cargo package` passes for both crates, in the repository, from a
  clean tree,** on this Mac (cargo 1.95):

  ```sh
  node scripts/crate-config.js > /tmp/sepal-patches.toml
  cargo package --manifest-path crates/host/Cargo.toml \
    --config /tmp/sepal-patches.toml --target-dir /tmp/sepal-package
  cargo package --manifest-path plugins/watch/Cargo.toml \
    --config /tmp/sepal-patches.toml \
    --config "patch.crates-io.sepal.path=\"$PWD/crates/host\"" \
    --target-dir /tmp/sepal-package
  ```

  sepal: "Packaged 43 files, 683.2KiB (192.4KiB compressed)", verified
  in 1 min 36 s with the guard satisfied; `sepal-0.2.0-alpha.0.crate` is
  197,011 bytes. sepal-watch: "Packaged 7 files, 113.0KiB (32.0KiB
  compressed)", verified in 35 s on the same target directory; 32,771
  bytes. Its packaged manifest names `sepal` by `version =
  "0.2.0-alpha.0"` alone; sepal's has no `[patch]` and no
  dev-dependency. Without the config file sepal's stops at the guard,
  in 1 min 28 s: "sepal is not built against this release's patched
  copies of blitz-dom, rquickjs-sys, anyrender_vello_hybrid, vello_gpu,
  wgpu-hal", the five lines, "failed to verify package tarball".
- **`rust-version` is 1.95, not the 1.91 the design had.** `cargo
  metadata` over the whole tree: oo7 0.7 (the keychain on Linux, step 6)
  declares 1.95; everything else is at 1.91 (the Blitz crates) or below.
  So since #30 a Linux build of the host has needed 1.95 while the
  `sepal` command checked for 1.91. Both are 1.95 now, on every OS: one
  number, and `tests/package.rs` compares them. A Mac with Rust 1.91 to
  1.94 is now told to update where it used to build. Say if the command
  should ask for 1.95 on Linux only; the manifest can hold one number.
- **`cargo package --list` resolves the dependencies** to write the
  package's `Cargo.lock`, which needs the registry's index: with an empty
  cargo home and `--offline` it fails. `--exclude-lockfile` lists without
  resolving, so that is what `tests/package.rs` runs: no network, and no
  registry needed.
- **`--config` takes no inline tables** ("sets a value to an inline
  table, which is not accepted"), so the docs.rs attempt is two arguments
  a crate, `patch.crates-io.<crate>.git=…` and `.tag=…`: twenty lines in
  `Cargo.toml`. `pnpm release` moves the tag in them and
  `check-versions.js` holds them to the version.
- **`plugins/watch/Cargo.lock` is ignored by git:** packaging or building
  the plugin on its own writes one, and a library keeps none.
- **`async-context.js` is still type-checked**, from its new place:
  `packages/sepal/tsconfig.host.json`, run by the package's `check`.
- **Both mutations of the package test were tried:** `/LICENSE` out of
  `include` fails `each_package_holds_what_its_include_names`; an
  `include_str!("../tests/package.rs")` in `src/lib.rs` fails
  `a_packaged_file_reads_nothing_outside_its_package`.
- **The tag step moved before npm's in this PR,** not with the `crates`
  job in PR B: it does not depend on the crate, and the release from
  PR A then runs the new order once before a job is added in front of it.
- **Tests, macOS:** `pnpm test` passes, 250 host tests on QuickJS (246
  and the four in `tests/package.rs`), and 242 on V8.
- **Not run:** release.yml's new step and the moved tag step (no release
  and no dry run was started; the two `cargo package` lines are the ones
  above, with `$RUNNER_TEMP` for `/tmp`); the docs.rs attempt, which only
  a publish can try. `cargo package` on Linux was run after the merge
  (below).

##### Before the release (1 Dec 2026, after #32 merged)

- **The version is 0.3.0-alpha.0:** `pnpm release 0.3.0-alpha.0`, the
  exact form. The changes since 0.2.0-alpha.0 (#5 to #32: the tag is the
  commit after #4) break apps: a web build from `index.html`,
  `sepalKit()` gone, an unknown permission key stopping the app. A
  breaking release takes the next 0.x, as 0.1.0-alpha.2 to 0.2.0-alpha.0
  did for the router, and as the carets of step 7 need: `^0.2.0-alpha.0`
  accepts 0.2.0-alpha.1. `pnpm release prerelease` would give
  0.2.0-alpha.1 and `minor` 0.2.0, a stable release.
- **What `pnpm release 0.3.0-alpha.0` changes,** run in a throwaway
  clone: one commit, 11 files. The seven `package.json`s; the crate's
  version and the five docs.rs tags in `crates/host/Cargo.toml`; sepal's
  entry in `Cargo.lock`; the CHANGELOG's heading; and
  `plugins/watch/Cargo.toml`, whose requirement moves from 0.2.0-alpha.0
  to 0.3.0-alpha.0, with the line that sepal-watch needs a release (its
  first). `check-versions.js` passes and `cargo metadata --locked`
  accepts the lock. Not moved: `examples/native/native/Cargo.lock` (PR
  B).
- **`cargo package` on Linux passes for both crates:** the two lines of
  release.yml's step, in the `sepal-linux` container (Ubuntu 22.04,
  aarch64, Rust 1.95.0), on a fresh clone of main at 42a6c28. sepal:
  "Packaged 43 files, 683.2KiB (192.4KiB compressed)", verified in
  1 min 59 s (21 minutes of CPU: some 10 to 15 minutes on a 4-core
  runner, in a job with 45). sepal-watch: "Packaged 7 files, 113.0KiB
  (32.0KiB compressed)", 32 s. The tree was clean after both. Not run:
  x86-64, which is what GitHub's runner is.
- **An app outside the repository builds its `native/` from git lines:**
  what `native init` writes, with `rev = "<main's commit>"` where a
  release has `tag`, in a folder under `/tmp`. Cargo finds `sepal` and
  the five patched crates in the repository, the guard is satisfied, one
  `sepal` in 597 packages, and `cargo check` passes in 1 min 4 s
  (macOS). It has no lock of its own: 26 crates resolved newer than the
  host's lock has them, all within their requirements (`sha2` 0.11.1 to
  0.11.3, `cc` 1.11.3 to 1.12.0, `zerocopy`, `toml`, …). Not run: a
  full build, the window, Linux (PR B, against the tag).
- **The CHANGELOG lacked step 6** (#27 to #31 never touched it): the
  five desktop APIs, `navigator`, dev as its own app, `watch()`'s
  `ignore`. Added, with the lines that had gone stale (an app's own host
  "in a later release", the host sizes).
- **The hosts at main (42a6c28), `--profile dist --features screenshot`,
  Rust 1.95.0, all four built on 1 Dec:** darwin-arm64 19,150,480 bytes;
  darwin-x64 21,181,460 (cross-built on this Mac); linux-arm64-gnu
  25,007,136 and linux-x64-gnu 28,539,760 (the two containers, Ubuntu
  22.04, the x86-64 one emulated). **linux-x64 is 1,460,240 under the
  30,000,000 budget.** 0.2.0-alpha.0's packages on npm unpack to
  26,244,532, 27,249,942, 30,517,588 and 33,358,908 bytes (the binary
  and two small files), which is where the CHANGELOG's "it was" comes
  from. The release's host job measures what ships, with the runner's
  Rust, which is newer.
- **npm on this Mac answers from its cache** (`prefer-offline = true` in
  its config): `npm view sepal versions` listed nothing after
  0.1.0-alpha.1. `--prefer-offline=false`, or the registry by `curl`,
  says what is published.

##### PR B, as built (1 Dec 2026, after the publish)

Branch `crates-line`, from main at the release commit (8bcd023); #34.

- **`native init` writes `sepal = { version = "=<version>", features =
  ["screenshot"] }`,** crates.io's, with the five patch lines by tag as
  before (`source()` in `vite/native.js`). `tag_problem` reads both: a
  `sepal` pinned to another version, or a patch line at another tag,
  stops dev and `bundle`. `update_tag` (`sepal native update`) moves
  both, and turns a `sepal` line by tag into the pinned one at any
  release, its own included. `SEPAL_CRATES` writes paths, as before.
- **A `native/` from 0.3.0-alpha.0 keeps working, and the update moves
  it. Run, on the outside app below:** with its `sepal` line put back to
  git and tag, `tag_problem` passes (same release) and the app alone
  would build, but with `sepal-watch` from crates.io the lock has two
  `sepal`s, crates.io's and the tag's, and the build stops in
  `native/src/plugins.rs`: "error[E0308]: mismatched types … expected
  `Plugin`, found `sepal::command::Plugin` … there are multiple different
  versions of crate `sepal` in the dependency graph". `sepal native
  update` then says "now builds from sepal v0.3.0-alpha.0 (1 line)", the
  manifest is byte for byte what `native init` writes now, the lock has
  one `sepal`, and it builds. This is the failure the CHANGELOG of
  0.3.0-alpha.0 announced, seen for real.
- **The plugin template names `sepal = { version = "<version>", … }`,** a
  caret, in both tables, with its patch lines by tag; its README has the
  paragraph on one 0.x line. `pnpm run test:template` now creates a
  plugin from the packed `create-sepal` and checks those lines (no cargo
  there). **Its `cargo test` was run by hand** on a plugin created
  outside the repository, against crates.io's sepal 0.3.0-alpha.0 with
  the patches from the tag: one `sepal`, from the registry, 1 test
  passed, 55 s on the outside app's build directory.
- **Found: every build of every app's `native/` printed an `error:`
  line.** `error: extra comma in inline table, expected `=``, pointing
  at `packages/create/plugin/Cargo.toml` in cargo's checkout of the
  repository (`~/.cargo/git/checkouts/sepal-…`), then the build went on
  and passed. Cargo reads every `Cargo.toml` in a repository it takes
  crates from, to find them, and the plugin template's has `__SEPAL__`
  where TOML wants a key. It is in the tag v0.3.0-alpha.0, so apps on
  that release see it on every cargo run (the check before the release
  used `cargo check` and I did not report the line). **Fixed for the
  next tag:** the file is `Cargo.template.toml`, renamed by the create
  script as `gitignore` is; `template.test.js` fails if the packed
  package has a `plugin/Cargo.toml`. Checked with the patched crates
  taken from a local clone of the tag plus that rename (`git =
  "file://…", rev = …`): cargo's stderr is empty. CLAUDE.md has the rule.
- **`pnpm release` moves `examples/native/native/Cargo.lock` too**
  (`LOCKS` in `scripts/release.js`), and `check-versions.js` holds it to
  the version with the host's. **That lock was stale beyond the
  version:** it named sepal 0.2.0-alpha.0 and lacked 64 packages (step
  6's: oo7, zbus, security-framework, …), so `cargo metadata --locked`
  failed on it and any build of the example rewrote it. It is rebuilt
  here from the host's lock (copied over it, then `cargo metadata`):
  every crate both have is at the host's version, 597 packages, and
  `--locked` passes. `check-versions.js` now imports the patterns from
  `release.js` instead of repeating them.
- **The `crates` job is in release.yml** ("release.yml: the publishing
  step" above has what differs from the sketch). `publish` needs it.
  Not run on Actions: the next release is its first run.
- **The docs.rs attempt is removed** ("docs.rs" above has the log).

**The outside-app check, for real** (1 Dec, crates.io's sepal
0.3.0-alpha.0 and sepal-watch 0.1.0, patches from the tag):

- **The app:** `/tmp/sepal-outside/outside`, made by the packed
  `create-sepal` of this branch, outside any workspace; `sepal` from this
  branch's tarball (an override), calyx from npm at 0.3.0-alpha.0;
  `sepal-watch` from a tarball packed from the tag with the commands
  under "The first publish, by hand" (peer `^0.3.0-alpha.0`, 7 files).
- **`pnpm sepal add watch`** found the package installed, wrote
  `native/` with the pinned line, ran `cargo add sepal-watch@=0.1.0`
  against crates.io, wrote `plugins.rs` and the key. **Cargo ends up
  with one `sepal`:** crates.io's 0.3.0-alpha.0, used by the app and by
  sepal-watch (`cargo tree -i sepal`), the five patched crates from
  `git+…?tag=v0.3.0-alpha.0#8bcd0232`, 605 packages.
- **macOS (arm64, Rust 1.95.0), a full build:** `pnpm sepal native
  build`, dev profile, into an empty build directory: 1 min 58 s (18
  minutes of CPU on 14 cores), 2.9 GB. No warning from sepal's guard.
- **The window:** `pnpm build`, then `pnpm sepal run` with
  `SEPAL_TRACE=1`. First frame 0.76 s after launch, 800 x 600. The page
  called the app's own command (`[js] [outside] command: Hello,
  outside!`) and started a watch on a folder under `/private/tmp`
  (`permissions.watch` set to that folder). A file made there, appended
  to and removed arrived as `create`, `modify` and `remove`, each
  followed by "the app changed the page" (5 or 6 ops) and a repaint.
  Idle with the watch open: no CPU time in 8 s and no trace line. Closed
  by its pid. Not looked at by eye: the trace and the page's log are
  the evidence.
- **Linux (the `sepal-linux` container, Ubuntu 22.04, aarch64, Rust
  1.95.0), the same app made the same way inside it:** the build passes
  in 2 min 24 s, one `sepal`, and `pnpm sepal screenshot` with the app's
  own host renders the page with "Hello, outside!" and "watching …"
  (looked at). No window on Linux, as ever; x86-64 not run.
- **26 crates resolve newer than the host's lock,** the same 26 as
  before the release: the builds above are on those, and pass.

**Should `native init` seed `native/Cargo.lock` from the host's? Asked
by Shivam; my answer was yes, and that `native update` writes it again.
Decided so on 1 Dec, and built ("The seeded lock and the docs.rs door,
as built" below). What the answer rested on:**

- **Tried:** the host's `Cargo.lock` from the tag, copied as it is to
  the outside app's `native/Cargo.lock`, then `cargo metadata`. Cargo
  takes a lock as preferences: it kept every crate the two have in
  common at the host's version (0 of 596 differ; without the seed, 26
  are newer), added the app's own package, `sepal` and `sepal-watch`
  with their checksums and the tag's commit for the patched crates, and
  dropped what the app does not build (V8 and bindgen's 30 packages). So
  the file is a seed, rewritten once by the first build, not a copy that
  stays.
- **Cost:** the `sepal` npm package carries the lock, 161 KB (the
  package unpacks to 580 KB today; its tarball is 142 KB and the lock
  gzips to 40 KB). The package cannot name a file outside its folder, so
  a `prepack` step copies `crates/host/Cargo.lock` in (git-ignored, like
  `types/`), and `test:template` checks the packed package has it; in
  this repository the copy is absent and `init` writes no lock, as now.
  And a new app is frozen on the release's versions: a dependency's fix
  reaches it with the next sepal or a `cargo update`, as it reaches
  calyx.
- **`sepal native update`:** left alone, the lock moves only where it
  must (sepal's pin, the patched crates' tag), and the rest stays on the
  old release's versions, a mix calyx was never built with; the seed is
  then worth one release. So the update should write the new release's
  lock over `native/Cargo.lock` and say so. The price: crates only the
  app has (another plugin's dependencies, the author's own) are resolved
  again by the next build; the old file is in git. sepal-watch's
  dependencies are in the host's lock (it is a dev-dependency there) and
  stay pinned. Not recommended: merging the two locks in JavaScript; a
  lock's entries refer to each other, and a bad merge is a broken file
  in someone's project.
- **Also possible, not recommended:** the `.crate` on crates.io already
  holds a lock with the host's versions (cargo writes one for a crate
  with a binary), in cargo's registry cache after the first fetch. Using
  it would cost the npm package nothing, but `native init` runs before
  cargo has fetched anything.

##### The seeded lock and the docs.rs door, as built (1 Dec 2026, in PR B, #34)

Both decided by Shivam after the report above.

**The seeded lock.**

- **The `sepal` package carries the host's lock** as `vite/Cargo.lock`:
  `prepack` copies `crates/host/Cargo.lock` in and `postpack` removes it
  again, so a checkout never holds a copy (git-ignored all the same) and
  the packed one is the commit's. `pnpm pack` runs both, in the release's
  pack job and in `test:template`, which now checks that the packed
  package has the host's lock byte for byte and that none is left behind.
  The tarball goes from 142 KB to 183 KB.
- **`native init` writes it** as `native/Cargo.lock` (`seed_lock` in
  `vite/native.js`), and lists it among the files it wrote. A sepal
  without the copy (this repository) writes none, as before.
- **`native update` writes it over the app's** when the update moved the
  release (a line changed), and says: "native/Cargo.lock is this
  release's now, in place of the one that was there: the versions calyx
  <version> was built and tested with. Crates only this app has (a
  plugin's, your own) are resolved again by the next build. The lock as
  it was is in git." Run again, with nothing to move, it leaves the lock
  alone: it would undo what cargo had resolved since.
- **The outside-app check, again, on the seeded lock** (a new app, the
  same way: this branch's packed `sepal`, crates.io's sepal
  0.3.0-alpha.0 and sepal-watch 0.1.0, patches from the tag):
  - `native init` wrote the four files, the lock byte for byte the
    host's. `sepal add watch` then went through cargo ("Locking 7
    packages"), and the lock has 596 packages, **every one the host's
    lock also has at the host's version** (26 were newer without the
    seed), one `sepal`, crates.io's.
  - **macOS:** a cold dev build in 2 min 2 s, the lock unchanged by it.
    The window: first frame at 1.08 s (the Mac was also building in the
    container), the command answered, the watch started, and a file
    made, appended to and removed arrived as `create`, `modify`,
    `remove`, each with a repaint. Idle with the watch open: no CPU time
    in 8 s.
  - **Linux (the container, aarch64):** the build passes in 2 min 28 s,
    one `sepal`, the same lock result, and the headless screenshot is
    pixel for pixel the unseeded run's.
  - **`native update`, for real:** with a crate of the app's own added
    (`lexopt`) and the manifest's six lines set to a release that is not
    this one, a build stops and names `sepal native update`; the update
    changes the six lines, puts the release's lock in place (byte for
    byte) with the message above; the next build resolves `lexopt` again
    and the lock is as it was before, package for package. A second
    update says the manifest already builds from this release and does
    not touch the lock.

**The docs.rs door.**

- **`build.rs` goes on when `DOCS_RS` is set,** after printing
  `cargo::warning=DOCS_RS is set: sepal is built without Sepal's patched
  copies of <those missing>, which is enough for its documentation and
  for nothing else`. It asks cargo to run it again when `DOCS_RS`
  changes, on that path only (a build with the copies prints nothing
  new). `documentation` still points at the README; the manifest's
  comment says until when.
- **Tried on the package as crates.io would have it** (`cargo package`,
  unpacked, no patches), default features, which is what docs.rs builds
  now that the manifest has no docs.rs table:
  - macOS, stable 1.95: without `DOCS_RS` the guard stops it with the
    five lines, as before; with it, the warning, then seven items in
    53 s; without it again, the guard stops it again.
  - Linux (the container), stable: the same.
  - Linux, **nightly 1.102 (27 Nov) with docs.rs's own arguments** from
    its log (`cargo rustdoc --lib -Zrustdoc-map -Zrustdoc-scrape-examples
    …`, its rustdoc flags, `--target`): passes, the seven items. Cargo
    notes that no example matches (`drive` needs `screenshot`).
- **Still only a publish can show:** docs.rs's sandbox (x86-64, its
  memory and time limits, the system libraries of its image), on the
  nightly of that day. If it builds, switch `documentation` to
  `https://docs.rs/sepal` and say so in the crate's README.
- **What keeps it working:** rustdoc reads signatures, not bodies. An
  item whose signature needs something only a patched copy has would
  stop docs.rs and nothing here; CLAUDE.md says so next to the guard.

##### The next release, and sepal-watch's npm package

As they stand after PR B. The version is **0.3.0-alpha.1**: nothing in
PR B breaks an app (a `native/` needs `sepal native update`, as after
any upgrade), so it is a pre-release of the same 0.3.0, and
sepal-watch's `^0.3.0-alpha.0` accepts it: `pnpm release` leaves
`plugins/watch/Cargo.toml` alone and says nothing about it.

```sh
git switch main && git pull --ff-only origin main && git status --short   # nothing
pnpm release prerelease        # 0.3.0-alpha.0 -> 0.3.0-alpha.1, commits "Release 0.3.0-alpha.1"
git show --stat HEAD           # 11 files, a line each: 7 package.json, the crate's Cargo.toml, 2 Cargo.lock, CHANGELOG.md
git push origin main           # release.yml: tests, hosts, pack, crates.io, tag, npm, GitHub Release
gh run watch "$(gh run list --workflow release.yml --branch main --limit 1 --json databaseId --jq '.[0].databaseId')"
```

(Run in a throwaway clone of the branch on 1 Dec: that commit, those 11
files, `check-versions.js` passes, `cargo metadata --locked` accepts
both locks, and `cargo package --no-verify` on the crate, which is
`cargo publish --no-verify` without the upload, packs 43 files with the
commit in `.cargo_vcs_info.json`, the one the job's first step compares.)

**First run of the `crates` job.** If it fails before `cargo publish`
(the environment, the trusted publisher), nothing is published anywhere:
fix the setting and re-run the failed jobs (`gh run rerun <id>
--failed`). If anything fails after it, the same: re-run that run, never
a new commit at 0.3.0-alpha.1 (the version is spent once crates.io has
it).

Then sepal-watch's npm package, from the tag its crate was published
from, once `sepal@0.3.0-alpha.1` is on npm:

```sh
git fetch origin --tags
git worktree add --detach /tmp/sepal-watch-0.1.0 v0.3.0-alpha.0
cd /tmp/sepal-watch-0.1.0 && pnpm install --frozen-lockfile
cd plugins/watch && pnpm pack          # pnpm, not npm: it writes `workspace:^` as the range
tar -xzOf sepal-watch-0.1.0.tgz package/package.json | grep -A1 peerDependencies   # "sepal": "^0.3.0-alpha.0"
npm publish sepal-watch-0.1.0.tgz --access public
cd - && git worktree remove --force /tmp/sepal-watch-0.1.0
```

(Run on 1 Dec up to `npm publish`: the peer is `^0.3.0-alpha.0` and the
tarball has 7 files, `Cargo.toml` and `src/lib.rs` among them. An app
still on 0.3.0-alpha.0 that runs `sepal add watch` after this gets the
type error above, in an edited project: its peer range accepts that
release. Packed from v0.3.0-alpha.1 instead, the peer would be
`^0.3.0-alpha.1` and pnpm and `sepal check` would say so first, at the
price of a package whose range is not its crate's. Not chosen: the rule
is one range for both.)

Then deprecate the release whose `native/` cannot take a plugin from
crates.io, so that whoever installs it is told (decided by Shivam,
1 Dec). After sepal-watch's package is up, since from then `sepal add
watch` goes through in a 0.3.0-alpha.0 app and ends in the type error:

```sh
npm deprecate sepal@0.3.0-alpha.0 "Use sepal 0.3.0-alpha.1 or newer: plugins from crates.io (sepal add watch) need it."
npm view sepal@0.3.0-alpha.0 deprecated --prefer-offline=false   # prints the message
```

(By hand, logged in to npm as an owner of `sepal`; with two-factor
authentication npm asks for the code, or takes `--otp=<code>`. It marks
that one version of that one package: the calyx packages and
`create-sepal` at 0.3.0-alpha.0 are left alone, and `create-sepal`'s
`^0.3.0-alpha.0` already resolves to the newer `sepal`. `npm install`
then prints the message for anyone who still gets 0.3.0-alpha.0. To
take it back: the same command with `""` as the message.)

And a look that it works, in an app made with `pnpm create sepal`:

```sh
pnpm sepal add watch && pnpm dev
```

##### Decided (Shivam, 1 Dec 2026)

1. **`async-context.js` moves into the crate.** No copy.
2. **`doc(hidden)` and the sentence in the crate docs; `App::load` is
   hidden.** No feature in front of the hidden modules.
3. **A plugin names sepal with a caret, and the app's exact pin
   decides.** With it: the plugin template's docs say a plugin fits one
   0.x line of sepal, so each sepal minor needs a plugin release;
   sepal-watch's npm peer on sepal is `workspace:^`, the crate's range,
   not `workspace:*`, which publishes as an exact version; `sepal
   check` names an installed plugin whose range does not accept the
   installed sepal, so the author sees that and not Cargo's resolver
   error.
4. **sepal-watch is released by hand, at its own version.** `pnpm
   release` keeps its requirement on sepal accepting the new version,
   and says when sepal-watch needs a release because of it.
5. **`cargo publish --no-verify` in the publish job**, after the test
   job verified the same commit.
6. **Order: crates.io, tag, npm, GitHub Release.** The tag moves before
   npm. A version is spent once crates.io has it (above).
7. **No GitHub Pages for now.** `documentation` points at the README's
   native section. The docs.rs `cargo-args` attempt stays; the three
   rustdoc warnings are fixed.
8. **The first version on crates.io is the next ordinary release after
   PR A.**

Also decided: `sepal screenshot` passing `--dev` is right. And one change
to the design: no full `cargo package` verify on pull requests, a second
host build in every PR; the two checks under "`cargo package`, verify
build and guard included" instead, and the full verify in release.yml's
test job.

### Later, as separate work

- **A GitHub Actions workflow** that apps can copy to build on each OS.
- **Merging update feeds across CI machines,** which per-OS builds now make
  necessary.
- **Plugins:** tray and menus, global shortcuts, autostart, SQLite.
- **Typed TS generated from Rust commands.**

The JS backend thread is phase 2, before this work: a second QuickJS runtime
on its own thread, with code in `src/backend/` called from the UI through
`$backend` stubs, and SvelteKit's server files and remote functions running
there (`sepalKit()` refuses them until it lands).

### Rules

- The CLAUDE.md invariants still hold, especially no. 7 (no frame loop, no
  polling). A plugin must never start a thread that wakes on an interval, and
  idle wake-ups stay at today's level with plugins loaded.
- Commands never run inside a JS turn. They are queued, the same way
  `host_call` is today.
- Default-deny: a plugin command whose permission isn't granted is refused with
  the same "add it to `permissions.<key>`" message the built-ins give.
- Do not bump the pinned Blitz versions in this work.

### Suggested prompt for Claude Code

```
Read CLAUDE.md, then the "Native layer" section of HANDOVER.md.
Do steps 1 to 7 in order. After each step, run the check it names
and show me the result before starting the next one. Ask me about
anything the plan doesn't settle; do not guess. Keep the invariants
in CLAUDE.md.
```

## requestAnimationFrame on real frames (25 Nov 2026, branch `raf-frames`)

Item 1 of the list below. `requestAnimationFrame` was a 16 ms timer; its
callbacks now run when the window draws its next frame, before the shell
lays out and paints (`SvelteDocument::begin_frame`, from `window.rs`), and
a turn that ends with one queued asks for that frame (`TurnStats::frame`).
None queued, none asked for. Hidden or minimised, they wait. A timer that is
already due when a turn ends wakes the loop at once, from the UI thread, and
timers nested six deep wait at least 4 ms, as in HTML.
`performance.now()` reads the host's clock on both engines, as timers and
frame timestamps do.

Measured (session `raf-1`, `compare/results/raf-frames.md`, 1,000 issues,
PR #3's head against this branch against Tauri, interleaved, 75 Hz display):
opening an issue went from 35 to 19 ms to its mark (Tauri 14), the screen
switches 5-20 ms sooner. Idle, the clock and the New issue dialog's animation
cost the same: same frames, CPU and GPU time within 3 %. The raw data is in
`compare/results/raw/raf-1`, which stays off main like the rest of `raw/`.
`compare/harness/run.mjs` has a scenario 12 for the dialog (open and close
it ten times); the others are unchanged. 120 Hz is untested.

Found on the way, not this branch's: on both builds the dialog draws at
the display's rate for about 280 ms after each open and each Escape,
though its animation is 100 ms. Something else animates on (a transition, or
Blitz holding an animation). Worth a look of its own.

Also found, also its own job: keys reach the app 21-35 ms after `drive`
posts them, on both builds (the traces of scenarios 5 and 8). Measure each
hop (event posted, winit event, blitz-shell dispatch, the document's
handler) and compare with Tauri.

## SvelteKit as the only router (24 Nov 2026, branch `sveltekit-only`)

Phase 1 of the bigger plan. Sepal's own router is gone, with its modules,
the preset's `router` option and its example; pages in `src/routes` are
always a SvelteKit app built with `sepalKit()`. What went, and the migration
table, are in CHANGELOG.md under Unreleased. The Tracker and the Tauri build in `compare/`
run SvelteKit from the same install, and `examples/router-dom-probe` runs it
under Bits UI.

Measured (session `sk-1`, `compare/results/raw/sk-1`, 1,000 issues, `main`
against this branch against Tauri, interleaved): link clicks are 18-34 ms
slower to their mark, the `start` mark 5 ms later (QuickJS parses a 95 KB
larger bundle), RAM 5 s after load about 2 MB higher (0.5 MB of it the
JavaScript heap). Idle, the clock, the New issue dialog and scrolling are the
same.

Next, each its own job after this branch:

1. ~~**`requestAnimationFrame` at the next frame the host draws**~~: done on
   `raf-frames` (above).
2. **Then a fresh comparison session**, and `compare.md` regenerated from it
   (`make_compare_report.py` reads sessions by name).
3. ~~**Blitz hit testing clipped to `overflow: hidden`.**~~ Done (blitz-dom patch 14, 26 Nov).
    Blitz descends into
   content that overflows an `overflow: hidden` box, so invisible text can
   take clicks. In `Node::hit_inner` (`crates/blitz-dom/src/node/node.rs`), a
   point outside the box on an axis whose overflow is `hidden` or `clip`
   should return `None`, as a `sepal patch`. That patch passes a test of its
   own, but 5 Tracker tests click elements far below the window (y up to
   7,300 in an 800 px window), which only works while hit testing ignores the
   clip: they would have to scroll their target into view first. Until then
   `sepalKit()` gives SvelteKit's route announcer `pointer-events: none`,
   which is the one place it bit (`sepal/adapter` does it now).
4. ~~**Same-origin requests answered from the app folder**~~: done on
   `html-entry` (above); the adapter writes `_app/version.json`.

## Goal

1. **Icons**, in both senses:
   - UI icons inside apps (inline SVG, Lucide, Iconify-style components) render
     correctly, including with Tailwind colours.
   - An app can set its window, taskbar and dock icon.
2. **Release** the project on npm as **`sepal`**, with the
   Rust host shipped as **prebuilt per-platform binaries** so users need no Rust
   toolchain.

## Decisions already made (by Shivam)

- Package name: `sepal`, unscoped (decided with the rename, 24 Nov 2026;
  `sepal`, `create-sepal` and `sepal-secrets` were free on npm). The host
  package stays in the `@ethercorps` scope, which already publishes
  `@ethercorps/sveltekit-og`.
- Host distribution: prebuilt binaries through npm optional dependencies (the
  esbuild pattern). Not `cargo install`.
- Draw target stays Blitz; no native controls; one codebase for all platforms.
- Tailwind is a first-class requirement, and so is performance: no frame loop,
  near-zero idle CPU (this was the complaint about gpuix-svelte).

## Open decisions — ask Shivam, do not guess

- ~~Licence.~~ Decided 22 Nov 2026: MIT. `LICENSE` is in the root and in each
  package. Still to do: a third-party licence file for the binary (Stylo is
  MPL-2.0).
- ~~GitHub repo.~~ Decided 22 Nov 2026, renamed 24 Nov: `etherCorps/sepal`. A local git
  repository exists; the GitHub repo has to be created by Shivam and nothing
  has been pushed.
- Package manager: pnpm (decided 22 Nov 2026).
- **First version and dist-tag.** Suggested: `0.1.0-alpha.0` under the `alpha`
  tag, because the window has not been battle-tested.
- **Scope of "app icon".** Runtime window/dock icon only, or also a `bundle`
  command that produces a `.app` / `.exe` / `.desktop` with the icon baked in?
  This brief treats bundling as a stretch goal (task 3c).

## Order of work

Do these in order. Each ends with something Shivam can check.

### 0. Make the window real (blocker for everything else)

`crates/host/src/window.rs` compiles but has never opened a window: it was
written in a sandbox with no display. Shivam is on macOS.

- Run `pnpm install && pnpm test`, then `pnpm start`.
- Fix whatever breaks. Likely suspects: renderer initialisation
  (`VelloHybridWindowRenderer`), HiDPI scale, the first paint before fonts
  resolve, `Poll` events not arriving after input.
- Then check, by hand, in the counter example:
  - clicking the counter, the timer button and a row all work;
  - the list scrolls with the wheel or trackpad;
  - hover styles on the buttons appear;
  - **idle CPU is ~0%** in Activity Monitor with the timer stopped, and stays
    low with it running (one wake-up per second);
  - resizing the window relayouts.
- Record the results in `README.md` under "What was verified".

If the GPU renderer is the problem, `anyrender_vello_cpu` also has a window
renderer; getting a window up on the CPU first is a fine intermediate step.

### 1. Repo hygiene and rename

**Status (22 Nov 2026):** the rename to the scoped npm name is done (itself
renamed to Sepal on 24 Nov), the
crate is `publish = false`, and the package has `bin` and `files`. The repo
uses pnpm. `git init`, `LICENSE` and the package metadata are done.
`.github/workflows/ci.yml` is written but has never run: it needs the GitHub
repo. Expect to fix the Linux system-library list on its first run.

- `git init`, first commit of the tree as delivered, then work in small commits.
- Rename the npm package to `sepal`. Places that hard-code
  the old name:
  - `packages/renderer/package.json` (`name`)
  - `packages/renderer/src/vite.js` (`customRenderer: 'sepal/renderer'`
    must become the new specifier; this string ends up as an `import` in every
    compiled component)
  - `examples/*/package.json`, `examples/*/src/main.ts`,
    `examples/*/vite.config.ts`
  - `README.md`, `CLAUDE.md`
- The crate (now `sepal`, its binary `calyx`) is `publish = false`.
- Add `LICENSE` once decided, plus `repository`, `license`, `files`,
  `keywords` and `engines` to the package.
- Add a CI workflow that runs `pnpm test` on Linux for every push. It needs no
  display. Cache `~/.cargo` and `crates/host/target`; a cold build is 8+ minutes.

**Check:** `pnpm test` green locally and in CI under the new name.

### 2. UI icons

**Status (22 Nov 2026): done on macOS**, all eight probe rows correct,
`tests/icons.rs` asserts on pixels.
- 2a: cause confirmed, with one correction to the text below: the Tailwind
  colour arrives as `lab(...)`, not `oklch(...)`. Fixed in a vendored copy of
  blitz-dom (`crates/blitz-dom`, see its `PATCH.md`). Icons do follow a
  colour change after mount; no damage flag was needed.
- 2b: `src/net.rs`. Found on the way: upstream blitz-dom panics on a relative
  or malformed URL; the vendored copy no longer does.
- 2c: full SVG element list in `ops.rs`, with a test.
- Open: **upstream PRs to Blitz for the two fixes** (needs Shivam's go-ahead,
  it is an outward action), and trying CSS `url()` and `@font-face`.

`examples/icons` is a ready-made probe and `docs/icons-probe.png` is what it
renders today. Rebuild it with the commands at the top of
`examples/icons/src/App.svelte`.

What the probe shows:

| Row | Case | Today |
|---|---|---|
| 1 | inline `<svg>`, `currentColor`, parent colour is hex | correct |
| 2 | same, parent colour from a Tailwind class | stroke icon invisible, fill icon black |
| 3 | `@lucide/svelte` components, hex colour | correct, including `size` and `strokeWidth` |
| 4 | Lucide, Tailwind colour | invisible |
| 5 | `<img>` with an SVG data URI | nothing rendered |

So the renderer side already works: `svelte:element`, SVG attributes and
third-party Svelte packages all come through. The failures are two specific
gaps.

**2a. `currentColor` with Tailwind colours.** Tailwind v4's palette is
`oklch()`. Blitz renders inline SVG by serialising the `<svg>` subtree and
handing it to `usvg`; while serialising it replaces `currentColor` with the
element's computed colour as a CSS string
(`blitz-dom/src/node/serialize.rs`, `write_outer_html_in_style`, the
`current_color` binding using `clone_color().to_css_string()`). For an oklch
colour that string is `oklch(...)`, which `usvg` cannot parse, so strokes drop
out and fills fall back to black. This cause is inferred from the code and from
rows 1 vs 2; confirm it before fixing (log the serialised SVG).

Preferred fix: convert the computed colour to sRGB before serialising, in a
fork of `blitz-dom` wired in with `[patch.crates-io]`, and open an upstream PR.
Because the host ships as binaries, a git patch does not block the release.
Rejected alternative: downlevelling oklch in the CSS at build time. Lightning
CSS emits the rgb fallback *and* the oklch declaration, and Stylo will pick the
oklch one, so it does not help.

Also test that an icon's colour **updates** when the class or inherited colour
changes after mount. Blitz builds the SVG tree during layout construction; a
colour-only restyle may not rebuild it. If it does not, find the damage flag
that forces reconstruction rather than re-inserting the node from JS.

**2b. Images and data URIs.** `SvelteDocument::new` passes no `net_provider`, so
nothing that needs fetching loads: `<img>`, CSS `url()`, `@font-face` (which
also rules out icon fonts). Add a `NetProvider` that handles:
- `data:` URLs (blitz-shell has `DataUriNetProvider` behind its `data-uri`
  feature; the headless path needs one that does not depend on the shell);
- relative and `file:` URLs resolved against the directory of `app.js`, with
  `base_url` set accordingly, and refusing paths that escape that directory.

Vite library mode inlines imported assets as data URIs (verify for Vite 8), so
`import logo from './logo.svg'` should work once `data:` does.

**2c. SVG namespace.** `createElement(name)` in the renderer API carries no
namespace, so `ops.rs` decides by name from a short hard-coded list
(`SVG_ELEMENTS`). Extend it to the full SVG element set, keeping the names that
collide with HTML (`a`, `title`, `style`, `script`) as HTML, and add a test that
fails loudly when an unknown element appears inside an `<svg>`.

**Check:** a new `crates/host/tests/icons.rs` that renders `examples/icons` with
`screenshot::render_rgba` and asserts on pixels: for each of rows 1–4, a pixel on
the stroke and one in the fill match the expected colour within a tolerance, and
row 5 is not blank. Add one test that changes the colour by clicking and asserts
the icon follows. Commit the updated `docs/icons-probe.png` with all five rows
correct, and add an "Icons" section to the README (Lucide example, colour and
size via Tailwind classes).

### 3. App and window icon

**Status (22 Nov 2026):** 3a and 3b are implemented and tested headless
(`tests/manifest.rs`). Left over:
- Shivam to confirm by eye: Dock icon and window title on macOS.
- Wayland app id from the manifest name, and the Windows taskbar icon. Both are
  platform-gated code that could not be compiled on the Mac; do them when the
  Linux and Windows builds exist (task 4 matrix).
- 3c: the macOS `.app` is done (`--bundle`, `src/bundle.rs`, `tests/bundle.rs`),
  with `--sign` (tested with a real Developer ID) and `--notarize` (written,
  never run: it needs Shivam's notarytool credentials). Not done: a `.dmg`,
  and the Windows and Linux equivalents.

There is currently no place for an app to declare anything about itself: the
host takes two file paths. Icons need one, and so will the window title and
size.

**3a. App manifest.** Extend the Vite preset so that
`sepal({ app: { name, icon, window: { title, width, height } } })` writes
`dist/app.json` and copies the icon next to it. Let the host accept a directory
(`calyx dist/`) and read the manifest; keep the two-path form
working for tests. Use `WindowConfig::with_attributes` in `window.rs` to apply
title and size.

**3b. Runtime icon.** One source PNG (1024×1024), decoded in the host (`png` is
already an optional dependency).
- **Windows and X11:** winit 0.31 has
  `WindowAttributes::with_window_icon(Option<Icon>)` and
  `RgbaIcon::new(rgba, width, height)`. Windows additionally has a taskbar icon
  setter in `winit-win32`.
- **macOS:** winit's window icon does nothing. The Dock icon of an unbundled
  binary has to be set at runtime with `NSApplication.applicationIconImage`
  (via `objc2-app-kit`), after the event loop has created the application.
- **Wayland:** the icon comes from a `.desktop` file matched by app id. Set the
  app id from the manifest name; there is no runtime icon to set.

**3c. Stretch: `bundle`.** A command that wraps the host binary, `app.js`,
`app.css` and the manifest into a `.app` (with a generated `.icns` and
`Info.plist`), and the Windows and Linux equivalents. Do not start this without
checking with Shivam; it is a project of its own.

**Check:** on Shivam's Mac, `pnpm start` shows the example's icon in the Dock and
the manifest's title on the window. A headless test covers manifest parsing and
PNG decoding (including a malformed icon producing a clear error, not a panic).

### 4. Release

**Status (22 Nov 2026):** the package shape works end to end on macOS arm64,
from tarballs: `packages/host-darwin-arm64`, `scripts/build-host-package.js`,
`optionalDependencies` as `workspace:*` (packed as the exact version), and
`pnpm run test:template` installs both tarballs into a scratch project and
renders with no `SEPAL_HOST`. `strip = true` is on (25.3 → 21.2 MB);
the `screenshot` feature is in the shipped binary (+1.5 MB, 22.8 MB total).
Still open: the other three platform packages (add a `package.json` each and
list them in `optionalDependencies`), the CI matrix, `codegen-units`/
`opt-level` measurements, the package README, licence fields, and publishing.

**Package shape**

```
sepal                             renderer, Vite preset, CLI; no binary
@ethercorps/calyx-darwin-arm64    one file: the host binary
@ethercorps/calyx-darwin-x64
@ethercorps/calyx-linux-x64-gnu
@ethercorps/calyx-win32-x64-msvc
```

- Each platform package sets `os` and `cpu` (and `libc` on Linux) so npm
  installs only the matching one. The main package lists all of them under
  `optionalDependencies` at exactly its own version.
- The `bin` (`sepal`: `create`, `run`, `bundle`, `screenshot`) exists in
  `packages/renderer/src/cli.js`, with host lookup in `src/host.js`. What is
  left is the platform packages it looks for. Original brief:
  Add a `bin` (`sepal`) to the main package: a small Node script that
  finds the platform package with `require.resolve`, honours a
  `SEPAL_HOST` override for local builds, prints a useful message when
  no binary matches the platform, and forwards arguments. Minimum commands:
  `sepal run [dist]` and `sepal screenshot <out.png> [dist]`.
  Dev reload already exists in the Vite preset (`SEPAL_HOST` + `vite build
  --watch`, see README); a `dev` command only has to set that variable. It is
  not required for the first release.
- Type declarations: done. `tsc` generates `packages/renderer/types/` from the
  JSDoc on `prepare`. Still to do for the release: add `types` to `files`, and
  check the packed tarball contains them.
- The package needs its own README (install, a 10-line example, the limits).

**Binary**

- The release binary is 36 MB unstripped. Add `strip = true` and
  `codegen-units = 1`, try `opt-level = "s"` against `3`, and measure size and
  the numbers printed by `tests/counter.rs` before choosing.
- Decide whether the shipped binary includes the `screenshot` feature (CPU
  rasteriser). It is valuable for users' CI; check what it costs in size.
- Build Linux on the oldest runner image available to keep the glibc floor low.
  Document the system libraries the Linux binary needs at runtime.
- macOS arm64 binaries must be at least ad-hoc signed to run; the linker
  normally does this. Verify on a clean machine by installing from a packed
  tarball, not from the build tree.

**Pipeline**

- A release workflow triggered by a `v*` tag: build matrix (macOS arm64, macOS
  x64, Linux x64, Windows x64) → upload binaries as artifacts → one job
  assembles the packages, checks all versions match, and publishes the
  platform packages before the main one.
- Publish with provenance. Prefer npm trusted publishing (OIDC) over a
  long-lived token; either way the npm-side setup is Shivam's to do.
- Run `pnpm test` in the matrix on every platform that can run it headless.
  Windows and macOS have never been built: expect fixes.
- Add a dry-run path (`npm publish --dry-run`, or `npm pack` and install the
  tarballs into a scratch project) and use it before any real publish.

**Check:** in an empty directory on a machine with no Rust installed,
`npm create vite` → add `sepal` from the packed tarballs →
`npx sepal run` opens the app. Then, and only with Shivam's explicit
go-ahead, tag and publish the alpha.

**CI (23 Nov 2026).** `.github/workflows/ci.yml` runs on every push:
`pnpm test` on Linux and macOS and the host tests on V8, all passing. What
it took to get there:

- A test that compared with Node's `URL`: Node 22 (CI) and 26 (this Mac)
  disagree in four corners, which the test now skips.
- macOS CI failed two shadcn tests that pass on this Mac. A headless document
  ran scripts on real time and animations on the test's clock; the runner is
  four times slower and the two drifted apart. They are one clock now
  (`JsEngine::set_time`), and `doc.wait()` no longer sleeps.

**Windows: on hold (Shivam, 23 Nov 2026).** The CI job is still there but
only runs when started by hand (`gh workflow run ci.yml -f job=windows`). Where it stands,
from run 45059364101:

- The host builds with MSVC. Passing: type checks, all example builds, the JS
  tests, and the host's `bundle`, `counter`, `icons`, `manifest`, `restyle`,
  `routing` (removed with the built-in router on 24 Nov), `shadcn`,
  `sveltekit` and `updater` tests.
- What was fixed to get there: paths with `\` compared against Vite's and
  SvelteKit's `/` (`sveltekit.js`, `vite.js`, and the built-in router's route
  scanner); `/logo.svg`
  resolving to `D:\logo.svg` (`net.rs` now works on URLs); and QuickJS's
  1 MB stack limit, which is about 220 calls deep with MSVC's frames, too few
  for a Bits UI page. The limit is 4 MB now and the Windows main thread is
  linked with 8 MB (`build.rs`).
- Still failing, three things. `calls_nest_deeply…` in `js.rs`: 887 calls
  deep on Windows against 4159 on macOS, under the test's floor of 2000;
  either the floor is per platform or the limit goes up there.
  `what_may_be_opened` in `tests/desktop.rs`: the path that would be opened
  comes back canonical, which on Windows is `\\?\C:\…`; the test expects
  the path it gave, and whether the shell opens a `\\?\` path is not known.
  And `test:template`: `pnpm pack` fails when started from the test.
- Never tried: opening a window, the release build, the updater installing.
  Windows is not in the release workflow's matrix.

**Release workflow (23 Nov 2026).** `.github/workflows/release.yml`. Run by
hand (Actions -> Release -> Run workflow, or `gh workflow run release.yml`)
it publishes nothing: it builds the host on macOS arm64 and x64 and Linux x64
and arm64, runs `test:template` on each with the binary just built (both
starters created from the packed packages, built, and rendered by the
packaged host), collects the four binaries and the licence file into
`packages/host`, packs the three packages (`sepal`, `create-sepal`,
`@ethercorps/calyx`) and attaches the tarballs to the run
as the `packages` artifact. That has been run once and passed. Pushing a
`v<version>` tag does the same and then publishes those tarballs with
`npm publish --provenance`; that half has never run. It needs an `NPM_TOKEN`
secret in the repository, and the tag has to equal the packages' version. A
prerelease version publishes under its own dist-tag (`0.1.0-alpha.0` as
`alpha`).

**First release: 0.1.0-alpha.0 (23 Nov 2026).** All five packages of the
layout at the time are on npm, under the names they had before the rename
(`CHANGELOG.md`). The tarballs were built by the release workflow run by hand
(run 45102868820, commit `9937a1a`), downloaded, checked, and published by
Shivam from his terminal with `pnpm publish <tarball> --access public --tag
alpha`: the account asks for a second factor, which only an interactive
terminal can answer. The registry's checksums match the tarballs. Being the
first version of each package it is `latest` as well as `alpha`. Checked from
the registry afterwards on macOS arm64: both starters created with the
published create package's `@alpha`, installed, type-checked, built and
rendered by the host that came with them.

No git tag was pushed. A `v*` tag makes the workflow publish, which needs an
`NPM_TOKEN` secret that does not exist, and that half of the workflow has
still never run. For the next release either set the secret up and tag, or
repeat what was done here: bump the three versions, push, `gh workflow run
release.yml`, download the `packages` artifact, publish `@ethercorps/calyx`
first, then `sepal`, then `create-sepal`.

**Sepal: 0.1.0-alpha.0 (24 Nov 2026).** Published that way under the new
names (release run 45367543845, commit `1654633`), and the five old packages
deprecated with "Renamed to sepal: github.com/etherCorps/sepal". Checked from
the registry: `pnpm create sepal@alpha`, installed, built, and rendered by the
calyx that came with it. Two things that cost time: an expired `npm login`
makes publishing fail with `404 Not Found`, not 401 (`npm whoami` tells), and
calyx's 50 MB tarball was not downloadable for about five minutes after its
metadata was.

The registry took about four minutes to show the new packages; a 404 right
after publishing a new name means nothing.

**Releases from 0.1.0-alpha.1 (24 Nov 2026).** The host is split by platform
(see "Package layout"), so a run packs seven packages, and publishing is
`node scripts/publish.js packs`, in CI or by hand:

- Order: the four `@ethercorps/calyx-<platform>` packages, then
  `@ethercorps/calyx`, `sepal`, `create-sepal`. Before each stage it waits
  until the previous stage's tarballs download from the registry, for up to
  20 minutes.
- A package already at the version is skipped (its dist-tags are still set),
  so a run that failed halfway is simply repeated.
- `--dry-run` prints what it would run; the release workflow does that on
  every run started by hand.

**The dist-tag rule.** A stable release is `latest`. A prerelease goes out
under its own tag (`0.1.0-alpha.1` as `alpha`) and, as long as `sepal` has
no stable release, also moves `latest`, on every package: otherwise
`pnpm create sepal` and `pnpm add sepal` keep getting the first alpha. Once
a stable release exists, prereleases leave `latest` alone.
`scripts/publish.js` applies it and says so at the top; `release.yml` repeats
it.

**Automatic releases (from 0.1.0-alpha.2).** CI publishes, nobody else. A
commit on main whose version is not on npm yet is released by
`.github/workflows/release.yml`; every other push stops at its first job.
To release:

```sh
pnpm release prerelease      # or patch, minor, or an exact version
git push origin main
```

**Before a pre-release is cut: the sv pin** (Shivam, 13 Dec 2026). The pin
moves once per Sepal release, not when sv releases: as a job of its own
just before the release, to the newest sv, or stays with the reason
written here. In between, the nightly job runs the add-on on the newest
sv, and a red run there is looked at without moving the pin. The job:

1. Move the pin everywhere it is: `sv` in `create-sepal`'s dependencies
   and sepal's devDependencies, `SV` in `vite/add.js`, and
   `@sveltejs/sv-utils` in both manifests to the one that sv ships
   (`add.test.js` and `sv.test.js` fail while they disagree).
2. The compatibility list again: `SEPAL_ADDONS=<every name in WORKS, and
   devtools, experimental> pnpm run test:template`, then each add-on used
   once for what it is for, as on 12 Dec 2026 ("The CLI on sv", 7).
   Results into `vite/addons.js`, and `TRIED_WITH` to the new pin.
3. `sepal add`'s unwrap and re-wrap on sv's own `experimental`: the case
   in `add.test.js` runs the workspace's sv, which is the pin, so it runs
   on the new one; read what it left in the config, not only that it
   passed. Look also at which add-ons now go through `svelteConfig.edit`
   (12 Dec, 1.9.0 and 1.10.0: `experimental`, `sveltekit-adapter`,
   `drizzle`), for `NOT_YET` and the README.
4. `pnpm test`, its own commit, then `pnpm release`.

`pnpm release` (`scripts/release.js`) sets every package, the host crate and
its Cargo.lock entry to the new version, files CHANGELOG.md's "Unreleased"
section under it with today's date, and commits "Release <version>"; it does
not push. The workflow then checks the CHANGELOG has a section for the
version, runs what ci.yml runs, builds and checks the host on all four
platforms (`calyx --version` must say the version), packs, publishes with
`scripts/publish.js`, tags `v<version>` on that commit, and makes a GitHub
Release from the CHANGELOG section with the tarballs attached (a prerelease
for prerelease versions). Re-running a failed release finishes it: what is
already on npm, tagged or released is skipped. Run by hand, on any branch,
it is a dry run.

Publishing is npm trusted publishing: no token anywhere. Shivam's one-time
setup is a GitHub environment named `npm` in the repository, and each
package trusting release.yml from it:

```sh
for p in sepal create-sepal @ethercorps/calyx \
  @ethercorps/calyx-darwin-arm64 @ethercorps/calyx-darwin-x64 \
  @ethercorps/calyx-linux-x64-gnu @ethercorps/calyx-linux-arm64-gnu; do
  npm trust github "$p" --file release.yml --repo etherCorps/sepal --env npm --allow-publish
done
```

Then, on npmjs.com, each package's trusted publisher needs "Allow npm
dist-tag" turned on. `npm trust` has no flag for it (npm 12.2.3), and without
it npm publishes but refuses to move `latest`: "This trusted publisher cannot
manage dist-tags". 0.1.0-alpha.2's first run stopped there, after one
package.

npm only trusts a package that exists. A brand-new package (a Windows calyx,
`sepal-secrets`) is published once by hand, then given the same `npm trust`
line, before CI can publish it. The publish job updates npm to 11.21 or
newer first: older npm can publish with OIDC but not set dist-tags, and the
dist-tag rule above moves `latest`.

Do not fetch a tarball's URL before it is published: the registry's CDN
caches the 404 for five minutes (`max-age=300`), and installs at that edge
fail until it expires. On 24 Nov a check made a second before `sepal`
0.1.0-alpha.1's tarball existed did exactly that. Add a query string
(`?probe=…`) to anything that probes; `scripts/publish.js` does. And do not
trust a package's listing right after a publish either: during 0.1.0-alpha.2
the CDN edge near the runner served @ethercorps/calyx-darwin-x64's listing
from before its publish for over 15 minutes, while the tarball itself was
there. `scripts/publish.js` asks for each tarball directly, and treats npm's
"cannot publish over the previously published version" as published.

## What only Shivam can do

- Choose the licence, the repo location and the first version.
- Create the GitHub repo and give Claude Code access.
- npm: confirm publish rights on `@ethercorps`, set up trusted publishing or an
  automation token.
- Hands-on checks that need eyes: the window, idle CPU, the Dock icon.
- Say "publish".

## Package layout (decided by Shivam, 22 Nov 2026; renamed 24 Nov 2026)

This replaces the "Package shape" in task 4 below and the single
`packages/renderer` the older notes refer to. With the rename to Sepal the
runtime, the Vite preset and the CLI became one package.

| Package | Directory |
|---|---|
| `sepal`: the runtime; the Vite presets (`sepal/vite`, and `sepal/sveltekit` for apps with routes); the `sepal` command | `packages/sepal` |
| `create-sepal`: the seeds | `packages/create` |
| `@ethercorps/calyx`: calyx, the host; finds this machine's binary | `packages/host` |
| `@ethercorps/calyx-darwin-arm64`, `-darwin-x64`, `-linux-x64-gnu`, `-linux-arm64-gnu`: one binary each | `packages/calyx-<platform>` |

One version for all of them, pinned exactly: sepal -> calyx -> the platform
package. Until 0.1.0-alpha.0 the host package held every platform's binary,
so every install downloaded all four (50 MB). From 0.1.0-alpha.1 each
platform's binary is its own package (the esbuild pattern again), listed by
calyx as optionalDependencies with `os`, `cpu` and, on Linux, `libc`, so
only the matching one installs. `find_host()` looks for it next to calyx and,
if it is missing, names the package this machine needs. Shivam's alternative,
"the way Prisma does it" (download the matching binary on first use), still
needs release hosting.

## Added outside the original brief (22 Nov 2026)

- TypeScript in the package and the examples.
- Dev reload (`vite build --watch`), run from a throwaway bundle on macOS.
- `sepal` CLI and a starter template with `static/`.
- File routing in `src/routes` (`load`, `$app/navigation`, `$app/state`):
  first a router of Sepal's own, replaced on 24 Nov by SvelteKit's (see
  "SvelteKit as the only router").
- Updater (Tauri-style: ed25519 key, `latest.json` feed, JS API). Decided by
  Shivam: own signing key, app-driven through JS, built-in HTTPS client
  (`ureq` + rustls, +2.2 MB). Not done: installing on Windows and Linux,
  download progress, merging feeds across CI machines.
- Async host calls (`__sb_host.call` / `__sb.resolve`), which `fetch` and
  other host APIs can now be built on.
- `sepal.config.ts` for app settings, so `vite.config.ts` stays small
  (Shivam's request).
- Desktop APIs behind a default-deny `permissions` manifest (Shivam's
  decision): `fetch`, files, dialogs, clipboard, open, window. Not done:
  notifications, menus, tray, shortcuts, multiple windows, a settings store.

- A DOM layer for web component libraries (`dom: true`, Shivam's choice
  after the shadcn probe), then layout measurement for it (also his call):
  Switch, Checkbox, Tabs, Accordion, Dialog, Select and Tooltip from
  shadcn-svelte work with mouse and keyboard. A measurement is a forced layout
  (`__sb_host.measure`, the one exception to invariant 2, which Shivam asked
  for so that the Accordion slides open), and the host also reports boxes
  after each layout. See "Measuring the page" in the README.
  Not done:
  - CSS transforms in reported boxes, `getComputedStyle`. (`scroll` events
    and `scrollTop` came later; see "Scrolling" in the README.)
  - The other Bits UI components (Popover, DropdownMenu, Combobox, …) were
    not tried. They use the same pieces as Select and Tooltip.

- Keyboard and text input: Tab, Enter/Space on buttons, typing, `focus()`
  from JavaScript (`FOCUS` op). Two more Blitz patches came with it (a press
  moves the focus; `:focus-visible` matches), see `crates/blitz-dom/PATCH.md`.
- Performance pass (22 Nov 2026). Fixed: a measurement no longer lays out
  when nothing changed (opening a Select went from 153 layouts to 7), ops that
  cannot show do not cause a redraw, Blitz no longer restyles a whole list
  for one attribute change (patch 7) or everything under a parent when a
  child is added (patch 9), and the renderer keeps a glyph atlas
  (`crates/anyrender_vello_hybrid`, vendored for it). Looked at and left:
  - Turns are bound by JavaScript in QuickJS. Nothing to tune on the Rust
    side; opening a Dialog took the same 8 ms in the release build and in
    the dev build (which optimises dependencies).
  - The JavaScript engine: see "V8 spike" below.
  - Memory of a drawn window was seen at about 110 MB and at about 330 MB in
    different runs of the same page. Not understood; it is on the GPU side.
  - `codegen-units` and `opt-level` (step 4 below) were not measured: with the
    time in QuickJS they will mostly change the size.

## V8 spike (22 Nov 2026)

Question: what does a JIT engine cost and buy here? Built as a second engine
behind a cargo feature (`--features engine-v8`, `crates/host/src/js/v8_engine.rs`,
the `v8` crate 152). QuickJS is still the default and nothing ships V8.

All 63 host tests pass on both engines.

| | QuickJS | V8 |
|---|---|---|
| Release binary | 24.0 MB | 62.4 MB |
| Start to first layout, counter / shadcn | 0.18 s / 0.14 s | 0.08 s / 0.11 s |
| Peak memory, headless, counter / shadcn | 63 / 50 MB | 96 / 69 MB |
| Counter: click the button | 1.0 ms | 1.0 ms |
| Counter: select a row among 1000 | 4.8 ms | 1.8 ms |
| Counter: shuffle 1000 rows | 35 ms | 10 ms |
| shadcn: open a Dialog, first time | 8.4 ms | 9.8 ms |
| shadcn: open a Dialog, after a few times | 8.3 ms | 5.5 ms |
| shadcn: open a Select, first time | 19.7 ms | 21.1 ms |
| shadcn: open a Select, after a few times | 17 ms | 12 ms |

Timings are of a whole click, headless, on a loaded machine: read them as
ratios. What they say:

- Work that is mostly JavaScript (long lists) is about 3.5 times faster.
- A component opening is 1.4 to 1.5 times faster once it has been opened a
  few times, because half of that click is layout and styling, which the
  engine does not touch.
- The first time anything runs, V8 is no faster, and slightly slower: it
  compiles each function when it is first called and its JIT only pays off
  on code that has run a few times. A code cache made at build time would
  help the first; not tried.
- With `SEPAL_V8_FLAGS=--jitless` V8 lands between the two.

Not done, and needed before V8 could ship:

- Signing. A hardened-runtime app needs the
  `com.apple.security.cs.allow-jit` entitlement for the JIT; `bundle.rs`
  signs without entitlements today. Or ship it jitless.
- The watchdog thread is woken twice for every call into JavaScript. Cheap,
  but it is a wake-up per event that QuickJS does not have.
- `cargo fetch` now downloads the `v8` crate (large) even for a QuickJS
  build, because optional dependencies are still resolved.
- JavaScriptCore on macOS (no size cost, macOS only) was not tried.

Recommendation given to Shivam: keep QuickJS as the default; offer V8 as a
build option for apps with long lists or heavy computation, where it is worth
38 MB. Not yet decided.

## SvelteKit spike (22 Nov 2026)

Question: can SvelteKit's own client router run in the host? Yes.
`examples/sveltekit` (SvelteKit 3.4, a layout, three routes, one with a
parameter and a `load`) routes by link, by `goto` and by the back button, on
both engines. `crates/host/tests/sveltekit.rs` drives it.

Each expected blocker, and what happened:

| Expected blocker | Outcome |
|---|---|
| SvelteKit's build may not accept `customRenderer` | It does, server pass included |
| Output is HTML plus module chunks | `bundleStrategy: 'single'` gives one module; `to-blitz.mjs` turns it into a script (drops the `export`, replaces `import.meta`) and adds what the HTML's start script did |
| SvelteKit mounts its root without a renderer | One build-time edit to its `client.js` |
| No `URL`, `history`, `location` in QuickJS | Written (`url.js`, and in `dom.js`), plus `TextEncoder`/`TextDecoder`, `sessionStorage`, `pageXOffset` |
| `<svelte:head>` is refused for custom renderers | Still refused: a compile error. Not solved |

Found on the way: SvelteKit listens for link clicks on `<html>`, which the
DOM layer kept outside the event path; and its startup failed without a word
(a rejected promise nobody looks at), so the build now makes it report.

Shivam's decisions (22 Nov 2026): V8 stays an opt-in build feature;
SvelteKit is productised; `<svelte:head>` is rewritten.

Done since: `sepalKit()` in `sepal/sveltekit`
(`packages/sepal/vite/sveltekit.js`). It is a SvelteKit adapter (writes
`dist/app.js`, `app.css`, `app.json` and the static files) plus the two edits
to SvelteKit's client, and it reads `sepal.config.ts` and opens and reloads the
dev window like the other preset. `head.js` rewrites `<svelte:head>` for both
presets. The host resolves `/file` against the app directory.

`create-sepal`'s starter is a SvelteKit app (the only one since 24 Nov);
`pnpm run test:template` creates, checks, builds and renders it.

Still to do for SvelteKit:

- Tested with SvelteKit 3.4.0 only. The two edits (`patch` in
  `sveltekit.js`) target its internal files; try every new SvelteKit release
  before raising the peer range.
- Scroll restoration was not looked at. Focus after a navigation is
  SvelteKit's: it moves to `<body>` only when nothing else has it.
- `$app/environment`'s `browser` is true, `building` false: fine. `$env`
  modules and service workers were not tried. Remote functions and server
  files stop the build until the backend thread lands.

## Known gaps outside this brief

IME, real key presses in a window (only scripted ones were run), state-preserving HMR,
multiple
windows, the scriptc experiment. See "Next steps" in `README.md`. Do not pull
these into the icon or release work unless one turns out to block it.

## Suggested first prompt for Claude Code

> Read CLAUDE.md, README.md and HANDOVER.md. Start with task 0 in HANDOVER.md:
> run `pnpm install && pnpm test`, then `pnpm start`, and get the window working on
> this Mac. Tell me what you see and what you changed before moving on to
> task 1. Ask me the open decisions in HANDOVER.md when you reach them; do not
> publish or push tags without my say-so.
