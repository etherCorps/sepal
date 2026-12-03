//! CSS animations, and the transitions around them. An element whose
//! `transition-duration` is set (shadcn's `duration-100` sets it, and leaves
//! `transition-property` at `all`) must not start a transition when one of
//! its animations ends: the animation's values are not the element's
//! (blitz-dom patch 16, crates/blitz-dom/PATCH.md). Tracker item
//! dialog-draws-too-long: the New issue dialog drew for 100 ms more after
//! each open.
//!
//! A filter that draws nothing (`blur(0)`, which tw-animate-css's `enter`
//! and `exit` leave on whatever they animate) makes no filter layer in the
//! window's renderer, though the element keeps its stacking context
//! (anyrender_vello_hybrid patch 13, its PATCH.md).
//!
//! Uses the shadcn example's bundle for its DOM layer, with a stylesheet of
//! its own. Build the bundle first: `pnpm run build` in the repository root.

use std::path::Path;

use anyrender::recording::RenderCommand;
use anyrender_vello_hybrid::draws_filter;
use blitz_dom::NodeId;
use sepal::SvelteDocument;
use sepal::screenshot::{record, render_rgba};

const SHADCN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/shadcn/dist");

/// The window's frames: a style pass every 1/75 s, as on the display these
/// were measured on. The last pass while an animation runs is then short of
/// its end, which is where the trouble was.
const FRAME: f64 = 1.0 / 75.0;

const CSS: &str = "
    body { margin: 0; background: white }
    #box { width: 40px; height: 40px; background: rgb(0, 0, 255); opacity: 1; transition-duration: .1s }
    #box.from-only { animation: from-only .1s linear }
    #box.from-to { animation: from-to .1s linear }
    #box.forwards { animation: to-half .1s linear forwards }
    #box.both { animation: to-half .1s linear both }
    #box.dim { opacity: .4 }
    #box.enter { animation: enter .1s linear }
    #box.blur-in { animation: blur-in .1s linear }
    #box.still { filter: blur(0) }
    .fade { --tw-enter-opacity: 0; --tw-enter-scale: .95 }
    .under { position: relative; z-index: -1; width: 20px; height: 20px; background: rgb(255, 0, 0) }
    @keyframes from-only { from { opacity: 0; transform: scale(.5); filter: blur(4px) } }
    @keyframes from-to { from { opacity: .2; transform: scale(.5) } to { opacity: 1; transform: none } }
    @keyframes to-half { to { opacity: .5 } }
    @keyframes enter {
        from {
            opacity: var(--tw-enter-opacity, 1);
            transform: scale3d(var(--tw-enter-scale, 1), var(--tw-enter-scale, 1), var(--tw-enter-scale, 1));
            filter: blur(var(--tw-enter-blur, 0));
        }
    }
    @keyframes blur-in { from { filter: blur(8px) } }
";

/// A `#box` with `class`, whose animation starts with the next style pass.
/// `then` runs in a timer when the animation ends, in the pass that ends it.
fn start(class: &str, then: &str) -> (SvelteDocument, NodeId) {
    let (doc, node) = page(class, then);
    assert!(running(&doc, node), "the animation started");
    (doc, node)
}

/// A `#box` with `class`; `then` runs in a timer 100 ms on.
fn page(class: &str, then: &str) -> (SvelteDocument, NodeId) {
    let mut doc = SvelteDocument::with_css(Path::new(SHADCN), CSS)
        .expect("run `pnpm run build` in the repository root first");
    doc.layout(200, 200);
    doc.js()
        .eval_string(&format!(
            "(() => {{
                document.body.textContent = '';
                const box = document.createElement('div');
                box.id = 'box';
                box.className = {class:?};
                document.body.appendChild(box);
                setTimeout(() => {{ {then} }}, 100);
                return '';
            }})()"
        ))
        .unwrap();
    doc.settle();
    doc.resolve();
    let node = doc.query("#box").unwrap();
    (doc, node)
}

fn running(doc: &SvelteDocument, node: NodeId) -> bool {
    doc.base().animations_end(node).is_some()
}

fn opacity(doc: &SvelteDocument, node: NodeId) -> f32 {
    let base = doc.base();
    let style = base.get_node(node).unwrap().primary_styles().unwrap();
    style.get_effects().opacity
}

/// Frames until nothing runs on the box; how many it took.
fn frames_until_still(doc: &mut SvelteDocument, node: NodeId) -> usize {
    for frame in 1..=60 {
        doc.wait(FRAME);
        if !running(doc, node) {
            return frame;
        }
    }
    panic!("still animating after 60 frames");
}

/// The colour drawn at the box's corner, inside it: the scale of
/// `from-only` would have moved its edge 10 px in.
fn corner(doc: &mut SvelteDocument) -> (u8, u8, u8) {
    let (pixels, width, _) = render_rgba(doc, 200, 200, 1.0);
    let at = ((2 * width + 2) * 4) as usize;
    (pixels[at], pixels[at + 1], pixels[at + 2])
}

/// 100 ms is the eighth frame: nothing may run after it.
const LAST: usize = 8;

/// In the frame drawn now: the layers that have a filter, and how many of
/// those filters draw anything, which is what makes the window's renderer
/// draw a filter layer and run its filter passes.
fn filter_layers(doc: &mut SvelteDocument) -> (usize, usize) {
    let frame = record(doc, 200, 200, 1.0);
    let filters: Vec<_> = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            RenderCommand::PushLayer(layer) => layer.filter.clone(),
            _ => None,
        })
        .collect();
    let drawn = filters.iter().filter(|filter| draws_filter(filter)).count();
    (filters.len(), drawn)
}

#[test]
fn an_animation_from_its_first_keyframe_ends_without_a_transition() {
    let (mut doc, node) = start("from-only", "");
    assert_ne!(
        corner(&mut doc),
        (0, 0, 255),
        "scaled and faded while it runs"
    );
    assert_eq!(frames_until_still(&mut doc, node), LAST);
    assert!(!doc.base().is_animating());
    assert_eq!(opacity(&doc, node), 1.0);
    // Drawn as the element is: opaque, full size, not blurred.
    assert_eq!(corner(&mut doc), (0, 0, 255));
}

#[test]
fn an_animation_that_ends_on_the_elements_value_ends_without_a_transition() {
    let (mut doc, node) = start("from-to", "");
    assert_eq!(frames_until_still(&mut doc, node), LAST);
    assert!(!doc.base().is_animating());
    assert_eq!(opacity(&doc, node), 1.0);
}

/// Filled forwards, an animation holds its last keyframe after it ends,
/// whatever this patch does to animations that are not.
#[test]
fn filled_animations_keep_their_last_keyframe() {
    for class in ["forwards", "both"] {
        let (mut doc, node) = start(class, "");
        assert_eq!(frames_until_still(&mut doc, node), LAST, "{class}");
        assert_eq!(opacity(&doc, node), 0.5, "{class}");
        // And keep holding it through a later style pass.
        doc.wait(0.2);
        assert_eq!(opacity(&doc, node), 0.5, "{class}");
    }
}

/// A change of the element's own value in the pass where the animation
/// ends is a change: it transitions, from the value the element had.
#[test]
fn a_change_in_the_pass_an_animation_ends_still_transitions() {
    let (mut doc, node) = start(
        "from-only",
        "document.getElementById('box').className = 'from-only dim';",
    );
    for _ in 0..LAST {
        doc.wait(FRAME);
    }
    assert!(running(&doc, node), "the change transitions");
    // From 1, the element's value before the change; not from the
    // animation's last frame.
    let first = opacity(&doc, node);
    assert_eq!(first, 1.0, "starts at 1");
    let frames = frames_until_still(&mut doc, node);
    assert!((7..=9).contains(&frames), "a 100 ms transition: {frames}");
    assert_eq!(opacity(&doc, node), 0.4);
}

/// The colour the window's renderer draws at the box's corner, as
/// `corner` does on the CPU, or `None` without a GPU. The CPU renderer
/// draws no filters at all, so a blur can only be seen here.
fn gpu_corner(doc: &mut SvelteDocument) -> Option<(u8, u8, u8)> {
    let drawn = anyrender_vello_hybrid::render_to_rgba(200, 200, |painter| {
        blitz_paint::paint_scene(painter, &mut doc.base_mut(), 1.0, 200, 200, 0, 0)
    });
    match drawn {
        Ok(pixels) => {
            let at = (2 * 200 + 2) * 4;
            Some((pixels[at], pixels[at + 1], pixels[at + 2]))
        }
        Err(error) => {
            eprintln!("no GPU ({error}): the GPU check is skipped");
            None
        }
    }
}

/// tw-animate-css's `enter` writes `filter: blur(var(--tw-enter-blur, 0))`.
/// The box animates as a layer with a filter, as before, but the filter
/// draws nothing, so the window's renderer makes it no filter layer. (At
/// opacity 0, its first frame, the box is not drawn at all.)
#[test]
fn an_enter_animation_draws_no_filter_pass() {
    let (mut doc, node) = start("enter fade", "");
    let mut frames = 0;
    while running(&doc, node) {
        let visible = (frames > 0) as usize;
        assert_eq!(filter_layers(&mut doc), (visible, 0), "frame {frames}");
        doc.wait(FRAME);
        frames += 1;
    }
    assert_eq!(frames, LAST);
    assert_eq!(filter_layers(&mut doc), (0, 0));
}

/// A blur that animates to 0 is drawn in every frame until it ends: its
/// last frame before the end, at 93 ms, still blurs by about half a pixel.
#[test]
fn a_blur_in_animation_blurs_while_its_radius_is_above_0() {
    let (mut doc, node) = start("blur-in", "");
    if let Some(colour) = gpu_corner(&mut doc) {
        assert_ne!(colour, (0, 0, 255), "blurred at the start");
    }
    let mut frames = 0;
    while running(&doc, node) {
        assert_eq!(filter_layers(&mut doc), (1, 1), "frame {frames}");
        doc.wait(FRAME);
        frames += 1;
    }
    assert_eq!(frames, LAST);
    assert_eq!(filter_layers(&mut doc), (0, 0));
    if let Some(colour) = gpu_corner(&mut doc) {
        assert_eq!(colour, (0, 0, 255), "sharp once it ends");
    }
}

/// `filter: blur(0)` draws nothing, and the element still makes a stacking
/// context, as with any filter: a child with `z-index: -1` paints over the
/// box's background, not under it. Checked on the CPU, and with the window's
/// renderer when there is a GPU.
#[test]
fn a_filter_that_draws_nothing_still_makes_a_stacking_context() {
    let under = "document.getElementById('box').appendChild(Object.assign(document.createElement('div'), { className: 'under' }))";
    for (class, colour) in [("still", (255, 0, 0)), ("", (0, 0, 255))] {
        let (mut doc, _) = page(class, "");
        doc.js().eval_string(&format!("{under}; ''")).unwrap();
        doc.settle();
        doc.resolve();
        assert_eq!(
            filter_layers(&mut doc),
            ((class == "still") as usize, 0),
            "{class:?}"
        );
        assert_eq!(corner(&mut doc), colour, "{class:?}, on the CPU");
        if let Some(drawn) = gpu_corner(&mut doc) {
            assert_eq!(drawn, colour, "{class:?}, on the GPU");
        }
    }
}
