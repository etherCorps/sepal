# Patched copy of wgpu-hal 30.0.2

This is the crates.io source of `wgpu-hal` 30.0.2 (MIT OR Apache-2.0,
https://github.com/gfx-rs/wgpu), with four changes, in its Metal backend only.
`crates/host/Cargo.toml` swaps it in through `[patch.crates-io]`. All of it is
marked `sepal patch`.

## The changes

**1. Clears and uploads in render passes, not blits.** `src/metal/render_copy.rs`
(new), and hooks in `src/metal/command.rs` (`clear_buffer`,
`copy_buffer_to_buffer`, `copy_buffer_to_texture`, `render_copy_encoder`),
`src/metal/device.rs` (`create_texture`) and `src/metal/mod.rs`
(`AdapterShared`).

On Apple GPUs the driver commits about 120 MB the first time a process runs a
render pass, and about 80 MB more the first time it runs any blit or compute
work, for as long as frames are drawn (it is reclaimed 1-2 s after the last
one). Measured with plain Metal programs, outside wgpu: a 16x16 clear costs the
120 MB whatever the target size, and adding one 512 KB `fillBuffer` or one tiny
compute dispatch to it costs the 80 MB. wgpu does blit work all the time:
every `Queue::write_buffer` and `write_texture` is a copy from a staging buffer,
and resources are zero-initialised with `fillBuffer` and copies. A window that
never needs a blit paid for one.

The same work done in render encoders does not trigger it (also measured):
buffer words are written by a vertex function with rasterization off
(`copy_words`, `zero_words`, 32 words per vertex: one per vertex cost
measurably more, 1 to 128 measured the same), and texels by a fragment function that reads the
source buffer, drawn over the region (`to_rgba8unorm`, `to_rgba32uint`, the two
formats vello_gpu uploads to). It stays on the GPU timeline, in order with
everything else in the command buffer; doing the copies on the CPU instead
broke text, because a texture's zero-initialisation then landed after the
glyphs written into it. Textures of those formats that are copied into get the
render-target usage so they can be drawn into. Other formats, 3D textures,
texture-to-texture and texture-to-buffer copies still use blits. Apple7 GPUs
(M1) and later only; `SEPAL_GPU_COPIES=blit` turns it off.

Measured on the Tracker (release, bench mode, a clock repainting once a
second, `footprint`): 377 MB with blits, 285 MB without. Window captures of the
Issues list, the New issue dialog, the Board and Insights, and `gpushot:`
renders of an image drawn from the atlas and of one in a texture of its own,
are byte-identical either way.

**2. A log of what each frame asks of the GPU.** `src/metal/gpu_log.rs` (new),
and one call each in `src/metal/command.rs` (`begin_encoding`, `clear_buffer`,
the four copies, `begin_render_pass`, `begin_compute_pass`) and
`src/metal/mod.rs` (`Queue::submit`, `Queue::present`). With
`SEPAL_GPU_LOG=1` every command buffer, render or compute pass (with
its targets' sizes, formats and load/store actions), clear and copy (with its
size, and whether change 1 draws it in a render pass) is printed on stderr as
`[gpu] …`, and so is every submit and present. A frame is what lies between two
presents. Off (the default), it costs one cached check per call. For
measuring, not for shipping builds to read. Every texture and buffer made and
freed is printed too (`+ texture #<address> "<label>": <size> <format>, <n> B
allocated`, `- texture #<address>`; `src/metal/device.rs`), so
`compare/harness/gpu_live.py` can list what is alive at any point of a log.

**3. Empty command buffers are not committed.** `src/metal/command.rs`
(`CommandEncoder::encoded`, set wherever an encoder is opened on the command
buffer, and `end_encoding`), `src/metal/device.rs` (`create_command_encoder`)
and `src/metal/mod.rs` (`CommandBuffer::empty`, `Queue::submit`). wgpu-core
encodes a "Pre Pass" command buffer before every pass, a "Transit" one per
submit and a "PendingWrites" one when there are queued writes; on Metal,
where transitions do nothing, most of these hold nothing, and every committed
command buffer costs GPU time (about 0.15 ms each at the clocks an idle app
runs at). A command buffer nothing was encoded into is now dropped instead of
committed; the fence's signal goes on the last one that is committed, or on a
command buffer of its own when none is, as for an empty submit upstream. It is
counted out of `command_buffer_created_not_submitted` when it is dropped (the
existing `Drop for CommandBuffer`; counting it at submit too wrapped the
counter, and the next `begin_encoding` reported the device lost). A command
buffer handed out through `raw_command_buffer()` counts as used, and with
strict event sync every one does (its relay wait is work).

A clock tick on the Tracker commits 6 command buffers instead of 10. Measured
against the code without it in one interleaved session (compare harness,
1,000 issues, 3 runs each): GPU time the same within noise (clock 14.1 -> 13.4
ms, New issue dialog 67.1 -> 65.8, view switches 62.6 -> 61.9, scrolling 518 ->
546 with runs spread 364-555), CPU time 268 -> 250 ms for the dialog and
unchanged elsewhere. Empty command buffers turned out cheap; it is kept for
the CPU it saves and because change 9 of anyrender_vello_hybrid was measured
on top of it.

**4. Frames presented with the window's new size during a live resize.**
`src/metal/surface.rs` (`acquire_texture`, `configure`, `new`,
`end_live_resize`),
`src/metal/mod.rs` (`Surface::drawables`, and the `present` line of change
2's log). While the user drags a window's edge or corner, each acquire turns
the layer's `presentsWithTransaction` on, and the first acquire after the
drag turns it off again. With it on, `present` (upstream's own branch for
it) waits until the frame's command buffer is scheduled and presents the
drawable inside the current Core Animation transaction.

Such a drawable is held until the transaction commits, and the app's own
redraw (the app hears the new layout and changes the page) can come before
that. With the one drawable on screen and the other waiting, the layer had
none to give (`maximumDrawableCount` is the frame latency plus one: 2), and
`nextDrawable` blocked the UI thread for a second, twice per drag and once
after it. So while resizing the layer may have one more drawable (never
past 3), set before `nextDrawable`; after the drag the count goes back to
what `configure` asked for (kept in `Surface::drawables`), once the first
frame has its drawable, since that frame may still find one waiting.
A lower count does not free the third drawable: Core Animation keeps every
drawable it made (15 MB each at 2400x1600) until the drawable size changes.
`end_live_resize` frees it: the window renderer calls it from its idle
release, two seconds after the last frame (anyrender_vello_hybrid change 10).
After a drag that used the third drawable it sets the drawable size one pixel
taller and back, which drops them all; the window shows what it showed (no
pixel of a window shot changes) and the next frame makes what it needs. It
also turns `presentsWithTransaction` off, should no frame have come after the
drag. It prints `[trace] present: 2 drawables, the third let go (idle
release)`.

Of two drawables presented that way into one Core Animation transaction the
screen shows the first, of three the third, of four the third
(`compare/harness/present_probe.swift`), and AppKit asks for a redraw from
`drawRect:` after every step of a drag, inside the transaction of the frame
just presented: the app's answer to a new size was the frame that got lost (8
of 15 at the end of a drag). The host does not present twice
(`crates/host/src/window.rs`): during a drag at most one frame per run-loop
turn, the app told a new size before the frame is painted, and one frame in
full, presented on its own, when the drag ends
(`NSWindowDidEndLiveResizeNotification`).

Measured on the Tracker (`compare/results/live-resize.md`): bad frames in a
corner drag 101 -> 12 of 338, and none of them the app's frame scaled to
another size; what is left is the whole window, title bar included, scaled
for a frame by the window server. Frames drawn, frames shown, CPU and GPU over
the drag the same; the longest frame 23 -> 31 ms. Window surfaces 46.9 MB
during a drag and until the idle release (31.3 before the change), 15.6 after
it (31.3). In the middle of a drag a frame can still be lost: the last of an
animation's, 3 of 75 stops with a dialog open. Outside a drag nothing changes.

winit draws a frame at the new size inside `viewFrameDidChange`, in the
transaction that carries the window's new size. Presented on its own,
through the command buffer as before, the frame reached the screen before
the window had that size, and the window server scaled it to the old one:
in a corner drag 25-50% of the frames on screen were the next size's frame,
stretched or squeezed by a few points (`compare/results/backdrop-filter.md`,
scenarios 13-15), in every build back to 0.3.0-alpha.1. The window looked
as if it flickered. Off outside a live resize, so no other frame waits to be
scheduled. It asks the window that upstream's occlusion check, just above
it, already looks up on every acquire. With
`SEPAL_TRACE=1` each change of mode is printed (`[trace] present: …`).

## The marker

A `sepal patch` of its own, not counted among the changes above. `build.rs`, upstream's, prints one more line:
`cargo:patched=4`, the revision of the patches above. `Cargo.toml`
gives the crate that build script and `links = "sepal-wgpu-hal"`, so the line
reaches the `sepal` crate's build script as `DEP_SEPAL_WGPU_HAL_PATCHED`.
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
code without a word. The first revision, 3, was the count of changes on
29 Nov 2026.

## Updating

Do not edit anything else here, and do not run `cargo fmt` on the crate (the
patched files were rustfmt-clean upstream, and only the patch was formatted).
To move to a new version, replace the directory with that version's source,
add `render_copy.rs` and `gpu_log.rs` back and reapply the hooks (search for
`sepal patch`).
