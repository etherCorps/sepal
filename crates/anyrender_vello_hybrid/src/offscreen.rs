//! sepal patch: this whole file. Upstream can only draw into a window.
//!
//! Draws a scene with the same renderer the window uses, into a texture, and
//! reads the pixels back. For looking at what the GPU renderer produces
//! without a window; needs a GPU, which a CI machine may not have.

use std::num::NonZeroU32;

use anyrender::{PaintScene, ResourceId};
use peniko::Color;
use rustc_hash::FxHashMap;
use vello_common::paint::ImageId;
use vello_gpu::{ClearSettings, RenderTargetConfig, Renderer, Resources, Scene, TargetInit};
use wgpu::{
    BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Extent3d, TexelCopyBufferInfo,
    TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages, TextureView, TextureViewDescriptor,
};
use wgpu_context::{DeviceHandle, WGPUContext};

use crate::backdrop::Canvas;
use crate::scene::OwnTexture;
use crate::{VelloHybridRendererOptions, VelloHybridScenePainter};


/// A GPU device with the window's renderer on it, drawing into textures.
pub(crate) struct Offscreen {
    pub(crate) device_handle: DeviceHandle,
    renderer: Renderer,
    resources: Resources,
    cache: FxHashMap<u64, ImageId>,
    own_textures: FxHashMap<u64, OwnTexture>,
    pub(crate) bindings: FxHashMap<ResourceId, TextureView>,
    atlas_page: (u16, u16),
    pub(crate) scene: Scene,
    /// Of every texture it draws into.
    format: TextureFormat,
}

impl Offscreen {
    /// `Err` without a GPU. Draws RGBA.
    pub(crate) fn new() -> Result<Self, String> {
        Self::with_format(TextureFormat::Rgba8Unorm)
    }

    /// Drawing into textures of `format`: a window's is BGRA.
    pub(crate) fn with_format(format: TextureFormat) -> Result<Self, String> {
        let options = VelloHybridRendererOptions::default();
        let features = wgpu::Features::CLEAR_TEXTURE | wgpu::Features::PIPELINE_CACHE;
        let context = WGPUContext::with_features_and_limits(Some(features), None);
        let device_handle = pollster::block_on(DeviceHandle::new_from_compatible_surface(
            context.instance.clone(),
            None,
            context.extra_features(),
            context.override_limits(),
        ))
        .map_err(|error| format!("no GPU device: {error:?}"))?;
        let (renderer, resources) = Renderer::new_with(
            &device_handle.device,
            // The first frame sets the real size (`maybe_update_config_buffer`).
            &RenderTargetConfig { format, width: 1, height: 1 },
            options.render_settings,
        );
        Ok(Self {
            device_handle,
            renderer,
            resources,
            cache: FxHashMap::default(),
            own_textures: FxHashMap::default(),
            bindings: FxHashMap::default(),
            atlas_page: options.render_settings.memory_settings.image_atlas_config.atlas_size,
            scene: Scene::new_with(1, 1, options.render_settings.level),
            format,
        })
    }

    /// For tests that compare pixels: `None`, saying so, without a GPU, or
    /// with a software one (llvmpipe, lavapipe, WARP), where tolerances
    /// measured on a real GPU need not hold. Says which GPU, once.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Option<Self> {
        Self::for_tests_in(TextureFormat::Rgba8Unorm)
    }

    /// `for_tests`, drawing into textures of `format`.
    #[cfg(test)]
    pub(crate) fn for_tests_in(format: TextureFormat) -> Option<Self> {
        let Ok(off) = Self::with_format(format) else {
            eprintln!("skipped, no GPU");
            return None;
        };
        let info = off.device_handle.adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu {
            eprintln!("skipped, software GPU: {} ({:?})", info.name, info.backend);
            return None;
        }
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| eprintln!("GPU: {} ({:?}, {:?})", info.name, info.backend, info.device_type));
        Some(off)
    }

    /// What drawing into one of this device's textures needs, and the scene to draw with.
    pub(crate) fn canvas(&mut self) -> (Canvas<'_>, &mut Scene) {
        let canvas = Canvas {
            renderer: &mut self.renderer,
            resources: &mut self.resources,
            device_handle: &self.device_handle,
            cache: &mut self.cache,
            own_textures: &mut self.own_textures,
            texture_bindings: &mut self.bindings,
            atlas_page: self.atlas_page,
            format: self.format,
        };
        (canvas, &mut self.scene)
    }

    /// A texture to draw into and read back.
    pub(crate) fn target(&self, width: u32, height: u32) -> Texture {
        self.device_handle.device.create_texture(&TextureDescriptor {
            label: Some("offscreen target"),
            size: Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// The texture's pixels: RGBA, 8 bits per channel, row by row.
    pub(crate) fn read(&self, texture: &Texture) -> Result<Vec<u8>, String> {
        let (device, queue) = (&self.device_handle.device, &self.device_handle.queue);
        let (width, height) = (texture.width(), texture.height());
        // Rows in a copy have to be padded to a multiple of 256 bytes.
        let row = width as usize * 4;
        let padded = row.div_ceil(256) * 256;
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("offscreen readback"),
            size: (padded * height as usize) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("offscreen readback"),
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: NonZeroU32::new(padded as u32).map(u32::from),
                    rows_per_image: None,
                },
            },
            Extent3d { width, height, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("waiting for the GPU failed: {error:?}"))?;
        let data = slice
            .get_mapped_range()
            .map_err(|error| format!("reading the pixels back failed: {error:?}"))?;
        let mut pixels = Vec::with_capacity(row * height as usize);
        for line in data.chunks(padded) {
            pixels.extend_from_slice(&line[..row]);
        }
        Ok(pixels)
    }
}

/// Render what `draw` paints onto a white page of `width` × `height` pixels.
/// Returns RGBA, 8 bits per channel, row by row.
pub fn render_to_rgba(
    width: u32,
    height: u32,
    draw: impl FnOnce(&mut VelloHybridScenePainter<'_>),
) -> Result<Vec<u8>, String> {
    Offscreen::new()?.render(width, height, draw)
}

impl Offscreen {
    /// `render_to_rgba` on this device.
    pub(crate) fn render(
        &mut self,
        width: u32,
        height: u32,
        draw: impl FnOnce(&mut VelloHybridScenePainter<'_>),
    ) -> Result<Vec<u8>, String> {
        let target = self.target(width, height);
        let view = target.create_view(&TextureViewDescriptor::default());
        let everything = kurbo::Rect::new(0., 0., width as f64, height as f64);
        let (mut canvas, scene) = self.canvas();
        canvas.draw(
            scene,
            &view,
            (width, height),
            everything,
            TargetInit::Clear(ClearSettings::default()),
            None,
            |painter| {
                painter.fill(peniko::Fill::NonZero, kurbo::Affine::IDENTITY, Color::WHITE, None, &everything);
                draw(painter);
            },
        )?;
        self.read(&target)
    }
}
