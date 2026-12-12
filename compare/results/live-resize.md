# Live resize, presented with the window

Builds (compare/builds/make-flicker.sh): the bench Tracker on the host with the fix (rf-fixed; rff-fixed with compare/harness/frosted-header.patch) against the same Tracker on the host before it (bf-on, bff-on, from make-backdrop.sh), and in scenario 13 the Tauri build. rf-one (make-one.sh) is the host that presents once per run-loop turn during a drag and tells the app a new size before painting it; rf-one-flush the same with the transaction committed after every frame presented into it, a trial that was not kept. Each cell is the median of the runs, the range under it; warm-up and aborted runs are left out. Stage Manager was on in every session.

Live resize (scenarios 13 and 15): every frame the window showed while its corner was dragged in and out, judged against a settled frame of the same size (compare/harness/resize_frames.swift). Frames drawn and the time each held the UI thread are the host's trace (`RedrawRequested took`); frames shown are the complete frames the window server gave the recording. Scenario 16: five corner drags, the footprint by category 600 ms and 4.6 s after each (the renderer's idle release is two seconds after the last frame), a window shot a second after mouse up, after the idle release and after the next frame (the pointer moved over the first row), compared pixel by pixel (compare/harness/png_differ.swift); then a sixth drag and the reference resizes scenario 13 ends with. Scenario 17: five drags with the New issue dialog open, the pointer stopped for a second on the way in with the button down, a window shot there and a second after mouse up, each against a settled shot of the same size.

Sessions: resize-flicker-1, resize-flicker-f1, resize-flicker-12, resize-flicker-14, resize-flicker-tauri, resize-flicker-16c, one-frame-13b, one-frame-1b, one-frame-flush-13, one-frame-flush-24.

### Scenario 12: the New issue dialog opened and closed ten times

| | bf-on (1) | rf-fixed (1) |
|---|---|---|
| GPU, ms | 734 | 722 |
| CPU, ms | 2,648 | 2,639 |
| frames drawn | 372 | 370 |
| of them partial | 177 | 169 |
| footprint after, MB | 370.7 | 365.8 |
| of it graphics, MB | 252.1 | 249.7 |
| peak footprint, MB | 434.7 | 436.4 |

### Scenario 13: live resize

| | bf-on (3) | rf-fixed (3) | rf-one (3) | rf-one-flush (3) | tauri (3) |
|---|---|---|---|---|---|
| frames judged | 338<br>(336-338) | 331<br>(331-335) | 333<br>(328-334) | 332<br>(331-335) | 337<br>(335-338) |
| bad frames | 101<br>(95-106) | 9<br>(7-14) | 5<br>(2-5) | 6<br>(3-15) | 284<br>(280-285) |
|   wrong_size | 5<br>(2-6) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 125<br>(122-173) |
|   stretched | 68<br>(50-72) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   blank | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   other | 25<br>(24-50) | 9<br>(7-14) | 5<br>(2-5) | 6<br>(3-15) | 155<br>(112-162) |
| bad on screen, ms | 1,413<br>(1,326-1,474) | 126<br>(95-194) | 70<br>(27-70) | 83<br>(41-204) | 3,968<br>(3,919-3,973) |
|   of the bad, the title bar too (the whole window scaled) | - | 9<br>(7-14) | 5<br>(2-5) | 6<br>(3-15) | 7<br>(6-9) |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| drag, s | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) |
| frames drawn during the drag | 568<br>(565-572) | 577<br>(575-579) | 561<br>(559-568) | 544<br>(541-562) | 0<br>(0-0) |
|   of them presented (something changed) | - | 294<br>(292-294) | 295<br>(293-295) | 293<br>(293-294) | - |
|   drawn inside the resize | - | - | 295<br>(293-295) | 293<br>(293-294) | - |
|   drawn from drawRect | - | - | 0<br>(0-0) | 0<br>(0-0) | - |
|   drawn on request | - | - | 266<br>(265-273) | 251<br>(249-268) | - |
| redraws held for the next turn | - | - | 560<br>(559-569) | 545<br>(542-562) | - |
| frames shown during the drag | 296<br>(294-297) | 293<br>(293-293) | 294<br>(294-295) | 294<br>(294-296) | 294<br>(294-296) |
| a frame held the UI thread, median ms | 4.6<br>(4.5-4.7) | 4.4<br>(4.3-4.6) | 4.3<br>(4.2-4.5) | 4.3<br>(4.2-4.4) | - |
|   90th percentile, ms | 11.2<br>(9.1-11.2) | 10.3<br>(9.9-10.9) | 7.2<br>(6.8-7.4) | 8.0<br>(7.4-8.2) | - |
|   longest, ms | 23.0<br>(20.0-30.5) | 24.6<br>(24.4-26.3) | 20.3<br>(19.4-25.4) | 22.5<br>(19.9-26.7) | - |
|   longest until the references were taken, ms | 23.0<br>(20.0-30.5) | 24.6<br>(24.4-26.3) | 20.3<br>(19.4-25.4) | 22.5<br>(19.9-26.7) | 0.0<br>(0.0-0.0) |
| frames of 100 ms or more, from mouse down | - | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| CPU over the drag, ms | 2,657<br>(2,639-2,659) | 2,727<br>(2,678-2,742) | 2,738<br>(2,725-2,766) | 2,716<br>(2,706-2,762) | 3,485<br>(3,422-3,488) |
| GPU over the drag, ms | 241<br>(219-262) | 310<br>(269-311) | 329<br>(282-333) | 305<br>(279-342) | 180<br>(175-184) |
| in the transaction from, ms after mouse down | - | 142<br>(137-146) | 141<br>(140-142) | 145<br>(144-146) | - |
| on its own again at, ms after mouse down | - | 4,133<br>(4,130-4,139) | 4,125<br>(4,124-4,126) | 4,130<br>(4,128-4,139) | - |
|   or at the idle release, ms after mouse down | - | - | - | - | - |
| mouse up at, ms after mouse down | 4,118<br>(4,118-4,119) | 4,118<br>(4,116-4,118) | 4,119<br>(4,118-4,119) | 4,118<br>(4,118-4,119) | 4,117<br>(4,116-4,118) |
| footprint 600 ms after the drag, MB | 327.6<br>(325.5-335.3) | 345.6<br>(329.1-345.8) | 345.2<br>(340.6-345.6) | 346.3<br>(324.4-347.9) | 463.0<br>(458.9-481.8) |
|   of it graphics, MB | 225.1<br>(223.4-225.1) | 239.1<br>(225.1-240.7) | 239.1<br>(239.0-240.6) | 239.1<br>(223.1-240.6) | 130.2<br>(129.5-131.0) |
| footprint at the end, MB | 138.5<br>(137.1-145.2) | 139.3<br>(138.3-139.4) | 138.8<br>(134.2-139.4) | 140.7<br>(134.6-141.3) | 167.3<br>(160.7-168.5) |
|   of it graphics, MB | 44.3<br>(42.7-44.4) | 33.7<br>(32.0-33.7) | 32.0<br>(31.9-33.6) | 32.0<br>(31.7-33.6) | 8.2<br>(6.8-8.3) |
| peak footprint, MB | 346.0<br>(331.8-355.6) | 367.4<br>(364.3-380.4) | 351.3<br>(346.3-375.5) | 358.5<br>(355.5-382.0) | 433.9<br>(345.6-436.3) |

### Scenario 14: live resize with the New issue dialog open

| | bf-on (3) | rf-fixed (3) | rf-one (3) |
|---|---|---|---|
| frames judged | 333<br>(332-336) | 337<br>(336-338) | 332<br>(329-334) |
| bad frames | 279<br>(277-284) | 281<br>(277-282) | 278<br>(276-279) |
|   wrong_size | 8<br>(5-9) | 21<br>(14-22) | 9<br>(6-14) |
|   stretched | 77<br>(75-85) | 46<br>(38-51) | 31<br>(30-40) |
|   blank | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   other | 191<br>(189-201) | 218<br>(209-221) | 234<br>(230-239) |
| bad on screen, ms | 3,923<br>(3,882-3,983) | 3,906<br>(3,864-3,925) | 3,879<br>(3,872-3,906) |
|   of the bad, the title bar too (the whole window scaled) | 3<br>(0-3) | 7<br>(3-8) | 9<br>(4-11) |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| drag, s | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) | 4.12<br>(4.11-4.12) |
| frames drawn during the drag | 293<br>(292-307) | 413<br>(409-431) | 280<br>(277-283) |
|   of them presented (something changed) | - | - | 274<br>(272-275) |
|   drawn inside the resize | - | - | 227<br>(215-228) |
|   drawn from drawRect | - | - | 0<br>(0-0) |
|   drawn on request | - | - | 62<br>(52-71) |
| redraws held for the next turn | - | - | 274<br>(273-279) |
| frames shown during the drag | 293<br>(293-293) | 296<br>(295-297) | 294<br>(293-294) |
| a frame held the UI thread, median ms | 12.2<br>(11.9-12.4) | 8.4<br>(8.3-8.5) | 11.0<br>(10.7-11.1) |
|   90th percentile, ms | 15.5<br>(15.3-15.6) | 13.2<br>(13.2-13.7) | 17.0<br>(16.8-17.2) |
|   longest, ms | 26.8<br>(25.1-27.7) | 20.0<br>(19.4-31.4) | 31.0<br>(27.7-31.8) |
|   longest until the references were taken, ms | 26.8<br>(26.4-27.7) | 29.9<br>(27.8-31.4) | 32.5<br>(29.0-39.4) |
| frames of 100 ms or more, from mouse down | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| CPU over the drag, ms | 2,728<br>(2,690-2,830) | 3,330<br>(3,313-3,436) | 3,553<br>(3,488-3,566) |
| GPU over the drag, ms | 698<br>(663-760) | 900<br>(842-902) | 943<br>(942-976) |
| in the transaction from, ms after mouse down | - | 145<br>(144-150) | 150<br>(149-152) |
| on its own again at, ms after mouse down | - | 4,145<br>(4,136-4,146) | 4,145<br>(4,141-4,152) |
|   or at the idle release, ms after mouse down | - | - | - |
| mouse up at, ms after mouse down | 4,116<br>(4,116-4,118) | 4,119<br>(4,118-4,119) | 4,118<br>(4,115-4,118) |
| footprint 600 ms after the drag, MB | 413.8<br>(409.7-414.7) | 420.6<br>(419.9-420.7) | 420.9<br>(420.5-426.1) |
|   of it graphics, MB | 289.5<br>(289.3-294.1) | 289.5<br>(289.3-294.4) | 294.1<br>(294.1-294.5) |
| footprint at the end, MB | 164.0<br>(161.8-165.8) | 167.7<br>(167.2-168.5) | 151.9<br>(150.3-152.2) |
|   of it graphics, MB | 51.4<br>(50.2-51.5) | 51.4<br>(50.5-51.5) | 34.7<br>(34.7-35.1) |
| peak footprint, MB | 454.7<br>(451.8-456.9) | 463.4<br>(463.0-472.9) | 470.7<br>(463.6-471.2) |

### Scenario 15: live resize, list scrolled 400 px under the frosted header

| | bff-on (3) | rff-fixed (3) |
|---|---|---|
| frames judged | 337<br>(336-338) | 337<br>(333-337) |
| bad frames | 108<br>(102-117) | 10<br>(6-10) |
|   wrong_size | 3<br>(3-4) | 0<br>(0-0) |
|   stretched | 68<br>(51-78) | 0<br>(0-0) |
|   blank | 0<br>(0-0) | 0<br>(0-0) |
|   other | 46<br>(26-48) | 10<br>(6-10) |
| bad on screen, ms | 1,510<br>(1,441-1,642) | 139<br>(81-139) |
|   of the bad, the title bar too (the whole window scaled) | - | - |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) |
| drag, s | 4.12<br>(4.12-4.12) | 4.12<br>(4.12-4.12) |
| frames drawn during the drag | 568<br>(566-573) | 568<br>(556-569) |
|   of them presented (something changed) | - | - |
|   drawn inside the resize | - | - |
|   drawn from drawRect | - | - |
|   drawn on request | - | - |
| redraws held for the next turn | - | - |
| frames shown during the drag | 297<br>(294-297) | 295<br>(294-296) |
| a frame held the UI thread, median ms | 6.3<br>(6.1-6.5) | 5.1<br>(3.7-6.0) |
|   90th percentile, ms | 11.1<br>(10.7-11.3) | 10.3<br>(10.3-11.1) |
|   longest, ms | 22.2<br>(21.4-24.3) | 31.9<br>(29.4-37.0) |
|   longest until the references were taken, ms | 22.2<br>(22.0-24.3) | 31.9<br>(29.4-37.0) |
| frames of 100 ms or more, from mouse down | - | - |
| CPU over the drag, ms | 3,470<br>(3,458-3,485) | 3,483<br>(3,448-3,600) |
| GPU over the drag, ms | 504<br>(499-561) | 542<br>(497-551) |
| in the transaction from, ms after mouse down | - | 148<br>(145-149) |
| on its own again at, ms after mouse down | - | 4,837<br>(4,835-4,839) |
|   or at the idle release, ms after mouse down | - | - |
| mouse up at, ms after mouse down | 4,118<br>(4,116-4,118) | 4,118<br>(4,118-4,118) |
| footprint 600 ms after the drag, MB | 383.3<br>(383.1-391.9) | 397.2<br>(388.5-406.9) |
|   of it graphics, MB | 266.1<br>(265.3-272.4) | 278.4<br>(271.5-285.8) |
| footprint at the end, MB | 156.7<br>(155.0-157.1) | 167.7<br>(165.4-169.9) |
|   of it graphics, MB | 46.7<br>(46.7-46.8) | 46.7<br>(46.7-46.8) |
| peak footprint, MB | 402.9<br>(401.5-407.1) | 414.7<br>(410.0-437.1) |

### Scenario 16: live resize five times, footprint by category after each, then the reference resizes

The footprint outside graphics and, after the slash, graphics, MB.

| | bf-on (2) | rf-fixed (2) | rf-one (3) |
|---|---|---|---|
| before the first | 77.4<br>(76.5-78.2) / 30.8<br>(30.7-30.9) | 78.8<br>(78.5-79.2) / 32.6<br>(32.6-32.6) | 77.1<br>(76.7-90.3) / 30.9<br>(30.9-32.7) |
| drag 1, 600 ms after | 86.6<br>(85.5-87.8) / 223.3<br>(223.1-223.4) | 90.3<br>(87.4-93.2) / 240.7<br>(240.7-240.7) | 95.0<br>(92.8-103.5) / 238.9<br>(223.4-240.6) |
| drag 1, 4.6 s after | 86.6<br>(85.5-87.7) / 47.5<br>(47.3-47.6) | 90.3<br>(87.4-93.2) / 33.7<br>(33.7-33.7) | 95.0<br>(92.8-103.4) / 31.9<br>(31.9-33.6) |
| drag 2, 600 ms after | 92.3<br>(92.1-92.4) / 228.0<br>(225.8-230.3) | 93.0<br>(90.1-96.0) / 240.8<br>(240.8-240.8) | 97.1<br>(96.7-106.9) / 241.4<br>(240.6-241.4) |
| drag 2, 4.6 s after | 92.2<br>(92.1-92.4) / 47.6<br>(47.5-47.7) | 93.0<br>(90.0-96.0) / 33.7<br>(33.7-33.7) | 97.0<br>(96.7-106.9) / 32.0<br>(32.0-33.6) |
| drag 3, 600 ms after | 94.2<br>(93.9-94.4) / 223.4<br>(223.3-223.5) | 98.2<br>(98.0-98.5) / 231.0<br>(229.9-232.2) | 101.4<br>(98.6-109.0) / 239.0<br>(225.1-243.1) |
| drag 3, 4.6 s after | 94.2<br>(93.9-94.4) / 47.6<br>(47.5-47.7) | 98.2<br>(98.0-98.5) / 33.8<br>(33.8-33.8) | 101.4<br>(98.6-109.0) / 33.7<br>(32.0-33.7) |
| drag 4, 600 ms after | 96.6<br>(96.4-96.7) / 226.9<br>(223.5-230.3) | 100.2<br>(99.9-100.5) / 247.8<br>(247.8-247.8) | 103.3<br>(100.6-113.8) / 240.7<br>(239.0-243.1) |
| drag 4, 4.6 s after | 96.6<br>(96.4-96.7) / 47.6<br>(47.5-47.7) | 100.2<br>(99.9-100.5) / 33.8<br>(33.8-33.8) | 103.3<br>(100.6-113.8) / 33.7<br>(32.0-33.8) |
| drag 5, 600 ms after | 98.1<br>(97.9-98.3) / 224.6<br>(223.3-225.9) | 101.8<br>(101.6-102.0) / 233.0<br>(225.2-240.8) | 104.7<br>(101.9-114.5) / 240.8<br>(239.1-240.8) |
| drag 5, 4.6 s after | 98.1<br>(97.9-98.3) / 47.6<br>(47.5-47.7) | 101.8<br>(101.6-102.0) / 33.8<br>(33.8-33.8) | 104.7<br>(101.9-114.5) / 33.7<br>(32.0-33.8) |
| drag 6, 600 ms after | 98.8<br>(98.3-99.2) / 224.0<br>(223.5-224.5) | 101.9<br>(101.6-102.1) / 240.8<br>(240.8-240.8) | 104.7<br>(104.1-114.6) / 244.6<br>(232.2-247.9) |
|   800 ms after its reference resizes | 101.7<br>(101.1-102.2) / 219.0<br>(218.5-219.5) | 104.7<br>(104.4-105.0) / 220.2<br>(220.2-220.2) | 107.0<br>(107.0-116.5) / 220.2<br>(220.1-220.2) |
|   4.6 s after them | 101.7<br>(101.1-102.2) / 43.2<br>(42.7-43.7) | 104.7<br>(104.4-105.0) / 33.8<br>(33.8-33.8) | 107.0<br>(107.0-116.5) / 33.7<br>(33.7-33.8) |

Window surfaces (IOSurface), MB:

| | bf-on (2) | rf-fixed (2) | rf-one (3) |
|---|---|---|---|
| before the first | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 1, 600 ms after | 31.3<br>(31.3-31.3) | 46.9<br>(46.9-46.9) | 46.9<br>(31.3-46.9) |
| drag 1, 4.6 s after | 31.3<br>(31.3-31.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 2, 600 ms after | 31.3<br>(31.3-31.3) | 46.9<br>(46.9-46.9) | 46.9<br>(46.9-46.9) |
| drag 2, 4.6 s after | 31.3<br>(31.3-31.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 3, 600 ms after | 31.3<br>(31.3-31.3) | 31.3<br>(31.3-31.3) | 46.9<br>(31.3-46.9) |
| drag 3, 4.6 s after | 31.3<br>(31.3-31.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 4, 600 ms after | 31.3<br>(31.3-31.3) | 46.9<br>(46.9-46.9) | 46.9<br>(46.9-46.9) |
| drag 4, 4.6 s after | 31.3<br>(31.3-31.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 5, 600 ms after | 31.3<br>(31.3-31.3) | 39.1<br>(31.3-46.9) | 46.9<br>(46.9-46.9) |
| drag 5, 4.6 s after | 31.3<br>(31.3-31.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |
| drag 6, 600 ms after | 31.3<br>(31.3-31.3) | 46.9<br>(46.9-46.9) | 46.9<br>(31.3-46.9) |
|   800 ms after its reference resizes | 26.3<br>(26.3-26.3) | 26.3<br>(26.3-26.3) | 26.3<br>(26.3-26.3) |
|   4.6 s after them | 26.3<br>(26.3-26.3) | 15.6<br>(15.6-15.6) | 15.6<br>(15.6-15.6) |

| | bf-on (2) | rf-fixed (2) | rf-one (3) |
|---|---|---|---|
| frames drawn per drag | 575<br>(569-586) | 596<br>(591-599) | 583<br>(478-595) |
| longest frame, ms | 19.7<br>(17.8-30.6) | 16.1<br>(12.4-17.7) | 14.7<br>(8.9-33.6) |
| frames of 100 ms or more | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| presenting on its own again when the drag ends, drags | 0 of 10 | 10 of 10 | 15 of 15 |
|   ms after mouse up | - | 10<br>(7-19) | 9<br>(4-21) |
| the third drawable let go at the idle release, drags | 0 of 10 | 10 of 10 | 15 of 15 |
|   ms after mouse up | - | 2,014<br>(2,011-2,031) | 2,012<br>(2,007-2,024) |
| window shot before it, ms after mouse up | 1,000<br>(999-1,001) | 1,001<br>(1,000-1,001) | 1,001<br>(1,000-1,001) |
|   pixels differing after the release, % | 0.000<br>(0.000-0.000) | 0.000<br>(0.000-0.000) | 0.000<br>(0.000-0.000) |
|   pixels differing at all, of the window's | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| the drag's last frame on screen (the bottom row's hover) | 10 of 10 | 10 of 10 | 15 of 15 |
|   and after the next frame (a hover), % | 0.000<br>(0.000-0.000) | 0.000<br>(0.000-0.000) | 0.000<br>(0.000-0.000) |
|   pixels differing at all | 233,380<br>(233,380-233,380) | 233,380<br>(233,380-233,380) | 233,380<br>(233,380-233,380) |

Outside graphics, before the first drag -> 4.6 s after the fifth, by category (MB, median of the runs; the categories that moved most):

| | bf-on (2) | rf-fixed (2) | rf-one (3) |
|---|---|---|---|
| Malloc Small | +17.9 | +21.7 | +22.8 |
| Owned physical footprint (unmapped) | +2.5 | +1.0 | +2.1 |
| CoreUI Image Data | +0.1 | +0.1 | +0.1 |
| Stack | +0.0 | -0.1 | -0.1 |
| Malloc Metadata | +0.0 | +0.1 | +0.1 |
| __DATA | +0.0 | +0.0 | +0.0 |
| Dispatch Continuations | +0.0 | -0.0 | +0.0 |
| page table | +0.0 | +0.0 | +0.0 |

### Scenarios 17 and 24: live resize with the New issue dialog open, the pointer stopped for 1 s mid-drag

| | bf-on | rf-fixed | rf-one | rf-one-flush |
|---|---|---|---|---|
| still for 1 s, button down: the window is not its size's settled frame | 0 of 10 | 1 of 10 | 3 of 75 | 0 of 60 |
| 1 s after mouse up: the window is not the settled frame | 0 of 10 | 0 of 10 | 0 of 75 | 0 of 60 |
| pixels differing while still, % (worst) | 0.00 | 0.49 | 0.49 | 0.00 |
| pixels differing after mouse up, % (worst) | 0.00 | 0.00 | 0.00 | 0.00 |


## Notes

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

