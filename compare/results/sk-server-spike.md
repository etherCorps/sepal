# SvelteKit's server on the stem: spike

29 Nov 2026. Branch `sk-server-spike`, from `stem` (PR #18) at 0083453,
local only. SvelteKit 3.4.0, Svelte 5.59.1, Vite 8.3.8; Apple M4 Pro, macOS
27.0.1. Facts for choosing between SvelteKit's own server on the stem and
stem functions of our own; neither is built.

## What ran

`examples/sk-server`, a SvelteKit 3.4 app, with `sepal/adapter` changed
(spike only) to write the server instead of refusing server files:

- `builder.writeServer()` into `_server/kit/`, and
  `builder.generateServerInstance()` into `_server/instance.js`.
  SvelteKit 3 writes the server as an instance (`create_server(manifest)`);
  `new Server(manifest)` still exists, deprecated, and wraps the same thing.
- `_server/index.js`, bundled with `sepal/stem`: `server.init({ env: {}, read })`,
  then `serve((request) => server.respond(request, { getClientAddress }))`.
  `read` streams app files through `fetch`.
- `ssr: { noExternal: true }`, so the server build has no package names
  left (the stem's loader takes paths only). The only `node:` imports left
  are `node:async_hooks` (the host's) and two that are looked up lazily
  (`node:crypto` for SvelteKit's `sha256`, `node:module`).

The fixture:
- `data.remote.ts`: queries (`getCount`, `echo`), `query.batch`, a command
  that refreshes a query, a plain command, and two `query.live`s: one
  ticking each second, one that yields once and waits.
- `+page.server.ts`: a load and a default action.
- `api/ping/+server.ts`: GET and POST.
- `hooks.server.ts`: a `handle` that sets `event.locals.user` and adds a
  response header.

Nothing inside SvelteKit was edited.

| | QuickJS | V8 |
|---|---|---|
| `+page.server` load (`__data.json`), with `locals` from `hooks.server` | yes | yes |
| query | yes | yes |
| `getRequestEvent().locals` in a query | yes | yes |
| `query.batch` | yes, with fix 3 | yes, with 3 |
| command that refreshes a query | yes, with fix 4 | yes, with 4 and 5 |
| `query.live` (streamed; it connects once something reads it) | yes | yes |
| `+server` endpoint, GET and POST, with the `hooks.server` header | yes | yes |
| form action, server side (posted as `use:enhance` posts it) | yes | yes |
| form action from the page (`use:enhance`) | no: fix 6 | no: 6 |
| sveltekit-superforms + valibot: load, valid and invalid action, `superForm()` on the page | yes, with fix 8 | yes, with 8 |
| better-auth (memory adapter) | no: fix 9 | no: 9 |

## What broke, and what each fix costs

Each was fixed on the branch to reach the next one, except 6 and 9. "Ours"
means Sepal's code; none needs an edit inside SvelteKit.

1. **Server components compile to nothing, and remote functions vanish.**
   Svelte, given `experimental.customRenderer` with `generate: 'server'`,
   compiles a component to an empty function, imports and all. A page's
   import of its `.remote.ts` file is how SvelteKit finds the file for the
   server build, so the client build stopped: "Expected to find metadata for
   remote file". Fix, ours: `withSepal()` adds a `dynamicCompileOptions` that
   drops `customRenderer` for the server environment (6 lines; in the
   spike, in the fixture's config). The server bundle then also holds every
   component compiled for SSR and Svelte's server runtime, which never run
   (`ssr = false`).
2. **SvelteKit's modules need the web platform while they load.**
   `internal.js` makes a `TextEncoder` at the top level, and an entry's
   static imports run before its own code, so they ran before `sepal/stem`
   had installed anything: "TextEncoder is not defined". Fix, ours: the
   entry imports the server instance dynamically, after `sepal/stem`
   (1 line, adapter).
3. **No `Origin` on the page's requests.** SvelteKit refuses a remote call
   other than GET whose `Origin` is not its own ("Cross-site remote requests
   are forbidden", 403): `query.batch`, commands, `form()`. Its CSRF check on
   form actions is the same. A browser always sends it; our page's `fetch`
   did not. Fix, ours: the host adds `origin: http://app.localhost` to page
   requests that go to the stem (4 lines, `http.rs`).
4. **No `FormData`, `Blob` or `File` in a SvelteKit app's page: a bug on
   main since #17.** With the `browser` condition (every SvelteKit app, and
   `dom: true`), formdata-node resolves to a file that re-exports the
   browser's classes, so `web.js` installed `undefined`. SvelteKit's client
   stringifies a command's argument with `instanceof File`: "invalid
   'instanceof' right operand". Fix, ours: `sepal()` aliases `formdata-node`
   to its own classes (8 lines, `vite.js`). This one is worth its own PR on
   main, whatever is chosen.
5. **V8 has no `btoa`/`atob`.** QuickJS-ng has them; a bare V8 isolate does
   not, and SvelteKit encodes remote functions' arguments with them, on both
   sides. Fix, ours: `web.js` adds both when missing (20 lines, over
   `base64.js`).
6. **Forms cannot be submitted from the page.** The DOM layer has
   `HTMLFormElement` but no `cloneNode`, `requestSubmit` or `elements`; a
   click on a submit button fires no `submit`; `new FormData(form)` reads
   no fields. SvelteKit's router and `use:enhance` both throw on
   `HTMLFormElement.prototype.cloneNode.call(form)`. Not a stem problem:
   remote `form()` and any form library need the same. Fix, ours, not done:
   form submission in the DOM layer and the host's default action for a
   submit button (estimate 100-150 lines).
7. **A server entry that throws while it loads said nothing.** The
   rejection is reported through `__sb`, which did not exist yet. Fix, ours:
   the stem asks for it (12 lines, `stem.rs`). Tooling, but needed.
8. **sveltekit-superforms:** its main entry re-exports `SuperDebug.svelte`,
   which uses legacy `on:`, and Svelte refuses `on:` with a custom renderer,
   so the client build stops. Importing `superForm` from
   `sveltekit-superforms/client` leaves it out. Its valibot adapter imports
   `@valibot/to-json-schema`, which it does not declare: the app has to add
   it. With those, its server side (`superValidate`, `message`, `fail`) and
   valibot ran unchanged on both engines.
9. **better-auth does not load.** It needs, in order of what it reaches:
   - `node:crypto`'s `randomBytes` and `scrypt`, imported statically by
     `@better-auth/utils/password` under Node's export condition (elsewhere
     it takes `@noble/hashes`' scrypt, in plain JavaScript, which an
     interpreter runs slowly at its parameters, N = 16384, r = 16);
   - Web Crypto: `crypto.getRandomValues`, and `crypto.subtle` for digests,
     HMAC sign and verify, AES-GCM/CBC/KW, `importKey` and `deriveBits`.
     Neither engine has `crypto` at all;
   - cookies for its sessions, which the stem ignores (no jar).
   Its 1 MB chunk also stays JavaScript: compiling it fails on the
   `node:crypto` import. Cost of a fix: `getRandomValues` is one host
   function (`getrandom` is in the tree); `crypto.subtle` natively in the
   host is the bulk (RustCrypto's sha2, hmac, aes-gcm, aes-kw, hkdf, pbkdf2:
   an estimate of 150-300 KB of host), or in JavaScript (~100 KB of noble
   libraries, and interpreter speed); a `node:crypto` subset (`randomBytes`
   over `getRandomValues`, `scrypt` natively, ~30 KB); and the cookie jar
   (built and taken out of PR B, ~300 lines).
10. **Present, not hit:** `structuredClone` is missing on both engines, and
    SvelteKit's `sha256` (CSP hashes) takes `crypto.subtle` or falls back to
    `node:crypto`'s, neither of which exists.

## Numbers

All on the dist profile (`--profile dist --features screenshot`), QuickJS,
the engine the release host has. V8 was run for what works, not timed.

### Server code

| | modules | JavaScript | bytecode |
|---|---:|---:|---:|
| PR B's fixture (a plain handler, `sepal/stem`, the web module) | 1 | 164 KB | compiled when bundled |
| this fixture: SvelteKit's server, the entry, `sepal/stem` | 25 | 580 KB | 382 KB |
| with sveltekit-superforms, valibot and better-auth | 43 | 2,346 KB | 856 KB (better-auth's 1 MB chunk stays JavaScript, fix 9) |

### Start-up

Direct launches of a probe host, 10 alternating, 3 s each: PR B's stem
fixture against this one. Both bundles made by the same host, each with an
inline module in its page that marks the page mounted and the answer to
its first request to the stem (`/api/hello`, `/api/ping`). ms from exec,
median (min-max):

| | PR B fixture (plain handler) | SvelteKit fixture |
|---|---:|---:|
| stem's engine made | 53.9 (46.0-56.9) | 50.5 (46.1-54.2) |
| stem ready (its entry ran) | 54.7 (46.8-57.7) | 52.9 (48.5-56.7) |
| SvelteKit's `init()` done | - | 52.7 (47.8-56.5) |
| page mounted | 54.4 (46.4-58.1) | 53.7 (48.8-57.5) |
| first answer from the stem on the page | 147.1 (132.2-152.1) | 122.1 (112.8-127.7) |
| window visible | 150.4 (133.4-154.9) | 148.1 (139.2-154.4) |
| first frame presented | 154.0 (137.9-157.2) | 151.6 (143.2-158.9) |

- **Loading the stem's code** (engine made to entry run, per launch):
  0.80 ms (0.78-0.94) for the plain handler, 2.42 ms (2.39-2.57) for
  SvelteKit's server, from bytecode; SvelteKit's `init()` is done 1.6-2.2
  ms after the engine. All of it on the stem's thread, while the page
  starts: the window and its first frame are where they were.
- The first answer is not like for like (different pages, different
  requests), and is shown only to say it arrives before the window does.

### RAM 5 s after load, and idle

The dist host without probes; each launch waits for the page's first
answer, then 5 s, reads `phys_footprint`, then counts wake-ups and CPU over
20 s (`proc_pid_rusage`). 3 alternating launches each. The SvelteKit app
was also run with `server: false` in the same build, so that only the stem
differs:

| | RAM, MB | wake-ups in 20 s | CPU in 20 s, ms |
|---|---|---|---|
| SvelteKit fixture, `server: true` | 52.8, 52.4, 53.0 | 11, 12, 11 | 2.0, 2.7, 2.0 |
| SvelteKit fixture, `server: false` | 51.0, 50.8, 51.0 | 11, 11, 11 | 2.8, 2.1, 2.9 |
| PR B fixture, `server: true` | 48.4, 47.6, 47.9 | 11, 12, 10 | 3.1, 2.2, 2.0 |

- **The stem with SvelteKit's server loaded: +1.8 MB** (52.8 against
  51.0). PR B's plain stem was +1.2 MB (`stem.md`). SvelteKit's server
  adds ~0.6 MB to the stem.
- Idle is the same with and without it.

### One call, end to end

`drive` on the dist host, with a document on real time whose turns run as
soon as the host wakes it, as in a window (`SEPAL_DRIVE_CLOCK=real`,
`woken:`; added on the branch). Each call is timed in the page with
`performance.now()`, from the call to its result, 101 calls in a row: the
first, and the median (min-max) of the other 100. Three processes; the
ranges are across them.

| | first call | repeat, median | repeat, min-max |
|---|---:|---:|---:|
| a host call: fetch a file from the app folder, and its text | 1.44-2.11 | 0.20-0.21 | 0.16-0.82 |
| PR B's plain stem handler: GET, and its text | 0.27-0.35 | 0.13-0.13 | 0.11-0.64 |
| SvelteKit `+server` endpoint: GET, and its text | 0.52-0.64 | 0.18-0.20 | 0.16-0.62 |
| SvelteKit query `echo(string)` | 0.95-0.99 | 0.34-0.35 | 0.30-1.06 |
| SvelteKit command `ping(string)` | 0.28-0.32 | 0.23-0.23 | 0.21-0.75 |
| SvelteKit command that refreshes a query | 0.31-0.34 | 0.27-0.27 | 0.25-0.72 |
| the page's first remote call, at mount (`getCount`) | 6.13-6.55 | | |

- **What SvelteKit's request path costs per call:** a query with a small
  argument and result is 0.35 ms, against 0.13 ms for the same trip to a
  plain stem handler: ~0.2 ms, most of it SvelteKit's (route matching,
  the remote function's lookup and validation, devalue and base64 on both
  sides). A command is 0.23 ms; one that refreshes a query, 0.27 ms
  (single flight: one trip). A `+server` endpoint, 0.19 ms.
- **First call against repeat:** the page's first remote call, made as it
  mounts, takes 6.1-6.6 ms: SvelteKit's first request, which loads the
  route's server code. The first call of each remote function after that
  is 0.3-1.0 ms; repeats are 0.2-0.35 ms.
- A host call that reads a file is 0.20-0.21 ms: the plain stem trip is
  quicker, as it reads no file.

### Idle with a `query.live` open, 60 s

`drive` as above, on the fixture built with `VITE_LIVE=1`: the page opens
a live query that yields once and then waits. Sampled from outside: the
process's wake-ups, each thread's CPU (`proc_pidinfo`), and the stem's own
trace of each wake-up and its cause (`SEPAL_TRACE`, added on the branch).
Two runs with the query open, one without:

| | open, run 1 | open, run 2 | not open |
|---|---:|---:|---:|
| stem wake-ups | 2 | 2 | 0 |
| caused by | a timer, twice, 30 s apart | the same | |
| CPU on the stem's thread, ms | 1.37 | 1.22 | 0 |
| process wake-ups | 3 | 3 | 1 |
| process CPU, ms | 1.39 | 1.34 | 0.11 |

- **Where they come from:** SvelteKit's keep-alive. A live query's
  response stream has a 30 s interval (`KEEP_ALIVE_INTERVAL`) that writes
  `: keep-alive`; each tick wakes the stem, runs SvelteKit's interval, and
  hands the chunk to the host, which drops it (PR B) instead of waking
  the page. ~0.6-0.7 ms of the stem's CPU per tick; none on the page's
  thread.
- With nothing open, the stem does not wake at all.

## Method notes

- `proc_pid_rusage` gives CPU time in mach ticks on Apple silicon (125/3
  ns each), not ns. The figures here are converted. `compare/results/stem.md`
  in PR #18 read them as ns: its "CPU in 20 s" row is 41.67 times too low
  (0-4 ms, not 0.0-0.1 ms), the same with and without the stem.
- The headless runs (round trips, idle with a live query) have no window
  and no GPU; start-up and RAM come from windows.
- What runs here and what fails was checked on both engines with the
  debug host; nothing failed on one and not the other, once fix 5 was in.
