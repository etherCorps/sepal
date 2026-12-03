What the blur(0) filter layers cost in the New issue dialog's animations: a sizing run, no fix. 

Session `blur-1`, interleaved, 1 warm-up and 3 runs per build. M4 Pro, 5K display at 75 Hz.

### The whole span (scenario 12)

| | before | after |
|---|---:|---:|
| frames presented | 365<br><sub>364–367</sub> | 367<br><sub>360–369</sub> |
| CPU time, ms | 2,233<br><sub>2,115–2,256</sub> | 2,194<br><sub>2,191–2,215</sub> |
| GPU time, ms (driver) | 949.0<br><sub>939.1–955.3</sub> | 686.6<br><sub>663.3–690.7</sub> |
| GPU time, ms (probe: busy) | 1,025.5<br><sub>886.5–1,065.2</sub> | 727.9<br><sub>617.0–762.5</sub> |
| footprint after the scenario, MB | 370.6<br><sub>370.4–371.8</sub> | 350.6<br><sub>350.3–352.1</sub> |
| of it graphics, MB | 257.2<br><sub>257.2–257.3</sub> | 241.5 |
| peak footprint of a process, MB | 395.1<br><sub>395.1–396.6</sub> | 359.6<br><sub>357.9–360.8</sub> |

<sub>Runs: before: 3, after: 3.</sub>

### The animations' frames

Per frame presented, over the ten cycles of a run.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| | before | after |
|---|---:|---:|
| frames presented, per cycle | 8.5<br><sub>8.1–8.5</sub> | 8.7<br><sub>8.7–8.8</sub> |
| GPU time per frame, ms | 5.60<br><sub>4.69–5.69</sub> | 3.58<br><sub>2.92–3.74</sub> |
| command buffers per frame | 18.29<br><sub>18.14–18.91</sub> | 12.99<br><sub>12.80–13.05</sub> |
| filter passes per frame | 3.58<br><sub>3.53–3.70</sub> | 0.00 |
| render-to-texture passes per frame | 6.36<br><sub>6.32–6.60</sub> | 6.43<br><sub>6.34–6.48</sub> |
| clears per frame | 4.51<br><sub>4.46–4.67</sub> | 2.74<br><sub>2.70–2.77</sub> |
| share of the window repainted, per frame, % | 100.0<br><sub>97.8–100.0</sub> | 100.0 |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| | before | after |
|---|---:|---:|
| frames presented, per cycle | 8.3<br><sub>8.2–8.6</sub> | 8.4<br><sub>8.2–8.4</sub> |
| GPU time per frame, ms | 5.37<br><sub>4.45–5.59</sub> | 3.54<br><sub>2.92–3.56</sub> |
| command buffers per frame | 18.27<br><sub>17.86–18.78</sub> | 13.19<br><sub>13.02–13.44</sub> |
| filter passes per frame | 3.57<br><sub>3.49–3.71</sub> | 0.00 |
| render-to-texture passes per frame | 6.36<br><sub>6.21–6.52</sub> | 6.51<br><sub>6.48–6.66</sub> |
| clears per frame | 4.49<br><sub>4.40–4.65</sub> | 2.79<br><sub>2.76–2.85</sub> |
| share of the window repainted, per frame, % | 97.8<br><sub>96.7–100.0</sub> | 100.0 |

<sub>Runs: before: 3, after: 3.</sub>

### Where an animation frame's GPU time goes

Command buffers by label, per frame presented: how many, and their share of the busy time in µs.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.43 | 1804 | 6.42 | 1813 |
| Clear Rects | 4.54 | 1378 | 2.74 | 781 |
| Apply Filter Pass | 3.60 | 1056 | 0.00 | 0 |
| (wgpu internal) PendingWrites | 0.96 | 560 | 0.94 | 340 |
| (wgpu internal) Signal | 1.85 | 484 | 1.82 | 472 |
| (wgpu internal) Transit | 0.16 | 42 | 0.13 | 4 |
| (wgpu internal) Present | 0.90 | 0 | 0.90 | 0 |
| all | 18.44 | 5324 | 12.95 | 3410 |

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.36 | 1673 | 6.55 | 1788 |
| Clear Rects | 4.51 | 1343 | 2.80 | 773 |
| Apply Filter Pass | 3.59 | 1004 | 0.00 | 0 |
| (wgpu internal) PendingWrites | 0.94 | 549 | 0.96 | 297 |
| (wgpu internal) Signal | 1.84 | 488 | 1.86 | 471 |
| (wgpu internal) Transit | 0.15 | 67 | 0.14 | 6 |
| (wgpu internal) Present | 0.91 | 0 | 0.92 | 0 |
| all | 18.29 | 5125 | 13.22 | 3335 |

### Notes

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

