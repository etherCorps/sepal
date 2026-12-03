The New issue dialog after its animation: Sepal before and after blitz-dom change 16, at 1,000 issues. 

Session `dialog-1`, interleaved, 1 warm-up and 3 runs per build. M4 Pro, 5K display at 75 Hz.

### The whole span (scenario 12)

| | before | after |
|---|---:|---:|
| frames per second, 200 ms after opening | 76<br><sub>75–77</sub> | 64<br><sub>63–66</sub> |
| frames per second, 200 ms after Escape | 78<br><sub>78–78</sub> | 77<br><sub>77–78</sub> |
| frames presented | 408<br><sub>403–408</sub> | 367<br><sub>366–368</sub> |
| redraws asked for | 421<br><sub>415–421</sub> | 380<br><sub>378–383</sub> |
| CPU time, ms | 2,585<br><sub>2,576–2,657</sub> | 2,227<br><sub>2,096–2,263</sub> |
| GPU time, ms (driver) | 1,329.6<br><sub>1,323.9–1,333.2</sub> | 951.3<br><sub>937.0–962.1</sub> |
| GPU time, ms (probe: command buffers) | 1,517.4<br><sub>1,316.6–1,531.7</sub> | 970.7<br><sub>908.1–1,060.3</sub> |
| span, s | 8.74<br><sub>8.72–8.74</sub> | 8.74<br><sub>8.72–8.75</sub> |

<sub>Runs: before: 3, after: 3.</sub>

### By piece of each cycle (they add up)

Per open-close cycle: the mean of the ten in a run, then the median of the runs.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| | before | after |
|---|---:|---:|
| frames presented | 8.1<br><sub>8.0–8.4</sub> | 8.6<br><sub>8.4–8.7</sub> |
| frames with nothing to present | 0.0 | 0.0 |
| GPU time, ms | 46.45<br><sub>40.30–47.59</sub> | 43.26<br><sub>40.12–47.82</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 100.0<br><sub>98.9–100.0</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**open, 107–150 ms: the button's hover fade, overlay up (before: and the spurious transitions)**

| | before | after |
|---|---:|---:|
| frames presented | 3.2<br><sub>3.1–3.4</sub> | 3.3<br><sub>3.2–3.6</sub> |
| frames with nothing to present | 0.0 | 0.0 |
| GPU time, ms | 18.98<br><sub>17.18–21.20</sub> | 3.26<br><sub>2.46–3.86</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 3.5<br><sub>1.0–8.5</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**open, 150–215 ms: before, the spurious transitions alone; after, nothing**

| | before | after |
|---|---:|---:|
| frames presented | 4.9<br><sub>4.8–5.0</sub> | 0.9<br><sub>0.7–1.2</sub> |
| frames with nothing to present | 0.0 | 0.2<br><sub>0.1–0.3</sub> |
| GPU time, ms | 27.30<br><sub>25.17–28.39</sub> | 0.55<br><sub>0.51–0.61</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 0.7<br><sub>0.6–0.9</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**open, 215 ms to Escape: nothing should draw**

| | before | after |
|---|---:|---:|
| frames presented | 0.2<br><sub>0.1–0.2</sub> | 0.0 |
| frames with nothing to present | 0.0 | 0.0 |
| GPU time, ms | 1.64<br><sub>0.80–1.68</sub> | 0.00 |
| share of the window repainted, per frame presented, % | 20.0<br><sub>10.0–20.0</sub> | 0.0 |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| | before | after |
|---|---:|---:|
| frames presented | 8.1 | 8.0<br><sub>7.8–8.3</sub> |
| frames with nothing to present | 0.0 | 0.0 |
| GPU time, ms | 46.93<br><sub>39.64–47.31</sub> | 41.63<br><sub>39.44–45.32</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 100.0 |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 110–270 ms: the focus ring, then the hover colour fading in**

| | before | after |
|---|---:|---:|
| frames presented | 12.7<br><sub>12.6–12.7</sub> | 12.6<br><sub>12.2–12.8</sub> |
| frames with nothing to present | 0.0<br><sub>0.0–0.2</sub> | 0.0<br><sub>0.0–0.1</sub> |
| GPU time, ms | 7.24<br><sub>6.36–7.49</sub> | 6.62<br><sub>6.56–7.05</sub> |
| share of the window repainted, per frame presented, % | 12.7<br><sub>12.5–13.3</sub> | 12.6<br><sub>9.9–13.9</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 270 ms to the next open: the end of the hover fade, then nothing**

| | before | after |
|---|---:|---:|
| frames presented | 2.5<br><sub>2.0–2.8</sub> | 2.3<br><sub>2.2–2.7</sub> |
| frames with nothing to present | 1.1<br><sub>1.0–1.2</sub> | 1.0 |
| GPU time, ms | 1.19<br><sub>0.96–1.34</sub> | 1.07<br><sub>1.00–1.09</sub> |
| share of the window repainted, per frame presented, % | 1.0<br><sub>0.9–1.0</sub> | 0.9<br><sub>0.9–1.0</sub> |

<sub>Runs: before: 3, after: 3.</sub>

### The phases asked about (they overlap)

**open, 107–207 ms: the old spurious window**

| | before | after |
|---|---:|---:|
| frames presented | 7.7<br><sub>7.6–7.7</sub> | 4.3<br><sub>4.2–4.4</sub> |
| GPU time, ms | 44.09<br><sub>39.33–45.72</sub> | 3.82<br><sub>3.07–4.37</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 3.0<br><sub>1.0–7.5</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**open, 0–150 ms: the button's fades on open**

| | before | after |
|---|---:|---:|
| frames presented | 11.5<br><sub>11.2–11.5</sub> | 11.9<br><sub>11.9–12.0</sub> |
| GPU time, ms | 65.43<br><sub>57.48–68.79</sub> | 46.52<br><sub>42.59–51.68</sub> |
| share of the window repainted, per frame presented, % | 100.0 | 72.8<br><sub>71.8–74.3</sub> |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 0–270 ms: the fades after Escape**

| | before | after |
|---|---:|---:|
| frames presented | 20.8<br><sub>20.7–20.8</sub> | 20.6<br><sub>20.5–20.6</sub> |
| GPU time, ms | 54.42<br><sub>46.00–54.54</sub> | 48.25<br><sub>46.00–52.38</sub> |
| share of the window repainted, per frame presented, % | 46.8<br><sub>46.6–47.1</sub> | 46.6<br><sub>46.4–46.6</sub> |

<sub>Runs: before: 3, after: 3.</sub>

### Where a frame's GPU time goes

Command buffers by label, per frame presented: how many, and their share of the busy time in µs.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.66 | 1840 | 6.31 | 1703 |
| Clear Rects | 4.71 | 1410 | 4.47 | 1340 |
| Apply Filter Pass | 3.77 | 1075 | 3.56 | 996 |
| (wgpu internal) PendingWrites | 0.98 | 636 | 0.93 | 557 |
| (wgpu internal) Signal | 1.84 | 481 | 1.82 | 469 |
| (wgpu internal) Transit | 0.12 | 41 | 0.14 | 40 |
| (wgpu internal) Present | 0.89 | 0 | 0.90 | 0 |
| all | 18.98 | 5483 | 18.14 | 5105 |

**open, 107–150 ms: the button's hover fade, overlay up (before: and the spurious transitions)**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 7.32 | 1974 | 1.59 | 352 |
| Clear Rects | 5.41 | 1624 | 0.35 | 147 |
| Apply Filter Pass | 4.36 | 1237 | 0.07 | 13 |
| (wgpu internal) PendingWrites | 0.99 | 542 | 0.99 | 98 |
| (wgpu internal) Signal | 2.18 | 537 | 2.03 | 336 |
| (wgpu internal) Transit | 0.00 | 0 | 0.24 | 3 |
| (wgpu internal) Present | 1.05 | 0 | 1.01 | 0 |
| all | 21.31 | 5914 | 6.28 | 949 |

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.68 | 1779 | 6.57 | 1700 |
| Clear Rects | 4.73 | 1432 | 4.67 | 1363 |
| Apply Filter Pass | 3.77 | 1092 | 3.72 | 1014 |
| (wgpu internal) PendingWrites | 0.97 | 631 | 0.96 | 612 |
| (wgpu internal) Signal | 1.91 | 517 | 1.90 | 496 |
| (wgpu internal) Transit | 0.15 | 59 | 0.15 | 59 |
| (wgpu internal) Present | 0.95 | 0 | 0.95 | 0 |
| all | 19.16 | 5509 | 18.92 | 5244 |

**Escape, 110–270 ms: the focus ring, then the hover colour fading in**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| (wgpu internal) Signal | 1.93 | 234 | 1.95 | 223 |
| Render to Texture Pass | 1.26 | 183 | 1.26 | 175 |
| (wgpu internal) PendingWrites | 0.95 | 100 | 0.97 | 105 |
| Clear Rects | 0.15 | 33 | 0.15 | 30 |
| (wgpu internal) Transit | 0.14 | 6 | 0.15 | 6 |
| (wgpu internal) Present | 0.97 | 0 | 0.97 | 0 |
| Apply Filter Pass | 0.00 | 0 | 0.00 | 0 |
| all | 5.40 | 555 | 5.45 | 538 |

### Notes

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

