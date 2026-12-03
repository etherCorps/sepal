//! sepal patch: repaint only what changed.
//!
//! Each frame's drawing commands are recorded, compared with the last frame's, and
//! only the region whose commands differ is drawn again, over the last frame kept in
//! a texture of its own (`window_renderer`, `Kept`). The comparison needs no knowledge of the
//! document: whatever changes pixels (a hover, a caret, an animation, a loaded image)
//! changes a command. Commands are matched in order (Myers' diff), so a change in one
//! place does not mark everything painted after it.

use anyrender::recording::RenderCommand;
use anyrender::{Paint, PaintRef, PaintScene};
use kurbo::{Affine, Rect, Shape};
use std::sync::OnceLock;

use crate::backdrop::Found;

/// More edits than this between two frames: repaint everything.
const MAX_EDITS: usize = 500;
/// Damage covering more than this share of the window: repaint everything.
const MAX_SHARE: f64 = 0.5;
/// Damage is grown to multiples of these: vello_common's wide tile (256 x 4).
/// change 14: also for what changes under a backdrop layer.
pub(crate) const ALIGN: (f64, f64) = (256.0, 4.0);
const ALIGN_X: f64 = ALIGN.0;
const ALIGN_Y: f64 = ALIGN.1;

/// Whether windows repaint only what changed: on unless `SEPAL_DAMAGE=0`.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SEPAL_DAMAGE").as_deref() != Ok("0"))
}

/// `SEPAL_DAMAGE=verify`: after every frame that was not drawn in full,
/// also draw it in full and compare (`window_renderer`, `verify_frame`). Slow;
/// for checking, never for measuring.
pub(crate) fn verify() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SEPAL_DAMAGE").as_deref() == Ok("verify"))
}

/// `SEPAL_TRACE=1` prints each frame's damage.
pub(crate) fn trace() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SEPAL_TRACE").is_some())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Damage {
    /// Nothing changed on screen.
    None,
    /// Repaint the whole target.
    Full,
    /// Repaint this region, in device pixels, aligned and inside the target.
    Rect(Rect),
}

#[derive(Default)]
pub(crate) struct DamageTracker {
    commands: Vec<RenderCommand>,
    bounds: Vec<Rect>,
    size: (u32, u32),
    valid: bool,
    /// change 14: the frame's backdrop layers, each with what changed under
    /// it since the last frame (`None`: anything).
    backdrops: Vec<(Found, Option<Rect>)>,
}

impl DamageTracker {
    /// The next frame repaints everything: the target was resized or recreated.
    pub(crate) fn invalidate(&mut self) {
        self.valid = false;
    }

    /// Compares `commands` with the last frame's, keeps them for the next frame, and
    /// returns what has to be repainted. `bounds` (one per command) is filled in.
    pub(crate) fn update(&mut self, commands: Vec<RenderCommand>, size: (u32, u32)) -> Damage {
        let bounds = visible_bounds(&commands);
        let window = Rect::new(0.0, 0.0, f64::from(size.0), f64::from(size.1));
        let found = if crate::backdrop::enabled() {
            crate::backdrop::find(&commands, &bounds, window)
        } else {
            Vec::new()
        };
        let (damage, under) = if !self.valid || self.size != size {
            if trace() {
                eprintln!("[trace] damage: full repaint (first frame, or the target is new)");
            }
            (Damage::Full, vec![None; found.len()])
        } else {
            self.diff(&commands, &bounds, window, &found)
        };
        self.backdrops = found.into_iter().zip(under).collect();
        self.commands = commands;
        self.bounds = bounds;
        self.size = size;
        self.valid = true;
        damage
    }

    /// change 14: the backdrop layers of the frame just recorded, each with
    /// what changed under it since the last frame (`None`: anything), for
    /// `backdrop::Backdrops::update`.
    pub(crate) fn backdrops(&self) -> &[(Found, Option<Rect>)] {
        &self.backdrops
    }

    /// The commands of the frame just recorded, and their visible bounds.
    pub(crate) fn current(&self) -> (&[RenderCommand], &[Rect]) {
        (&self.commands, &self.bounds)
    }

    /// What has to be repainted, and for each backdrop layer in `found`
    /// what changed under it.
    fn diff(
        &self,
        commands: &[RenderCommand],
        bounds: &[Rect],
        window: Rect,
        found: &[Found],
    ) -> (Damage, Vec<Option<Rect>>) {
        // Commands that cannot draw (empty box: clipped away, or NaN geometry, which
        // never compares equal) are left out of the comparison.
        let drawing = |commands: &[RenderCommand], bounds: &[Rect]| -> Vec<usize> {
            (0..commands.len()).filter(|&i| bounds[i].area() > 0.0).collect()
        };
        let (old_at, new_at) = (drawing(&self.commands, &self.bounds), drawing(commands, bounds));
        let old: Vec<&RenderCommand> = old_at.iter().map(|&i| &self.commands[i]).collect();
        let new: Vec<&RenderCommand> = new_at.iter().map(|&i| &commands[i]).collect();
        let Some((unmatched_old, unmatched_new)) = unmatched(&old, &new, MAX_EDITS) else {
            if trace() {
                eprintln!("[trace] damage: full repaint (over {MAX_EDITS} commands changed of {})", new.len());
            }
            return (Damage::Full, vec![None; found.len()]);
        };
        if trace() {
            eprintln!(
                "[trace] damage: {} of {} commands gone, {} new",
                unmatched_old.len(),
                old.len(),
                unmatched_new.len()
            );
        }
        // What changed, as (index, where): in the last frame, and in this one.
        let gone: Vec<(usize, Rect)> = unmatched_old.into_iter().map(|i| (old_at[i], self.bounds[old_at[i]])).collect();
        let mut added: Vec<(usize, Rect)> = unmatched_new.into_iter().map(|i| (new_at[i], bounds[new_at[i]])).collect();
        // A texture registered by the app can change without its command changing.
        added.extend((0..commands.len()).filter(|&i| uses_resource(&commands[i])).map(|i| (i, bounds[i])));
        let before = |changes: &[(usize, Rect)], index: usize| {
            changes.iter().filter(|&&(i, _)| i < index).fold(Rect::ZERO, |region, &(_, r)| union(region, r))
        };
        let region = union(before(&gone, usize::MAX), before(&added, usize::MAX));
        // change 14: a backdrop layer shows what is painted before it
        // blurred, so a change there shows in the layer as far as the blur
        // reaches. Its own drawing changes what is beneath a later one.
        let last: Vec<Found> = self.backdrops.iter().map(|(f, _)| *f).collect();
        let mut under = Vec::with_capacity(found.len());
        let mut shown: Vec<Rect> = Vec::with_capacity(found.len());
        for (f, m) in found.iter().zip(crate::backdrop::pair(&last, found)) {
            let Some(m) = m else {
                // New, or moved: drawn in full.
                under.push(None);
                shown.push(f.area);
                continue;
            };
            let changed = [before(&gone, last[m].index), before(&added, f.index)]
                .into_iter()
                .chain(shown.iter().copied())
                .fold(Rect::ZERO, union);
            let changed = grow_to_filters(changed, &commands[..f.index], &bounds[..f.index]);
            under.push(Some(changed));
            shown.push(f.parts(window, changed).1.intersect(f.area));
        }
        let region = shown.into_iter().fold(region, union);
        let region = grow_to_filters(region, commands, bounds);
        let target = window;
        let region = Rect::new(
            (region.x0 / ALIGN_X).floor() * ALIGN_X,
            (region.y0 / ALIGN_Y).floor() * ALIGN_Y,
            (region.x1 / ALIGN_X).ceil() * ALIGN_X,
            (region.y1 / ALIGN_Y).ceil() * ALIGN_Y,
        )
        .intersect(target);
        let damage = if region.area() <= 0.0 {
            Damage::None
        } else if region.area() > target.area() * MAX_SHARE {
            Damage::Full
        } else {
            Damage::Rect(region)
        };
        (damage, under)
    }
}

/// Both, where either is empty or not.
fn union(a: Rect, b: Rect) -> Rect {
    match (a.area() > 0.0, b.area() > 0.0) {
        (true, true) => a.union(b),
        (true, false) => a,
        (false, _) => b,
    }
}

/// A filter's output anywhere depends on its whole layer: a region that cuts
/// one would draw it from part of what it filters. Grown to whole layers.
fn grow_to_filters(mut region: Rect, commands: &[RenderCommand], bounds: &[Rect]) -> Rect {
    loop {
        let grown = commands.iter().zip(bounds).fold(region, |region, (command, r)| {
            if is_filter_layer(command) && region.intersect(*r).area() > 0.0 {
                region.union(*r)
            } else {
                region
            }
        });
        if grown == region {
            return region;
        }
        region = grown;
    }
}

/// Draws the commands that touch `region` (with their layers), moved so that the
/// region's corner is the scene's (0, 0). The layers of `backdrops` (change 14)
/// start with their blurred backdrop, drawn inside them so that a layer's
/// opacity applies to it. Returns how many layers are left open: drawing only
/// the commands before a backdrop layer leaves its ancestors open.
pub(crate) fn replay(
    painter: &mut impl PaintScene,
    commands: &[RenderCommand],
    bounds: &[Rect],
    region: Rect,
    backdrops: &[crate::backdrop::Draw],
) -> usize {
    let to_region = Affine::translate((-region.x0, -region.y0));
    let as_clip = grouping_only(commands);
    // Layers that miss the region, with everything in them, are left out.
    let mut skipped = 0usize;
    let mut open = 0usize;
    for (i, (command, r)) in commands.iter().zip(bounds).enumerate() {
        let hits = r.intersect(region).area() > 0.0;
        match command {
            RenderCommand::PushLayer(c) => {
                if skipped > 0 || !hits {
                    skipped += 1;
                    continue;
                }
                open += 1;
                if as_clip[i] {
                    painter.push_clip_layer(c.fill, to_region * c.transform, &c.clip);
                } else {
                    painter.push_layer(
                        c.fill,
                        c.blend,
                        c.alpha,
                        to_region * c.transform,
                        &c.clip,
                        c.filter.clone(),
                        c.backdrop_filter.clone(),
                    );
                }
                if let Some(backdrop) = backdrops.iter().find(|b| b.index == i) {
                    backdrop.paint(painter, to_region, c, commands.get(i + 1));
                }
            }
            RenderCommand::PushClipLayer(c) => {
                if skipped > 0 || !hits {
                    skipped += 1;
                    continue;
                }
                open += 1;
                painter.push_clip_layer(c.fill, to_region * c.transform, &c.clip);
            }
            RenderCommand::PopLayer => {
                if skipped > 0 {
                    skipped -= 1;
                } else {
                    open = open.saturating_sub(1);
                    painter.pop_layer();
                }
            }
            _ if skipped > 0 || !hits => {}
            RenderCommand::Stroke(c) => painter.stroke(
                &c.style,
                to_region * c.transform,
                brush(&c.brush),
                c.brush_transform,
                &c.shape,
            ),
            RenderCommand::Fill(c) => painter.fill(
                c.fill,
                to_region * c.transform,
                brush(&c.brush),
                c.brush_transform,
                &c.shape,
            ),
            RenderCommand::GlyphRun(c) => painter.draw_glyphs(
                &c.font_data,
                c.font_size,
                c.hint,
                &c.normalized_coords,
                c.embolden,
                &c.style,
                brush(&c.brush),
                c.brush_alpha,
                to_region * c.transform,
                c.glyph_transform,
                c.glyphs.iter().copied(),
            ),
            RenderCommand::BoxShadow(c) => painter.draw_box_shadow(
                to_region * c.transform,
                c.rect,
                c.brush,
                c.radius,
                c.std_dev,
            ),
        }
    }
    open
}

/// For each command, whether it is a layer that only groups, which `replay`
/// draws as a clip, without a layer texture (change 11): opaque, normal
/// blending, no filter this renderer draws, and nothing inside it blended other
/// than normally. A backdrop filter does not count (change 14): its blurred
/// backdrop is drawn first inside the clip, which at opacity 1 is the same.
/// Such a group composites exactly like its contents drawn directly,
/// except for a blended child, which blends with what the group drew if there
/// is a group and with everything beneath if there is not. vello_gpu sizes its
/// layer texture for the largest layer of a frame; a dialog overlay, a layer
/// only because of its backdrop filter, made it window-sized.
pub(crate) fn grouping_only(commands: &[RenderCommand]) -> Vec<bool> {
    let normal = peniko::BlendMode::default();
    let mut out = vec![false; commands.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, command) in commands.iter().enumerate() {
        match command {
            RenderCommand::PushLayer(c) => {
                if c.blend != normal {
                    for &k in &open {
                        out[k] = false;
                    }
                }
                out[i] = c.alpha == 1.0
                    && c.blend == normal
                    && !c.filter.as_deref().is_some_and(crate::filters::draws_filter);
                open.push(i);
            }
            RenderCommand::PushClipLayer(_) => open.push(i),
            RenderCommand::PopLayer => {
                open.pop();
            }
            _ => {}
        }
    }
    out
}

fn brush(paint: &Paint) -> PaintRef<'_> {
    match paint {
        Paint::Solid(color) => Paint::Solid(*color),
        Paint::Gradient(gradient) => Paint::Gradient(gradient),
        Paint::Image(image) => Paint::Image(image.as_ref()),
        Paint::Resource(id) => Paint::Resource(*id),
        Paint::Custom(custom) => Paint::Custom(custom.as_ref()),
    }
}

fn uses_resource(command: &RenderCommand) -> bool {
    let brush = match command {
        RenderCommand::Fill(c) => &c.brush,
        RenderCommand::Stroke(c) => &c.brush,
        RenderCommand::GlyphRun(c) => &c.brush,
        _ => return false,
    };
    matches!(brush, Paint::Resource(_))
}

/// Indices of the commands of `old` and of `new` that the other does not share, in
/// order (Myers' diff), or `None` for more than `max_edits` edits.
pub(crate) fn unmatched<T: PartialEq>(
    old: &[T],
    new: &[T],
    max_edits: usize,
) -> Option<(Vec<usize>, Vec<usize>)> {
    // Common start and end first: usually all but a few commands.
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let a = &old[prefix..old.len() - suffix];
    let b = &new[prefix..new.len() - suffix];
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m).min(max_edits as isize);
    let offset = max + 1;
    let mut v = vec![0isize; 2 * offset as usize + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut end = None;
    'search: for d in 0..=max {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let i = (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[i - 1] < v[i + 1]) {
                v[i + 1]
            } else {
                v[i - 1] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[i] = x;
            if x >= n && y >= m {
                end = Some(d);
                break 'search;
            }
            k += 2;
        }
    }
    let d_end = end?;
    // Walk back through the trace: every step off the diagonal is an edit.
    let (mut gone, mut added) = (Vec::new(), Vec::new());
    let (mut x, mut y) = (n, m);
    for d in (1..=d_end).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let i = (k + offset) as usize;
        let down = k == -d || (k != d && v[i - 1] < v[i + 1]);
        let prev_k = if down { k + 1 } else { k - 1 };
        let prev_x = v[(prev_k + offset) as usize];
        let prev_y = prev_x - prev_k;
        // Back along the diagonal (matches), then one edit.
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
        }
        if down {
            added.push(prefix + prev_y as usize);
        } else {
            gone.push(prefix + prev_x as usize);
        }
        (x, y) = (prev_x, prev_y);
    }
    Some((gone, added))
}

/// A layer with a CSS filter that this renderer draws (`filters::draws_filter`:
/// not `blur(0)`, which draws nothing): blitz-paint widens its clip by how far
/// the filter reaches (blur, drop-shadow offsets), and what it draws anywhere in
/// there can depend on any command inside it. A backdrop filter does not make
/// one (change 14): what it shows is kept blurred whole, and a change beneath
/// grows by the blur's reach (`DamageTracker::diff`), not to the layer; as a
/// unit, a dialog overlay made every change under it a full repaint.
fn is_filter_layer(command: &RenderCommand) -> bool {
    matches!(command, RenderCommand::PushLayer(c) if c.filter.as_deref().is_some_and(crate::filters::draws_filter))
}

/// Where each command can change pixels, in device space: its shape's box (grown
/// for strokes, glyph extents and blur), transformed, and cut to the layers it is in.
/// A layer's own commands cover its clip. Inside a filter layer every command
/// covers the (outermost) filter layer's clip: a change to any of them changes
/// the filter's output, which reaches past their own boxes.
pub(crate) fn visible_bounds(commands: &[RenderCommand]) -> Vec<Rect> {
    let everywhere = Rect::new(-1e9, -1e9, 1e9, 1e9);
    let mut clips: Vec<Rect> = Vec::new();
    // The outermost filter layer open, as (its depth in `clips`, its bounds).
    let mut filter: Option<(usize, Rect)> = None;
    let mut out = Vec::with_capacity(commands.len());
    for command in commands {
        let clip = *clips.last().unwrap_or(&everywhere);
        let depth = clips.len();
        let r = match command {
            RenderCommand::PushLayer(c) => {
                let r = bbox(c.transform, c.clip.bounding_box()).intersect(clip);
                clips.push(r);
                r
            }
            RenderCommand::PushClipLayer(c) => {
                let r = bbox(c.transform, c.clip.bounding_box()).intersect(clip);
                clips.push(r);
                r
            }
            RenderCommand::PopLayer => clips.pop().unwrap_or(Rect::ZERO),
            RenderCommand::Fill(c) => bbox(c.transform, c.shape.bounding_box()).intersect(clip),
            RenderCommand::Stroke(c) => {
                // Miter joins reach out up to half the width times the miter limit.
                let grow = c.style.width * 0.5 * c.style.miter_limit.max(1.0) + 1.0;
                bbox(c.transform, c.shape.bounding_box().inflate(grow, grow)).intersect(clip)
            }
            RenderCommand::GlyphRun(c) => {
                let size = f64::from(c.font_size).max(1.0);
                let mut local = Rect::ZERO;
                for (i, g) in c.glyphs.iter().enumerate() {
                    let (x, y) = (f64::from(g.x), f64::from(g.y));
                    // A glyph can reach well past its pen position and above the
                    // baseline; generous, as damage only needs to cover it.
                    let glyph = Rect::new(x - size, y - 1.5 * size, x + 2.0 * size, y + size);
                    local = if i == 0 { glyph } else { local.union(glyph) };
                }
                let grow = c.embolden.x.abs().max(c.embolden.y.abs())
                    + if c.glyph_transform.is_some() { size } else { 0.0 };
                bbox(c.transform, local.inflate(grow, grow)).intersect(clip)
            }
            RenderCommand::BoxShadow(c) => {
                let grow = 3.0 * c.std_dev + 1.0;
                bbox(c.transform, c.rect.inflate(grow, grow)).intersect(clip)
            }
        };
        if r.area() <= 0.0 {
            // Draws nothing (and NaN geometry never compares equal): stays out of
            // the diff, filter or not.
            out.push(Rect::ZERO);
            continue;
        }
        if filter.is_none() && is_filter_layer(command) {
            filter = Some((depth, r));
        }
        out.push(filter.map_or(r, |(_, unit)| unit));
        if filter.is_some_and(|(depth, _)| clips.len() == depth) {
            filter = None;
        }
    }
    out
}

/// Empty for geometry that is not finite: blitz-paint emits border paths whose
/// points are all NaN (they draw nothing), and a NaN box intersected with a clip
/// would come out as the whole clip.
fn bbox(transform: Affine, r: Rect) -> Rect {
    let r = transform.transform_rect_bbox(r);
    if r.is_finite() {
        r.inflate(1.0, 1.0)
    } else {
        Rect::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::unmatched;

    #[test]
    fn diff_finds_only_the_edits() {
        let old = [1, 2, 3, 4, 5, 6, 7, 8];
        let new = [1, 2, 30, 4, 5, 6, 70, 8, 9];
        let (gone, added) = unmatched(&old, &new, 100).unwrap();
        assert_eq!(sorted(gone), vec![2, 6]);
        assert_eq!(sorted(added), vec![2, 6, 8]);
        assert_eq!(unmatched(&old, &old, 100).unwrap(), (vec![], vec![]));
        // Inserting in front does not mark what follows.
        let (gone, added) = unmatched(&old, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 100).unwrap();
        assert_eq!((gone, added), (vec![], vec![0]));
        assert!(unmatched(&[1, 2, 3], &[4, 5, 6], 2).is_none());
    }

    fn sorted(mut v: Vec<usize>) -> Vec<usize> {
        v.sort();
        v
    }

    /// A layer whose filter draws nothing (`blur(0)`, as tw-animate-css's
    /// keyframes leave on whatever they animate) is not a filter layer: a
    /// change inside it repaints its own box, not the layer, and the layer is
    /// drawn as a clip when it only groups. A blur of any radius above 0 is.
    #[test]
    fn a_filter_that_draws_nothing_makes_no_filter_layer() {
        use anyrender::PaintScene;
        use anyrender::filters::{Filter, FilterEffect};
        use kurbo::{Affine, Rect};
        use peniko::{BlendMode, Color, Fill};
        use std::sync::Arc;

        let frame = |radius: f32, square: Color| {
            let mut scene = anyrender::Scene::new();
            let blur = Arc::new(Filter::linear_list([FilterEffect::blur(radius)].into_iter()));
            let page = Rect::new(0.0, 0.0, 1024.0, 1024.0);
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(255, 255, 255), None, &page);
            scene.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &page, Some(blur), None);
            scene.fill(Fill::NonZero, Affine::IDENTITY, square, None, &Rect::new(16.0, 16.0, 48.0, 48.0));
            scene.pop_layer();
            scene.commands
        };
        let (red, blue) = (Color::from_rgb8(220, 40, 40), Color::from_rgb8(40, 80, 220));
        let damage = |radius: f32| {
            let mut tracker = super::DamageTracker::default();
            tracker.update(frame(radius, red), (1024, 1024));
            tracker.update(frame(radius, blue), (1024, 1024))
        };
        // The square's box, grown by a pixel and to whole wide tiles.
        assert_eq!(damage(0.0), super::Damage::Rect(Rect::new(0.0, 12.0, 256.0, 52.0)));
        assert_eq!(damage(0.01), super::Damage::Full);
        assert!(super::grouping_only(&frame(0.0, red))[1]);
        assert!(!super::grouping_only(&frame(0.01, red))[1]);
    }

    /// A layer that only groups is drawn as a clip (change 11), except where
    /// that would change pixels: a child blended with something other than
    /// normal blends with whatever is beneath, and inside a layer that is only
    /// what the layer itself drew. Drawn on the GPU; skipped without one.
    #[test]
    fn a_group_with_a_blended_child_keeps_its_layer() {
        use anyrender::PaintScene;
        use anyrender::filters::{Filter, FilterEffect};
        use kurbo::{Affine, Rect};
        use peniko::{BlendMode, Color, Fill, Mix};
        use std::sync::Arc;

        // Over a yellow page, a group (the outer layer, with a backdrop filter
        // as a dialog overlay has) holding a blue square blended with multiply.
        let Some(mut off) = crate::offscreen::Offscreen::for_tests() else {
            return;
        };
        let draw = |off: &mut crate::offscreen::Offscreen, group_alpha: f32, child_blend: BlendMode| {
            let mut scene = anyrender::Scene::new();
            let backdrop = Arc::new(Filter::linear_list([FilterEffect::blur(2.0)].into_iter()));
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(250, 200, 0), None, &Rect::new(0.0, 0.0, 64.0, 64.0));
            scene.push_layer(Fill::NonZero, BlendMode::default(), group_alpha, Affine::IDENTITY, &Rect::new(8.0, 8.0, 56.0, 56.0), None, Some(backdrop));
            scene.push_layer(Fill::NonZero, child_blend, 1.0, Affine::IDENTITY, &Rect::new(16.0, 16.0, 48.0, 48.0), None, None);
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgb8(40, 80, 220), None, &Rect::new(16.0, 16.0, 48.0, 48.0));
            scene.pop_layer();
            scene.pop_layer();
            let commands = scene.commands;
            let bounds = super::visible_bounds(&commands);
            let region = Rect::new(0.0, 0.0, 64.0, 64.0);
            off.render(64, 64, |painter| { super::replay(painter, &commands, &bounds, region, &[]); }).unwrap()
        };
        // The group kept as a layer: alpha just under 1, which nothing draws as a clip.
        let kept = 1.0 - f32::EPSILON;
        for (name, blend) in [("normal", BlendMode::default()), ("multiply", BlendMode::from(Mix::Multiply))] {
            let (as_drawn, as_layer) = (draw(&mut off, 1.0, blend), draw(&mut off, kept, blend));
            let differ = as_drawn
                .chunks(4)
                .zip(as_layer.chunks(4))
                .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 1))
                .count();
            assert_eq!(differ, 0, "{name} child: {differ} pixels differ from the group drawn as a layer");
        }
    }
}
