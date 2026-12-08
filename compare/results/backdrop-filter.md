# Backdrop-filter, step 4

Builds (compare/builds/make-backdrop.sh): the branch's host with the blur on (bf-on) and off (bf-off, SEPAL_BACKDROP=0, the same binary), main's (bf-main) and 0.3.0-alpha.1's (bf-alpha1); bff-* the same with compare/harness/frosted-header.patch. Warm-up and aborted runs are left out. Each cell is the median of the runs, the range under it. GPU time is the driver's (`accumulatedGPUTime`, what Activity Monitor shows); memory is the app's footprint after the scenario and its peak over the run.

Live resize (scenarios 13-15): every frame the window showed while its corner was dragged in and out, judged against a settled frame of the same size (compare/harness/resize_frames.swift).

Sessions: backdrop-perf-1, backdrop-perf-f1, backdrop-resize-1, backdrop-resize-f1, backdrop-resize-2.

### Scenario 8: create an issue (types the title in the open dialog)

| | bf-main (3) | bf-on (3) | bf-off (3) |
|---|---|---|---|
| GPU, ms | 54<br>(52-55) | 85<br>(76-87) | 53<br>(51-55) |
| CPU, ms | 244<br>(236-255) | 287<br>(284-288) | 236<br>(236-251) |
| frames drawn | 35<br>(29-36) | 37<br>(31-37) | 34<br>(32-34) |
| of them partial | 23<br>(17-23) | 24<br>(19-25) | 22<br>(19-22) |
| footprint after, MB | 357.4<br>(357.1-358.0) | 450.6<br>(444.3-451.7) | 357.2<br>(357.1-360.5) |
| of it graphics, MB | 259.7<br>(259.7-259.7) | 347.3<br>(341.4-348.6) | 259.7<br>(259.7-259.8) |
| peak footprint, MB | 346.2<br>(346.0-346.8) | 436.5<br>(434.2-477.1) | 346.1<br>(346.0-348.9) |

### Scenario 9: show all, scroll top to bottom

| | bff-main (3) | bff-on (3) | bff-off (3) |
|---|---|---|---|
| GPU, ms | 654<br>(640-657) | 1,300<br>(1,290-1,300) | 647<br>(644-652) |
| CPU, ms | 3,553<br>(3,534-3,613) | 4,514<br>(4,504-4,538) | 3,573<br>(3,556-3,578) |
| frames drawn | 894<br>(894-895) | 874<br>(868-888) | 886<br>(884-887) |
| of them partial | 49<br>(49-49) | 47<br>(47-48) | 46<br>(45-46) |
| footprint after, MB | 331.2<br>(329.8-333.5) | 365.5<br>(355.8-372.3) | 330.1<br>(325.7-332.8) |
| of it graphics, MB | 231.7<br>(230.1-231.7) | 263.3<br>(253.9-267.1) | 229.9<br>(227.0-231.7) |
| peak footprint, MB | 340.4<br>(336.7-341.4) | 377.0<br>(376.1-383.4) | 338.9<br>(337.0-341.0) |

### Scenario 12: the New issue dialog opened and closed ten times

| | bf-main (3) | bf-on (3) | bf-off (3) |
|---|---|---|---|
| GPU, ms | 662<br>(651-669) | 932<br>(931-959) | 649<br>(644-666) |
| CPU, ms | 2,205<br>(2,190-2,229) | 2,584<br>(2,569-2,621) | 2,201<br>(2,166-2,222) |
| frames drawn | 382<br>(381-383) | 376<br>(374-381) | 379<br>(377-386) |
| of them partial | 180<br>(178-186) | 184<br>(179-184) | 181<br>(181-183) |
| footprint after, MB | 351.5<br>(350.1-352.2) | 364.5<br>(363.9-375.2) | 350.1<br>(349.8-350.5) |
| of it graphics, MB | 241.5<br>(241.5-241.8) | 252.1<br>(247.1-263.0) | 241.5<br>(241.5-241.7) |
| peak footprint, MB | 358.9<br>(357.6-359.5) | 434.2<br>(428.5-435.4) | 358.2<br>(358.0-359.7) |

### Scenario 13: live resize

| | bf-main (3) | bf-on (3) | bf-off (3) | bf-alpha1 (3) |
|---|---|---|---|---|
| frames judged | 334<br>(333-334) | 333<br>(332-335) | 333<br>(333-334) | 331<br>(329-331) |
| bad frames | 131<br>(98-165) | 125<br>(83-126) | 120<br>(108-131) | 107<br>(84-129) |
|   wrong_size | 6<br>(6-6) | 6<br>(4-7) | 6<br>(4-6) | 4<br>(3-4) |
|   stretched | 112<br>(66-135) | 100<br>(66-112) | 98<br>(83-98) | 90<br>(70-111) |
|   blank | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   other | 24<br>(13-26) | 13<br>(8-18) | 19<br>(18-27) | 13<br>(10-15) |
| bad on screen, ms | 1,801<br>(1,350-2,265) | 1,727<br>(1,148-1,734) | 1,669<br>(1,491-1,804) | 1,481<br>(1,162-1,784) |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| GPU over the drag, ms | 292<br>(280-295) | 293<br>(277-353) | 291<br>(270-308) | 295<br>(280-295) |
| CPU over the drag, ms | 2,480<br>(2,387-2,537) | 2,426<br>(2,420-2,543) | 2,428<br>(2,409-2,453) | 2,489<br>(2,451-2,520) |
| footprint after the drag, MB | 330.3<br>(326.3-333.1) | 329.5<br>(323.8-335.6) | 330.8<br>(327.0-333.4) | 332.5<br>(323.7-333.6) |
| peak footprint, MB | 343.7<br>(339.5-353.2) | 344.7<br>(344.2-357.2) | 348.0<br>(346.8-357.2) | 349.4<br>(341.7-354.1) |

### Scenario 14: live resize, dialog open

| | bf-main (3) | bf-on (3) | bf-off (3) | bf-alpha1 (3) |
|---|---|---|---|---|
| frames judged | 336<br>(336-337) | 336<br>(336-337) | 337<br>(335-339) | 332<br>(332-333) |
| bad frames | 283<br>(277-287) | 278<br>(277-283) | 282<br>(282-287) | 283<br>(280-285) |
|   wrong_size | 0<br>(0-1) | 7<br>(7-11) | 0<br>(0-1) | 1<br>(1-2) |
|   stretched | 47<br>(42-52) | 71<br>(65-81) | 46<br>(41-51) | 49<br>(46-49) |
|   blank | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   other | 235<br>(225-245) | 199<br>(191-206) | 241<br>(230-241) | 233<br>(232-235) |
| bad on screen, ms | 3,965<br>(3,858-4,021) | 3,905<br>(3,870-3,970) | 3,956<br>(3,923-4,010) | 3,952<br>(3,916-3,987) |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| GPU over the drag, ms | 350<br>(324-360) | 674<br>(667-705) | 344<br>(343-360) | 336<br>(327-345) |
| CPU over the drag, ms | 2,289<br>(2,205-2,289) | 2,921<br>(2,906-2,975) | 2,287<br>(2,270-2,319) | 2,054<br>(2,000-2,088) |
| footprint after the drag, MB | 348.1<br>(342.0-350.0) | 408.9<br>(405.0-418.1) | 346.5<br>(344.3-346.6) | 347.4<br>(344.9-347.5) |
| peak footprint, MB | 375.8<br>(363.7-387.1) | 446.6<br>(444.6-448.6) | 369.4<br>(368.3-372.4) | 381.3<br>(377.1-382.4) |

### Scenario 15: live resize, list scrolled 400 px

| | bff-main (3) | bff-on (3) | bff-off (3) | bff-alpha1 (3) |
|---|---|---|---|---|
| frames judged | 332<br>(332-334) | 331<br>(331-333) | 332<br>(330-332) | 334<br>(333-335) |
| bad frames | 73<br>(57-73) | 72<br>(71-73) | 69<br>(67-71) | 84<br>(75-94) |
|   wrong_size | 3<br>(3-4) | 2<br>(1-2) | 3<br>(2-3) | 1<br>(1-3) |
|   stretched | 50<br>(38-52) | 55<br>(52-55) | 53<br>(53-53) | 69<br>(54-77) |
|   blank | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
|   other | 18<br>(15-20) | 17<br>(15-17) | 14<br>(11-15) | 14<br>(14-20) |
| bad on screen, ms | 1,011<br>(796-1,022) | 1,018<br>(982-1,024) | 955<br>(930-983) | 1,164<br>(1,038-1,292) |
| unchecked (no reference) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) | 0<br>(0-0) |
| GPU over the drag, ms | 299<br>(281-317) | 740<br>(728-742) | 281<br>(281-320) | 248<br>(240-292) |
| CPU over the drag, ms | 2,636<br>(2,600-2,644) | 3,320<br>(3,258-3,333) | 2,632<br>(2,624-2,700) | 2,582<br>(2,535-2,606) |
| footprint after the drag, MB | 338.9<br>(335.2-340.8) | 371.1<br>(369.9-385.9) | 335.4<br>(332.3-341.0) | 336.5<br>(332.3-339.5) |
| peak footprint, MB | 361.1<br>(352.5-365.1) | 379.6<br>(376.4-393.0) | 361.2<br>(357.8-375.8) | 370.9<br>(360.8-374.5) |

## Notes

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

