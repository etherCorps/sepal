"""What the blur(0) filter layers cost in the New issue dialog's animations: a sizing run, no fix.

    python3 compare/results/make_blur_report.py [session] > compare/results/blur-sizing.md

One interleaved session (default blur-1) of scenario 12 (open the New issue dialog, wait 400 ms,
Escape, wait 400 ms; ten times), warm-up and aborted runs left out. One host for both, main at
73f81dd (blitz-dom change 16) with the GPU probe (compare/harness/gpu-probe.patch):
  before  the Tracker as on main                                       build blitz
  after   tw-animate-css's enter and exit without their filter line   build blitzb
          (compare/harness/no-blur-keyframes.patch)
tw-animate-css's keyframes write `filter: blur(var(--tw-enter-blur, 0))`, so the dialog's overlay
and content are drawn as filter layers while they animate, though a 0 px blur changes nothing.
Frames, damage and GPU busy time are read as in make_dialog_report.py. Memory is the footprint
the harness takes right after the scenario. Each cell is the median of the runs, with the range
under it.
"""
import sys

if len(sys.argv) < 2:
    sys.argv.append('blur-1')
import make_dialog_report as d  # noqa: E402  (make_identity_report.py imports this module)

FILTER = 'Apply Filter Pass'
ANIMATION = [d.SEGMENTS[0], d.SEGMENTS[4]]


def per_frame(kind, lo, hi, what):
    """Over a run's cycles, per frame presented: GPU ms ('gpu'), command buffers ('buffers'),
    or command buffers with one label."""
    def get(r):
        frames, gpu, _ = d.parsed(r)
        shown, total = 0, 0.0
        for a, b in d.cycles(r, kind, lo, hi):
            shown += sum(1 for t, k, _ in frames if a <= t < b and k != 'none')
            if what == 'gpu':
                total += d.busy(gpu, a, b)
            else:
                total += sum(1 for s, e, l in gpu if e > a and s < b and (what == 'buffers' or l == what))
        return total / shown if shown else None
    return get


def mb(key, field):
    return lambda r: r[key][field] / 1e6 if r.get(key) else None


def peak(r):
    procs = (r.get('footprint') or {}).get('processes') or []
    return max((p.get('peak') or 0 for p in procs), default=0) / 1e6 or None


NOTES = '''### Notes

- **GPU time per animation frame** (median of the three runs, range in
  brackets): opening 5.60 (4.69-5.69) -> 3.58 (2.92-3.74) ms, Escape 5.37
  (4.45-5.59) -> 3.54 (2.92-3.56) ms. The saving, 2.0 and 1.8 ms, is larger
  than the spread inside either build (0.6-1.1 ms), and the ranges do not
  overlap: conclusive. Paired by run (interleaved, r1 with r1), it is 1.8-2.1
  ms on opening and 1.5-2.0 ms on Escape. Each build's third run is its lowest
  in both phases: the GPU ran faster for both then, which is most of the spread.
- **Command buffers per frame:** 18.3 -> 13.0. What goes is 3.6 filter passes
  and 1.8 clears; the render-to-texture passes stay at 6.4. In busy time the
  filter passes were 1.0 ms of a frame, the clears that go with them 0.6 ms,
  and the filters' data uploads (pending writes) 0.2-0.25 ms.
- **The cost of a filter pass**, with its clears and uploads: 2.02 ms over
  3.58 passes on opening, 0.56 ms each, and 1.83 ms over 3.57 on Escape, 0.51
  ms. These are `blur(0)` passes, two per layer (horizontal and vertical) at
  full size, and the overlay's cover the window.
- **Over the scenario:** GPU 949 (939-955) -> 687 (663-691) ms by the driver,
  28% less. Frames (365 -> 367) and CPU (2,233 -> 2,194 ms) are the same within
  their spread.
- **Memory:** the app's peak footprint falls 35.5 MB, 395.1 (395.1-396.6) ->
  359.6 (357.9-360.8) MB. While the dialog animates, the overlay is a
  window-sized filter layer, which holds its input and a second region to blur
  into: two RGBA8 regions of 2400 x 1600 px (15.4 MB each), with padding.
  80 ms after the scenario, 15.7 MB more of graphics memory is still held
  (257.2 -> 241.5 MB), about one such region.
- A fix would drop an identity filter (`blur(0)`) before it makes a layer, in
  `anyrender_vello_hybrid`'s `convert_filter` or in blitz-paint. Not done here:
  this is a sizing run.
'''


def main(doc=__doc__, notes=None):
    """The report, under `doc`'s first paragraph and over `notes` (this session's by default)."""
    print(doc.split('\n\n')[0].strip('"'), '\n')
    print(f'Session `{d.SESSION}`, interleaved, 1 warm-up and 3 runs per build. M4 Pro, 5K display at 75 Hz.\n')

    print('### The whole span (scenario 12)\n')
    d.table([
        ('frames presented', d.presented, 0),
        ('CPU time, ms', d.cpu, 0),
        ('GPU time, ms (driver)', d.gpu_driver, 1),
        ('GPU time, ms (probe: busy)', d.gpu_total_probe, 1),
        ('footprint after the scenario, MB', mb('footprint', 'total'), 1),
        ('of it graphics, MB', mb('footprint', 'gpu'), 1),
        ('peak footprint of a process, MB', peak, 1),
    ])

    print('### The animations\' frames\n')
    print('Per frame presented, over the ten cycles of a run.\n')
    for kind, lo, hi, title in ANIMATION:
        print(f'**{title}**\n')
        d.table([
            ('frames presented, per cycle', d.by(kind, lo, hi, 0), 1),
            ('GPU time per frame, ms', per_frame(kind, lo, hi, 'gpu'), 2),
            ('command buffers per frame', per_frame(kind, lo, hi, 'buffers'), 2),
            ('filter passes per frame', per_frame(kind, lo, hi, FILTER), 2),
            ('render-to-texture passes per frame', per_frame(kind, lo, hi, 'Render to Texture Pass'), 2),
            ('clears per frame', per_frame(kind, lo, hi, 'Clear Rects'), 2),
            ('share of the window repainted, per frame, %', d.by(kind, lo, hi, 3, 100), 1),
        ])

    print('### Where an animation frame\'s GPU time goes\n')
    print('Command buffers by label, per frame presented: how many, and their share of the busy time in µs.\n')
    d.label_tables(ANIMATION)

    print(NOTES if notes is None else notes)


if __name__ == '__main__':
    main()
