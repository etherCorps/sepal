//! sepal patch: CSS `backdrop-filter`, drawn by composition (change 14).
//!
//! vello_gpu has no backdrop filters: a layer only ever filters what is drawn
//! inside it. So for each backdrop layer, what is painted before it is drawn
//! into a texture of its own (`beneath`), blurred into another (`blurred`),
//! and that is drawn at the start of the layer, inside it (`Draw`, from
//! `damage::replay`), so the layer's opacity applies to it as in a browser.
//! The textures cover the layer grown by the blur's reach (`Found::areas`),
//! not the window: a frosted header keeps a strip. `blurred` reaches past
//! the window's edges by the reach, filled there with `beneath` mirrored: a
//! blur reads nothing past its input (vello_gpu pads it with transparent
//! pixels and ignores edge modes), and a browser mirrors the backdrop at the
//! window's edges.
//!
//! Every layer whose filter is a blur and whose open ancestors only clip or
//! group is drawn (`find`), each from what is painted before it, earlier
//! backdrops included. One inside an opacity, blend, filter or backdrop
//! group is drawn without its backdrop, as before. With damage tracking
//! only: the layers come from the recorded frame. `SEPAL_BACKDROP=0` draws
//! none.

use std::sync::{Arc, OnceLock};

use anyrender::filters::{Filter, FilterEffect};
use anyrender::recording::{LayerCommand, RenderCommand};
use anyrender::{PaintRef, PaintScene, ResourceId};
use kurbo::{Affine, Point, Rect, Shape, Vec2};
use peniko::{BlendMode, Extend, Fill, ImageBrush, ImageSampler};
use rustc_hash::FxHashMap;
use vello_common::TextureId;
use vello_common::filter::gaussian_blur::GaussianBlur;
use vello_common::filter_effects::EdgeMode;
use vello_common::paint::ImageId;
use vello_gpu::{ClearSettings, RenderSize, Renderer, Resources, Scene, TargetInit, TextureBindings};
use wgpu::{CommandEncoderDescriptor, TextureView, TextureViewDescriptor};
use wgpu_context::DeviceHandle;

use crate::VelloHybridScenePainter;
use crate::damage::ALIGN;
use crate::scene::{ImageManager, OwnTexture};

/// Whether windows draw backdrop filters: on unless `SEPAL_BACKDROP=0`.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SEPAL_BACKDROP").as_deref() != Ok("0"))
}

/// A backdrop layer of a frame: where it is pushed, its blur's standard
/// deviation in device pixels, and where it can draw (its visible bounds,
/// `damage::visible_bounds`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) index: usize,
    pub(crate) sigma: f32,
    pub(crate) area: Rect,
}

/// The layers with a backdrop blur whose open ancestors only clip or group,
/// with normal blending and no filter of their own that draws, and that
/// show in `window`. Their own opacity is fine: that is what fades the blur
/// in and out.
pub(crate) fn find(commands: &[RenderCommand], bounds: &[Rect], window: Rect) -> Vec<Found> {
    let groups = crate::damage::grouping_only(commands);
    let mut found = Vec::new();
    // For each open layer, whether a backdrop inside it can see through it.
    // A backdrop layer cannot be seen through: in a browser it is a
    // backdrop root, which a backdrop inside it reads up to.
    let mut open: Vec<bool> = Vec::new();
    for (index, command) in commands.iter().enumerate() {
        match command {
            RenderCommand::PushLayer(c) => {
                if open.iter().all(|&through| through)
                    && c.blend == BlendMode::default()
                    && !c.filter.as_deref().is_some_and(crate::filters::draws_filter)
                    && bounds[index].intersect(window).area() > 0.0
                    && let Some(sigma) = c.backdrop_filter.as_deref().and_then(blur)
                {
                    let scale = c.transform.determinant().abs().sqrt() as f32;
                    found.push(Found { index, sigma: sigma * scale, area: bounds[index] });
                }
                open.push(groups[index] && c.backdrop_filter.is_none());
            }
            RenderCommand::PushClipLayer(_) => open.push(true),
            RenderCommand::PopLayer => {
                open.pop();
            }
            _ => {}
        }
    }
    found
}

/// For each of `new`'s layers, the one of `old`'s that it is: the same area
/// and blur, in order. Its kept textures can be drawn over.
pub(crate) fn pair(old: &[Found], new: &[Found]) -> Vec<Option<usize>> {
    let mut next = 0;
    new.iter()
        .map(|n| {
            let m = (next..old.len()).find(|&m| old[m].area == n.area && old[m].sigma == n.sigma)?;
            next = m + 1;
            Some(m)
        })
        .collect()
}

impl Found {
    fn reach(&self) -> f64 {
        f64::from(reach(self.sigma))
    }

    /// The blur's downscaled grid: a part blurred from an origin on it comes
    /// out as the whole does.
    fn grid(&self) -> (f64, f64) {
        let grid = f64::from(1u32 << GaussianBlur::new(self.sigma, EdgeMode::None).n_decimations);
        (grid, grid)
    }

    /// Where the blurred backdrop is kept: the layer inside `window`, from
    /// the blur's grid. And what it is blurred from: that grown by the
    /// reach, inside the window, aligned as damage is.
    pub(crate) fn areas(&self, window: Rect) -> (Rect, Rect) {
        let shown = align(self.area.intersect(window), self.grid()).intersect(window);
        let r = self.reach();
        (shown, align(shown.inflate(r, r), ALIGN).intersect(window))
    }

    /// What a change underneath (`changed`, in the window's pixels) draws
    /// again: of `beneath`, the change aligned as damage is; of `blurred`,
    /// the change grown by the reach, on the blur's grid. The rest of the
    /// aligned part of `beneath` comes out as it was, so blurs the same.
    pub(crate) fn parts(&self, window: Rect, changed: Rect) -> (Rect, Rect) {
        let (shown, beneath) = self.areas(window);
        let changed = changed.intersect(beneath);
        if changed.area() <= 0.0 {
            return (Rect::ZERO, Rect::ZERO);
        }
        let r = self.reach();
        (align(changed, ALIGN).intersect(beneath), align(changed.inflate(r, r), self.grid()).intersect(shown))
    }
}

/// A blur's standard deviation, for a filter that is one.
fn blur(filter: &Filter) -> Option<f32> {
    match &filter.nodes().first()?.effect {
        FilterEffect::GaussianBlur(b) if b.std_deviation > 0.0 => Some(b.std_deviation),
        _ => None,
    }
}

/// How far, in device pixels, a blur of `sigma` reads around an output pixel
/// as vello_gpu draws it: its kernel at the downscaled size, and each
/// downscale and upscale at its own (a [1, 3, 3, 1] filter, and samples up to
/// 1.5 px away). Rounded up to its downscales' grid. 40 for `blur(4px)` at 2x.
pub(crate) fn reach(sigma: f32) -> u32 {
    let plan = GaussianBlur::new(sigma, EdgeMode::None);
    let grid = 1u32 << plan.n_decimations;
    let kernel = u32::from(plan.kernel_size / 2);
    (kernel * grid + 4 * grid).div_ceil(grid) * grid
}

/// `r` grown to multiples of `x` and `y`; empty stays empty.
fn align(r: Rect, (x, y): (f64, f64)) -> Rect {
    if r.area() <= 0.0 {
        return Rect::ZERO;
    }
    Rect::new((r.x0 / x).floor() * x, (r.y0 / y).floor() * y, (r.x1 / x).ceil() * x, (r.y1 / y).ceil() * y)
}

/// What drawing a scene into a texture needs, borrowed from a renderer (the
/// window's, or `offscreen`'s).
pub(crate) struct Canvas<'a> {
    pub(crate) renderer: &'a mut Renderer,
    pub(crate) resources: &'a mut Resources,
    pub(crate) device_handle: &'a DeviceHandle,
    pub(crate) cache: &'a mut FxHashMap<u64, ImageId>,
    pub(crate) own_textures: &'a mut FxHashMap<u64, OwnTexture>,
    pub(crate) texture_bindings: &'a mut FxHashMap<ResourceId, TextureView>,
    pub(crate) atlas_page: (u16, u16),
    /// The renderer's target format, which its pipelines draw: the
    /// backdrops' textures are made in it.
    pub(crate) format: wgpu::TextureFormat,
}

impl Canvas<'_> {
    /// Draws what `draw` paints, as a scene the size of `region`, into
    /// `region` of `target` (`target_size` in all), in a submit of its own:
    /// vello_gpu writes its buffers through the queue, so two renders in one
    /// submit would see the second one's. `except` is left unbound: the
    /// texture being drawn into.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        scene: &mut Scene,
        target: &TextureView,
        target_size: (u32, u32),
        region: Rect,
        init: TargetInit<'_>,
        except: Option<ResourceId>,
        draw: impl FnOnce(&mut VelloHybridScenePainter<'_>),
    ) -> Result<(), String> {
        let device = &self.device_handle.device;
        let queue = &self.device_handle.queue;
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("sepal backdrop"),
        });
        scene.reset_and_resize(region.width() as u16, region.height() as u16);
        {
            let image_manager = ImageManager {
                renderer: self.renderer,
                resources: self.resources,
                device,
                queue,
                encoder: &mut encoder,
                cache: self.cache,
                own_textures: self.own_textures,
                atlas_page: self.atlas_page,
            };
            let mut painter = VelloHybridScenePainter {
                recorder: None,
                scene,
                layer_stack: Vec::new(),
                image_manager,
                texture_bindings: self.texture_bindings,
                device_handle: self.device_handle,
            };
            draw(&mut painter);
        }
        let mut bindings = TextureBindings::new();
        for (id, view) in self.texture_bindings.iter() {
            if Some(*id) != except {
                bindings.insert(TextureId(id.into_ffi()), view.clone());
            }
        }
        for own in self.own_textures.values() {
            bindings.insert(own.id, own.view.clone());
        }
        self.renderer.set_root_offset([region.x0 as i32, region.y0 as i32]);
        self.renderer
            .render(
                scene,
                self.resources,
                device,
                queue,
                &mut encoder,
                &RenderSize { width: target_size.0 as u16, height: target_size.1 as u16 },
                target,
                None,
                &bindings,
                init,
            )
            .map_err(|error| format!("rendering failed: {error:?}"))?;
        queue.submit([encoder.finish()]);
        Ok(())
    }
}

/// A blurred backdrop, for `damage::replay` to draw at the start of its
/// layer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub(crate) index: usize,
    image: ResourceId,
    /// Where the image's corner is in the window.
    origin: Point,
}

impl Draw {
    /// Fills the layer's clip with the blurred backdrop, pixel for pixel
    /// where it is on the screen.
    pub(crate) fn paint(&self, painter: &mut impl PaintScene, to_region: Affine, layer: &LayerCommand) {
        let brush = ImageBrush { image: self.image, sampler: ImageSampler::default() };
        painter.fill(
            Fill::NonZero,
            to_region * layer.transform,
            PaintRef::Resource(brush),
            Some(layer.transform.inverse() * Affine::translate(self.origin.to_vec2())),
            &layer.clip,
        );
    }
}

/// The kept textures of a window's backdrop layers, a pair per layer, in
/// the order of the last frame's layers.
#[derive(Default)]
pub(crate) struct Backdrops {
    kept: Vec<Kept>,
}

impl Backdrops {
    /// Brings the textures up to the frame: for each of its backdrop
    /// layers, with what changed under it since the last frame (`None`:
    /// anything; `DamageTracker::backdrops`), draws what is beneath again
    /// where it changed and blurs that again. Textures of layers gone are
    /// let go, and a new layer's are made and drawn in full. Returns what
    /// `damage::replay` draws the frame with.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        canvas: &mut Canvas<'_>,
        scene: &mut Scene,
        window: Rect,
        commands: &[RenderCommand],
        bounds: &[Rect],
        layers: &[(Found, Option<Rect>)],
    ) -> Result<Vec<Draw>, String> {
        let old_found: Vec<Found> = self.kept.iter().map(|k| k.found).collect();
        let new_found: Vec<Found> = layers.iter().map(|(f, _)| *f).collect();
        let pairs = pair(&old_found, &new_found);
        let mut old: Vec<Option<Kept>> = std::mem::take(&mut self.kept).into_iter().map(Some).collect();
        let mut draws = Vec::with_capacity(layers.len());
        let mut result = Ok(());
        for (&(found, changed), m) in layers.iter().zip(pairs) {
            // Kept for another window size, a pair is let go below.
            let reused = m.filter(|&m| old[m].as_ref().is_some_and(|k| k.window == window)).and_then(|m| old[m].take());
            let (mut kept, changed) = match reused {
                Some(kept) => (kept, changed),
                None => (Kept::new(canvas, window, found), None),
            };
            kept.found = found;
            result = kept.blur(canvas, scene, commands, bounds, &draws, changed);
            draws.push(kept.draw());
            self.kept.push(kept);
            if result.is_err() {
                break;
            }
        }
        for kept in old.into_iter().flatten() {
            kept.release(canvas.texture_bindings);
        }
        if let Err(error) = result {
            self.release(canvas.texture_bindings);
            return Err(error);
        }
        Ok(draws)
    }

    /// Lets go of every texture: the window's size changed, or it is idle.
    /// The next frame makes them again and draws them in full.
    pub(crate) fn release(&mut self, bindings: &mut FxHashMap<ResourceId, TextureView>) {
        for kept in self.kept.drain(..) {
            kept.release(bindings);
        }
    }
}

/// The two textures a backdrop layer is drawn from, kept from frame to frame.
struct Kept {
    /// The layer, as of the last frame drawn.
    found: Found,
    window: Rect,
    /// Where the blurred backdrop is kept, and what it is blurred from
    /// (`Found::areas`), in the window's pixels: `beneath` covers the
    /// second; `blurred`, the first grown by the reach.
    shown: Rect,
    under: Rect,
    beneath: TextureView,
    blurred: TextureView,
    beneath_id: ResourceId,
    blurred_id: ResourceId,
}

impl Kept {
    /// For `found` in a window of `window`'s size, in the canvas's format.
    /// The textures are registered in its bindings; `release` takes them
    /// out.
    fn new(canvas: &mut Canvas<'_>, window: Rect, found: Found) -> Self {
        let texture = |label, size: kurbo::Size| {
            canvas
                .device_handle
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.width as u32, height: size.height as u32, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: canvas.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        // The tests read them back.
                        | if cfg!(test) { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        let (shown, under) = found.areas(window);
        let r = found.reach();
        let beneath = texture("sepal backdrop: beneath", under.size());
        let blurred = texture("sepal backdrop: blurred", shown.inflate(r, r).size());
        let (beneath_id, blurred_id) = (ResourceId::new(), ResourceId::new());
        canvas.texture_bindings.insert(beneath_id, beneath.clone());
        canvas.texture_bindings.insert(blurred_id, blurred.clone());
        Self { found, window, shown, under, beneath, blurred, beneath_id, blurred_id }
    }

    /// Takes the textures out of `bindings`; they go when the GPU is done with them.
    fn release(self, bindings: &mut FxHashMap<ResourceId, TextureView>) {
        bindings.remove(&self.beneath_id);
        bindings.remove(&self.blurred_id);
    }

    /// Draws what is before the layer into `beneath` where it `changed`
    /// (all of it for `None`), the earlier backdrops (`draws`) included,
    /// and blurs again what that changes (`reblur`). Drawn over what is
    /// kept (`SrcOver`), as damage tracking draws the window, which needs
    /// the page opaque: the window's base colour.
    fn blur(
        &self,
        canvas: &mut Canvas<'_>,
        scene: &mut Scene,
        commands: &[RenderCommand],
        bounds: &[Rect],
        draws: &[Draw],
        changed: Option<Rect>,
    ) -> Result<(), String> {
        let (under, blurred) = match changed {
            Some(changed) => self.found.parts(self.window, changed),
            None => (self.under, self.shown),
        };
        if crate::damage::trace() && under.area() > 0.0 {
            let how = if changed.is_none() { "in full" } else { "in part" };
            eprintln!(
                "[trace] backdrop: layer {} (sigma {}) drawn again {how}: beneath {under:?}, blurred {blurred:?}",
                self.found.index, self.found.sigma
            );
        }
        if under.area() <= 0.0 {
            return Ok(());
        }
        let before = self.found.index;
        let init = if under == self.under { TargetInit::Clear(ClearSettings::default()) } else { TargetInit::SrcOver };
        let size = (self.under.width() as u32, self.under.height() as u32);
        let at = under - self.under.origin().to_vec2();
        canvas.draw(scene, &self.beneath, size, at, init, Some(self.beneath_id), |painter| {
            let open = crate::damage::replay(painter, &commands[..before], &bounds[..before], under, draws);
            for _ in 0..open {
                painter.pop_layer();
            }
        })?;
        self.reblur(canvas, scene, blurred)
    }

    /// Blurs `beneath` into `blurred` again over `part` (the window's
    /// pixels, on the blur's grid).
    ///
    /// A part is blurred from its own input grown by the reach once more,
    /// with origins on the blur's downscaled grid, so it comes out as the
    /// whole blur would: same input, same grid. Only the part is written:
    /// vello_gpu draws a filter's input just 3 sigma past the scene (its
    /// `source_padding`), short of the reach, so the scene is the grown input
    /// and an isolated clip layer of vello_gpu's own, which clips the
    /// filter's output and not its input (a clip path would be drawn again
    /// inside the filter), keeps the rest.
    fn reblur(&self, canvas: &mut Canvas<'_>, scene: &mut Scene, part: Rect) -> Result<(), String> {
        if part.area() <= 0.0 {
            return Ok(());
        }
        let r = self.found.reach();
        // `blurred`'s pixels are the window's moved so that the kept area,
        // grown by the reach, starts at (0, 0).
        let to_blurred = Vec2::new(r - self.shown.x0, r - self.shown.y0);
        let output = part + to_blurred;
        let input = output.inflate(r, r);
        let size = self.shown.inflate(r, r).size();
        let size = (size.width as u32, size.height as u32);
        let scene_rect = Rect::from_origin_size((0.0, 0.0), input.size());
        let whole = part == self.shown;
        let init = if whole { TargetInit::Clear(ClearSettings::default()) } else { TargetInit::SrcOver };
        // The scene's (0, 0) is the window's `input.origin() - to_blurred`;
        // `beneath`'s, the window's `self.under.origin()`. Mirrored past its
        // edges, which are the window's wherever the input crosses them.
        let mirrored = ImageBrush {
            image: self.beneath_id,
            sampler: ImageSampler { x_extend: Extend::Reflect, y_extend: Extend::Reflect, ..Default::default() },
        };
        let to_scene = Affine::translate(self.under.origin() - input.origin() + to_blurred);
        let blur = Arc::new(Filter::linear_list([FilterEffect::blur(self.found.sigma)].into_iter()));
        canvas.draw(scene, &self.blurred, size, input, init, Some(self.blurred_id), |painter| {
            // Blurring all of it writes past the kept area only into the
            // margin around it, which nothing reads.
            if !whole {
                painter.scene.set_transform(Affine::IDENTITY);
                painter.scene.push_clip_layer(&(output - input.origin().to_vec2()).to_path(0.1));
            }
            painter.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &scene_rect, Some(blur), None);
            painter.fill(Fill::NonZero, Affine::IDENTITY, PaintRef::Resource(mirrored), Some(to_scene), &scene_rect);
            painter.pop_layer();
            if !whole {
                painter.scene.pop_layer();
            }
        })
    }

    /// What `damage::replay` draws at the layer.
    fn draw(&self) -> Draw {
        let r = self.found.reach();
        Draw { index: self.found.index, image: self.blurred_id, origin: Point::new(self.shown.x0 - r, self.shown.y0 - r) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::{Damage, DamageTracker, visible_bounds};
    use crate::offscreen::Offscreen;
    use peniko::Color;

    const W: u32 = 192;
    const H: u32 = 128;

    fn whole(w: u32, h: u32) -> Rect {
        Rect::new(0.0, 0.0, f64::from(w), f64::from(h))
    }

    fn fill(scene: &mut anyrender::Scene, colour: Color, r: Rect) {
        scene.fill(Fill::NonZero, Affine::IDENTITY, colour, None, &r);
    }

    /// A page of `w` × `h` that shows a blur and its edges: stripes, a red
    /// column down the left edge and a green band along the top.
    fn page(scene: &mut anyrender::Scene, w: u32, h: u32) {
        fill(scene, Color::from_rgb8(255, 255, 255), whole(w, h));
        for x in (0..w).step_by(16) {
            fill(scene, Color::from_rgb8(40, 80, 220), Rect::new(f64::from(x), 0.0, f64::from(x + 8), f64::from(h)));
        }
        fill(scene, Color::from_rgb8(220, 40, 40), Rect::new(0.0, 0.0, 3.0, f64::from(h)));
        fill(scene, Color::from_rgb8(30, 160, 60), Rect::new(0.0, 0.0, f64::from(w), 5.0));
    }

    /// A layer over `area` with `backdrop-filter: blur(sigma)`, a 10% black
    /// background and `opacity: alpha`.
    fn frosted(scene: &mut anyrender::Scene, alpha: f32, sigma: f32, area: Rect) {
        let backdrop = Arc::new(Filter::linear_list([FilterEffect::blur(sigma)].into_iter()));
        scene.push_layer(Fill::NonZero, BlendMode::default(), alpha, Affine::IDENTITY, &area, None, Some(backdrop));
        fill(scene, Color::from_rgba8(0, 0, 0, 26), area);
        scene.pop_layer();
    }

    /// The page with an overlay over all of it, as the Tracker's dialog has.
    fn frame(alpha: f32, sigma: f32) -> Vec<RenderCommand> {
        changed_frame(alpha, sigma, None)
    }

    /// `frame`, with an orange box on the page at `change`.
    fn changed_frame(alpha: f32, sigma: f32, change: Option<Rect>) -> Vec<RenderCommand> {
        let mut scene = anyrender::Scene::new();
        page(&mut scene, W, H);
        if let Some(change) = change {
            fill(&mut scene, Color::from_rgb8(250, 150, 20), change);
        }
        frosted(&mut scene, alpha, sigma, whole(W, H));
        scene.commands
    }

    /// A window drawn as `window_renderer` draws one: damage tracking, the
    /// backdrops' textures, then the damaged region replayed with them.
    struct Window {
        tracker: DamageTracker,
        backdrops: Backdrops,
        target: wgpu::Texture,
        size: (u32, u32),
    }

    impl Window {
        fn new(off: &Offscreen, (w, h): (u32, u32)) -> Self {
            Self { tracker: DamageTracker::default(), backdrops: Backdrops::default(), target: off.target(w, h), size: (w, h) }
        }

        /// What `VelloHybridWindowRenderer::set_size` does.
        fn resize(&mut self, off: &mut Offscreen, (w, h): (u32, u32)) {
            self.size = (w, h);
            self.target = off.target(w, h);
            self.tracker.invalidate();
            self.backdrops.release(&mut off.bindings);
        }

        fn draw(&mut self, off: &mut Offscreen, commands: Vec<RenderCommand>) -> Vec<u8> {
            let damage = self.tracker.update(commands, self.size);
            let window = whole(self.size.0, self.size.1);
            let view = self.target.create_view(&TextureViewDescriptor::default());
            {
                let (mut canvas, scene) = off.canvas();
                let (commands, bounds) = self.tracker.current();
                let draws = self
                    .backdrops
                    .update(&mut canvas, scene, window, commands, bounds, self.tracker.backdrops())
                    .unwrap();
                let (region, init) = match damage {
                    Damage::None => (Rect::ZERO, TargetInit::SrcOver),
                    Damage::Full => (window, TargetInit::Clear(ClearSettings::default())),
                    Damage::Rect(region) => (region, TargetInit::SrcOver),
                };
                if region.area() > 0.0 {
                    canvas
                        .draw(scene, &view, self.size, region, init, None, |painter| {
                            crate::damage::replay(painter, commands, bounds, region, &draws);
                        })
                        .unwrap();
                }
            }
            off.read(&self.target).unwrap()
        }

        fn texture_sizes(&self) -> Vec<((u32, u32), (u32, u32))> {
            let size = |view: &TextureView| (view.texture().width(), view.texture().height());
            self.backdrops.kept.iter().map(|k| (size(&k.beneath), size(&k.blurred))).collect()
        }
    }

    /// A Gaussian blur of `pixels` (`w` wide) on the CPU, exactly,
    /// separably, with what lies past an edge either mirrored (`mirror`) or
    /// transparent.
    fn gaussian(pixels: &[u8], w: u32, sigma: f32, mirror: bool) -> Vec<f32> {
        let radius = (3.0 * sigma).ceil() as i64;
        let weights: Vec<f32> =
            (-radius..=radius).map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let total: f32 = weights.iter().sum();
        let (w, h) = (i64::from(w), (pixels.len() / 4) as i64 / i64::from(w));
        let at = |n: i64, i: i64| -> Option<i64> {
            if (0..n).contains(&i) {
                Some(i)
            } else if mirror {
                Some(if i < 0 { -i - 1 } else { 2 * n - i - 1 })
            } else {
                None
            }
        };
        let src: Vec<f32> = pixels.iter().map(|&v| f32::from(v)).collect();
        let pass = |src: &[f32], across: bool| -> Vec<f32> {
            let mut out = vec![0.0f32; src.len()];
            for y in 0..h {
                for x in 0..w {
                    for c in 0..4 {
                        let mut sum = 0.0;
                        for (k, wt) in weights.iter().enumerate() {
                            let d = k as i64 - radius;
                            let from = if across { at(w, x + d).map(|sx| y * w + sx) } else { at(h, y + d).map(|sy| sy * w + x) };
                            if let Some(i) = from {
                                sum += wt * src[(i * 4 + c) as usize];
                            }
                        }
                        out[((y * w + x) * 4 + c) as usize] = sum / total;
                    }
                }
            }
            out
        };
        pass(&pass(&src, true), false)
    }

    /// What a browser draws: the page; over it inside `area` (`w` wide), with
    /// the layer's opacity, the blurred page under the layer's 10% black.
    fn composite(page: &[u8], blurred: &[f32], alpha: f32, w: u32, area: Rect) -> Vec<f32> {
        let black = 26.0 / 255.0;
        page.chunks(4)
            .zip(blurred.chunks(4))
            .enumerate()
            .flat_map(|(i, (p, b))| {
                let (x, y) = ((i as u32 % w) as f64 + 0.5, (i as u32 / w) as f64 + 0.5);
                let inside = area.contains(kurbo::Point::new(x, y));
                (0..4).map(move |c| {
                    let under = f32::from(p[c]);
                    if !inside {
                        return under;
                    }
                    let layer_alpha = b[3] / 255.0 * (1.0 - black) + black;
                    let layer = if c == 3 { layer_alpha * 255.0 } else { b[c] * (1.0 - black) };
                    // The layer, premultiplied, over the page, at the layer's opacity.
                    under * (1.0 - alpha * layer_alpha) + layer * alpha
                })
            })
            .collect()
    }

    fn largest_difference(got: &[u8], want: &[f32]) -> (f32, f32) {
        let diffs: Vec<f32> = got.iter().zip(want).map(|(&g, &w)| (f32::from(g) - w).abs()).collect();
        let max = diffs.iter().cloned().fold(0.0, f32::max);
        (max, diffs.iter().sum::<f32>() / diffs.len() as f32)
    }

    fn largest(a: &[u8], b: &[u8]) -> u8 {
        a.iter().zip(b).map(|(&x, &y)| x.abs_diff(y)).max().unwrap()
    }

    fn page_pixels(off: &mut Offscreen, w: u32, h: u32) -> Vec<u8> {
        let mut scene = anyrender::Scene::new();
        page(&mut scene, w, h);
        Window::new(off, (w, h)).draw(off, scene.commands)
    }

    /// Step 1: the backdrop blurred in full is the page blurred, mirrored at
    /// the window's edges, under the overlay, at the overlay's opacity.
    #[test]
    fn a_backdrop_blur_matches_a_reference_with_mirrored_edges() {
        let Some(mut off) = Offscreen::for_tests() else {
            return;
        };
        let sigma = 4.0;
        let page = page_pixels(&mut off, W, H);
        for alpha in [1.0, 0.5] {
            let got = Window::new(&off, (W, H)).draw(&mut off, frame(alpha, sigma));
            let want = composite(&page, &gaussian(&page, W, sigma, true), alpha, W, whole(W, H));
            let (max, mean) = largest_difference(&got, &want);
            eprintln!("alpha {alpha}: against the mirrored reference, largest difference {max:.1}, mean {mean:.2}");
            // vello's blur is a downscaled approximation of a Gaussian: 1.6 and
            // 0.27 measured at full opacity.
            assert!(max <= 3.0 && mean <= 0.5, "alpha {alpha}: {max:.1} at most, {mean:.2} on average");
            // The edges are mirrored, not faded: along the left and top
            // edges, a blur with nothing past them is far from what is drawn.
            let unmirrored = composite(&page, &gaussian(&page, W, sigma, false), alpha, W, whole(W, H));
            let off_edge = (0..got.len())
                .filter(|i| (i / 4) as u32 % W < 2 || (i / 4) as u32 / W < 2)
                .map(|i| (f32::from(got[i]) - unmirrored[i]).abs())
                .fold(0.0, f32::max);
            eprintln!("alpha {alpha}: at the edges, {off_edge:.1} from a blur with nothing past them");
            assert!(off_edge > 10.0, "alpha {alpha}: the edges look unmirrored");
        }
    }

    /// Step 2: after a change underneath, blurring again only the change grown
    /// by the reach gives what blurring everything again gives: in the
    /// middle, at the window's edge (mirrored), and for a box off the pixel
    /// grid.
    #[test]
    fn a_partial_reblur_equals_a_full_one() {
        let Some(mut off) = Offscreen::for_tests() else {
            return;
        };
        // blur(4px) at 2x, as the Tracker's dialog: reach 40, a 4 px grid.
        let sigma = 8.0;
        let margin = reach(sigma);
        let window = whole(W, H);
        let found = |commands: &[RenderCommand]| find(commands, &visible_bounds(commands), window)[0];
        // `beneath` and the window's part of `blurred`, read back.
        let read = |off: &Offscreen, kept: &Kept| -> (Vec<u8>, Vec<u8>) {
            let beneath = off.read(kept.beneath.texture()).unwrap();
            let blurred = off.read(kept.blurred.texture()).unwrap();
            let row = (W + 2 * margin) as usize * 4;
            let inside = (margin..margin + H)
                .flat_map(|y| {
                    let start = y as usize * row + margin as usize * 4;
                    blurred[start..start + W as usize * 4].to_vec()
                })
                .collect();
            (beneath, inside)
        };
        let old = changed_frame(1.0, sigma, None);
        for (change, exact) in [
            (Rect::new(80.0, 48.0, 96.0, 64.0), true),
            (Rect::new(0.0, 60.0, 10.0, 70.0), true),
            // Its edge at y = 101.3, drawn from the region's corner (y = 100),
            // rounds 1/255 away from the same edge drawn from the window's:
            // damage tracking's own rounding, which `SEPAL_DAMAGE=verify`
            // allows up to 2. The blur passes it on, and adds nothing (below).
            (Rect::new(151.5, 101.3, 160.2, 128.0), false),
        ] {
            let new = changed_frame(1.0, sigma, Some(change));
            let (old_bounds, new_bounds) = (visible_bounds(&old), visible_bounds(&new));
            let (mut partial, full) = {
                let (mut canvas, scene) = off.canvas();
                let partial = Kept::new(&mut canvas, window, found(&old));
                // The box moves the backdrop layer one command on.
                let full = Kept::new(&mut canvas, window, found(&new));
                partial.blur(&mut canvas, scene, &old, &old_bounds, &[], None).unwrap();
                (partial, full)
            };
            let (_, blurred_before) = read(&off, &partial);
            partial.found = found(&new);
            {
                let (mut canvas, scene) = off.canvas();
                partial.blur(&mut canvas, scene, &new, &new_bounds, &[], Some(change)).unwrap();
                full.blur(&mut canvas, scene, &new, &new_bounds, &[], None).unwrap();
            }
            let (partial_beneath, partial_blurred) = read(&off, &partial);
            let (full_beneath, full_blurred) = read(&off, &full);
            // The blur alone: the full one blurred again where the change
            // reaches, from the same `beneath`, comes out the same.
            {
                let (mut canvas, scene) = off.canvas();
                full.reblur(&mut canvas, scene, full.found.parts(window, change).1).unwrap();
            }
            let (_, blurred_again) = read(&off, &full);
            partial.release(&mut off.bindings);
            full.release(&mut off.bindings);
            let moved = largest(&blurred_before, &full_blurred);
            let beneath = largest(&partial_beneath, &full_beneath);
            let blurred = largest(&partial_blurred, &full_blurred);
            let again = largest(&blurred_again, &full_blurred);
            eprintln!(
                "change {change:?}: the blur moved up to {moved}; partial against full: beneath {beneath}, \
                 blurred {blurred}; the blur alone {again}"
            );
            assert!(moved > 20, "the change does not show in the blur");
            let allowed = if exact { 0 } else { 1 };
            assert!(beneath <= allowed && blurred <= allowed, "a partial re-blur differs from a full one");
            assert_eq!(again, 0, "a partial blur differs from the full one");
        }
    }

    /// Step 3: a layer smaller than the window keeps textures the size of
    /// the layer grown by the reach, and is blurred as from the whole
    /// window: a header along the top edge (mirrored there) and a card in
    /// the middle.
    #[test]
    fn a_small_layer_keeps_small_textures_and_blurs_as_the_whole_window_would() {
        let Some(mut off) = Offscreen::for_tests() else {
            return;
        };
        let sigma = 8.0;
        let pixels = page_pixels(&mut off, W, H);
        let blurred_page = gaussian(&pixels, W, sigma, true);
        // Reach 40 on a 4 px grid. `blurred` is the layer (grown a pixel by
        // `visible_bounds`, then to the grid) grown by 40; `beneath`, that
        // inside the window, from damage's 256 x 4 grid.
        for (area, sizes) in [
            (Rect::new(0.0, 0.0, f64::from(W), 24.0), ((192, 68), (272, 108))),
            (Rect::new(64.0, 56.0, 128.0, 96.0), ((192, 116), (152, 128))),
        ] {
            let mut scene = anyrender::Scene::new();
            page(&mut scene, W, H);
            frosted(&mut scene, 1.0, sigma, area);
            let mut window = Window::new(&off, (W, H));
            let got = window.draw(&mut off, scene.commands);
            let want = composite(&pixels, &blurred_page, 1.0, W, area);
            let (max, mean) = largest_difference(&got, &want);
            eprintln!("{area:?}: textures {:?}; against the reference, largest difference {max:.1}, mean {mean:.3}", window.texture_sizes());
            assert_eq!(window.texture_sizes(), vec![sizes]);
            assert!(max <= 3.0 && mean <= 0.5, "{area:?}: {max:.1} at most, {mean:.3} on average");
            window.backdrops.release(&mut off.bindings);
        }
    }

    /// A frosted header and a dialog overlay in one frame: the overlay's
    /// backdrop is the page with the header frosted. A change under the
    /// header, drawn in part, comes out as a fresh window draws it.
    #[test]
    fn two_backdrop_layers_in_one_frame() {
        let Some(mut off) = Offscreen::for_tests() else {
            return;
        };
        let (header, sigma) = (Rect::new(0.0, 0.0, f64::from(W), 24.0), 8.0);
        let both = |change: Option<Rect>| {
            let mut scene = anyrender::Scene::new();
            page(&mut scene, W, H);
            if let Some(change) = change {
                fill(&mut scene, Color::from_rgb8(250, 150, 20), change);
            }
            frosted(&mut scene, 1.0, sigma, header);
            frosted(&mut scene, 1.0, sigma, whole(W, H));
            scene.commands
        };
        let mut window = Window::new(&off, (W, H));
        let got = window.draw(&mut off, both(None));
        let page = page_pixels(&mut off, W, H);
        let with_header: Vec<u8> = composite(&page, &gaussian(&page, W, sigma, true), 1.0, W, header)
            .into_iter()
            .map(|v| v.round() as u8)
            .collect();
        let want = composite(&with_header, &gaussian(&with_header, W, sigma, true), 1.0, W, whole(W, H));
        let (max, mean) = largest_difference(&got, &want);
        eprintln!("header and overlay: against the reference, largest difference {max:.1}, mean {mean:.3}");
        assert!(max <= 3.0 && mean <= 0.5, "{max:.1} at most, {mean:.3} on average");
        // Under the header, outside it, within its reach.
        let change = Rect::new(96.0, 32.0, 112.0, 40.0);
        let partial = window.draw(&mut off, both(Some(change)));
        let fresh = Window::new(&off, (W, H)).draw(&mut off, both(Some(change)));
        let moved = largest(&got, &fresh);
        let differs = largest(&partial, &fresh);
        eprintln!("a change under the header: the frame moved up to {moved}; drawn in part, {differs} from a fresh window");
        assert!(moved > 20);
        assert_eq!(differs, 0, "a frame drawn in part differs from one drawn fresh");
        window.backdrops.release(&mut off.bindings);
    }

    /// Resizing the window with a dialog open lets the textures go at once
    /// (`set_size`); the next frame makes them for the new size and draws
    /// as a fresh window of that size does. In the window's format, BGRA,
    /// which the renderer's pipelines are made for: textures of another
    /// format cannot be drawn into.
    #[test]
    fn resizing_with_a_dialog_open() {
        let Some(mut off) = Offscreen::for_tests_in(wgpu::TextureFormat::Bgra8Unorm) else {
            return;
        };
        let at = |w: u32, h: u32| {
            let mut scene = anyrender::Scene::new();
            page(&mut scene, w, h);
            frosted(&mut scene, 1.0, 8.0, whole(w, h));
            scene.commands
        };
        let mut window = Window::new(&off, (W, H));
        window.draw(&mut off, at(W, H));
        assert_eq!(window.texture_sizes(), vec![((W, H), (W + 80, H + 80))]);
        assert_eq!(off.bindings.len(), 2);
        let (w, h) = (160, 100);
        window.resize(&mut off, (w, h));
        assert_eq!(off.bindings.len(), 0, "the textures outlive the window's size");
        let got = window.draw(&mut off, at(w, h));
        assert_eq!(window.texture_sizes(), vec![((w, h), (w + 80, h + 80))]);
        assert_eq!(off.bindings.len(), 2);
        let fresh = Window::new(&off, (w, h)).draw(&mut off, at(w, h));
        assert_eq!(largest(&got, &fresh), 0, "after a resize, the frame differs from a fresh window's");
        window.backdrops.release(&mut off.bindings);
    }

    /// The textures go with the layer: a frame without it lets them go.
    #[test]
    fn closing_the_dialog_lets_the_textures_go() {
        let Some(mut off) = Offscreen::for_tests() else {
            return;
        };
        let mut window = Window::new(&off, (W, H));
        window.draw(&mut off, frame(1.0, 8.0));
        assert_eq!(off.bindings.len(), 2);
        let mut scene = anyrender::Scene::new();
        page(&mut scene, W, H);
        let closed = window.draw(&mut off, scene.commands);
        assert_eq!(off.bindings.len(), 0);
        assert!(window.backdrops.kept.is_empty());
        assert_eq!(largest(&closed, &page_pixels(&mut off, W, H)), 0);
    }

    /// A change before a backdrop layer repaints as far as its blur reaches
    /// into the layer; a change too far away, or after the layer, only its
    /// own box. No GPU: damage alone.
    #[test]
    fn a_change_under_a_backdrop_layer_repaints_as_far_as_its_blur_reaches() {
        let card = Rect::new(400.0, 400.0, 600.0, 600.0);
        let draw = |box_at: Option<Rect>, after: bool| {
            let mut scene = anyrender::Scene::new();
            fill(&mut scene, Color::WHITE, whole(1024, 1024));
            if let (Some(r), false) = (box_at, after) {
                fill(&mut scene, Color::BLACK, r);
            }
            frosted(&mut scene, 1.0, 8.0, card);
            if let (Some(r), true) = (box_at, after) {
                fill(&mut scene, Color::BLACK, r);
            }
            scene.commands
        };
        let damage = |box_at: Rect, after: bool| {
            let mut tracker = DamageTracker::default();
            tracker.update(draw(None, after), (1024, 1024));
            let damage = tracker.update(draw(Some(box_at), after), (1024, 1024));
            (damage, tracker.backdrops()[0].1)
        };
        // 20 px left of the card: reach 40, so about 20 px into it, on the
        // blur's 4 px grid (y = 408..504); and the box's own rows.
        let near = Rect::new(370.0, 450.0, 380.0, 460.0);
        assert_eq!(damage(near, false), (Damage::Rect(Rect::new(256.0, 408.0, 512.0, 504.0)), Some(near.inflate(1.0, 1.0))));
        // 90 px away: out of reach.
        let far = Rect::new(300.0, 450.0, 310.0, 460.0);
        assert_eq!(damage(far, false).0, Damage::Rect(Rect::new(256.0, 448.0, 512.0, 464.0)));
        // Painted after the layer: on top of it, not beneath.
        assert_eq!(damage(near, true), (Damage::Rect(Rect::new(256.0, 448.0, 512.0, 464.0)), Some(Rect::ZERO)));
    }

    #[test]
    fn reach_covers_vellos_blur() {
        // blur(4px) at 2x: two downscales, a 13-tap kernel at a quarter.
        assert_eq!(reach(8.0), 40);
        assert_eq!(reach(4.0), 20);
        // backdrop-blur (8px) at 2x: three downscales, an 8 px grid.
        assert_eq!(reach(16.0), 80);
        assert_eq!(reach(4.0) % 2, 0);
    }

    #[test]
    fn find_takes_every_backdrop_layer_that_can_see_the_page() {
        let all = Rect::new(0.0, 0.0, 10.0, 10.0);
        let window = Rect::new(0.0, 0.0, 100.0, 100.0);
        let found = |scene: anyrender::Scene| {
            let bounds = visible_bounds(&scene.commands);
            find(&scene.commands, &bounds, window).into_iter().map(|f| (f.index, f.sigma)).collect::<Vec<_>>()
        };
        let blur = || Some(Arc::new(Filter::linear_list([FilterEffect::blur(4.0)].into_iter())));
        // Two in a row, both.
        let mut scene = anyrender::Scene::new();
        frosted(&mut scene, 1.0, 4.0, all);
        frosted(&mut scene, 0.5, 4.0, all);
        assert_eq!(found(scene), vec![(0, 4.0), (3, 4.0)]);
        // Inside a group with an opacity, or inside another backdrop layer
        // (a backdrop root in a browser), not.
        for group_alpha in [0.5, 1.0] {
            let mut scene = anyrender::Scene::new();
            let group_backdrop = if group_alpha == 1.0 { blur() } else { None };
            scene.push_layer(Fill::NonZero, BlendMode::default(), group_alpha, Affine::IDENTITY, &all, None, group_backdrop);
            scene.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &all, None, blur());
            scene.pop_layer();
            scene.pop_layer();
            let outer = if group_alpha == 1.0 { vec![(0, 4.0)] } else { vec![] };
            assert_eq!(found(scene), outer);
        }
        // At 2x, its blur is twice as wide in device pixels.
        let mut scene = anyrender::Scene::new();
        scene.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::scale(2.0), &all, None, blur());
        scene.pop_layer();
        assert_eq!(found(scene), vec![(0, 8.0)]);
        // Outside the window, not.
        let mut scene = anyrender::Scene::new();
        frosted(&mut scene, 1.0, 4.0, Rect::new(200.0, 0.0, 210.0, 10.0));
        assert_eq!(found(scene), vec![]);
    }
}
