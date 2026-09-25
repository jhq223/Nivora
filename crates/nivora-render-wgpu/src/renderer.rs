use std::{collections::HashMap, error::Error};

use glyphon::{
    Cache, Color as GlyphColor, Resolution, SwashCache, TextArea, TextAtlas, TextBounds,
    TextRenderer, Viewport,
};
use nivora_platform::{
    Color, DrawCommand, FontRole, Frame, ImageBackend, ImageInterpolation, ImageOptions, Point,
    Rect, RenderBackend, RgbaImage, Size, TextAlign, TextMeasurer,
};
use nivora_text::TextLayout;

use crate::{
    geometry::{SHADER, Vertex, append_box_shadow, append_line, append_radial_glow, append_shape},
    image::{ImagePipeline, ImageUploadError, ImageVertex, append_image_quad, image_quad},
};

/// Recoverable failures while preparing or drawing a display list.
#[derive(Debug)]
pub enum WgpuError {
    TextPrepare(glyphon::PrepareError),
    TextRender(glyphon::RenderError),
}

impl std::fmt::Display for WgpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TextPrepare(error) => write!(f, "text preparation failed: {error}"),
            Self::TextRender(error) => write!(f, "text rendering failed: {error}"),
        }
    }
}

impl Error for WgpuError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::TextPrepare(error) => Some(error),
            Self::TextRender(error) => Some(error),
        }
    }
}

impl From<glyphon::PrepareError> for WgpuError {
    fn from(error: glyphon::PrepareError) -> Self {
        Self::TextPrepare(error)
    }
}

impl From<glyphon::RenderError> for WgpuError {
    fn from(error: glyphon::RenderError) -> Self {
        Self::TextRender(error)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Clip {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Clip {
    fn viewport(width: u32, height: u32) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }
    fn intersect(self, rect: Rect) -> Self {
        let left = self
            .left
            .max(rect.x.floor().max(0.0) as u32)
            .min(self.right);
        let top = self
            .top
            .max(rect.y.floor().max(0.0) as u32)
            .min(self.bottom);
        let right = self
            .right
            .min((rect.x + rect.width).ceil().max(0.0) as u32)
            .max(left);
        let bottom = self
            .bottom
            .min((rect.y + rect.height).ceil().max(0.0) as u32)
            .max(top);
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
    fn nonempty(self) -> bool {
        self.right > self.left && self.bottom > self.top
    }
}

struct RectDraw {
    start: u32,
    end: u32,
    clip: Clip,
}

struct TextDraw {
    key: TextKey,
    bounds: Rect,
    color: Color,
    clip: Clip,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct TextKey {
    text: String,
    font_size: u32,
    width: u32,
    align: TextAlign,
    font: FontRole,
}

struct CachedText {
    buffer: glyphon::Buffer,
    last_used: u64,
}

struct ImageDraw {
    start: u32,
    end: u32,
    clip: Clip,
    asset: String,
    interpolation: ImageInterpolation,
}

#[derive(Clone, Copy)]
enum Draw {
    Rect(usize),
    Text(usize),
    Image(usize),
}

struct Geometry {
    vertices: Vec<Vertex>,
    image_vertices: Vec<ImageVertex>,
    rects: Vec<RectDraw>,
    images: Vec<ImageDraw>,
    draws: Vec<Draw>,
    text_batches: Vec<std::ops::Range<usize>>,
    size: Size,
    srgb_target: bool,
}

impl Geometry {
    fn new(size: Size, srgb_target: bool) -> Self {
        Self {
            vertices: Vec::new(),
            image_vertices: Vec::new(),
            rects: Vec::new(),
            images: Vec::new(),
            draws: Vec::new(),
            text_batches: Vec::new(),
            size,
            srgb_target,
        }
    }

    fn reset(&mut self, size: Size) {
        self.vertices.clear();
        self.image_vertices.clear();
        self.rects.clear();
        self.images.clear();
        self.draws.clear();
        self.text_batches.clear();
        self.size = size;
    }

    fn record_text(&mut self, index: usize) {
        if let Some(Draw::Text(batch)) = self.draws.last() {
            self.text_batches[*batch].end = index + 1;
        } else {
            self.text_batches.push(index..index + 1);
            self.draws.push(Draw::Text(self.text_batches.len() - 1));
        }
    }

    fn add_rect(&mut self, rect: Rect, color: Color, clip: Clip) {
        self.add_shape(rect, color, 0.0, 0.0, clip);
    }

    fn add_line(&mut self, from: Point, to: Point, color: Color, width: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let start = self.vertices.len() as u32;
        append_line(
            &mut self.vertices,
            from,
            to,
            color,
            width,
            self.size,
            self.srgb_target,
        );
        self.record_rect(start, self.vertices.len() as u32, clip);
    }

    fn add_box_shadow(
        &mut self,
        rect: Rect,
        color: Color,
        radius: f32,
        blur: f32,
        offset_y: f32,
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let start = self.vertices.len() as u32;
        append_box_shadow(
            &mut self.vertices,
            rect,
            color,
            radius,
            blur,
            offset_y,
            self.size,
            self.srgb_target,
        );
        self.record_rect(start, self.vertices.len() as u32, clip);
    }

    fn add_shape(&mut self, rect: Rect, color: Color, radius: f32, stroke: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let start = self.vertices.len() as u32;
        append_shape(
            &mut self.vertices,
            rect,
            color,
            radius,
            stroke,
            self.size,
            self.srgb_target,
        );
        let end = self.vertices.len() as u32;
        self.record_rect(start, end, clip);
    }

    fn record_rect(&mut self, start: u32, end: u32, clip: Clip) {
        if end == start {
            return;
        }
        if let Some(Draw::Rect(index)) = self.draws.last()
            && self.rects[*index].clip == clip
        {
            self.rects[*index].end = end;
            return;
        }
        self.rects.push(RectDraw { start, end, clip });
        self.draws.push(Draw::Rect(self.rects.len() - 1));
    }

    #[allow(clippy::too_many_arguments)]
    fn add_focus_ring(
        &mut self,
        rect: Rect,
        base: Color,
        glow: Color,
        radius: f32,
        stroke: f32,
        gradient: nivora_platform::Point,
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let start = self.vertices.len() as u32;
        append_shape(
            &mut self.vertices,
            rect,
            base,
            radius,
            stroke,
            self.size,
            self.srgb_target,
        );
        append_radial_glow(
            &mut self.vertices,
            rect,
            glow,
            gradient,
            radius,
            stroke,
            self.size,
            self.srgb_target,
        );
        append_radial_glow(
            &mut self.vertices,
            rect,
            glow,
            nivora_platform::Point {
                x: 1.0 - gradient.x,
                y: 1.0 - gradient.y,
            },
            radius,
            stroke,
            self.size,
            self.srgb_target,
        );
        let end = self.vertices.len() as u32;
        self.record_rect(start, end, clip);
    }

    fn add_image(
        &mut self,
        rect: Rect,
        asset: &str,
        options: ImageOptions,
        dimensions: (u32, u32),
        clip: Clip,
    ) {
        let clip = clip.intersect(rect);
        let Some(quad) = image_quad(rect, dimensions.0, dimensions.1, options) else {
            return;
        };
        if !clip.nonempty() {
            return;
        }
        let start = self.image_vertices.len() as u32;
        append_image_quad(
            &mut self.image_vertices,
            quad,
            self.size.width,
            self.size.height,
            options.opacity,
        );
        let end = self.image_vertices.len() as u32;
        self.images.push(ImageDraw {
            start,
            end,
            clip,
            asset: asset.to_owned(),
            interpolation: options.interpolation,
        });
        self.draws.push(Draw::Image(self.images.len() - 1));
    }
}

/// A host-owned wgpu texture and the device used to render into it.
pub struct WgpuTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
}

/// Device and queue used to upload a decoded image before drawing frames.
pub struct WgpuUpload<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
}

#[derive(Default)]
struct VertexBuffer {
    buffer: Option<wgpu::Buffer>,
    capacity: u64,
}

impl VertexBuffer {
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, label: &str, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let needed = bytes.len() as u64;
        if needed > self.capacity {
            self.capacity = needed.next_power_of_two().max(1024);
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: self.capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        queue.write_buffer(self.buffer.as_ref().expect("allocated above"), 0, bytes);
    }
}

/// Renders Nivora rectangles and shaped glyphs on a caller-owned wgpu surface.
pub struct WgpuRenderer {
    layout: TextLayout,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderers: Vec<TextRenderer>,
    text_cache: HashMap<TextKey, CachedText>,
    frame_index: u64,
    rect_pipeline: wgpu::RenderPipeline,
    image_pipeline: ImagePipeline,
    geometry: Geometry,
    texts: Vec<TextDraw>,
    rect_buffer: VertexBuffer,
    image_buffer: VertexBuffer,
}

impl WgpuRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self::new_with_text_layout(device, queue, format, TextLayout::new())
    }

    /// Creates a renderer with an application-provided body font.
    /// The same face is used for measuring and drawing text.
    pub fn with_body_font(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        data: Vec<u8>,
        family: impl Into<String>,
    ) -> Self {
        Self::new_with_text_layout(
            device,
            queue,
            format,
            TextLayout::with_body_font(data, family),
        )
    }

    fn new_with_text_layout(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        layout: TextLayout,
    ) -> Self {
        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let atlas = TextAtlas::new(device, queue, &cache, format);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nivora rectangles"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let rect_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nivora rectangle pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::layout())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            layout,
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderers: Vec::new(),
            text_cache: HashMap::new(),
            frame_index: 0,
            rect_pipeline,
            image_pipeline: ImagePipeline::new(device, format),
            geometry: Geometry::new(Size::default(), format.is_srgb()),
            texts: Vec::new(),
            rect_buffer: VertexBuffer::default(),
            image_buffer: VertexBuffer::default(),
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        frame: &Frame,
    ) -> Result<(), WgpuError> {
        let width = frame.size.width.ceil() as u32;
        let height = frame.size.height.ceil() as u32;
        if width == 0 || height == 0 {
            return Ok(());
        }
        self.frame_index = self.frame_index.wrapping_add(1);
        let frame_index = self.frame_index;
        let geometry = &mut self.geometry;
        geometry.reset(frame.size);
        let texts = &mut self.texts;
        texts.clear();
        let mut clips = vec![Clip::viewport(width, height)];
        {
            let mut fonts = self.layout.font_system_mut();
            for command in &frame.commands {
                let clip = *clips.last().expect("viewport clip exists");
                match command {
                    DrawCommand::PushClip { rect } => clips.push(clip.intersect(*rect)),
                    DrawCommand::PopClip => {
                        if clips.len() > 1 {
                            clips.pop();
                        }
                    }
                    DrawCommand::FillRect { rect, color } => geometry.add_rect(*rect, *color, clip),
                    DrawCommand::FillRoundedRect {
                        rect,
                        color,
                        radius,
                    } => geometry.add_shape(*rect, *color, *radius, 0.0, clip),
                    DrawCommand::StrokeRect { rect, color, width } => {
                        if *width > 0.0 {
                            geometry.add_shape(*rect, *color, 0.0, *width, clip);
                        }
                    }
                    DrawCommand::StrokeRoundedRect {
                        rect,
                        color,
                        width,
                        radius,
                    } => {
                        if *width > 0.0 {
                            geometry.add_shape(*rect, *color, *radius, *width, clip);
                        }
                    }
                    DrawCommand::FocusRing {
                        rect,
                        base,
                        glow,
                        width,
                        radius,
                        gradient,
                    } => {
                        geometry
                            .add_focus_ring(*rect, *base, *glow, *radius, *width, *gradient, clip);
                    }
                    DrawCommand::BoxShadow {
                        rect,
                        color,
                        radius,
                        blur,
                        offset_y,
                    } => geometry.add_box_shadow(*rect, *color, *radius, *blur, *offset_y, clip),
                    DrawCommand::StrokeLine {
                        from,
                        to,
                        color,
                        width,
                    } => geometry.add_line(*from, *to, *color, *width, clip),
                    DrawCommand::Text {
                        bounds,
                        text,
                        font_size,
                        color,
                        align,
                        font,
                    } if bounds.width > 0.0 && bounds.height > 0.0 => {
                        let clip = clip.intersect(*bounds);
                        if !clip.nonempty() {
                            continue;
                        }
                        let key = TextKey {
                            text: text.clone(),
                            font_size: font_size.to_bits(),
                            width: bounds.width.to_bits(),
                            align: *align,
                            font: *font,
                        };
                        self.text_cache
                            .entry(key.clone())
                            .or_insert_with(|| CachedText {
                                buffer: TextLayout::buffer(
                                    &mut fonts,
                                    text,
                                    nivora_platform::TextStyle {
                                        font_size: *font_size,
                                        font: *font,
                                        align: *align,
                                    },
                                    Some(bounds.width),
                                ),
                                last_used: frame_index,
                            })
                            .last_used = frame_index;
                        texts.push(TextDraw {
                            key,
                            bounds: *bounds,
                            color: *color,
                            clip,
                        });
                        geometry.record_text(texts.len() - 1);
                    }
                    DrawCommand::Image {
                        rect,
                        asset,
                        options,
                    } => {
                        if let Some(dimensions) = self.image_pipeline.dimensions(asset) {
                            geometry.add_image(*rect, asset, *options, dimensions, clip);
                        } else {
                            geometry.add_rect(
                                *rect,
                                Color {
                                    a: options.opacity,
                                    ..Color::rgb(91, 91, 105)
                                },
                                clip,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        self.viewport.update(queue, Resolution { width, height });
        while self.text_renderers.len() < geometry.text_batches.len() {
            self.text_renderers.push(TextRenderer::new(
                &mut self.atlas,
                device,
                wgpu::MultisampleState::default(),
                None,
            ));
        }
        for (batch, renderer) in geometry.text_batches.iter().zip(&mut self.text_renderers) {
            let areas = texts[batch.clone()].iter().map(|item| {
                let cached = self.text_cache.get(&item.key).expect("text cached above");
                TextArea {
                    buffer: &cached.buffer,
                    left: item.bounds.x,
                    top: item.bounds.y,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: item.clip.left as i32,
                        top: item.clip.top as i32,
                        right: item.clip.right as i32,
                        bottom: item.clip.bottom as i32,
                    },
                    default_color: GlyphColor::rgba(
                        item.color.r,
                        item.color.g,
                        item.color.b,
                        item.color.a,
                    ),
                    custom_glyphs: &[],
                }
            });
            renderer.prepare(
                device,
                queue,
                &mut self.layout.font_system_mut(),
                &mut self.atlas,
                &self.viewport,
                areas,
                &mut self.swash_cache,
            )?;
        }
        self.rect_buffer.upload(
            device,
            queue,
            "nivora rectangles",
            bytemuck::cast_slice(&geometry.vertices),
        );
        self.image_buffer.upload(
            device,
            queue,
            "nivora image vertices",
            bytemuck::cast_slice(&geometry.image_vertices),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("nivora frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("nivora UI"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for &draw in &geometry.draws {
                match draw {
                    Draw::Rect(index) => {
                        let draw = &geometry.rects[index];
                        let Some(buffer) = &self.rect_buffer.buffer else {
                            continue;
                        };
                        if !draw.clip.nonempty() {
                            continue;
                        }
                        pass.set_pipeline(&self.rect_pipeline);
                        pass.set_vertex_buffer(0, buffer.slice(..));
                        pass.set_scissor_rect(
                            draw.clip.left,
                            draw.clip.top,
                            draw.clip.right - draw.clip.left,
                            draw.clip.bottom - draw.clip.top,
                        );
                        pass.draw(draw.start..draw.end, 0..1);
                    }
                    Draw::Text(index) => {
                        pass.set_scissor_rect(0, 0, width, height);
                        self.text_renderers[index].render(
                            &self.atlas,
                            &self.viewport,
                            &mut pass,
                        )?;
                    }
                    Draw::Image(index) => {
                        let draw = &geometry.images[index];
                        let Some(buffer) = &self.image_buffer.buffer else {
                            continue;
                        };
                        let Some(bind_group) =
                            self.image_pipeline.binding(&draw.asset, draw.interpolation)
                        else {
                            continue;
                        };
                        pass.set_pipeline(&self.image_pipeline.pipeline);
                        pass.set_bind_group(0, bind_group, &[]);
                        pass.set_vertex_buffer(0, buffer.slice(..));
                        pass.set_scissor_rect(
                            draw.clip.left,
                            draw.clip.top,
                            draw.clip.right - draw.clip.left,
                            draw.clip.bottom - draw.clip.top,
                        );
                        pass.draw(draw.start..draw.end, 0..1);
                    }
                }
            }
        }
        queue.submit(Some(encoder.finish()));
        self.atlas.trim();
        if frame_index.is_multiple_of(120) {
            let oldest = frame_index.saturating_sub(120);
            self.text_cache.retain(|_, entry| entry.last_used >= oldest);
        }
        Ok(())
    }
}

impl<'a> RenderBackend<WgpuTarget<'a>> for WgpuRenderer {
    type Error = WgpuError;

    fn render(&mut self, target: WgpuTarget<'a>, frame: &Frame) -> Result<(), Self::Error> {
        self.render(target.device, target.queue, target.view, frame)
    }
}

impl<'a> ImageBackend<WgpuUpload<'a>> for WgpuRenderer {
    type Error = ImageUploadError;

    fn upload_image(
        &mut self,
        context: WgpuUpload<'a>,
        asset: &str,
        image: RgbaImage<'_>,
    ) -> Result<(), Self::Error> {
        self.image_pipeline
            .upload(context.device, context.queue, asset.to_owned(), image)
    }

    fn remove_image(&mut self, _context: WgpuUpload<'a>, asset: &str) -> bool {
        self.image_pipeline.remove(asset)
    }
}

impl TextMeasurer for WgpuRenderer {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        max_width: Option<f32>,
    ) -> Size {
        self.layout.measure_text(text, style, max_width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_rectangles_share_a_draw_without_crossing_clip_boundaries() {
        let size = Size {
            width: 128.0,
            height: 32.0,
        };
        let clip = Clip::viewport(128, 32);
        let mut geometry = Geometry::new(size, true);
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 16.0,
            height: 16.0,
        };
        geometry.add_rect(rect, Color::WHITE, clip);
        geometry.add_rect(Rect { x: 16.0, ..rect }, Color::WHITE, clip);
        assert_eq!(geometry.rects.len(), 1);
        assert_eq!(geometry.rects[0].end - geometry.rects[0].start, 12);
        geometry.add_rect(rect, Color::WHITE, clip.intersect(rect));
        assert_eq!(geometry.rects.len(), 2);
    }

    #[test]
    fn text_layout_cache_reuses_shape_and_keys_changed_width() {
        let instance = wgpu::Instance::default();
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        else {
            eprintln!("No wgpu adapter available; skipping text cache test");
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("wgpu device");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nivora text cache test"),
            size: wgpu::Extent3d {
                width: 128,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut renderer = WgpuRenderer::new(&device, &queue, format);
        let mut frame = Frame {
            size: Size {
                width: 128.0,
                height: 32.0,
            },
            commands: vec![DrawCommand::Text {
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 32.0,
                },
                text: "Cached".into(),
                font_size: 18.0,
                color: Color::WHITE,
                align: TextAlign::Start,
                font: FontRole::Body,
            }],
        };
        renderer.render(&device, &queue, &view, &frame).unwrap();
        let first_buffer = &renderer.text_cache.values().next().unwrap().buffer as *const _;
        renderer.render(&device, &queue, &view, &frame).unwrap();
        assert_eq!(renderer.text_cache.len(), 1);
        assert_eq!(
            first_buffer,
            &renderer.text_cache.values().next().unwrap().buffer as *const _
        );
        if let DrawCommand::Text { bounds, .. } = &mut frame.commands[0] {
            bounds.width = 80.0;
        }
        renderer.render(&device, &queue, &view, &frame).unwrap();
        assert_eq!(renderer.text_cache.len(), 2);
    }
}
