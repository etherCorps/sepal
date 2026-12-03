"""The New issue dialog after its animation: Sepal before and after blitz-dom change 16, at 1,000 issues.

    python3 compare/results/make_dialog_report.py [session] > compare/results/dialog-draws.md

One interleaved session (default dialog-1) of scenario 12 (open the New issue dialog, wait 400 ms,
Escape, wait 400 ms; ten times), warm-up and aborted runs left out:
  before  Sepal at main after #35, with the GPU probe   build blitz
  after   Sepal on dialog-draws, with the GPU probe     build blitzb
Both hosts carry a probe in wgpu-hal (compare/harness/gpu-probe.patch, applied for the build only) that prints each command buffer's
GPU start and end on the host clock, with its label (`[probe-gpu] start end label`, under
SEPAL_GPU_PROBE=1), so GPU time can be split by phase. Frames and repainted regions come from the
host's trace (SEPAL_TRACE=1: `[trace] damage: Full | Rect(...) | None`, one line per frame drawn).
GPU time from the probe is busy time: the union of the command buffers' spans, as they overlap
(their sum counts the overlaps again, about 7 times over here). It agrees with the driver's
total for the run (accumulatedGPUTime) to within 15%.
Each cell is the median of the runs, with the range under it.
"""
import json
import re
import statistics as st
import sys
from pathlib import Path

RESULTS = Path(__file__).parent
SESSION = sys.argv[1] if len(sys.argv) > 1 else 'dialog-1'  # make_blur_report.py imports this module
COLS = [('before', 'blitz'), ('after', 'blitzb')]
# The window: 1200 x 800 CSS px on a 2x display, in the device pixels the damage is given in.
WINDOW_PX = 2400 * 1600

RUNS = [json.loads(line) for line in (RESULTS / 'raw' / SESSION / 'runs.jsonl').open()]


def runs(build):
    return [r for r in RUNS if r['status'] == 'ok' and not r.get('warmup') and r['build'] == build and r['scenario'] == 12]


def cell(vals, d):
    vals = [v for v in vals if v is not None]
    if not vals:
        return 'n/a'
    f = lambda v: f'{v:,.{d}f}'
    lo, hi = min(vals), max(vals)
    return f'{f(st.median(vals))}<br><sub>{f(lo)}–{f(hi)}</sub>' if len(vals) > 1 and lo != hi else f(st.median(vals))


def table(rows, cols=COLS):
    print('| | ' + ' | '.join(c for c, _ in cols) + ' |')
    print('|---|' + '---:|' * len(cols))
    for label, fn, d in rows:
        print(f'| {label} | ' + ' | '.join(cell([fn(r) for r in runs(b)], d) for _, b in cols) + ' |')
    print(f'\n<sub>Runs: ' + ', '.join(f'{c}: {len(runs(b))}' for c, b in cols) + '.</sub>\n')


_parsed = {}

FRAME = re.compile(r'\[trace\] damage: (Full|None|Rect\(Rect \{ x0: ([\d.]+), y0: ([\d.]+), x1: ([\d.]+), y1: ([\d.]+) \}\))')
GPU = re.compile(r'\[probe-gpu\] ([\d.]+) ([\d.]+) ?(.*)$')


def parsed(r):
    """The run's frames `(t, kind, area)`, command buffers `(start, end, label)` and input anchors, in ns."""
    if r['key'] in _parsed:
        return _parsed[r['key']]
    frames, gpu, lines = [], [], []
    for line in (RESULTS / r['log']).open(errors='replace'):
        parts = line.rstrip('\n').split(' ', 2)
        if len(parts) != 3 or not parts[0].replace('.', '', 1).isdigit():
            continue
        t, s = float(parts[0]), parts[2]
        lines.append((t, s))
        m = FRAME.search(s)
        if m:
            if m.group(1) == 'Full':
                frames.append((t, 'full', WINDOW_PX))
            elif m.group(1) == 'None':
                frames.append((t, 'none', 0))
            else:
                x0, y0, x1, y1 = map(float, m.groups()[1:])
                frames.append((t, 'rect', (x1 - x0) * (y1 - y0)))
            continue
        m = GPU.search(s)
        if m:
            start, end = float(m.group(1)) * 1e9, float(m.group(2)) * 1e9
            if start > 0 and end >= start:
                gpu.append((start, end, m.group(3).strip()))
    # Where the app handled each input: the button acts on the release of the
    # click, Escape on the key going down. Keys reach the app 20-35 ms after
    # `drive` posts them, so the input's own `t` is not the start.
    def handled(after, kind):
        return next((t for t, s in lines if t >= after and f'] +' in s and f' {kind} took' in s), None)
    anchors = []
    for i in r['inputs']:
        if i['what'] == 'click nav-new':
            anchors.append(('open', handled(i['up'], 'PointerButton')))
        elif i['what'] == 'key escape':
            anchors.append(('escape', handled(i['down'], 'KeyboardInput')))
    _parsed[r['key']] = (frames, gpu, [a for a in anchors if a[1] is not None])
    return _parsed[r['key']]


# Each cycle cut into pieces that do not overlap, in ms from the input, so they add up. `None`:
# until the next input (Escape comes 350-400 ms after the click that opens, the next open
# 490-520 ms after Escape).
# What happens in each, from the headless probe at 75 Hz (HANDOVER, "The dialog that kept drawing"):
SEGMENTS = [
    ('open', 0, 107, 'open, 0–107 ms: the enter animation (100 ms), the button\'s hover fade'),
    ('open', 107, 150, 'open, 107–150 ms: the button\'s hover fade, overlay up (before: and the spurious transitions)'),
    ('open', 150, 215, 'open, 150–215 ms: before, the spurious transitions alone; after, nothing'),
    ('open', 215, None, 'open, 215 ms to Escape: nothing should draw'),
    ('escape', 0, 110, 'Escape, 0–110 ms: the exit animation, the focus ring fading in'),
    ('escape', 110, 270, 'Escape, 110–270 ms: the focus ring, then the hover colour fading in'),
    ('escape', 270, None, 'Escape, 270 ms to the next open: the end of the hover fade, then nothing'),
]
# The phases asked for; they overlap, so they do not add up.
PHASES = [
    ('open', 107, 207, 'open, 107–207 ms: the old spurious window'),
    ('open', 0, 150, 'open, 0–150 ms: the button\'s fades on open'),
    ('escape', 0, 270, 'Escape, 0–270 ms: the fades after Escape'),
]


def busy(gpu, a, b):
    """GPU ms in [a, b): the union of the command buffers' spans, cut to the window."""
    total, cur = 0.0, None
    for s, e in sorted((max(s, a), min(e, b)) for s, e, _ in gpu if e > a and s < b):
        if cur and s <= cur[1]:
            cur[1] = max(cur[1], e)
            continue
        if cur:
            total += cur[1] - cur[0]
        cur = [s, e]
    return (total + (cur[1] - cur[0] if cur else 0)) / 1e6


def cycles(r, kind, lo, hi):
    """Each cycle's window [a, b) in ns, cut at the next input: the next cycle's."""
    _, _, anchors = parsed(r)
    times = [t for _, t in anchors] + [r['measured']['to']]
    out = []
    for i, (k, s) in enumerate(anchors):
        if k == kind:
            out.append((s + lo * 1e6, min(s + (hi or 1e9) * 1e6, times[i + 1])))
    return out


def window(r, kind, lo, hi):
    """Per cycle: frames presented, frames with nothing to present, GPU ms, repainted share of the window."""
    frames, gpu, _ = parsed(r)
    spans = cycles(r, kind, lo, hi)
    if not spans:
        return None
    out = []
    for a, b in spans:
        fs = [f for f in frames if a <= f[0] < b]
        shown = [f for f in fs if f[1] != 'none']
        g = busy(gpu, a, b)
        area = sum(f[2] for f in shown) / len(shown) / WINDOW_PX if shown else 0
        out.append((len(shown), len(fs) - len(shown), g, area))
    n = len(out)
    return tuple(sum(o[i] for o in out) / n for i in range(4))


def by(kind, lo, hi, i, scale=1):
    def get(r):
        w = window(r, kind, lo, hi)
        return None if w is None else w[i] * scale
    return get


def gpu_total_probe(r):
    _, gpu, _ = parsed(r)
    return busy(gpu, r['measured']['from'], r['measured']['to'])


def presented(r):
    d = r.get('trace_damage')
    return d['full'] + d['partial'] if d else None


def fps_after(what, ms=200):
    def get(r):
        frames, _, anchors = parsed(r)
        starts = [t for k, t in anchors if k == what]
        shown = [t for t, k, _ in frames if k != 'none']
        if not starts:
            return None
        return st.mean(sum(1 for t in shown if s <= t < s + ms * 1e6) for s in starts) / (ms / 1e3)
    return get


def labels(kind, lo, hi):
    """Per label, over a build's runs: command buffers, and their share of the busy time in ms
    (while k buffers run at once, each is given 1/k of it), in a window; and frames presented."""
    def for_build(b):
        per = {}
        shown_total = 0
        for r in runs(b):
            frames, gpu, _ = parsed(r)
            for a, z in cycles(r, kind, lo, hi):
                shown_total += sum(1 for t, kk, _ in frames if a <= t < z and kk != 'none')
                inside = [(max(s, a), min(e, z), l) for s, e, l in gpu if e > a and s < z]
                for _, _, l in inside:
                    n, ms = per.get(l, (0, 0.0))
                    per[l] = (n + 1, ms)
                edges = sorted({t for s, e, _ in inside for t in (s, e)})
                for t0, t1 in zip(edges, edges[1:]):
                    on = [l for s, e, l in inside if s <= t0 and e >= t1]
                    for l in on:
                        n, ms = per[l]
                        per[l] = (n, ms + (t1 - t0) / len(on) / 1e6)
        return per, shown_total
    return for_build


cpu = lambda r: r['usage']['cpu_ns'] / 1e6
gpu_driver = lambda r: r['gpu_ns'] / 1e6

def label_tables(segments):
    """Per segment: command buffers by label per frame presented, and their share of the busy time."""
    for kind, lo, hi, title in segments:
        print(f'**{title}**\n')
        print('| label | ' + ' | '.join(f'{c}: buffers | {c}: µs' for c, _ in COLS) + ' |')
        print('|---|' + '---:|---:|' * len(COLS))
        data = {b: labels(kind, lo, hi)(b) for _, b in COLS}
        names = sorted({l for per, _ in data.values() for l in per}, key=lambda l: -max(data[b][0].get(l, (0, 0))[1] for _, b in COLS))
        for name in names:
            cells = []
            for _, b in COLS:
                per, shown = data[b]
                n, ms = per.get(name, (0, 0.0))
                cells.append(f'{n / shown:.2f}' if shown else 'n/a')
                cells.append(f'{ms / shown * 1000:.0f}' if shown else 'n/a')
            print(f'| {name or "(no label)"} | ' + ' | '.join(cells) + ' |')
        cells = []
        for _, b in COLS:
            per, shown = data[b]
            cells.append(f'{sum(n for n, _ in per.values()) / shown:.2f}' if shown else 'n/a')
            cells.append(f'{sum(ms for _, ms in per.values()) / shown * 1000:.0f}' if shown else 'n/a')
        print('| all | ' + ' | '.join(cells) + ' |')
        print()


NOTES = '''### Notes

- **The spurious transitions are gone.** From 107 to 207 ms after opening, the
  build before drew 7.7 frames a cycle with 44 ms of GPU time, all full
  repaints; after, 4.3 frames and 3.8 ms, repainting 3% of the window. From
  150 ms to Escape it draws 0.9 frames (0.6 ms of GPU), the last of the
  button's hover fade; before, 5.1 frames and 29 ms. Over the span: frames
  408 -> 367 (10% fewer), GPU 1,330 -> 951 ms by the driver (28% less), CPU
  2,585 -> 2,227 ms (14% less).
- **The button's fade with the overlay up** repaints a strip of 512 x 80
  device px, 1.1% of the window (its box, grown to 256 x 4 px tiles). The
  3.5% median for 107-150 ms is the odd cycle whose first frame there is
  still the enter animation's last, a full repaint. Before the fix, those
  frames were full repaints because the overlay's own transitions (opacity,
  and `filter: blur(0)` on it and on the content) changed a layer that covers
  the window: real changes, not the damage code widening a small one.
- **Where the rest of the GPU time goes.** After the fix a cycle costs about
  96 ms of GPU, and 85 ms of it (88%) is the 16-17 frames of the enter and
  exit animations, at 5.1-5.2 ms each, against 0.3-1 ms for a frame that
  repaints a strip. Those frames are full repaints by right: the overlay's
  opacity changes over the whole window in each. Each submits 18-19 command
  buffers: 6.3-6.6 render-to-texture passes, 4.5-4.7 clears, 3.6-3.7 filter
  passes, and wgpu's signal, pending writes and present. The filter passes
  come from tw-animate-css: its `enter` and `exit` keyframes write
  `filter: blur(var(--tw-enter-blur, 0))`, so the overlay and the content are
  filter layers for as long as they animate, though a 0 px blur changes
  nothing. How many of the layer and clear passes go with them was not
  measured. After the animations (Escape, 110-270 ms) a frame is 5.4 command
  buffers and 0.54 ms, with no filter pass.
- **One full repaint per close is the damage code's.** About 30 ms after
  the dialog is removed, Bits UI's scroll lock takes `overflow: hidden` off
  `<body>` (on a timer), and blitz-paint drops the body's clip layer. Nothing
  draws differently: the frame has 785 -> 783 commands, a `PushClipLayer` and
  its `PopLayer` gone, the other 4 + 4 being the button. `visible_bounds` in
  `crates/anyrender_vello_hybrid/src/damage.rs` gives a layer's push and pop
  the layer's whole clip as their bounds ("A layer's own commands cover its
  clip"), so the pair is damage over all of `<body>`, the window, which is
  over `MAX_SHARE` (half the window): a full repaint, 1.7 ms of GPU against
  0.3 ms for the button's strip. The same happens when the lock is set on
  open, where the animation repaints everything anyway. It is why
  Escape 110-270 ms averages 12.6% of the window, not about 1%. Left as it
  is here; it is the next job.
- **The probe agrees with the driver** once overlapping command buffers are
  counted once: 1,317-1,532 ms against 1,324-1,333 ms before, 908-1,060
  against 937-962 after. Summed, their spans came to 6-7 times the driver's.
- **Frames a second after opening** fall from 76 to 64 because the 200 ms
  holds 100 ms of nothing to draw now. **Small and not explained:** the after
  build draws 8.6 frames in the first 107 ms after opening, against 8.1.
'''


def main():
    print(__doc__.split('\n\n')[0].strip('"'), '\n')
    print(f'Session `{SESSION}`, interleaved, 1 warm-up and 3 runs per build. M4 Pro, 5K display at 75 Hz.\n')

    print('### The whole span (scenario 12)\n')
    table([
        ('frames per second, 200 ms after opening', fps_after('open'), 0),
        ('frames per second, 200 ms after Escape', fps_after('escape'), 0),
        ('frames presented', presented, 0),
        ('redraws asked for', lambda r: r.get('trace_redraws'), 0),
        ('CPU time, ms', cpu, 0),
        ('GPU time, ms (driver)', gpu_driver, 1),
        ('GPU time, ms (probe: command buffers)', gpu_total_probe, 1),
        ('span, s', lambda r: r['measured']['seconds'], 2),
    ])

    print('### By piece of each cycle (they add up)\n')
    print('Per open-close cycle: the mean of the ten in a run, then the median of the runs.\n')
    for kind, lo, hi, title in SEGMENTS:
        print(f'**{title}**\n')
        table([
            ('frames presented', by(kind, lo, hi, 0), 1),
            ('frames with nothing to present', by(kind, lo, hi, 1), 1),
            ('GPU time, ms', by(kind, lo, hi, 2), 2),
            ('share of the window repainted, per frame presented, %', by(kind, lo, hi, 3, 100), 1),
        ])

    print('### The phases asked about (they overlap)\n')
    for kind, lo, hi, title in PHASES:
        print(f'**{title}**\n')
        table([
            ('frames presented', by(kind, lo, hi, 0), 1),
            ('GPU time, ms', by(kind, lo, hi, 2), 2),
            ('share of the window repainted, per frame presented, %', by(kind, lo, hi, 3, 100), 1),
        ])

    print('### Where a frame\'s GPU time goes\n')
    print('Command buffers by label, per frame presented: how many, and their share of the busy time in µs.\n')
    label_tables([SEGMENTS[0], SEGMENTS[1], SEGMENTS[4], SEGMENTS[5]])

    print(NOTES)


if __name__ == '__main__':
    main()
