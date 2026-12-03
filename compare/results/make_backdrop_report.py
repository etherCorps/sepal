"""Backdrop-filter, step 4 (PR #38): what drawing `backdrop-filter: blur()` costs, and what a
live resize shows.

    python3 compare/results/make_backdrop_report.py <session>... > compare/results/backdrop-filter.md

Builds (compare/builds/make-backdrop.sh): the branch's host with the blur on (bf-on) and off
(bf-off, SEPAL_BACKDROP=0, the same binary), main's (bf-main) and 0.3.0-alpha.1's (bf-alpha1);
bff-* the same with compare/harness/frosted-header.patch. Warm-up and aborted runs are left out.
Each cell is the median of the runs, the range under it. GPU time is the driver's
(`accumulatedGPUTime`, what Activity Monitor shows); memory is the app's footprint after the
scenario and its peak over the run.

Live resize (scenarios 13-15): every frame the window showed while its corner was dragged in
and out, judged against a settled frame of the same size (compare/harness/resize_frames.swift).
"""
import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

RAW = Path(__file__).parent / 'raw'
ORDER = ['bf-main', 'bf-on', 'bf-off', 'bf-alpha1', 'bff-main', 'bff-on', 'bff-off', 'bff-alpha1']
NAMES = {
    1: 'first launch', 8: 'create an issue (types the title in the open dialog)', 9: 'show all, scroll top to bottom',
    12: 'the New issue dialog opened and closed ten times', 13: 'live resize', 14: 'live resize, dialog open',
    15: 'live resize, list scrolled 400 px',
}
KINDS = ['wrong_size', 'stretched', 'blank', 'other']


def runs(sessions):
    """The sessions' runs; a later session's runs of a scenario and build replace an earlier's."""
    by = {}
    for s in sessions:
        mine = defaultdict(list)
        for line in (RAW / s / 'runs.jsonl').read_text().splitlines():
            r = json.loads(line)
            if r.get('status') == 'ok' and not r.get('warmup'):
                mine[(r['scenario'], r['build'])].append(r)
        by.update(mine)
    return [r for rs in by.values() for r in rs]


def cell(values, digits=0):
    values = [v for v in values if v is not None]
    if not values:
        return '-'
    fmt = f'{{:,.{digits}f}}'
    m = statistics.median(values)
    if len(values) == 1:
        return fmt.format(m)
    return f'{fmt.format(m)}<br>({fmt.format(min(values))}-{fmt.format(max(values))})'


def peak_mb(r):
    procs = (r.get('footprint') or {}).get('processes') or []
    return max((p.get('peak') or 0 for p in procs), default=0) / 1e6 or None


ROWS = [
    ('GPU, ms', lambda r: r['gpu_ns'] / 1e6 if r.get('gpu_ns') is not None else None, 0),
    ('CPU, ms', lambda r: r['usage']['cpu_ns'] / 1e6, 0),
    ('frames drawn', lambda r: r.get('trace_redraws'), 0),
    ('of them partial', lambda r: (r.get('trace_damage') or {}).get('partial'), 0),
    ('footprint after, MB', lambda r: r['footprint']['total'] / 1e6 if r.get('footprint', {}).get('total') else None, 1),
    ('of it graphics, MB', lambda r: r['footprint']['gpu'] / 1e6 if r.get('footprint', {}).get('gpu') is not None else None, 1),
    ('peak footprint, MB', peak_mb, 1),
]


def table(rs, scenario):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == scenario:
            by[r['build']].append(r)
    builds = [b for b in ORDER if b in by] + sorted(b for b in by if b not in ORDER)
    if not builds:
        return ''
    out = [f'### Scenario {scenario}: {NAMES.get(scenario, "")}', '', '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |',
           '|---|' + '---|' * len(builds)]
    for label, get, digits in ROWS:
        out.append(f'| {label} | ' + ' | '.join(cell([get(r) for r in by[b]], digits) for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def resize_table(rs, scenario):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == scenario and (r.get('extra') or {}).get('judged'):
            by[r['build']].append(r)
    builds = [b for b in ORDER if b in by] + sorted(b for b in by if b not in ORDER)
    if not builds:
        return ''
    j = lambda r: r['extra']['judged']
    rows = [
        ('frames judged', lambda r: j(r)['complete'] - j(r)['counts'].get('unchecked', 0), 0),
        ('bad frames', lambda r: j(r)['bad'], 0),
        *[(f'  {k}', (lambda k: lambda r: j(r)['counts'].get(k, 0))(k), 0) for k in KINDS],
        ('bad on screen, ms', lambda r: sum(v for k, v in j(r)['on_screen_ms'].items() if k in KINDS), 0),
        ('unchecked (no reference)', lambda r: j(r)['counts'].get('unchecked', 0), 0),
        ('GPU over the drag, ms', lambda r: r['extra']['drag']['gpu_ns'] / 1e6, 0),
        ('CPU over the drag, ms', lambda r: r['extra']['drag']['usage']['cpu_ns'] / 1e6, 0),
        ('footprint after the drag, MB', lambda r: r['extra']['drag']['footprint_after']['total'] / 1e6, 1),
        ('peak footprint, MB', peak_mb, 1),
    ]
    out = [f'### Scenario {scenario}: {NAMES.get(scenario, "")}', '', '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |',
           '|---|' + '---|' * len(builds)]
    for label, get, digits in rows:
        out.append(f'| {label} | ' + ' | '.join(cell([get(r) for r in by[b]], digits) for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def main(sessions, notes=''):
    rs = runs(sessions)
    print('# Backdrop-filter, step 4\n')
    for paragraph in __doc__.split('\n\n')[2:]:
        print(' '.join(paragraph.split()) + '\n')
    print(f'Sessions: {", ".join(sessions)}.\n')
    for n in sorted({r['scenario'] for r in rs}):
        print(resize_table(rs, n) if n in (13, 14, 15) else table(rs, n))
    if notes:
        print(notes)


NOTES = """## Notes

### What the blur costs (scenarios 12, 8 and 9)

- **Blur off is main:** with `SEPAL_BACKDROP=0` the branch's host draws as main's to
  within the runs' spread, in every scenario: the switch turns all of it off.
- **The New issue dialog, opened and closed ten times (12):** GPU 649 -> 932 ms
  (+44%), CPU 2,201 -> 2,584 ms (+17%), frames the same. HANDOVER predicted 950-1,000
  ms. The peak footprint 358 -> 434 MB (+76; predicted about 425); after the dialog
  closes the kept textures are gone, and graphics memory is 11 MB over main's.
- **Typing the title in the open dialog (8):** GPU 53 -> 85 ms, CPU 236 -> 287 ms,
  over 1.4 s that include opening the dialog: typing is painted after the overlay and
  blurs nothing again, so the difference is the first full blur. With the dialog
  open, graphics memory is 88 MB over main's.
- **Scrolling the whole list under the frosted header (9):** GPU 647 -> 1,300 ms
  (2.0x), CPU 3,573 -> 4,514 ms (+26%), the same frames. Every scroll frame draws
  what is under the header again and blurs it (sigma 16, three downscales). Graphics
  memory +33 MB, peak +38 MB.
- **Where the memory goes** (`backdrop::tests::memory_of_a_blur`, a probe drawing a
  2400x1600 window through the window's code, run by hand). At rest a blur holds its
  kept textures and nothing else: 3 s after the last frame, a dialog's process holds
  69 MB of graphics and a header's 43, as their kept textures are 32 and 5.3 MB. While
  frames are drawn, each blur also makes vello_gpu's two intermediate textures for
  its filter layer, at the blurred input's size with padding (2544x1740, 35.4 MB, for
  the dialog; 2088x512, 8.6 MB, for the header), which the next window frame drops
  (vello_gpu shrinks them when a frame needs under a quarter of their area), and the
  Metal driver keeps freed memory 1-3 s before giving it back. That is the harness's
  +88 and +33 MB: kept textures, one blur's intermediates, and what the driver still
  holds. Nothing leaks. Scrolling under a header makes and drops the two textures
  every frame.
- **Scenario 8's footprint is taken with the dialog just closed:** the first frame
  without the overlay comes 107 ms after the issue is created, after its exit
  animation, and lets the kept textures go; the footprint follows 7 ms later, before
  the driver gives the memory back. Scenario 12 waits 400 ms after each Escape, and
  ends 11 MB over main's. During that exit animation something under the overlay
  changes every frame (19 commands, after the new issue is added; not traced
  further), so each of its six frames draws most of the window again under the
  overlay and blurs it.
- **Scrolling under the header draws what is under it twice:** once into the kept
  texture the blur reads, once into the window's frame, where the frosted header
  then covers it. In the probe (`cpu_of_scrolling_under_a_header`) a frame costs
  this thread 7.1 ms against 5.5 with a plain header: drawing it again 1.0 ms, the
  blur 0.34 ms, the window's frame 0.3 ms more. Drawing the frame's commands before
  the header into the window first and copying that region into the kept texture
  would save most of the 1.0 ms of the 1.6 ms extra, so up to about 60% of the +26%
  CPU, less a second render of the rest of the frame and a texture copy. Not done.

### Live resize (scenarios 13-15)

- **The flicker is the window and its content a frame apart.** In a corner drag
  (scenario 13) 25-50% of the frames are not the frame of the window's size, on
  screen 1.1-2.2 s of the 4.1 s drag. Nearly all show the frame of the next size,
  scaled to the window's current size (`stretched`, `ahead`): the app presents the
  frame for the size the window is about to have before the window has it, and the
  window server scales it to fit. Each such frame is about 0.4% too large or small (a
  step of 4 x 3 pt), so text and lines wobble by a pixel or two while the corner moves. A few show the next
  size's frame unscaled (`wrong_size`): shrinking, a white strip 4 x 3 pt wide is left
  at the right and bottom edges (the window's background); growing, the edge is cut.
  A handful show the previous size's frame scaled (`behind`). No frame is blank or
  transparent. The same sizes give the same verdicts in each of the three cycles.
- **Not the blur's, and not new:** main, 0.3.0-alpha.1 and the branch with the blur on
  or off are alike in every scenario; the spread between runs (25-50% in one build) is
  larger than any difference between builds. Each build's third run is its lowest.
- **`other`** frames (4-7% in scenario 13) are closest to a neighbouring size scaled,
  1.5-3% off: most likely frames drawn for sizes the window passed through but never
  settled at, which have no reference.
- **With the dialog open (14), 85% of frames differ**, in every build. On top of the
  same stretched frames, the dialog slides after each change of size: it has
  `top-[14vh]` and `duration-100`, which leaves `transition-property: all`, so each
  change of the window's height starts a 100 ms transition of `top`. The pixels that
  differ are the dialog's box (about x 305-860, y 140-570 pt). The settled references,
  held 300 ms, show it where the transition ends. That is the app's CSS, not the
  flicker; whether Chrome transitions a `vh` length when the viewport changes was not
  checked.
- **With the list scrolled under the frosted header (15)** 17-28% of frames differ,
  the same kinds.
- **The blur's cost during a resize:** a window that changes size changes everything
  under a full-window overlay, so each frame of a live resize blurs in full. Before
  this PR's last change `set_size` also let the kept textures go and each frame made
  them again: with the dialog open 323-336 -> 947 ms of GPU over the drag
  (backdrop-resize-1). The textures are kept now while the layer fits in them:
  344 -> 674 ms (backdrop-resize-2, the table above), the peak still 77 MB over, as
  vello_gpu's intermediates come and go every frame. With the frosted header (15,
  before the change) GPU 248-299 -> 740 ms.
"""

if __name__ == '__main__':
    main(sys.argv[1:] or ['backdrop-perf-1', 'backdrop-perf-f1', 'backdrop-resize-1', 'backdrop-resize-f1', 'backdrop-resize-2'], NOTES)
