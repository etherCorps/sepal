# The stem (backend PR B): start-up, idle, RAM and size

Branch `stem` at b741d24 against main at a6f5f6e. Apple M4 Pro, 64 GB,
macOS 27.0.1, 29 Nov 2026, under `caffeinate -di`, Stage Manager off.

The app is the stem's test fixture (`examples/stem`): a small page that
mounts and fetches `/api/hello`, and `_server/index.js`, 164 KB of server
JavaScript (the fixture's handler, `sepal/stem` and the web module). Two
copies of the same build, bundled by the same host, differ only in
`app.json`: `server: true`, and `server: false`, where nothing starts the
stem and `/api/hello` is a 404 from the folder. Each bundle compiles its
modules to bytecode, `_server/` included.

## Start-up

A dist host (`--profile dist --features screenshot`) with temporary
`[probe]` lines (wall time): at `main`, around the stem's engine and
module, when the window stops being occluded, and at each present. The
page adds two marks of its own in an inline module after its entry:
mounted, and the answer to its `fetch('/api/hello')`. 10 launches of each,
alternating, 3 s each, after one launch of each not counted.

ms from exec, median (min-max):

| | server: true | server: false |
|---|---:|---:|
| process started (main) | 6.7 (6.4-6.8) | 6.5 (6.3-6.7) |
| page mounted | 48.9 (47.0-58.9) | 48.0 (46.2-57.2) |
| stem's engine made | 48.0 (46.1-58.2) | - |
| stem ready (its module ran) | 48.8 (46.9-59.0) | - |
| first answer on the page | 137.5 (115.0-147.9) | 135.9 (129.4-167.5) |
| window visible | 138.8 (134.2-153.3) | 140.4 (135.2-164.5) |
| first frame presented | 143.2 (138.6-155.7) | 143.4 (138.4-170.2) |

## Idle and RAM

The same app bundled by the dist host without probes. Each launch waits
for the page's answer, then 5 s, reads the process's `phys_footprint`,
then counts wake-ups (idle and interrupt) and CPU over the next 20 s
(`proc_pid_rusage`). 3 launches of each, alternating, after one of each
not counted. CPU is in ms: `proc_pid_rusage` gives mach ticks (125/3 ns
each here), which this report first read as ns, showing 41.67 times less.

| | server: true | server: false |
|---|---:|---:|
| RAM 5 s after load, MB | 48.0, 47.6, 48.0 | 47.0, 46.8, 46.5 |
| wake-ups in 20 s | 10, 9, 10 | 10, 9, 10 |
| CPU in 20 s, ms | 1.9, 1.8, 2.3 | 2.2, 2.9, 1.6 |

## Host size

`--profile dist --features screenshot`, what `pnpm run build:host` packages:

| | bytes |
|---|---:|
| main (a6f5f6e) | 18,801,168 |
| branch (b741d24), as measured above | 18,933,536 (+132,368) |
| branch after the review fixes | 18,950,080 (+148,912) |

## Notes

- **Start-up does not change.** Every milestone is within a millisecond
  or two, with ranges that overlap. The stem is made on its own thread
  while the page starts: its engine is ready about when the page has
  mounted (~48 ms from exec), and its module, from bytecode, runs in under
  a millisecond after that.
- **The page's first answer arrives before the window is shown** in both
  builds: it waits in the channel for the document's first turn in the
  window (`can_create_surfaces`), as every early host call does. With
  server code it is the stem's answer, without it the folder's 404.
- **Idle is the same: no wake-ups from the stem.** Its thread blocks on its
  channel with no timer pending; the 9-10 wake-ups in 20 s and the ~2 ms of
  CPU are the app's with or without it.
- **RAM: +1.2 MB** (medians 48.0 against 46.8): the second engine, its heap
  with the server bundle loaded, and the thread's stack.
- **Host: +149 KB** for the stem, routing and streaming, the server view
  of the folder, and `async-context.js` compiled in for `node:async_hooks`;
  132 KB as measured, 16.5 KB more with the review fixes.
- A cookie jar was built on this branch and taken out (decision of 29
  Nov); these numbers are without it.
- **Start-up, idle and RAM were measured at b741d24, before the review
  fixes** (Stop interrupting the stem's JavaScript, the 256 KB window on
  streamed bodies, `Origin` on page requests, the check that the entry
  loaded). Of those, only the check runs at start-up: one dynamic import of
  the already loaded entry, on the stem's thread. The idle test counts
  the stem's wake-ups with them in (`the_stem_sleeps_until_something_arrives`).

