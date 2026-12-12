# `position: sticky` in a window (blitz-dom change 17)

11 Dec 2026. The Tracker's bench build (1,000 issues), window 1200 x 832 on a
75 Hz 5K display, Stage Manager on. Bundles from `compare/builds/make-sticky.sh`
on the `sticky` branch's dist host:

| column | what |
|---|---|
| `st-sticky` | the frosted header as the list's first child, `sticky top-0 z-10 backdrop-blur` (`compare/harness/sticky-header.patch`) |
| `st-sticky-off` | the same bundle with `SEPAL_BACKDROP=0`: no blur |
| `st-overlay` | the header as an overlay on top of the list, as before (`frosted-header.patch`) |
| `st-sticky-z0` | `st-sticky` without `z-10` |

Raw results (git-ignored): `compare/results/raw/sticky-21`, `sticky-25`,
`sticky-25z`, `sticky-9`, and after blitz-dom changes 18 and 19 `sticky-25b`
and `sticky-21b`.

## The blur: scenario 21, 2 runs each

The list scrolled 400 px, the pointer on the title bar, a shot of the window.

- `st-sticky` against `st-sticky-off`: 260,632 pixels differ, all in the
  header's band (y 64-246 of 1,664 px, x 480-2,400: the list's width), by
  62/255 at most, and one pixel elsewhere by 1/255. The rows under the stuck
  header are blurred.
- `st-sticky` against `st-overlay`: no pixel differs. (The scrollbar has faded
  by the time of the shot.)
- Each build's two runs: no pixel differs.

## The scrollbar thumb over the header: scenario 25

The list scrolled 400 px, the pointer put on the thumb 65 px down the list (in
the thumb and in the 92 px header; the thumb takes a press only while it shows,
and the pointer resting on it keeps it shown), pressed, held, dragged 100 px
down. The header logs `pointerdown` and `click` on stdout. Then one click on
the header itself, away from the thumb, as a control.

| | runs | the list scrolled (the app's page changes after the press) | the header heard | the thumb |
|---|---|---|---|---|
| `st-sticky` (`z-10`) | 5 | 0 in every run | `pointerdown` in 5, `click` in none | under the header: only its part below it shows |
| `st-sticky-z0` | 2 | 20 in each | `pointerdown` in 2, `click` in none | over the header, and dragged |

The control click reached the header (`pointerdown` and `click`) in all 7.

**With `z-10` it fails, for a reason that is not sticky's.** A box with a
`z-index` other than 0 is lifted out of a scroll box that is not a stacking
context into the enclosing one (blitz-dom `layout/paint_tree.rs`), which paints
it after the scroll box and the scroll box's scrollbar (blitz-paint
`render.rs`: the scrollbar after the box's own children, the lifted box in an
ancestor's positive-z pass) and hit-tests it before them. So the thumb is
drawn under the header and the press goes to the header. Any z-indexed box in
a scroll box does the same, sticky or not, and so did the overlay header,
which lies over the list from outside it. Chromium draws a scroll box's overlay
scrollbar above such boxes and gives it the press.

**Without a `z-index` the thumb is drawn over the header and drags the list**;
the header stays stuck, the rows still blur under it, and nothing in the rows
paints over it. The header still hears `pointerdown`: Blitz sends it to the
box under the pointer before the drag starts (blitz-dom
`events/driver.rs`, handlers before `handle_pointerdown`), for every thumb.
In Chromium the event goes to the scroll box, so a child does not hear it.
No `click` reaches the header either way.

**Since, 12 Dec:** a scroll box is a stacking context (blitz-dom change 18),
so the `z-10` header is painted and hit-tested inside the list, under its
thumb, and over a shown thumb the pointer is over the list (change 19), so
the header hears no `pointerdown`. Run again on the rebased branch (after
#40), host and bundles rebuilt (session `sticky-25b`):

| | runs | the list scrolled | the header heard | the thumb |
|---|---|---|---|---|
| `st-sticky` (`z-10`) | 5 | 19, 22, 20, 20, 20 page changes; the list's pixels differ before and after in all 5 | nothing | over the header, and dragged |

The control click reached the header (`pointerdown` and `click`) in all 5.
`raw/sticky-25b/thumb-crops.png`: the thumb's edge of the window, `z-10`
held mid-drag before the change, then after it before the press and held.

Scenario 21 again (session `sticky-21b`, 2 runs each): every build's shot is
the 11 Dec one pixel for pixel, so the results above stand.

## Scenario 9: show all, then scroll top to bottom

3 runs after a warm-up each, interleaved. "Frame" is the trace's
`RedrawRequested`, the UI thread's time for one frame.

| | `st-sticky` | `st-overlay` |
|---|---|---|
| CPU, ms | 4,470 / 4,536 / 4,489 | 4,519 / 4,503 / 4,495 |
| GPU, ms | 1,321 / 1,342 / 1,315 | 1,315 / 1,324 / 1,334 |
| frames drawn | 898 / 895 / 895 | 883 / 886 / 897 |
| frame, median ms | 4.0 / 4.4 / 4.1 | 5.1 / 4.7 / 4.4 |
| frame, 90th percentile ms | 10.2 / 10.2 / 9.6 | 10.3 / 9.8 / 9.9 |
| longest frame, ms | 15.4 / 16.2 / 16.9 | 15.9 / 17.8 / 15.1 |
| footprint at the end, MB | 346 / 353 / 357 | 357 / 344 / 359 |
| Show all, press to frame, ms | 24.2 / 28.6 / 24.1 | 21.1 / 29.4 / 28.9 |

The same within the runs' spread: the sticky offset, rewritten on every
scroll, costs nothing measurable here.
