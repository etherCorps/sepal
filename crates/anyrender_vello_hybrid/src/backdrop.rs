//! sepal patch: CSS `backdrop-filter`, drawn by composition (change 14).
//!
//! vello_gpu has no backdrop filters: a layer only ever filters what is drawn
//! inside it. So what is painted before a backdrop layer is drawn into a
//! texture of its own (`beneath`), blurred into another (`blurred`), and that
//! is drawn at the start of the layer, inside it (`Draw`, from
//! `damage::replay`), so the layer's opacity applies to it as in a browser.
//! `blurred` is larger than the window by the blur's reach on every side,
//! filled there with `beneath` mirrored: a blur reads nothing past its input
//! (vello_gpu pads it with transparent pixels and ignores edge modes), and a
//! browser mirrors the backdrop at the window's edges.
//!
//! One backdrop layer per frame is drawn: the first whose filter is a blur
//! and whose open ancestors only clip or group (`find`). One inside an
//! opacity, blend, filter or transform group, or a second one, is drawn
//! without its backdrop, as before.

// Step 3 draws this in the window; until then only the tests use it.
#![cfg_attr(not(test), allow(dead_code))]

use std::sync::Arc;

use anyrender::filters::{Filter, FilterEffect};
use anyrender::recording::{LayerCommand, RenderCommand};
use anyrender::{PaintRef, PaintScene, ResourceId};
use kurbo::{Affine, Rect};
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
use crate::scene::{ImageManager, OwnTexture};

/// The frame's backdrop layer: where it is pushed, and its blur's standard
/// deviation in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Found {
    pub(crate) index: usize,
    pub(crate) sigma: f32,
}

/// The first layer with a backdrop blur whose open ancestors only clip or
/// group, with normal blending and no filter of its own that draws. Its own
/// opacity is fine: that is what fades the blur in and out.
pub(crate) fn find(commands: &[RenderCommand]) -> Option<Found> {
    let groups = crate::damage::grouping_only(commands);
    // For each open layer, whether a backdrop inside it can see through it.
    let mut open: Vec<bool> = Vec::new();
    for (index, command) in commands.iter().enumerate() {
        match command {
            RenderCommand::PushLayer(c) => {
                if open.iter().all(|&through| through)
                    && c.blend == BlendMode::default()
                    && !c.filter.as_deref().is_some_and(crate::filters::draws_filter)
                    && let Some(sigma) = c.backdrop_filter.as_deref().and_then(blur)
                {
                    let scale = c.transform.determinant().abs().sqrt() as f32;
                    return Some(Found { index, sigma: sigma * scale });
                }
                open.push(groups[index]);
            }
            RenderCommand::PushClipLayer(_) => open.push(true),
            RenderCommand::PopLayer => {
                open.pop();
            }
            _ => {}
        }
    }
    None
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

/// The blurred backdrop, for `damage::replay` to draw at the start of its
/// layer.
pub(crate) struct Draw {
    pub(crate) index: usize,
    pub(crate) image: ResourceId,
    pub(crate) margin: f64,
}

impl Draw {
    /// Fills the layer's clip with the blurred backdrop, pixel for pixel
    /// where it is on the screen: `blurred`'s pixel (margin, margin) is the
    /// window's (0, 0).
    pub(crate) fn paint(&self, painter: &mut impl PaintScene, to_region: Affine, layer: &LayerCommand) {
        let brush = ImageBrush { image: self.image, sampler: ImageSampler::default() };
        painter.fill(
            Fill::NonZero,
            to_region * layer.transform,
            PaintRef::Resource(brush),
            Some(layer.transform.inverse() * Affine::translate((-self.margin, -self.margin))),
            &layer.clip,
        );
    }
}

/// The two textures a backdrop layer is drawn from, kept from frame to frame.
pub(crate) struct Kept {
    size: (u32, u32),
    margin: u32,
    beneath: TextureView,
    blurred: TextureView,
    beneath_id: ResourceId,
    blurred_id: ResourceId,
}

impl Kept {
    /// For a window of `size`, and a blur that reads `margin` px around a
    /// pixel. The textures are registered in `bindings`; `release` takes them
    /// out.
    pub(crate) fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        margin: u32,
        bindings: &mut FxHashMap<ResourceId, TextureView>,
    ) -> Self {
        let texture = |label, width, height| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        let beneath = texture("sepal backdrop: beneath", size.0, size.1);
        let blurred = texture("sepal backdrop: blurred", size.0 + 2 * margin, size.1 + 2 * margin);
        let (beneath_id, blurred_id) = (ResourceId::new(), ResourceId::new());
        bindings.insert(beneath_id, beneath.clone());
        bindings.insert(blurred_id, blurred.clone());
        Self { size, margin, beneath, blurred, beneath_id, blurred_id }
    }

    /// Takes the textures out of `bindings`; they go when the GPU is done with them.
    pub(crate) fn release(self, bindings: &mut FxHashMap<ResourceId, TextureView>) {
        bindings.remove(&self.beneath_id);
        bindings.remove(&self.blurred_id);
    }

    /// Draws everything before the backdrop layer into `beneath`, and all of
    /// it, mirrored past the window's edges, blurred into `blurred`.
    pub(crate) fn blur_all(
        &self,
        canvas: &mut Canvas<'_>,
        scene: &mut Scene,
        commands: &[RenderCommand],
        bounds: &[Rect],
        found: Found,
    ) -> Result<(), String> {
        let window = Rect::new(0.0, 0.0, f64::from(self.size.0), f64::from(self.size.1));
        let before = found.index;
        canvas.draw(
            scene,
            &self.beneath,
            self.size,
            window,
            TargetInit::Clear(ClearSettings::default()),
            Some(self.beneath_id),
            |painter| {
                let open = crate::damage::replay(painter, &commands[..before], &bounds[..before], window, None);
                for _ in 0..open {
                    painter.pop_layer();
                }
            },
        )?;
        let margin = f64::from(self.margin);
        let size = (self.size.0 + 2 * self.margin, self.size.1 + 2 * self.margin);
        let all = Rect::new(0.0, 0.0, f64::from(size.0), f64::from(size.1));
        let mirrored = ImageBrush {
            image: self.beneath_id,
            sampler: ImageSampler { x_extend: Extend::Reflect, y_extend: Extend::Reflect, ..Default::default() },
        };
        let blur = Arc::new(Filter::linear_list([FilterEffect::blur(found.sigma)].into_iter()));
        canvas.draw(
            scene,
            &self.blurred,
            size,
            all,
            TargetInit::Clear(ClearSettings::default()),
            Some(self.blurred_id),
            |painter| {
                painter.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &all, Some(blur), None);
                painter.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    PaintRef::Resource(mirrored),
                    Some(Affine::translate((margin, margin))),
                    &all,
                );
                painter.pop_layer();
            },
        )
    }

    /// What `damage::replay` draws at the backdrop layer.
    pub(crate) fn draw(&self, found: Found) -> Draw {
        Draw { index: found.index, image: self.blurred_id, margin: f64::from(self.margin) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offscreen::Offscreen;
    use peniko::Color;

    const W: u32 = 192;
    const H: u32 = 128;

    /// A page that shows a blur and its edges: stripes, a red column down the
    /// left edge and a green band along the top.
    fn page(scene: &mut anyrender::Scene) {
        let fill = |scene: &mut anyrender::Scene, colour: Color, r: Rect| {
            scene.fill(Fill::NonZero, Affine::IDENTITY, colour, None, &r);
        };
        fill(scene, Color::from_rgb8(255, 255, 255), Rect::new(0.0, 0.0, f64::from(W), f64::from(H)));
        for x in (0..W).step_by(16) {
            fill(scene, Color::from_rgb8(40, 80, 220), Rect::new(f64::from(x), 0.0, f64::from(x + 8), f64::from(H)));
        }
        fill(scene, Color::from_rgb8(220, 40, 40), Rect::new(0.0, 0.0, 3.0, f64::from(H)));
        fill(scene, Color::from_rgb8(30, 160, 60), Rect::new(0.0, 0.0, f64::from(W), 5.0));
    }

    /// The page with an overlay over all of it: `backdrop-filter: blur(sigma)`,
    /// a 10% black background and `opacity: alpha`.
    fn frame(alpha: f32, sigma: f32) -> Vec<RenderCommand> {
        let mut scene = anyrender::Scene::new();
        page(&mut scene);
        let all = Rect::new(0.0, 0.0, f64::from(W), f64::from(H));
        let backdrop = Arc::new(Filter::linear_list([FilterEffect::blur(sigma)].into_iter()));
        scene.push_layer(Fill::NonZero, BlendMode::default(), alpha, Affine::IDENTITY, &all, None, Some(backdrop));
        scene.fill(Fill::NonZero, Affine::IDENTITY, Color::from_rgba8(0, 0, 0, 26), None, &all);
        scene.pop_layer();
        scene.commands
    }

    /// `commands` drawn by the backdrop's path: `blurred` made in full, then
    /// the frame replayed with it.
    fn drawn(off: &mut Offscreen, commands: &[RenderCommand]) -> Vec<u8> {
        let bounds = crate::damage::visible_bounds(commands);
        let found = find(commands).expect("a backdrop layer");
        let device = off.device_handle.device.clone();
        let kept = Kept::new(&device, (W, H), reach(found.sigma), &mut off.bindings);
        let target = off.target(W, H);
        let view = target.create_view(&TextureViewDescriptor::default());
        let window = Rect::new(0.0, 0.0, f64::from(W), f64::from(H));
        {
            let (mut canvas, scene) = off.canvas();
            kept.blur_all(&mut canvas, scene, commands, &bounds, found).unwrap();
            let draw = kept.draw(found);
            canvas
                .draw(scene, &view, (W, H), window, TargetInit::Clear(ClearSettings::default()), None, |painter| {
                    crate::damage::replay(painter, commands, &bounds, window, Some(&draw));
                })
                .unwrap();
        }
        kept.release(&mut off.bindings);
        off.read(&target).unwrap()
    }

    /// `commands` drawn plainly, as a frame without backdrops is.
    fn plain(off: &mut Offscreen, commands: &[RenderCommand]) -> Vec<u8> {
        let bounds = crate::damage::visible_bounds(commands);
        let target = off.target(W, H);
        let view = target.create_view(&TextureViewDescriptor::default());
        let window = Rect::new(0.0, 0.0, f64::from(W), f64::from(H));
        let (mut canvas, scene) = off.canvas();
        canvas
            .draw(scene, &view, (W, H), window, TargetInit::Clear(ClearSettings::default()), None, |painter| {
                crate::damage::replay(painter, commands, &bounds, window, None);
            })
            .unwrap();
        off.read(&target).unwrap()
    }

    /// A Gaussian blur of `pixels` on the CPU, exactly, separably, with what
    /// lies past an edge either mirrored (`mirror`) or transparent.
    fn gaussian(pixels: &[u8], sigma: f32, mirror: bool) -> Vec<f32> {
        let radius = (3.0 * sigma).ceil() as i64;
        let weights: Vec<f32> =
            (-radius..=radius).map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let total: f32 = weights.iter().sum();
        let (w, h) = (W as i64, H as i64);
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
        let mut across = vec![0.0f32; src.len()];
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let mut sum = 0.0;
                    for (k, wt) in weights.iter().enumerate() {
                        if let Some(sx) = at(w, x + k as i64 - radius) {
                            sum += wt * src[((y * w + sx) * 4 + c) as usize];
                        }
                    }
                    across[((y * w + x) * 4 + c) as usize] = sum / total;
                }
            }
        }
        let mut out = vec![0.0f32; src.len()];
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let mut sum = 0.0;
                    for (k, wt) in weights.iter().enumerate() {
                        if let Some(sy) = at(h, y + k as i64 - radius) {
                            sum += wt * across[((sy * w + x) * 4 + c) as usize];
                        }
                    }
                    out[((y * w + x) * 4 + c) as usize] = sum / total;
                }
            }
        }
        out
    }

    /// What a browser draws: the page; over it, with the overlay's opacity,
    /// the blurred page under the overlay's 10% black.
    fn composite(page: &[u8], blurred: &[f32], alpha: f32) -> Vec<f32> {
        let black = 26.0 / 255.0;
        page.chunks(4)
            .zip(blurred.chunks(4))
            .flat_map(|(p, b)| {
                (0..4).map(move |c| {
                    let layer_alpha = b[3] / 255.0 * (1.0 - black) + black;
                    let layer = if c == 3 { layer_alpha * 255.0 } else { b[c] * (1.0 - black) };
                    let under = f32::from(p[c]);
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

    /// Step 1: the backdrop blurred in full is the page blurred, mirrored at
    /// the window's edges, under the overlay, at the overlay's opacity.
    #[test]
    fn a_backdrop_blur_matches_a_reference_with_mirrored_edges() {
        let Ok(mut off) = Offscreen::new() else {
            eprintln!("skipped, no GPU");
            return;
        };
        let sigma = 4.0;
        let mut page_commands = anyrender::Scene::new();
        page(&mut page_commands);
        let page_pixels = plain(&mut off, &page_commands.commands);
        for alpha in [1.0, 0.5] {
            let got = drawn(&mut off, &frame(alpha, sigma));
            let want = composite(&page_pixels, &gaussian(&page_pixels, sigma, true), alpha);
            let (max, mean) = largest_difference(&got, &want);
            eprintln!("alpha {alpha}: against the mirrored reference, largest difference {max:.1}, mean {mean:.2}");
            // vello's blur is a downscaled approximation of a Gaussian: 1.6 and
            // 0.27 measured at full opacity.
            assert!(max <= 3.0 && mean <= 0.5, "alpha {alpha}: {max:.1} at most, {mean:.2} on average");
            // The edges are mirrored, not faded: along the left and top
            // edges, a blur with nothing past them is far from what is drawn.
            let unmirrored = composite(&page_pixels, &gaussian(&page_pixels, sigma, false), alpha);
            let edges = |pixels: &[u8]| -> Vec<usize> {
                (0..pixels.len()).filter(|i| (i / 4) as u32 % W < 2 || (i / 4) as u32 / W < 2).collect()
            };
            let off_edge = edges(&got).into_iter().map(|i| (f32::from(got[i]) - unmirrored[i]).abs()).fold(0.0, f32::max);
            eprintln!("alpha {alpha}: at the edges, {off_edge:.1} from a blur with nothing past them");
            assert!(off_edge > 10.0, "alpha {alpha}: the edges look unmirrored");
        }
    }

    #[test]
    fn reach_covers_vellos_blur() {
        // blur(4px) at 2x: two downscales, a 13-tap kernel at a quarter.
        assert_eq!(reach(8.0), 40);
        assert_eq!(reach(4.0), 20);
        assert_eq!(reach(4.0) % 2, 0);
    }

    #[test]
    fn find_takes_the_first_backdrop_layer_that_can_see_the_page() {
        let found = find(&frame(1.0, 4.0)).unwrap();
        assert_eq!(found.sigma, 4.0);
        // Inside a group with an opacity, it is not drawn.
        let mut scene = anyrender::Scene::new();
        let all = Rect::new(0.0, 0.0, 10.0, 10.0);
        let backdrop = Arc::new(Filter::linear_list([FilterEffect::blur(4.0)].into_iter()));
        scene.push_layer(Fill::NonZero, BlendMode::default(), 0.5, Affine::IDENTITY, &all, None, None);
        scene.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &all, None, Some(backdrop));
        scene.pop_layer();
        scene.pop_layer();
        assert_eq!(find(&scene.commands), None);
        // At 2x, its blur is twice as wide in device pixels.
        let mut scene = anyrender::Scene::new();
        let backdrop = Arc::new(Filter::linear_list([FilterEffect::blur(4.0)].into_iter()));
        scene.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::scale(2.0), &all, None, Some(backdrop));
        scene.pop_layer();
        assert_eq!(find(&scene.commands).map(|f| f.sigma), Some(8.0));
    }
}
