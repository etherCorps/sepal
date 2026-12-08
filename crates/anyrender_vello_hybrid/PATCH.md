# Patched copy of anyrender_vello_hybrid 0.11.0

This is the crates.io source of `anyrender_vello_hybrid` 0.11.0 (MIT OR
Apache-2.0, https://github.com/DioxusLabs/anyrender), the renderer Blitz draws
windows with, with fourteen changes. `crates/host/Cargo.toml` swaps it in through
`[patch.crates-io]`. All are marked `sepal patch`.

## The changes

**1. The glyph atlas is on.** `src/scene.rs`, `draw_glyphs`, and the switch in
`src/lib.rs` (`glyph_cache`, `set_glyph_cache`): `vello_gpu` can rasterise a
glyph once into an atlas and reuse it (`.atlas_cache(true)` on a glyph run).
Upstream does not ask for that, so every glyph on the page is rasterised again
for every frame. On a page of ordinary text that was half of the work of
painting a frame.

Measured on the shadcn example while its Skeleton pulses, 4 s sampled at
1 ms: time in `paint_scene` 290 ms without the atlas, 143 ms with it.

The text is not pixel-identical: about 5500 pixels of a 900 × 700 page differ
by more than 8/255, none by more than 64, all on glyph edges. Enlarged, the
two cannot be told apart. If text looks wrong on some machine, run the host
with `SEPAL_GLYPH_CACHE=0`, which calls `set_glyph_cache(false)`.

**2. Drawing without a window.** `src/offscreen.rs`, exported as
`render_to_rgba`: draws a scene into a texture with the same renderer and
reads the pixels back. Upstream can only draw into a window surface. It is
how the first change was checked, and how to look at what the window's
renderer produces from a terminal:
`cargo run --features screenshot --example drive -- <app dir> gpushot:out.png`
in `crates/host`. It needs a GPU, so no test depends on it.

With the atlas off, its output matches the CPU renderer used for screenshots
and tests to within 2/255 per channel.

**3. Layers as large as the window.** `src/window_renderer.rs`,
`render_settings()`, used by `VelloHybridRendererOptions::default()` and so by
the window and by `render_to_rgba`: vello_gpu caps the textures it draws
layers into at 4096 px (`LayersConfig::max_texture_size`). A layer the size of
the window, such as a Dialog's dimmed backdrop, is 5132 px wide in a
full-screen window on a 5K display at 2x, so the frame failed and `render`
panicked with `IntermediateTexture(TooLarge { .. })`. The patch asks for
`u16::MAX`, which vello_gpu clamps to the device's own limit (16384 on an M4).
A window larger than the device allows still fails. Reproduce with
`drive -- ../../examples/router-dom-probe/dist 5200x2800 click:#open-dialog
time:0.5 gpushot:out.png` in `crates/host`.

**4. Small atlas pages.** `src/window_renderer.rs`, `render_settings()`:
the atlas that holds cached glyphs (change 1) and images defaults to pages of
4096 x 4096, 64 MB each, the first allocated with the first cached glyph. A
page of text needs a few hundred glyphs, so it sat mostly empty. Pages are now
1024 x 1024 (4 MB), added as they fill; 128 of them hold as much as the
default's 8. Measured on the Tracker (1200x800 window on a 2x display, a
clock repainting once a second, `footprint`): 448 MB with 4096 pages, 383 MB
with 2048, 371 MB with 1024, the same as with no glyph atlas at all.

**5. Images larger than an atlas page get a texture of their own.**
`src/scene.rs`, `ImageManager::image_source` and `OwnTexture`; their textures
are bound with the app's in `window_renderer.rs` and `offscreen.rs`. vello_gpu's
`upload_image` unwraps the atlas allocation, so an image larger than a page
panicked the renderer (`TextureTooLarge`): with change 4 any image over 1024 px,
before it any over 4096 px. Such an image is now written to its own texture
and drawn as an external texture at its natural size. One larger than the
device's texture limit is not drawn. Images up to a page still go to the
atlas. Checked with a 4500 x 300 PNG as a CSS background: `gpushot:` matches
`shot:` except on glyph edges, and 1024 and 1025 px images both draw.

**6. Repaint only what changed.** `src/damage.rs` (new), the recording mode of
`VelloHybridScenePainter` (`recorder`, `src/scene.rs`) and `render` in
`src/window_renderer.rs`. Each frame's drawing commands are recorded (anyrender's
`recording::Scene`), compared in order with the last frame's (Myers' diff), and
only the commands that touch the region whose commands changed are drawn, moved
so the region's corner is the scene's origin and placed with vello_gpu's root
offset (its PATCH.md, change 2), over the last frame, kept in a texture of
its own (change 9; `TargetInit::SrcOver`). A frame that changes nothing on
screen draws nothing and returns at once; `skipped_last_frame()` says so.
Presenting is what paced the redraw loop (it waits for a drawable), and
something animating without changing pixels asks for a redraw after every
frame, so the caller has to put the next redraw off itself: the host does, to
the next 60 Hz frame, waiting in the OS (`defer_redraw` in its `window.rs`).
Waiting here instead held up input behind every skipped frame. Full repaints:
first frame, resize, new surface, `repaint_all()` (the host calls it when the
window comes on screen: macOS drops a frame presented before that), over 500
changed commands, or a region over half the window. Commands drawn
from an app-registered texture count as changed every frame. Commands with an
empty box are left out (blitz-paint emits border paths whose points are all
NaN; they draw nothing and never compare equal). A layer with a filter is
one unit: blitz-paint widens its clip by how far the filter
reaches, and every command inside takes that clip as its box, since a change to
any of them changes the filter's output past their own boxes (a drop shadow
whose colour changed left its old shadow behind). A region that touches such a
layer grows to all of it, since drawing part of a filter's input gives a
different output at the cut (a hover next to a shadow erased the part of the
shadow inside the region). A backdrop filter does not make such a unit
(change 14): what a backdrop layer shows is kept blurred whole, and a change
beneath it grows by the blur's reach into the layer instead; as a unit, every
change under the Tracker's dialog overlay (`backdrop-blur-xs` over the whole
window) was a full repaint.

Partial frames rely on an opaque base colour: the region is drawn
`SrcOver` the last frame, starting with the base colour's fill, which covers
what was there. A window with a transparent base colour would blend the new
region over the old one; it would have to clear the region first. Partial frames draw without
the depth buffer (clearing and storing a window-sized one costs more than the
overdraw it saves there). `SEPAL_DAMAGE=0` turns it off, and with it
backdrop filters (change 14), which are drawn from the recorded frame;
`SEPAL_BACKDROP=0` draws no backdrop filters and keeps damage tracking;
`SEPAL_TRACE=1` prints each frame's damage.

Measured on the Tracker (release, 1200x800 at 2x, GPU time from the driver's
per-client `accumulatedGPUTime`): a clock repainting once a second 29 -> 18 ms
over 20 s, the New issue dialog 103 -> 68 ms, switching four views 97 -> 69 ms,
Show all and scrolling 583 -> 269 ms GPU and 2.5 -> 1.9 s CPU. Cost: the
kept frame, ~15-20 MB. Window captures of seven states (list, hover,
dialog open and closed, Board, Insights, list again) match a full repaint
exactly or within 1/255 on a few dozen antialiased edge pixels of what changed
(vello reaches them through a different path in a small scene); a partial frame
starts from the opaque background fill, so that does not accumulate.

On this GPU the cost of a frame is mostly per command buffer (~0.15 ms each at
the clocks an idle app runs at), not per pixel or per pass; wgpu submits about
five a frame (pending writes, two for the passes, the copy to the surface,
transitions). That, not drawing, is most of what a partial frame still costs.

**7. A switch for the depth buffer.** `src/window_renderer.rs`,
`depth_texture()`: `SEPAL_DEPTH=0` draws without vello_gpu's depth
buffer (Depth32Float on Apple GPUs, 15 MB at 2400x1600), in paint order. On by
default. It cannot be memoryless (which would cost no memory): vello_gpu draws
all opaque strips first, in a pass of their own, and later passes load that
depth to keep alpha strips hidden behind them, so it has to outlive a pass.
Partial frames (change 6) already draw without it. Measured on the Tracker
(release, 1,000 issues, 2 runs each, the compare harness): without it, 15-17
MB less GPU memory and ~14 MB less RAM in every scenario; GPU time the same
within noise for the clock, the New issue dialog and view switches (mostly
partial frames), but Show all + scrolling 533 -> 768 ms (+44%, ~0.6 ms more
per full repaint). Kept on until scrolling stops being full repaints.

**8. A check mode for damage tracking.** `src/window_renderer.rs`,
`verify_frame` and `draw_region`, and `damage::verify()`:
`SEPAL_DAMAGE=verify` draws every frame that was not drawn in full a
second time, in full, into a texture of its own (the window's renderer, so the
same glyph atlas and settings), reads both back and prints a `[verify]` line
per frame: `same as a full repaint (largest difference N/255)`, or `DIFFERS`
with how many pixels differ by more than 2/255, the rectangle they are in, and
every command drawn there. The kept frame gets `COPY_SRC` for it. Reading back
is a blit, so this mode costs the driver memory change 1 of wgpu-hal avoids,
and a frame takes tens of milliseconds more: for checking, never for measuring.

**9. The kept frame is ours, copied to the surface in the frame's submit.**
`src/window_renderer.rs`, `SurfaceCopy` and `Kept`: with damage tracking
(change 6) the last frame used to be kept in wgpu_context's intermediate
texture, which `maybe_blit_and_present` copies to the surface with wgpu's
`TextureBlitter`, in a submit of its own and in a pass that loads the surface
texture; a surface texture is new every frame, so wgpu cleared it first, in a
full-window pass of its own. The renderer now owns the kept frame (created on
resume and resize) and copies it to the surface texture at the end of the
frame's own command encoder, in a pass that clears instead of loading. The
surface is created without an intermediate texture on Apple (elsewhere, a
`PostMultiplied` surface still has one, for its alpha conversion).

A clock tick is one submit of 3 command buffers plus the present, 5 render
passes instead of 6, and no full-window clear. Measured against the code
before it in one interleaved session (compare harness, 1,000 issues, 3 runs
each): switching views 61.9 -> 39.4 ms GPU and 382 -> 340 ms CPU; the clock,
the New issue dialog and scrolling the same within noise. Window captures of
seven states (list, hover, New issue open and closed, Board, Insights, list
again) match `SEPAL_DAMAGE=0`.

**10. The kept frame and the depth buffer are let go when idle.**
`src/window_renderer.rs`, `release_due()`, `release_if_idle()` and the start of
`render`: two seconds after the last frame presented, the kept frame (change 9)
and the depth buffer (2400x1600 each, 15 MB each) are dropped; the next frame
makes them again and is drawn in full, as nothing keeps the last frame any
more. The host wakes for it once, with a `ControlFlow::WaitUntil` at
`release_due()` that every new frame moves on: one wake-up after a burst of
frames, none after it. (It first released on whatever woke the loop next, so a
window that nothing woke kept them.)
The same release ends a live resize's way of presenting, inside the window's
transaction, and lets go of its third drawable (wgpu-hal change 4,
`end_live_resize`): macOS only.

Measured against the build before it, interleaved (compare harness, 1,000
issues, 3 runs each): idle, RAM 119 -> 88 MB and GPU memory 59 -> 28 MB at the
end, RAM 5 s after load 124 -> 94 MB in every scenario; the first wake-up in
the bench Tracker is its own toast timer, 5 s after start. A window shown again
after it repaints correctly (captures match `SEPAL_DAMAGE=0`).

**11. A layer that only groups is drawn as a clip.** `src/damage.rs`,
`grouping_only`, used by `replay`: a layer with alpha 1, normal blending, no
filter this renderer draws and nothing inside it blended other than normally
composites exactly like its contents drawn directly, so it is pushed as a clip
path, without a layer. A backdrop filter does not stop it (change 14): the
blurred backdrop is drawn first inside the clip, which at alpha 1 is the
same. A child with a
blend mode is what makes the difference: in a group it blends with what the
group drew, without one with everything beneath (`a_group_with_a_blended_child_
keeps_its_layer`: a multiply child over a coloured page, 1,024 of 1,024 pixels
different when its group became a clip; now the group stays a layer and the
pixels match). Deciding that needs the whole frame, so it is done when a
recorded frame is replayed, that is with damage tracking (change 6); without it
every layer is drawn as a layer, as upstream. blitz-paint never emits a blend
mode (CSS `mix-blend-mode` is not implemented), so in a Blitz page the case
does not arise today.
vello_gpu sizes its layer texture for the largest layer of a frame: the
Tracker's dialog overlay, a layer only because it has `backdrop-filter`, made
it 2400x1600 (15 MB) for as long as the dialog was open. Window captures with
the dialog open are identical before and after (0 pixels differ).

Until change 14 this and change 6 counted a backdrop filter only while one
check, `filters::BACKDROP_FILTERS_DRAWN`, said backdrop filters were drawn.
Change 14 draws them by composition, which needs neither rule, and the check
is gone.

Measured against the code before it, interleaved (compare harness, 1,000
issues, 3 runs each): New issue dialog 123 -> 78 ms GPU, 350 -> 326 ms CPU;
scrolling 622 -> 574 ms GPU; the clock and view switches the same within
noise. With the dialog open, wgpu's textures and buffers 53.6 -> 39.6 MB
(`compare/results/dialog-memory.md`).

**12. The device and the pipelines are made before the window.**
`src/window_renderer.rs`, `prepare` and the start of `resume` (the `Prepared`
struct, the `prepared` field): `prepare` makes the wgpu device (an adapter
requested without a surface) and the renderer's pipelines on a thread while
the app starts. The first `resume` makes the surface on the UI thread, as
before, then offers the prepared device to `find_compatible_device_handle`,
which checks that it supports the surface; if it is the device taken, the
prepared renderer is used, and anything else falls back to making both there,
as upstream. The pipelines are made for a 1x1 target: the first frame sets
the real size (`maybe_update_config_buffer`). The host calls `prepare` at the
start of `window::run`.

Measured on the bench Tracker, bundled, 5 launches each: the host's
`can_create_surfaces` (making the window, the first layout, the renderer)
took 39.5 ms instead of 52.8, and the window was visible 15 ms sooner. That
is more than the device and the pipelines took inside `resume` when timed
there (~8.5 ms); the rest was not broken down.

**13. A filter that draws nothing makes no filter layer.** `src/filters.rs`,
`draws_filter` (exported), used by `convert_filter` and by `src/damage.rs`
(`is_filter_layer`, `grouping_only`). tw-animate-css's `enter` and `exit`
keyframes write `filter: blur(var(--tw-enter-blur, 0))`, so every element
they animate (the overlay and the content of every shadcn Dialog, Popover,
Select and Tooltip) was a filter layer for as long as it animated: two filter
passes a frame each, and for damage tracking a unit that a change anywhere
in it repainted whole. A blur of radius 0 and an offset of (0, 0) draw
nothing, and neither does a filter this renderer cannot draw (it draws a
filter's first node only, and no colour matrices); `draws_filter` says no
for those, and the layer is pushed without its filter. blitz-paint still
pushes the layer, so the element keeps its stacking context (and its
opacity); with damage tracking, a layer left with alpha 1 and nothing else
is drawn as a clip (change 11). Tests: `filters::tests` and
`damage::tests::a_filter_that_draws_nothing_makes_no_filter_layer` here
(`cargo test -p anyrender_vello_hybrid --lib` in `crates/host`), and in
`crates/host/tests/animations.rs` an enter animation that draws no filter, a
blur-in that draws one in every frame until its radius reaches 0, and a
`z-index: -1` child of a `blur(0)` element that still paints over its
background (on the CPU, and on the GPU where there is one).

Measured on the Tracker (compare harness, scenario 12, the New issue dialog
opened and closed ten times, interleaved, 3 runs each, GPU from the driver;
`compare/results/identity-filters.md`): a frame of the dialog's animations
5.0 -> 2.9-3.0 ms of GPU, 18.5 -> 12.8 command buffers, no filter pass; the
scenario 960 -> 676 ms of GPU; the app's peak footprint 395 -> 359 MB.

**14. `backdrop-filter`, drawn by composition.** `src/backdrop.rs` (new),
`src/damage.rs` (`DamageTracker::diff` and `backdrops`, `replay`'s blurred
backdrops, `grouping_only`, `is_filter_layer`), `src/window_renderer.rs`
(`render`, `set_size`, `release_if_idle`, `draw_region`, `verify_frame`),
`src/filters.rs` (`BACKDROP_FILTERS_DRAWN`, gone), and `src/offscreen.rs`
(split into `Offscreen`, which tests draw through the same
`backdrop::Canvas` as the window, in RGBA or the window's BGRA). vello_gpu
has no backdrop filters, so for each backdrop layer what is painted before
it is drawn into a texture of its own, blurred into another that reaches
past it by the blur's reach (`backdrop::reach`, from vello's own blur
plan), filled past the window's edges with the first one mirrored, and
drawn at the start of the layer, inside it, so the layer's opacity fades it
as in a browser. Drawn: a layer whose backdrop filter's first function is a
blur, with normal blending and no filter of its own that draws, inside
layers that only clip or group (`backdrop::find`). One inside an opacity
below 1, a filter, a blend mode or another backdrop layer (a backdrop root
in a browser) is drawn without its backdrop, as before; so is everything
with `SEPAL_BACKDROP=0`, and without damage tracking (`SEPAL_DAMAGE=0`),
whose recorded frame this needs. Checked against a
Gaussian blur on the CPU with mirrored edges
(`backdrop::tests::a_backdrop_blur_matches_a_reference_with_mirrored_edges`:
1.6/255 at most, 0.27 on average, at opacity 1 and 0.5).

A change underneath is drawn into the first texture over its region only,
aligned as damage is (`damage::ALIGN`), and blurred again over that region
grown by the reach (`Kept::reblur`): from an input grown by the reach once
more, with origins on the blur's downscaled grid, in an isolated clip layer
of vello_gpu's own (`Scene::push_clip_layer`), which clips the blur's output
and not its input. A clip path (anyrender's `push_clip_layer`) is drawn
again inside a filter layer and cuts its input; vello_gpu draws a filter's
input only 3 sigma past the scene (24 px for sigma 8, against a reach of
40). `backdrop::tests::a_partial_reblur_equals_a_full_one`: for a change in
the middle, one at the window's edge and one off the pixel grid, the blur
of a part equals the whole blur's to the bit; the first texture is the full
repaint's to the bit, but for the antialiased edge off the grid, 1/255
apart, as in damage tracking's own partial repaints. Without the clip layer
the part is 23/255 off, with a clip path 27, off the grid 2.

In a window (`backdrop::Backdrops`, from `render` after the frame is
recorded and diffed, each texture drawn in a submit of its own before the
frame's): every eligible layer is drawn, each from what is painted before
it, earlier backdrops included. Its textures cover the layer, not the
window (`Found::areas`): the blurred one the layer inside the window, on
the blur's grid, grown by the reach; the other that grown once more, inside
the window, on damage's grid. A frosted header of 48 px at 2x
(`backdrop-blur`, sigma 16, reach 80) keeps 2400x184 and 2560x264 (about
4.5 MB) instead of two window-sized textures (about 33 MB). A layer is the
same from frame to frame if its area and blur are (`backdrop::pair`). A
new, moved or resized one (the window resized) is drawn in full into
textures it does not outgrow, its own or a gone layer's (`Kept::fits`,
`refit`), and gets new ones only when it does; textures no layer took are
let go (a dialog that closes), and `release_if_idle` lets all of them go.
Textures larger than their layer hold it from (0, 0), and the blur reads
`beneath` as that sub-rectangle (`ImageSource::external_texture`'s
region), so its mirroring is at the window's edges, not the texture's:
read whole, a shrunk window came out 68/255 off at its edges. The textures
are made in the renderer's format, which its pipelines are made for (BGRA
in a window): a texture of another format cannot be drawn into, "wgpu
error: Validation Error".

The blurred backdrop fills the element's border box. blitz-paint clips the
layer to the border box's bounding rectangle, so the rounded box comes from
the layer's first command (`Draw::paint`): the background colour's fill,
or with background images only their clip, when it covers the same box
(`background-clip: border-box`, the default). An element with a
transparent background and no image keeps a rectangular backdrop.

Damage (`DamageTracker::diff`): what changed before a layer (commands gone
before it in the last frame, new before it in this one, an earlier backdrop
layer's drawing, all grown to whole filter layers) is what its first
texture draws again, aligned as damage is; the blurred one is drawn again
over that change grown by the reach, on the blur's grid, and that part of
the layer is repainted. A change painted after the layer, or out of the
blur's reach, repaints only its own box. A backdrop layer is no filter
unit (change 6) and does not stop a group being drawn as a clip (change
11).

Tests (`backdrop::tests`, through a `Window` that draws as `render`
does): a header along the top edge and a card in the middle keep textures
of their own size and come out within 1.9/255 of a CPU Gaussian blur of the
whole window, mirrored at its edges; a header and a dialog overlay in one
frame within 1.7/255, the overlay's backdrop being the page with the header
frosted, and after a change under the header the frame drawn in part is the
fresh window's to the bit; resizing with the overlay open, in BGRA,
smaller, back and larger, keeps the textures until the layer outgrows them
and draws as a fresh window of each size, to the bit; a rounded frosted
card is blurred inside its corners and not outside (0/255 from the page at
a corner, where a rectangle is 107 off); a frame without the overlay lets
its textures go; damage reaches 40 px into a card from a box 20 px from it, and
not at all from a box 90 px away or painted after the card. GPU tests say
"skipped, no GPU" without one and "skipped, software GPU" on llvmpipe,
lavapipe or WARP (`Offscreen::for_tests`), where tolerances measured here
need not hold.

Measured on the Tracker (`compare/results/backdrop-filter.md`, compare
harness, interleaved, 3 runs; `SEPAL_BACKDROP=0` on the same binary draws as
main to within the spread): the New issue dialog opened and closed ten times
649 -> 932 ms of GPU, CPU +17%, peak footprint 358 -> 434 MB; scrolling the
whole list under a frosted 92 px header 647 -> 1,300 ms of GPU, CPU +26%;
typing in the open dialog blurs nothing again.

Where the memory goes (`backdrop::tests::memory_of_a_blur`, a probe run by
hand, 2400x1600): at rest a blur holds its kept textures and nothing else
(after 3 s, a dialog's 69 MB of graphics against a header's 43, as 32 MB
against 5.3 of textures). While frames are drawn, each blur adds vello_gpu's
two intermediate textures for its filter layer, at the blurred input's size
with padding (2544x1740, 35.4 MB, for a dialog; 2088x512, 8.6 MB, for a
header), which the next window frame drops (vello_gpu shrinks them when a
frame needs a quarter of the area), and the Metal driver holds freed memory
1-3 s before giving it back. Scrolling under a header makes and drops those
two textures every frame. In the probe a frame of that scrolling costs this
thread 7.1 ms against 5.5 with a plain header: drawing what is under it
again about 1.0 ms, the blur 0.34, the window's frame 0.3
(`cpu_of_scrolling_under_a_header`).

## The marker

A `sepal patch` of its own, not counted among the changes above. `build.rs`, new (upstream has no build script), prints:
`cargo:patched=18`, the revision of the patches above. `Cargo.toml`
gives the crate that build script and `links = "sepal-anyrender-vello-hybrid"`, so the line
reaches the `sepal` crate's build script as `DEP_SEPAL_ANYRENDER_VELLO_HYBRID_PATCHED`.
`crates/host/build.rs` (`PATCHED`) checks it: a build against the stock
crate from crates.io, which has neither, or against another release's
copy, at another revision, stops there and names the `[patch.crates-io]`
line to add. Without it, an app's own build (`native/`, which has to carry
the patch lines itself) would quietly compile against the stock crate and
lose every change above.

**It changes with the patches.** Raise the revision by one whenever
anything in the patches above changes: a change added, dropped or edited,
or all of them carried over to a new upstream version when Blitz is
upgraded. Set it in this crate's `build.rs` and in `crates/host/build.rs`,
in the same commit. It is not the number of changes: an edited change
keeps the count, and an app whose `sepal` resolves to a newer 0.x.y while
its patch lines still point at an older tag would build against the old
code without a word. The first revision, 12, was the count of changes on
29 Nov 2026.

## Updating

Do not edit anything else here. To move to a new version, replace the
directory with that version's source and reapply the six changes (search for
`sepal patch`; `offscreen.rs` is new as a whole).
