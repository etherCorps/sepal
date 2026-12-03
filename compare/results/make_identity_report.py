"""A filter that draws nothing makes no filter layer: Sepal before and after anyrender_vello_hybrid change 13.

    python3 compare/results/make_identity_report.py [session] > compare/results/identity-filters.md

One interleaved session (default identity-1) of scenario 12 (open the New issue dialog, wait
400 ms, Escape, wait 400 ms; ten times), warm-up and aborted runs left out. The same Tracker in
both, as on main; both hosts with the GPU probe (compare/harness/gpu-probe.patch):
  before  main at 73f81dd                       build blitz
  after   blur-sizing with change 13            build blitzb
tw-animate-css's keyframes write `filter: blur(var(--tw-enter-blur, 0))`; with change 13 the
window's renderer draws that layer without its filter. The tables are make_blur_report.py's.
"""
import sys

if len(sys.argv) < 2:
    sys.argv.append('identity-1')
import make_blur_report as b  # noqa: E402

NOTES = '''### Notes

- **GPU time per animation frame** (median, range of the three runs):
  opening 5.00 (4.69-5.34) -> 2.86 (2.85-3.01) ms, Escape 5.03 (4.75-5.40)
  -> 3.03 (2.98-3.15) ms. The ranges do not overlap. Paired run by run, the
  saving is 1.8-2.3 ms on opening and 1.7-2.3 ms on Escape, against a spread
  of 0.2-0.7 ms inside either build: conclusive. It matches the sizing run
  (`blur-sizing.md`), where the keyframes themselves had no filter.
- **Per frame:** command buffers 18.5 -> 12.8, filter passes 3.7 -> 0,
  clears 4.6 -> 2.7; render-to-texture passes the same (6.4).
- **Over the scenario:** GPU 960 (950-971) -> 676 (665-681) ms by the
  driver, 30% less. CPU 2,274 (2,261-2,281) -> 2,243 (2,233-2,246) ms, 1%
  less, the ranges just apart. Frames the same (364, 367).
- **Memory:** the app's peak footprint 395.4 (393.0-395.5) -> 358.6
  (357.7-359.3) MB, 37 MB less: no window-sized filter layer while the
  overlay animates. Graphics memory 80 ms after the scenario 257.2 -> 241.5 MB.
'''

if __name__ == '__main__':
    b.main(__doc__, NOTES)
