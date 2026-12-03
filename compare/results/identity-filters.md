A filter that draws nothing makes no filter layer: Sepal before and after anyrender_vello_hybrid change 13. 

Session `identity-1`, interleaved, 1 warm-up and 3 runs per build. M4 Pro, 5K display at 75 Hz.

### The whole span (scenario 12)

| | before | after |
|---|---:|---:|
| frames presented | 364<br><sub>362–371</sub> | 367<br><sub>363–369</sub> |
| CPU time, ms | 2,274<br><sub>2,261–2,281</sub> | 2,243<br><sub>2,233–2,246</sub> |
| GPU time, ms (driver) | 959.9<br><sub>950.0–971.1</sub> | 675.7<br><sub>664.9–680.6</sub> |
| GPU time, ms (probe: busy) | 917.0<br><sub>909.0–986.5</sub> | 620.4<br><sub>619.3–656.2</sub> |
| footprint after the scenario, MB | 370.2<br><sub>368.1–370.4</sub> | 350.2<br><sub>349.8–350.2</sub> |
| of it graphics, MB | 257.2<br><sub>257.1–257.2</sub> | 241.5<br><sub>241.5–241.5</sub> |
| peak footprint of a process, MB | 395.4<br><sub>393.0–395.5</sub> | 358.6<br><sub>357.7–359.3</sub> |

<sub>Runs: before: 3, after: 3.</sub>

### The animations' frames

Per frame presented, over the ten cycles of a run.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| | before | after |
|---|---:|---:|
| frames presented, per cycle | 8.4<br><sub>8.3–8.5</sub> | 8.9<br><sub>8.7–9.0</sub> |
| GPU time per frame, ms | 5.00<br><sub>4.69–5.34</sub> | 2.86<br><sub>2.85–3.01</sub> |
| command buffers per frame | 18.54<br><sub>18.11–18.84</sub> | 12.83<br><sub>12.69–12.85</sub> |
| filter passes per frame | 3.67<br><sub>3.53–3.76</sub> | 0.00 |
| render-to-texture passes per frame | 6.45<br><sub>6.28–6.58</sub> | 6.36<br><sub>6.28–6.36</sub> |
| clears per frame | 4.58<br><sub>4.45–4.70</sub> | 2.71<br><sub>2.68–2.72</sub> |
| share of the window repainted, per frame, % | 100.0<br><sub>97.8–100.0</sub> | 100.0 |

<sub>Runs: before: 3, after: 3.</sub>

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| | before | after |
|---|---:|---:|
| frames presented, per cycle | 8.0<br><sub>7.7–8.2</sub> | 8.4<br><sub>8.4–8.5</sub> |
| GPU time per frame, ms | 5.03<br><sub>4.75–5.40</sub> | 3.03<br><sub>2.98–3.15</sub> |
| command buffers per frame | 19.01<br><sub>18.37–19.34</sub> | 13.40<br><sub>13.07–13.42</sub> |
| filter passes per frame | 3.75<br><sub>3.61–3.79</sub> | 0.00 |
| render-to-texture passes per frame | 6.62<br><sub>6.39–6.74</sub> | 6.63<br><sub>6.48–6.65</sub> |
| clears per frame | 4.70<br><sub>4.54–4.77</sub> | 2.82<br><sub>2.76–2.83</sub> |
| share of the window repainted, per frame, % | 100.0<br><sub>97.8–100.0</sub> | 100.0 |

<sub>Runs: before: 3, after: 3.</sub>

### Where an animation frame's GPU time goes

Command buffers by label, per frame presented: how many, and their share of the busy time in µs.

**open, 0–107 ms: the enter animation (100 ms), the button's hover fade**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.44 | 1663 | 6.33 | 1545 |
| Clear Rects | 4.58 | 1344 | 2.70 | 650 |
| Apply Filter Pass | 3.65 | 978 | 0.00 | 0 |
| (wgpu internal) PendingWrites | 0.94 | 494 | 0.92 | 289 |
| (wgpu internal) Signal | 1.85 | 484 | 1.81 | 418 |
| (wgpu internal) Transit | 0.13 | 46 | 0.13 | 3 |
| (wgpu internal) Present | 0.91 | 0 | 0.89 | 0 |
| all | 18.49 | 5009 | 12.79 | 2906 |

**Escape, 0–110 ms: the exit animation, the focus ring fading in**

| label | before: buffers | before: µs | after: buffers | after: µs |
|---|---:|---:|---:|---:|
| Render to Texture Pass | 6.58 | 1639 | 6.59 | 1613 |
| Clear Rects | 4.67 | 1323 | 2.81 | 678 |
| Apply Filter Pass | 3.72 | 976 | 0.00 | 0 |
| (wgpu internal) PendingWrites | 0.96 | 553 | 0.96 | 317 |
| (wgpu internal) Signal | 1.88 | 494 | 1.87 | 441 |
| (wgpu internal) Transit | 0.15 | 67 | 0.14 | 4 |
| (wgpu internal) Present | 0.93 | 0 | 0.93 | 0 |
| all | 18.90 | 5053 | 13.30 | 3054 |

### Notes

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

