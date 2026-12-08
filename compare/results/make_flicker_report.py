"""The live resize fix (wgpu-hal change 4): frames presented inside the window's Core Animation
transaction while its corner is dragged.

    python3 compare/results/make_flicker_report.py <session>... > compare/results/live-resize.md

Builds (compare/builds/make-flicker.sh): the bench Tracker on the host with the fix (rf-fixed;
rff-fixed with compare/harness/frosted-header.patch) against the same Tracker on the host
before it (bf-on, bff-on, from make-backdrop.sh), and in scenario 13 the Tauri build. rf-one
(make-one.sh) is the host that presents once per run-loop turn during a drag and tells the app
a new size before painting it; rf-one-flush the same with the transaction committed after
every frame presented into it, a trial that was not kept. Each
cell is the median of the runs, the range under it; warm-up and aborted runs are left out.
Stage Manager was on in every session.

Live resize (scenarios 13 and 15): every frame the window showed while its corner was dragged
in and out, judged against a settled frame of the same size (compare/harness/resize_frames.swift).
Frames drawn and the time each held the UI thread are the host's trace (`RedrawRequested
took`); frames shown are the complete frames the window server gave the recording.
Scenario 16: five corner drags, the footprint by category 600 ms and 4.6 s after each (the
renderer's idle release is two seconds after the last frame), a window shot a second after
mouse up, after the idle release and after the next frame (the pointer moved over the first
row), compared pixel by pixel (compare/harness/png_differ.swift); then a sixth drag and the
reference resizes scenario 13 ends with. Scenario 17: five drags with the New issue dialog
open, the pointer stopped for a second on the way in with the button down, a window shot
there and a second after mouse up, each against a settled shot of the same size.
"""
import re
import statistics
import sys
from collections import defaultdict

import make_backdrop_report as m

m.ORDER[:] = ['bf-on', 'rf-fixed', 'rf-one', 'rf-one-flush', 'bff-on', 'rff-fixed', 'tauri']
m.NAMES[13] = 'live resize'
m.NAMES[14] = 'live resize with the New issue dialog open'
m.NAMES[16] = 'live resize five times, footprint by category after each, then the reference resizes'
m.NAMES[17] = 'live resize with the New issue dialog open, the pointer stopped for 1 s mid-drag'
m.NAMES[15] = 'live resize, list scrolled 400 px under the frosted header'


def resize_table(rs, scenario):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == scenario and (r.get('extra') or {}).get('judged'):
            by[r['build']].append(r)
    builds = [b for b in m.ORDER if b in by] + sorted(b for b in by if b not in m.ORDER)
    if not builds:
        return ''
    j = lambda r: r['extra']['judged']
    d = lambda r: r['extra']['drag']
    switch = lambda what: lambda r: next((p['ms_from_down'] for p in d(r).get('present') or [] if p['what'].startswith(what)), None)
    rows = [
        ('frames judged', lambda r: j(r)['complete'] - j(r)['counts'].get('unchecked', 0), 0),
        ('bad frames', lambda r: j(r)['bad'], 0),
        *[(f'  {k}', (lambda k: lambda r: j(r)['counts'].get(k, 0))(k), 0) for k in m.KINDS],
        ('bad on screen, ms', lambda r: sum(v for k, v in j(r)['on_screen_ms'].items() if k in m.KINDS), 0),
        ('  of the bad, the title bar too (the whole window scaled)', lambda r: sum((j(r).get('title_bar_differs') or {}).values()) if 'title_bar_differs' in j(r) else None, 0),
        ('unchecked (no reference)', lambda r: j(r)['counts'].get('unchecked', 0), 0),
        ('drag, s', lambda r: d(r)['seconds'], 2),
        ('frames drawn during the drag', lambda r: (d(r).get('redraws') or {}).get('drawn'), 0),
        ('  of them presented (something changed)', lambda r: (d(r).get('redraws') or {}).get('presented'), 0),
        ('  drawn inside the resize', lambda r: ((d(r).get('redraws') or {}).get('from') or {}).get('the resize'), 0),
        ('  drawn from drawRect', lambda r: ((d(r).get('redraws') or {}).get('from') or {}).get('drawRect', 0) if (d(r).get('redraws') or {}).get('from') else None, 0),
        ('  drawn on request', lambda r: ((d(r).get('redraws') or {}).get('from') or {}).get('a request', 0) if (d(r).get('redraws') or {}).get('from') else None, 0),
        ('redraws held for the next turn', lambda r: (d(r).get('redraws') or {}).get('held') if (d(r).get('redraws') or {}).get('from') else None, 0),
        ('frames shown during the drag', lambda r: d(r).get('shown'), 0),
        ('a frame held the UI thread, median ms', lambda r: (d(r).get('redraws') or {}).get('median_ms'), 1),
        ('  90th percentile, ms', lambda r: (d(r).get('redraws') or {}).get('p90_ms'), 1),
        ('  longest, ms', lambda r: (d(r).get('redraws') or {}).get('max_ms'), 1),
        ('  longest until the references were taken, ms', lambda r: (d(r).get('redraws') or {}).get('slowest_ms'), 1),
        (f'frames of {STALL_MS} ms or more, from mouse down', lambda r: len((d(r).get('redraws') or {})['stalls']) if 'stalls' in (d(r).get('redraws') or {}) else None, 0),
        ('CPU over the drag, ms', lambda r: d(r)['usage']['cpu_ns'] / 1e6, 0),
        ('GPU over the drag, ms', lambda r: d(r)['gpu_ns'] / 1e6, 0),
        ('in the transaction from, ms after mouse down', switch('inside'), 0),
        ('on its own again at, ms after mouse down', switch('on its own (live resize over)'), 0),
        ('  or at the idle release, ms after mouse down', switch('on its own (idle release)'), 0),
        ('mouse up at, ms after mouse down', lambda r: d(r).get('up_ms'), 0),
        ('footprint 600 ms after the drag, MB', lambda r: d(r)['footprint_after']['total'] / 1e6, 1),
        ('  of it graphics, MB', lambda r: d(r)['footprint_after'].get('gpu', 0) / 1e6, 1),
        ('footprint at the end, MB', lambda r: r['footprint']['total'] / 1e6, 1),
        ('  of it graphics, MB', lambda r: r['footprint'].get('gpu', 0) / 1e6, 1),
        ('peak footprint, MB', m.peak_mb, 1),
    ]
    out = [f'### Scenario {scenario}: {m.NAMES.get(scenario, "")}', '', '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |',
           '|---|' + '---|' * len(builds)]
    for label, get, digits in rows:
        out.append(f'| {label} | ' + ' | '.join(m.cell([get(r) for r in by[b]], digits) for b in builds) + ' |')
    return '\n'.join(out) + '\n'


STALL_MS = 100
GPU = re.compile(r'\(graphics\)|^IOSurface$|^IOAccelerator')


def read_mb(read):
    """One footprint read: (outside graphics, graphics, {category: MB}), over the app's processes."""
    cats = defaultdict(float)
    total = 0
    for p in read['processes']:
        total += p['footprint'] / 1e6
        for c in p['categories']:
            cats[c['name']] += (c['dirty'] + c['swapped']) / 1e6
    gpu = sum(v for k, v in cats.items() if GPU.search(k))
    return total - gpu, gpu, cats


def drags_table(rs):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == 16 and (r.get('extra') or {}).get('drags'):
            by[r['build']].append(r['extra'])
    builds = [b for b in m.ORDER if b in by] + sorted(b for b in by if b not in m.ORDER)
    if not builds:
        return ''
    head = '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |'
    rule = '|---|' + '---|' * len(builds)
    reads = [('before the first', lambda x: x['before'])]
    for i in range(5):
        reads.append((f'drag {i + 1}, 600 ms after', (lambda i: lambda x: x['drags'][i]['after'])(i)))
        reads.append((f'drag {i + 1}, 4.6 s after', (lambda i: lambda x: x['drags'][i]['idle'])(i)))
    if any(x.get('refs') for b in builds for x in by[b]):
        reads.append(('drag 6, 600 ms after', lambda x: (x.get('refs') or {}).get('after')))
        reads.append(('  800 ms after its reference resizes', lambda x: (x.get('refs') or {}).get('end')))
        reads.append(('  4.6 s after them', lambda x: (x.get('refs') or {}).get('idle')))
    out = [f'### Scenario 16: {m.NAMES[16]}', '',
           'The footprint outside graphics and, after the slash, graphics, MB.', '', head, rule]
    for label, get in reads:
        cells = []
        for b in builds:
            vals = [read_mb(get(x)) for x in by[b] if get(x)]
            cells.append(f'{m.cell([v[0] for v in vals], 1)} / {m.cell([v[1] for v in vals], 1)}')
        out.append(f'| {label} | ' + ' | '.join(cells) + ' |')
    # The window's surfaces alone (IOSurface): one is 15.6 MB at 2400x1600.
    out += ['', 'Window surfaces (IOSurface), MB:', '', head, rule]
    for label, get in reads:
        out.append(f'| {label} | ' + ' | '.join(m.cell([read_mb(get(x))[2].get('IOSurface', 0) for x in by[b] if get(x)], 1) for b in builds) + ' |')
    out += ['', head, rule]
    drags = lambda b: [d for x in by[b] for d in x['drags']]
    shot = lambda d, k: 100 * d['shots'][k]['differ'] if 'differ' in ((d.get('shots') or {}).get(k) or {}) else None
    # `[trace] present:` lines, as ms after mouse up.
    line = lambda d, what: next((p['ms_from_down'] - d['up_ms'] for p in d['present'] if what in p['what']), None)
    for label, get, digits in [
        ('frames drawn per drag', lambda d: d['redraws']['drawn'], 0),
        ('longest frame, ms', lambda d: d['redraws']['slowest_ms'], 1),
        (f'frames of {STALL_MS} ms or more', lambda d: len(d['redraws']['stalls']), 0),
        ('presenting on its own again when the drag ends, drags', 'live resize over', 0),
        ('  ms after mouse up', lambda d: line(d, 'live resize over'), 0),
        ('the third drawable let go at the idle release, drags', 'third let go', 0),
        ('  ms after mouse up', lambda d: line(d, 'third let go'), 0),
        ('window shot before it, ms after mouse up', lambda d: (d.get('shots') or {}).get('held_ms'), 0),
        ('  pixels differing after the release, %', lambda d: shot(d, 'released'), 3),
        ('  pixels differing at all, of the window\'s', lambda d: ((d.get('shots') or {}).get('released') or {}).get('any'), 0),
        ('the drag\'s last frame on screen (the bottom row\'s hover)', 'last', 0),
        ('  and after the next frame (a hover), %', lambda d: shot(d, 'next'), 3),
        ('  pixels differing at all', lambda d: ((d.get('shots') or {}).get('next') or {}).get('any'), 0),
    ]:
        if get == 'last':
            # The hover of the row under the pointer, drawn as the drag's last frame, is in the
            # shot before the release when the next frame (the pointer elsewhere) takes it away:
            # the pixels that differ then reach the window's bottom row.
            def last(d):
                n = ((d.get('shots') or {}).get('next') or {})
                return bool(n.get('box')) and n['box'][1] + n['box'][3] == n['h']
            out.append(f'| {label} | ' + ' | '.join(f'{sum(last(d) for d in drags(b))} of {len(drags(b))}' for b in builds) + ' |')
        elif isinstance(get, str):
            out.append(f'| {label} | ' + ' | '.join(f'{sum(line(d, get) is not None for d in drags(b))} of {len(drags(b))}' for b in builds) + ' |')
        else:
            out.append(f'| {label} | ' + ' | '.join(m.cell([get(d) for d in drags(b)], digits) for b in builds) + ' |')
    # Where it went: outside graphics, before the first drag -> 4.6 s after the last.
    out += ['', 'Outside graphics, before the first drag -> 4.6 s after the fifth, by category (MB, '
            'median of the runs; the categories that moved most):', '', head, rule]
    deltas = {b: defaultdict(list) for b in builds}
    for b in builds:
        for x in by[b]:
            c0, c1 = read_mb(x['before'])[2], read_mb(x['drags'][-1]['idle'])[2]
            for k in set(c0) | set(c1):
                if not GPU.search(k):
                    deltas[b][k].append(c1.get(k, 0) - c0.get(k, 0))
    moved = sorted({k for b in builds for k in deltas[b]}, key=lambda k: -max(abs(statistics.median(deltas[b][k])) for b in builds if deltas[b][k]))
    for k in moved[:8]:
        out.append(f'| {k} | ' + ' | '.join(f'{statistics.median(deltas[b][k]):+.1f}' if deltas[b][k] else '-' for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def paused_table(rs):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] in (17, 24) and (r.get('extra') or {}).get('paused'):
            by[r['build']] += r['extra']['paused']
    builds = [b for b in m.ORDER if b in by] + sorted(b for b in by if b not in m.ORDER)
    if not builds:
        return ''
    # A window that shows its size's settled frame differs from it in no pixel by more than 40/255.
    off = lambda d, k: 'differ' not in d[k] or d[k]['differ'] > 0
    count = lambda b, test: f'{sum(test(d) for d in by[b])} of {len(by[b])}'
    out = [f'### Scenarios 17 and 24: {m.NAMES[17]}', '', '| | ' + ' | '.join(builds) + ' |', '|---|' + '---|' * len(builds)]
    for label, test in [
        ('still for 1 s, button down: the window is not its size\'s settled frame', lambda d: off(d, 'still')),
        ('1 s after mouse up: the window is not the settled frame', lambda d: off(d, 'end')),
    ]:
        out.append(f'| {label} | ' + ' | '.join(count(b, test) for b in builds) + ' |')
    for label, k in [('pixels differing while still, % (worst)', 'still'), ('pixels differing after mouse up, % (worst)', 'end')]:
        out.append(f'| {label} | ' + ' | '.join(f"{max(100 * d[k].get('differ', 1) for d in by[b]):.2f}" for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def main(sessions, notes=''):
    rs = m.runs(sessions)
    print('# Live resize, presented with the window\n')
    for paragraph in __doc__.split('\n\n')[2:]:
        print(' '.join(paragraph.split()) + '\n')
    print(f'Sessions: {", ".join(sessions)}.\n')
    for n in sorted({r['scenario'] for r in rs}):
        print(resize_table(rs, n) if n in (13, 14, 15) else drags_table(rs) if n == 16 else paused_table(rs) if n == 17 or (n == 24 and 17 not in {r['scenario'] for r in rs}) else '' if n == 24 else m.table(rs, n))
    if notes:
        print(notes)


NOTES = """## Notes

- **The change** (wgpu-hal change 4): while the user drags a window's corner, frames are
  presented inside the Core Animation transaction that carries the window's new size
  (`presentsWithTransaction`), with one more drawable for the drag. Before it, the frame for
  a size reached the screen before the window had that size, and was scaled to the old one.
- **Bad frames:** in a corner drag (13) 101 (95-106) -> 12 (3-13) of 338 in the first
  session (`resize-flicker-1`), 8 (5-14) in the second (`resize-flicker-tauri`, whose fixed
  runs are the ones in the table); on screen 1.4 s -> 0.1-0.2 s of the 4.1 s drag; with the
  list scrolled under the frosted header (15) 108 -> 10. No fixed run has a stretched,
  wrong-size or blank frame.
- **What is left** (`other`, 3-14 a run): every one of them, 27 of 27 in the second session,
  has the title bar changed too, which AppKit draws, not the app's layer: the whole window
  was scaled for a frame (16% of the title bar's pixels differ, 4-6% of the window's). A
  fourth run of scenario 13 with its raw frames kept (`--keep-frames`, 5 of 337) showed the
  same: no size comes within 1.3%, and the app's frames just before took 5-6 ms (median of
  the drag 6.3). The window server's doing, as far as the recording shows.
- **Tauri does it too:** in the same drag (13) 6-9 of its frames a run have the title bar
  changed, as many as Sepal's 5-14. Its other ~275 bad frames are WKWebView's: another
  size's page, unscaled (`wrong_size`, 122-173), or one matching no size (`other`), 3.9 s of
  the 4.1 s on screen. It draws no frames of its own to count; CPU over the drag 3,485 ms
  (Sepal 2,738), GPU 180 (238).
- **With a dialog open (14), no stall:** no frame of 100 ms or more, the longest 20-31 ms
  (current 25-28). After every new size the app moves the dialog, so a size takes two
  frames in both builds: the whole window at the new size, then the part the app changed.
  The current build has no drawable free for the second until the display takes the first
  (it holds the UI thread 10-11 ms, the fixed build's 5.4), which paces it to one frame a
  refresh: 283-293 presented, in as many of the drag's 309 refreshes (75 Hz). With the
  third drawable the fixed build does not wait: 413 (409-431) drawn, of which 17-26 changed
  nothing and presented nothing and 388-405 were presented, in 290-295 refreshes. About a
  hundred frames a drag were replaced by the next one before the display showed them; the
  window shows 296 either way. (Counted from when each frame ended in the trace, not from
  the drawables themselves.) The time goes into more sizes, 178-190 heard of during the drag
  against 145-154, and costs CPU 3,330 against 2,728 ms and GPU 900 against 698. One frame
  a size would end it: lay out and tell the app before painting, not after. Not built.
  Without a dialog (13) the second frame changes nothing and presents nothing in either
  build (about 280 of 570). Its bad frames (279 against 281) are not judged here.
- **The drag is not slower:** frames drawn 568 against 568, frames shown 295 against 296,
  a frame holds the UI thread 4.6 ms (median) against 4.6 and 10.7 (90th percentile)
  against 11.2; the longest 31 ms against 23, as presenting waits for the frame's command
  buffer to be scheduled. CPU over the drag 2,663 against 2,657 ms, GPU 230 against 241.
  Scenario 15 the same.
- **The end of a drag:** presented that way, the drag's last frame did not always reach the
  screen. In scenario 16 it is the hover of the row under the pointer, which the app draws
  once the window is back at its size: on screen in 7 of 15 drags (session
  `resize-flicker-16b`; the build before the fix 14 of 15, and did not draw it in the
  15th), the window keeping the frame before it until the next one, seconds later. So when
  AppKit says the drag ended, the host draws one frame in full, which finds the resize over
  and is presented on its own, 10 ms (7-19) after mouse up: on screen in 10 of 10 drags, and
  with the dialog open (17) the window is its settled frame a second after mouse up in 10
  of 10 (two runs each: the third of that session stopped on a window shot that failed),
  and in 15 of 15 and 75 of 75 with one frame per size, below.
- **Why, and one frame per size** (`rf-one`; `compare/harness/present_probe.swift`): of two
  drawables presented into one Core Animation transaction the screen shows the first (0 of
  40 last frames shown; on their own 30 of 30), and AppKit asks for a redraw from `drawRect`
  after every step of a drag, inside the transaction of the frame just presented (about 290
  a drag; in the probe 0 of 50 such frames shown). That redraw was the app's answer to the
  new size. The host now presents at most one frame per run-loop turn during a drag, a
  later redraw waiting for the next turn, and tells the app a new size before painting it,
  not after. A resize's own frame is never held: the first try held 46-72 a drag (two
  steps of a drag in one turn) and the window stretched, 21-61 bad frames (session
  `one-frame-13`, not in the tables). As measured: scenario 13 bad frames 10 (4-10) against
  9 (7-14) in the same session (`one-frame-13b`) and 5 (2-5) in the next, whose runs are the
  ones in the table, CPU and GPU the same; with the dialog open (14) 280 frames
  drawn and 274 presented for the 294 shown (413 drawn before), 215-228 sizes a drag
  (178-190), a frame holding the UI thread 11.0 ms (median) against 8.4, 17.0 (90th
  percentile) against 13.2, the longest 28-32 against 20-31, as the app's turn now runs
  before the paint, CPU 3,553 against 3,330 ms; the last frame of a drag on screen in 15 of
  15 (16); no frame of 100 ms or more.
- **Left, in the middle of a drag:** with the dialog open and the pointer still for a
  second (17, 24), the window was not its size's settled frame in 3 of 75 stops (1 of 10
  before one frame per size, 0 of 10 before the fix): a few of the dialog's fields 2 px
  off, 0.06-0.49% of the window's pixels, until the pointer moved again. The dialog
  animates for some 70 ms after a size, and the frame missing is its last, presented 5 ms
  after the one before it in the next turn of the loop, with no wait between.
- **A flush did end it, and was not kept** (`rf-one-flush`): with the transaction committed
  after every frame presented into it (`CATransaction.flush()`), 0 of 60 stops against 2 of
  60 in the same session, but scenario 13's bad frames were 6 (3-15) against 5 (2-5), higher
  in each of the three pairs. The rule set for it beforehand was no higher.
- **Memory:** the third drawable is 15.6 MB of window surfaces during a drag and until the
  idle release, two seconds after the last frame (46.9 MB against 31.3). A lower drawable
  count frees nothing: Core Animation keeps every drawable it made until the drawable size
  changes, so the idle release sets the size one pixel taller and back after such a drag.
  That drops them all, and the window then holds one surface, 15.6 MB against the 31.3 of
  the build before the fix (graphics 33.7 against 47.6-49.3 MB), in 25 of 25 drags over two
  sessions; no pixel of the window changes across it (0 of 2400x1664, 25 of 25). The first
  sessions' 6-13 MB outside graphics at the end of scenario 13 did not come back: after a
  drag and the same reference resizes, with the footprint by category, 104.7 against 101.7
  MB here and 106.4 against 106.1 in `resize-flicker-16b`, the spread of the runs.
- **What grows with every drag** is in both builds and not this change's: Malloc Small, +12
  MB with the first drag and +2-6 with each after it.
- **The setting goes back off** with the frame the host draws when the drag ends, 10 ms
  after mouse up; on at the first frame of the drag (138-157 ms after mouse down; the drag
  holds 100 ms before it moves). Scenario 12 printed no such line: it is never on outside a
  resize. Outside a drag nothing changes (scenario 12, one run each: GPU 734 -> 722 ms, CPU
  2,648 -> 2,639 ms, frames 372 -> 370).
- **Which build:** for bf-on, rf-fixed, bff-on and rff-fixed, scenarios 12, 14 and 15 were
  measured before the idle release let go of the third drawable and before the frame at
  the end of a drag; both act after the drag. rf-fixed in 13 is the build of PR #39, rf-one
  in 13, 14, 16 and 17 the one after it.
- **The first attempt had no third drawable** (session `resize-flicker-stall`, not in the
  tables): a frame presented that way keeps its drawable until the transaction commits,
  and the app's own redraw (it hears the new layout and changes the page) came first. With
  one drawable on screen and the other waiting, `nextDrawable` blocked the UI thread for a
  second, twice per drag and once after it: 1-2 bad frames a run, but 88-206 frames drawn
  instead of 577.
"""

if __name__ == '__main__':
    main(sys.argv[1:] or ['resize-flicker-1', 'resize-flicker-f1', 'resize-flicker-12', 'resize-flicker-14', 'resize-flicker-tauri', 'resize-flicker-16c', 'one-frame-13b', 'one-frame-1b', 'one-frame-flush-13', 'one-frame-flush-24'], NOTES)
