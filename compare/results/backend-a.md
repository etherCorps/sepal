Async context and the web module (backend PR A), against main, at 1,000 issues. 

Sessions `be-2` (start-up, 1 warm-up and 5 runs) and `be-1` (idle, 1 warm-up and 3 runs), interleaved, Stage Manager off, no screen recording. M4 Pro, macOS 27.0.1, 5K display at 75 Hz. Times are from `exec` of the app.

### Start-up: first launch after quit (scenario 1)

| | main | branch | branch − main |
|---|---:|---:|---:|
| the page started (host trace), ms | 29.8<br><sub>29.4–29.9</sub> | 29.2<br><sub>28.8–29.5</sub> | -0.6 |
| first JavaScript (`start` mark), ms | 66.6<br><sub>65.0–67.4</sub> | 65.9<br><sub>65.7–67.5</sub> | -0.7 |
| window on screen, ms | 214.5<br><sub>210.5–231.6</sub> | 214.1<br><sub>205.5–226.6</sub> | -0.4 |
| first frame presented, ms | 219.7<br><sub>208.8–224.2</sub> | 213.9<br><sub>201.6–223.9</sub> | -5.7 |
| fixture read (`read` mark), ms | 171.6<br><sub>165.0–176.6</sub> | 162.5<br><sub>160.7–172.4</sub> | -9.1 |
| fixture read, after the first frame presented, ms | -47.3<br><sub>-51.5–-42.4</sub> | -48.9<br><sub>-51.4–-40.6</sub> | -1.5 |
| issues on the page (`mounted` mark), ms | 180.2<br><sub>173.5–185.3</sub> | 172.2<br><sub>170.5–182.2</sub> | -8.0 |
| first frame after `mounted`, ms | 219.6<br><sub>192.8–224.0</sub> | 207.1<br><sub>196.5–222.0</sub> | -12.5 |
| first key press answered (`j`), ms | 342.3<br><sub>329.1–363.1</sub> | 343.4<br><sub>332.3–350.9</sub> | +1.2 |
| RAM 5 s after load, MB | 124.3<br><sub>120.0–125.3</sub> | 121.4<br><sub>120.5–126.3</sub> | -2.9 |
| CPU time, launch to settled, ms | 356<br><sub>355–360</sub> | 355<br><sub>349–358</sub> | -1 |

<sub>Runs: main: 5, branch: 5.</sub>

The first frame presented had the issues in it: main 5 of 5, branch 4 of 5.

### Start-up: warm start (scenario 2)

| | main | branch | branch − main |
|---|---:|---:|---:|
| the page started (host trace), ms | 28.2<br><sub>27.8–28.8</sub> | 27.5<br><sub>27.4–28.1</sub> | -0.7 |
| first JavaScript (`start` mark), ms | 56.8<br><sub>53.8–60.4</sub> | 59.7<br><sub>54.4–60.5</sub> | +2.9 |
| window on screen, ms | 207.5<br><sub>205.9–213.0</sub> | 208.0<br><sub>188.1–210.4</sub> | +0.6 |
| first frame presented, ms | 203.5<br><sub>198.5–211.4</sub> | 204.3<br><sub>198.2–208.2</sub> | +0.7 |
| fixture read (`read` mark), ms | 160.4<br><sub>158.0–162.6</sub> | 157.0<br><sub>154.2–161.4</sub> | -3.4 |
| fixture read, after the first frame presented, ms | -44.0<br><sub>-50.2–-40.5</sub> | -44.0<br><sub>-51.2–-42.9</sub> | -0.0 |
| issues on the page (`mounted` mark), ms | 168.9<br><sub>166.6–171.1</sub> | 166.7<br><sub>163.9–171.2</sub> | -2.2 |
| first frame after `mounted`, ms | 208.9<br><sub>187.3–224.4</sub> | 209.6<br><sub>182.8–211.0</sub> | +0.7 |
| first key press answered (`j`), ms | 334.9<br><sub>331.0–337.9</sub> | 330.4<br><sub>305.3–336.6</sub> | -4.4 |
| RAM 5 s after load, MB | 124.4<br><sub>120.1–124.6</sub> | 120.7<br><sub>120.0–124.6</sub> | -3.7 |
| CPU time, launch to settled, ms | 347<br><sub>343–349</sub> | 346<br><sub>338–347</sub> | -1 |

<sub>Runs: main: 5, branch: 5.</sub>

The first frame presented had the issues in it: main 5 of 5, branch 5 of 5.

### Idle, 20 s (scenario 3)

| | main | branch | branch − main |
|---|---:|---:|---:|
| CPU time, ms | 11.7<br><sub>11.1–12.4</sub> | 8.8<br><sub>7.7–9.9</sub> | -2.9 |
| GPU time, ms | 0.00 | 0.00 | +0.00 |
| frames presented | 0 | 0 | +0 |
| interrupt wake-ups | 34<br><sub>34–36</sub> | 33<br><sub>31–33</sub> | -1 |
| RAM 5 s after load, MB | 106.2<br><sub>102.5–106.3</sub> | 106.2<br><sub>104.3–106.3</sub> | -0.1 |
| RAM at the end, MB | 97.9<br><sub>96.2–98.2</sub> | 97.9<br><sub>97.8–98.2</sub> | +0.0 |

<sub>Runs: main: 3, branch: 3.</sub>

### Notes

- **Start-up does not change.** In `be-2` the branch is within the ranges
  of main everywhere, and to the first frame either ahead or within 1 ms
  (-5.7 ms on a first launch, +0.7 warm). The page starts as fast; loading
  the web module's bytecode costs ~0.4 ms on its own.
- **`be-1` had shown start-up 5 ms later to the issues and 11-12 ms later to
  the first frame** (3 runs a scenario). That did not come back: not in
  `be-2`, and not in 5 alternating launches of each build straight from
  the bundled binary with probes, where the branch was as fast as main at
  every step to the first frame (first frame presented 216.5 against
  219.2 ms, medians).
- **Collections while the app starts**, from those probes: 7 automatic ones
  before the issues mount on both builds, the threshold growing by half
  each time. The branch's heap is larger at each step (5.12 MB against 4.39
  at the sixth), so its seventh (7.66 MB, 1.4-1.6 ms) lands after the page
  has started, between the fixture's `read` and `parsed`, where main's
  (6.58 MB) ran while the page started. 0.5 ms more in all.
- **Idle is the same** (`be-1`): no frames, 33 against 34 wake-ups in 20 s,
  CPU 8.8 against 11.7 ms, RAM the same.
- **RAM** 5 s after load is 3-4 MB lower in scenarios 1 and 2 and the same
  idle: within what a launch varies (one drawable is 15 MB).

### Sizes

| | main | branch |
|---|---:|---:|
| host, packaged (dist, `screenshot`), bytes | 18,784,576 | 18,801,168 (+16,592) |
| counter's JavaScript, bytes | 66,190 | 156,605 (+90,415) |
| Tracker's JavaScript, bytes | 543,081 | 620,063 (+76,982) |
| Tracker's bytecode, bytes | 905,060 | 1,000,807 (+95,747) |

The app's growth is the web module: web-streams-polyfill (68 KB of
JavaScript, 82 KB of bytecode), formdata-node (6 KB), and the Fetch API
grown to its full Body. The counter grows by all of it; the Tracker
already had URL, TextEncoder and AbortController from the DOM layer.

