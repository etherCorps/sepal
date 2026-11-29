# compare/results/stem.md from raw/stem-1 (git-ignored): start-up, idle and
# RAM of the stem fixture with and without server code. See the notes.
import json, statistics, pathlib
raw = pathlib.Path(__file__).parent / 'raw/stem-1'
def metrics(rows):
    get = lambda label: next((t for t, l in rows if l == label), None)
    visible = get('occluded false')
    frame = next((t for t, l in rows if l == 'present' and visible is not None and t >= visible - 10), None)
    return {'process started (main)': get('main'), 'page mounted': get('MARK mounted'),
            "stem's engine made": get('stem engine'), 'stem ready (its module ran)': get('stem ready'),
            'first answer on the page': get('MARK answered'), 'window visible': visible,
            'first frame presented': frame}
runs = [json.loads(l) for l in open(raw / 'startup.jsonl')]
by = {}
for run in runs:
    for k, v in metrics(run['rows']).items():
        by.setdefault(run['build'], {}).setdefault(k, []).append(v)
def cell(values):
    values = [v for v in values if v is not None]
    return f'{statistics.median(values):.1f} ({min(values):.1f}-{max(values):.1f})' if values else '-'
idle = [json.loads(l) for l in open(raw / 'idle.jsonl')]
# idle.py took proc_pid_rusage's CPU times for ns. On Apple silicon they are
# mach ticks: mach_timebase_info is 125/3 on the M4 Pro these ran on, so the
# recorded figures are 41.67 times too small.
TICK_NS = 125 / 3
for run in idle:
    run['cpu_ms_20s'] *= TICK_NS
def idle_cell(build, key, fmt):
    return ', '.join(fmt.format(r[key]) for r in idle if r['build'] == build)
print('''# The stem (backend PR B): start-up, idle, RAM and size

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
|---|---:|---:|''')
for k in by['on']:
    print(f"| {k} | {cell(by['on'][k])} | {cell(by['off'][k])} |")
print(f'''
## Idle and RAM

The same app bundled by the dist host without probes. Each launch waits
for the page's answer, then 5 s, reads the process's `phys_footprint`,
then counts wake-ups (idle and interrupt) and CPU over the next 20 s
(`proc_pid_rusage`). 3 launches of each, alternating, after one of each
not counted. CPU is in ms: `proc_pid_rusage` gives mach ticks (125/3 ns
each here), which this report first read as ns, showing 41.67 times less.

| | server: true | server: false |
|---|---:|---:|
| RAM 5 s after load, MB | {idle_cell('on', 'ram_mb', '{:.1f}')} | {idle_cell('off', 'ram_mb', '{:.1f}')} |
| wake-ups in 20 s | {idle_cell('on', 'wakeups_20s', '{}')} | {idle_cell('off', 'wakeups_20s', '{}')} |
| CPU in 20 s, ms | {idle_cell('on', 'cpu_ms_20s', '{:.1f}')} | {idle_cell('off', 'cpu_ms_20s', '{:.1f}')} |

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
''')
