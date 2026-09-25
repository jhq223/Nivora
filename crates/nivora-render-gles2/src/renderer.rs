use std::{collections::HashMap, error::Error, fmt};

use crate::text_backend::TextEngine;
use glow::HasContext;
use nivora_platform::{
    Color, DrawCommand, Frame, ImageBackend, ImageInterpolation, Point, Rect, RenderBackend,
    RgbaImage, Size, TextMeasurer,
};

use crate::{
    geometry::{
        SHAPE_FRAGMENT_SHADER, SHAPE_VERTEX_SHADER, Vertex, append_box_shadow, append_line,
        append_radial_glow, append_shape,
    },
    image::{
        ImageQuad, TEXTURE_FRAGMENT_SHADER, TEXTURE_VERTEX_SHADER, TextureVertex, append_quad,
        image_quad,
    },
    text::{CachedText, GlyphAtlas, TextKey},
};

#[derive(Debug)]
pub enum Gles2Error {
    Font(String),
    Resource(String),
    GlOperation {
        operation: &'static str,
        code: u32,
    },
    Shader(String),
    Program(String),
    InvalidFrameSize,
    UnsupportedTextureSize(i32),
    InvalidAtlasOptions,
    ImageTooLarge {
        width: u32,
        height: u32,
        maximum: i32,
    },
    GlyphTooLarge,
    VertexBufferTooLarge,
}

impl fmt::Display for Gles2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Font(message) => write!(f, "Font: {message}"),
            Self::Resource(message) => write!(f, "OpenGL resource: {message}"),
            Self::GlOperation { operation, code } => {
                write!(f, "OpenGL {operation} failed: 0x{code:x}")
            }
            Self::Shader(message) => write!(f, "OpenGL shader: {message}"),
            Self::Program(message) => write!(f, "OpenGL program: {message}"),
            Self::InvalidFrameSize => write!(
                f,
                "frame size must be finite, nonnegative, and fit a GLES2 viewport"
            ),
            Self::UnsupportedTextureSize(size) => {
                write!(f, "GLES2 texture limit {size} is too small")
            }
            Self::InvalidAtlasOptions => write!(
                f,
                "glyph page size must be at least 64 and cached page count must be positive"
            ),
            Self::ImageTooLarge {
                width,
                height,
                maximum,
            } => {
                write!(
                    f,
                    "image {width}x{height} exceeds GLES2 texture limit {maximum}"
                )
            }
            Self::GlyphTooLarge => write!(f, "glyph exceeds the atlas page size"),
            Self::VertexBufferTooLarge => write!(f, "frame vertices exceed GLES2 buffer limits"),
        }
    }
}

impl Error for Gles2Error {}

/// Glyph atlas memory policy. More pages reduce rerasterization while
/// scrolling through many distinct characters; smaller pages reduce VRAM use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gles2Options {
    /// Requested side length of a square RGBA8 atlas page. Clamped to the
    /// device's `MAX_TEXTURE_SIZE`.
    pub glyph_page_size: u32,
    /// Number of pages to retain while they are not used by the current frame.
    /// A frame needing more pages may temporarily exceed this count.
    pub cached_glyph_pages: usize,
}

impl Default for Gles2Options {
    fn default() -> Self {
        Self {
            glyph_page_size: 1024,
            cached_glyph_pages: 4,
        }
    }
}

/// A scope in which the host keeps one GL context current on this thread.
/// Renderers borrow this scope and delete their GL resources before it ends.
#[must_use]
pub struct Gles2Target<'a> {
    gl: &'a glow::Context,
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl<'a> Gles2Target<'a> {
    /// # Safety
    /// `gl` must remain current on this thread for the entire lifetime of this
    /// scope and every renderer borrowing it, including during unwinding.
    /// Bind a framebuffer at least as large as each frame before rendering.
    pub unsafe fn new(gl: &'a glow::Context) -> Self {
        Self {
            gl,
            _thread: std::marker::PhantomData,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clip {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Clip {
    fn viewport(width: i32, height: i32) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    fn intersect(self, rect: Rect) -> Self {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width <= 0.0
            || rect.height <= 0.0
        {
            return Self {
                right: self.left,
                bottom: self.top,
                ..self
            };
        }
        let left = self.left.max(rect.x.floor() as i32).min(self.right);
        let top = self.top.max(rect.y.floor() as i32).min(self.bottom);
        let right = self
            .right
            .min((rect.x + rect.width).ceil() as i32)
            .max(left);
        let bottom = self
            .bottom
            .min((rect.y + rect.height).ceil() as i32)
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum BatchKind {
    Shape,
    Texture {
        texture: glow::Texture,
        interpolation: ImageInterpolation,
    },
}

struct Batch {
    kind: BatchKind,
    first: i32,
    count: i32,
    clip: Clip,
}

#[derive(Default)]
struct Geometry {
    shapes: Vec<Vertex>,
    textures: Vec<TextureVertex>,
    batches: Vec<Batch>,
    size: Size,
}

impl Geometry {
    fn reset(&mut self, size: Size) {
        self.shapes.clear();
        self.textures.clear();
        self.batches.clear();
        self.size = size;
    }

    fn shape(&mut self, rect: Rect, color: Color, radius: f32, stroke: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_shape(&mut self.shapes, rect, color, radius, stroke, self.size);
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    fn line(&mut self, from: Point, to: Point, color: Color, width: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_line(&mut self.shapes, from, to, color, width, self.size);
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    fn shadow(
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
        let first = self.shapes.len();
        append_box_shadow(
            &mut self.shapes,
            rect,
            color,
            radius,
            blur,
            offset_y,
            self.size,
        );
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    #[allow(clippy::too_many_arguments)]
    fn focus_ring(
        &mut self,
        rect: Rect,
        base: Color,
        glow: Color,
        radius: f32,
        width: f32,
        gradient: Point,
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_shape(&mut self.shapes, rect, base, radius, width, self.size);
        append_radial_glow(
            &mut self.shapes,
            rect,
            glow,
            gradient,
            radius,
            width,
            self.size,
        );
        append_radial_glow(
            &mut self.shapes,
            rect,
            glow,
            Point {
                x: 1.0 - gradient.x,
                y: 1.0 - gradient.y,
            },
            radius,
            width,
            self.size,
        );
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    fn image(
        &mut self,
        quad: ImageQuad,
        texture: glow::Texture,
        interpolation: ImageInterpolation,
        color: [f32; 4],
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let first = self.textures.len();
        append_quad(&mut self.textures, quad, self.size, color);
        self.record(
            BatchKind::Texture {
                texture,
                interpolation,
            },
            first,
            self.textures.len(),
            clip,
        );
    }

    fn record(&mut self, kind: BatchKind, first: usize, end: usize, clip: Clip) {
        if end == first {
            return;
        }
        if let Some(last) = self.batches.last_mut()
            && last.kind == kind
            && last.clip == clip
            && last.first as usize + last.count as usize == first
        {
            last.count += (end - first) as i32;
            return;
        }
        self.batches.push(Batch {
            kind,
            first: first as i32,
            count: (end - first) as i32,
            clip,
        });
    }
}

struct ImageResource {
    texture: glow::Texture,
    width: u32,
    height: u32,
}

/// Renders Nivora display lists on a host-owned, current OpenGL ES 2 context.
///
/// Rendering targets the framebuffer already bound by the host. It clears to
/// black, sets viewport, blend, scissor, and vertex attribute state, and does
/// not restore previous GL state. Resources are deleted on drop, including
/// early returns and unwinding, while the borrowed context scope is current.
pub struct Gles2Renderer<'gl> {
    target: &'gl Gles2Target<'gl>,
    layout: TextEngine,
    atlas: GlyphAtlas,
    text_cache: HashMap<TextKey, CachedText>,
    frame_index: u64,
    images: HashMap<String, ImageResource>,
    shape_program: glow::Program,
    texture_program: glow::Program,
    texture_sampler: glow::UniformLocation,
    shape_buffer: glow::Buffer,
    texture_buffer: glow::Buffer,
    max_texture_size: i32,
    scratch: Geometry,
}

impl<'gl> Gles2Renderer<'gl> {
    /// Creates a renderer that borrows the host's current-context scope.
    pub fn new(target: &'gl Gles2Target<'gl>) -> Result<Self, Gles2Error> {
        Self::new_with_options(target, Gles2Options::default())
    }

    /// Creates a renderer with an application-selected glyph atlas budget.
    pub fn new_with_options(
        target: &'gl Gles2Target<'gl>,
        options: Gles2Options,
    ) -> Result<Self, Gles2Error> {
        Self::new_with_layout(target, TextEngine::system()?, options)
    }

    /// Uses the same application font for measurement and drawing.
    pub fn with_body_font(
        target: &'gl Gles2Target<'gl>,
        data: Vec<u8>,
        family: impl Into<String>,
    ) -> Result<Self, Gles2Error> {
        Self::with_body_font_and_options(target, data, family, Gles2Options::default())
    }

    /// Combines a host-provided body font with a glyph atlas budget.
    pub fn with_body_font_and_options(
        target: &'gl Gles2Target<'gl>,
        data: Vec<u8>,
        family: impl Into<String>,
        options: Gles2Options,
    ) -> Result<Self, Gles2Error> {
        Self::new_with_layout(target, TextEngine::with_body_font(data, family)?, options)
    }

    /// Uses caller-provided font bytes and ab_glyph, even when both text features
    /// are enabled. This path never creates a system font database.
    #[cfg(feature = "ab-glyph")]
    pub fn with_ab_glyph_font(
        target: &'gl Gles2Target<'gl>,
        data: Vec<u8>,
    ) -> Result<Self, Gles2Error> {
        Self::with_ab_glyph_font_and_options(target, data, Gles2Options::default())
    }

    #[cfg(feature = "ab-glyph")]
    pub fn with_ab_glyph_font_and_options(
        target: &'gl Gles2Target<'gl>,
        data: Vec<u8>,
        options: Gles2Options,
    ) -> Result<Self, Gles2Error> {
        Self::new_with_layout(target, TextEngine::ab(data)?, options)
    }

    fn new_with_layout(
        target: &'gl Gles2Target<'gl>,
        layout: TextEngine,
        options: Gles2Options,
    ) -> Result<Self, Gles2Error> {
        // SAFETY: the borrowed target guarantees a current context for this scope.
        let gl = target.gl;
        let max_texture_size = unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) };
        let atlas = GlyphAtlas::new(max_texture_size, options)?;
        let shape_program = unsafe {
            create_program(
                gl,
                SHAPE_VERTEX_SHADER,
                SHAPE_FRAGMENT_SHADER,
                &[
                    "a_position",
                    "a_color",
                    "a_local",
                    "a_size",
                    "a_radius",
                    "a_stroke",
                ],
            )?
        };
        let texture_program = match unsafe {
            create_program(
                gl,
                TEXTURE_VERTEX_SHADER,
                TEXTURE_FRAGMENT_SHADER,
                &["a_position", "a_uv", "a_color"],
            )
        } {
            Ok(program) => program,
            Err(error) => {
                unsafe { gl.delete_program(shape_program) };
                return Err(error);
            }
        };
        let buffers = unsafe { (gl.create_buffer(), gl.create_buffer()) };
        let (Ok(shape_buffer), Ok(texture_buffer)) = buffers else {
            if let Ok(buffer) = buffers.0 {
                unsafe { gl.delete_buffer(buffer) };
            }
            if let Ok(buffer) = buffers.1 {
                unsafe { gl.delete_buffer(buffer) };
            }
            unsafe {
                gl.delete_program(shape_program);
                gl.delete_program(texture_program);
            }
            return Err(Gles2Error::Resource(
                "cannot allocate vertex buffers".into(),
            ));
        };
        let Some(texture_sampler) =
            (unsafe { gl.get_uniform_location(texture_program, "u_texture") })
        else {
            unsafe {
                gl.delete_buffer(shape_buffer);
                gl.delete_buffer(texture_buffer);
                gl.delete_program(shape_program);
                gl.delete_program(texture_program);
            }
            return Err(Gles2Error::Program(
                "texture sampler was optimized out".into(),
            ));
        };
        Ok(Self {
            target,
            layout,
            atlas,
            text_cache: HashMap::new(),
            frame_index: 0,
            images: HashMap::new(),
            shape_program,
            texture_program,
            texture_sampler,
            shape_buffer,
            texture_buffer,
            max_texture_size,
            scratch: Geometry::default(),
        })
    }

    /// Draws a physical-pixel [`Frame`] into the currently bound framebuffer.
    /// The bound framebuffer must be at least `frame.size` pixels wide and high.
    pub fn render(&mut self, frame: &Frame) -> Result<(), Gles2Error> {
        let gl = self.target.gl;
        let width = frame.size.width.ceil();
        let height = frame.size.height.ceil();
        if !width.is_finite()
            || !height.is_finite()
            || frame.size.width < 0.0
            || frame.size.height < 0.0
            || width > i32::MAX as f32
            || height > i32::MAX as f32
        {
            return Err(Gles2Error::InvalidFrameSize);
        }
        if width == 0.0 || height == 0.0 {
            return Ok(());
        }
        let (width, height) = (width as i32, height as i32);
        self.frame_index = self.frame_index.wrapping_add(1);
        self.atlas.begin_frame(self.frame_index);
        let mut geometry = std::mem::take(&mut self.scratch);
        geometry.reset(frame.size);
        let result = unsafe { self.render_with_scratch(gl, frame, width, height, &mut geometry) };
        self.scratch = geometry;
        self.atlas.trim(gl);
        result
    }

    /// Allocated GPU atlas pages, including pages needed by the latest frame.
    pub fn glyph_atlas_pages(&self) -> usize {
        self.atlas.page_count()
    }

    unsafe fn render_with_scratch(
        &mut self,
        gl: &glow::Context,
        frame: &Frame,
        width: i32,
        height: i32,
        geometry: &mut Geometry,
    ) -> Result<(), Gles2Error> {
        let mut clips = vec![Clip::viewport(width, height)];
        for command in &frame.commands {
            let clip = *clips.last().expect("viewport clip exists");
            match command {
                DrawCommand::PushClip { rect } => clips.push(clip.intersect(*rect)),
                DrawCommand::PopClip => {
                    if clips.len() > 1 {
                        clips.pop();
                    }
                }
                DrawCommand::FillRect { rect, color } => {
                    geometry.shape(*rect, *color, 0.0, 0.0, clip)
                }
                DrawCommand::FillRoundedRect {
                    rect,
                    color,
                    radius,
                } => geometry.shape(*rect, *color, *radius, 0.0, clip),
                DrawCommand::StrokeRect { rect, color, width } if *width > 0.0 => {
                    geometry.shape(*rect, *color, 0.0, *width, clip)
                }
                DrawCommand::StrokeRoundedRect {
                    rect,
                    color,
                    width,
                    radius,
                } if *width > 0.0 => geometry.shape(*rect, *color, *radius, *width, clip),
                DrawCommand::StrokeLine {
                    from,
                    to,
                    color,
                    width,
                } => geometry.line(*from, *to, *color, *width, clip),
                DrawCommand::BoxShadow {
                    rect,
                    color,
                    radius,
                    blur,
                    offset_y,
                } => geometry.shadow(*rect, *color, *radius, *blur, *offset_y, clip),
                DrawCommand::FocusRing {
                    rect,
                    base,
                    glow,
                    width,
                    radius,
                    gradient,
                } => {
                    geometry.focus_ring(*rect, *base, *glow, *radius, *width, *gradient, clip);
                }
                DrawCommand::Image {
                    rect,
                    asset,
                    options,
                } => {
                    if let Some(image) = self.images.get(asset) {
                        if let Some(quad) = image_quad(*rect, image.width, image.height, *options) {
                            geometry.image(
                                quad,
                                image.texture,
                                options.interpolation,
                                [1.0, 1.0, 1.0, f32::from(options.opacity) / 255.0],
                                clip.intersect(*rect),
                            );
                        }
                    } else {
                        geometry.shape(
                            *rect,
                            Color {
                                a: options.opacity,
                                ..Color::rgb(91, 91, 105)
                            },
                            0.0,
                            0.0,
                            clip,
                        );
                    }
                }
                DrawCommand::Text {
                    bounds,
                    text,
                    font_size,
                    color,
                    align,
                    font,
                } if clip.nonempty()
                    && bounds.width > 0.0
                    && bounds.height > 0.0
                    && !text.is_empty() =>
                {
                    unsafe {
                        self.append_text(
                            gl,
                            geometry,
                            clip.intersect(*bounds),
                            *bounds,
                            text,
                            *font_size,
                            *color,
                            *align,
                            *font,
                        )?
                    };
                }
                _ => {}
            }
        }
        let shape_bytes = bytemuck::cast_slice(&geometry.shapes);
        let texture_bytes = bytemuck::cast_slice(&geometry.textures);
        if shape_bytes.len() > i32::MAX as usize || texture_bytes.len() > i32::MAX as usize {
            return Err(Gles2Error::VertexBufferTooLarge);
        }
        // SAFETY: the current context and target framebuffer are supplied by
        // the caller; both buffers belong to this renderer.
        unsafe {
            gl.viewport(0, 0, width, height);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::STENCIL_TEST);
            gl.color_mask(true, true, true, true);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(0, 0, width, height);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.active_texture(glow::TEXTURE0);
            if !shape_bytes.is_empty() {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.shape_buffer));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, shape_bytes, glow::DYNAMIC_DRAW);
            }
            if !texture_bytes.is_empty() {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.texture_buffer));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, texture_bytes, glow::DYNAMIC_DRAW);
            }
        }
        let mut last_kind = None;
        let mut last_texture = None;
        for batch in &geometry.batches {
            if !batch.clip.nonempty() {
                continue;
            }
            // OpenGL scissor coordinates start at the bottom left.
            unsafe {
                gl.scissor(
                    batch.clip.left,
                    height - batch.clip.bottom,
                    batch.clip.right - batch.clip.left,
                    batch.clip.bottom - batch.clip.top,
                )
            };
            match batch.kind {
                BatchKind::Shape => {
                    if last_kind != Some(0) {
                        unsafe { bind_shape(gl, self.shape_program, self.shape_buffer) };
                        last_kind = Some(0);
                    }
                }
                BatchKind::Texture {
                    texture,
                    interpolation,
                } => {
                    if last_kind != Some(1) {
                        unsafe {
                            bind_texture(
                                gl,
                                self.texture_program,
                                self.texture_buffer,
                                &self.texture_sampler,
                            )
                        };
                        last_kind = Some(1);
                    }
                    if last_texture != Some((texture, interpolation)) {
                        let filter = match interpolation {
                            ImageInterpolation::Linear => glow::LINEAR,
                            ImageInterpolation::Nearest => glow::NEAREST,
                        };
                        unsafe {
                            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                            gl.tex_parameter_i32(
                                glow::TEXTURE_2D,
                                glow::TEXTURE_MIN_FILTER,
                                filter as i32,
                            );
                            gl.tex_parameter_i32(
                                glow::TEXTURE_2D,
                                glow::TEXTURE_MAG_FILTER,
                                filter as i32,
                            );
                        }
                        last_texture = Some((texture, interpolation));
                    }
                }
            }
            unsafe { gl.draw_arrays(glow::TRIANGLES, batch.first, batch.count) };
        }
        if self.frame_index.is_multiple_of(120) {
            let oldest = self.frame_index.saturating_sub(120);
            self.text_cache.retain(|_, item| item.last_used >= oldest);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn append_text(
        &mut self,
        gl: &glow::Context,
        geometry: &mut Geometry,
        clip: Clip,
        bounds: Rect,
        text: &str,
        font_size: f32,
        color: Color,
        align: nivora_platform::TextAlign,
        font: nivora_platform::FontRole,
    ) -> Result<(), Gles2Error> {
        if !clip.nonempty() {
            return Ok(());
        }
        let key = TextKey {
            text: text.to_owned(),
            size: font_size.to_bits(),
            width: bounds.width.to_bits(),
            align,
            font,
        };
        let cached = self.text_cache.entry(key).or_insert_with(|| CachedText {
            buffer: self.layout.prepare(
                text,
                nivora_platform::TextStyle {
                    font_size,
                    font,
                    align,
                },
                bounds.width,
            ),
            last_used: self.frame_index,
        });
        cached.last_used = self.frame_index;
        cached.buffer.for_each_glyph(
            Point {
                x: bounds.x,
                y: bounds.y,
            },
            |glyph| {
                let Some(raster) = self.atlas.get_or_upload(gl, &mut self.layout, glyph.key)?
                else {
                    return Ok(());
                };
                let quad = ImageQuad {
                    rect: Rect {
                        x: glyph.x + raster.left as f32,
                        y: glyph.y - raster.top as f32,
                        width: raster.width as f32,
                        height: raster.height as f32,
                    },
                    uv: raster.uv,
                };
                let tint = if raster.color_bitmap {
                    [1.0, 1.0, 1.0, color.a as f32 / 255.0]
                } else {
                    [
                        color.r as f32 / 255.0,
                        color.g as f32 / 255.0,
                        color.b as f32 / 255.0,
                        color.a as f32 / 255.0,
                    ]
                };
                geometry.image(quad, raster.texture, ImageInterpolation::Linear, tint, clip);
                Ok(())
            },
        )?;
        Ok(())
    }

    /// Uploads tightly packed RGBA8 pixels as an image asset. GLES2 NPOT rules
    /// are satisfied by clamp wrapping and no mipmaps.
    pub fn upload_image(
        &mut self,
        asset: impl Into<String>,
        image: RgbaImage<'_>,
    ) -> Result<(), Gles2Error> {
        let gl = self.target.gl;
        if image.width() > self.max_texture_size as u32
            || image.height() > self.max_texture_size as u32
        {
            return Err(Gles2Error::ImageTooLarge {
                width: image.width(),
                height: image.height(),
                maximum: self.max_texture_size,
            });
        }
        let texture = unsafe { gl.create_texture().map_err(Gles2Error::Resource)? };
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                image.width() as i32,
                image.height() as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(image.pixels())),
            );
        }
        let code = unsafe { gl.get_error() };
        if code != glow::NO_ERROR {
            unsafe { gl.delete_texture(texture) };
            return Err(Gles2Error::GlOperation {
                operation: "image upload",
                code,
            });
        }
        if let Some(old) = self.images.insert(
            asset.into(),
            ImageResource {
                texture,
                width: image.width(),
                height: image.height(),
            },
        ) {
            unsafe { gl.delete_texture(old.texture) };
        }
        Ok(())
    }

    /// Removes an uploaded image asset.
    pub fn remove_image(&mut self, asset: &str) -> bool {
        let gl = self.target.gl;
        if let Some(image) = self.images.remove(asset) {
            unsafe { gl.delete_texture(image.texture) };
            true
        } else {
            false
        }
    }
}

impl Drop for Gles2Renderer<'_> {
    fn drop(&mut self) {
        let gl = self.target.gl;
        for (_, image) in self.images.drain() {
            unsafe { gl.delete_texture(image.texture) };
        }
        self.atlas.destroy(gl);
        unsafe {
            gl.delete_buffer(self.shape_buffer);
            gl.delete_buffer(self.texture_buffer);
            gl.delete_program(self.shape_program);
            gl.delete_program(self.texture_program);
        }
    }
}

impl TextMeasurer for Gles2Renderer<'_> {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        max_width: Option<f32>,
    ) -> Size {
        self.layout.measure_text(text, style, max_width)
    }
}

impl RenderBackend<()> for Gles2Renderer<'_> {
    type Error = Gles2Error;

    fn render(&mut self, _target: (), frame: &Frame) -> Result<(), Self::Error> {
        Gles2Renderer::render(self, frame)
    }
}

impl ImageBackend<()> for Gles2Renderer<'_> {
    type Error = Gles2Error;

    fn upload_image(
        &mut self,
        _target: (),
        asset: &str,
        image: RgbaImage<'_>,
    ) -> Result<(), Self::Error> {
        Gles2Renderer::upload_image(self, asset, image)
    }

    fn remove_image(&mut self, _target: (), asset: &str) -> bool {
        Gles2Renderer::remove_image(self, asset)
    }
}

unsafe fn create_program(
    gl: &glow::Context,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<glow::Program, Gles2Error> {
    let compile = |kind, source: &str| -> Result<glow::Shader, Gles2Error> {
        let shader = unsafe { gl.create_shader(kind).map_err(Gles2Error::Resource)? };
        unsafe {
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
        }
        if !unsafe { gl.get_shader_compile_status(shader) } {
            let message = unsafe { gl.get_shader_info_log(shader) };
            unsafe { gl.delete_shader(shader) };
            return Err(Gles2Error::Shader(message));
        }
        Ok(shader)
    };
    let vs = compile(glow::VERTEX_SHADER, vertex)?;
    let fs = match compile(glow::FRAGMENT_SHADER, fragment) {
        Ok(shader) => shader,
        Err(error) => {
            unsafe { gl.delete_shader(vs) };
            return Err(error);
        }
    };
    let program = match unsafe { gl.create_program() } {
        Ok(program) => program,
        Err(error) => {
            unsafe {
                gl.delete_shader(vs);
                gl.delete_shader(fs)
            };
            return Err(Gles2Error::Resource(error));
        }
    };
    unsafe {
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        for (index, name) in attributes.iter().enumerate() {
            gl.bind_attrib_location(program, index as u32, name);
        }
        gl.link_program(program);
        gl.detach_shader(program, vs);
        gl.detach_shader(program, fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
    }
    if !unsafe { gl.get_program_link_status(program) } {
        let message = unsafe { gl.get_program_info_log(program) };
        unsafe { gl.delete_program(program) };
        return Err(Gles2Error::Program(message));
    }
    Ok(program)
}

unsafe fn bind_shape(gl: &glow::Context, program: glow::Program, buffer: glow::Buffer) {
    unsafe {
        gl.use_program(Some(program));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
        let stride = std::mem::size_of::<Vertex>() as i32;
        for attribute in 0..6 {
            gl.enable_vertex_attrib_array(attribute);
        }
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 8);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 24);
        gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, stride, 32);
        gl.vertex_attrib_pointer_f32(4, 1, glow::FLOAT, false, stride, 40);
        gl.vertex_attrib_pointer_f32(5, 1, glow::FLOAT, false, stride, 44);
    }
}

unsafe fn bind_texture(
    gl: &glow::Context,
    program: glow::Program,
    buffer: glow::Buffer,
    sampler: &glow::UniformLocation,
) {
    unsafe {
        gl.use_program(Some(program));
        gl.uniform_1_i32(Some(sampler), 0);
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
        let stride = std::mem::size_of::<TextureVertex>() as i32;
        for attribute in 0..3 {
            gl.enable_vertex_attrib_array(attribute);
        }
        for attribute in 3..6 {
            gl.disable_vertex_attrib_array(attribute);
        }
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
        gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_clip_intersects_and_empty_clip_suppresses_geometry() {
        let viewport = Clip::viewport(100, 80);
        let clip = viewport.intersect(Rect {
            x: 20.2,
            y: 9.5,
            width: 30.0,
            height: 20.0,
        });
        assert_eq!(
            clip,
            Clip {
                left: 20,
                top: 9,
                right: 51,
                bottom: 30
            }
        );
        let empty = clip.intersect(Rect {
            x: 90.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        });
        assert!(!empty.nonempty());
        let mut geometry = Geometry::default();
        geometry.reset(Size {
            width: 100.0,
            height: 80.0,
        });
        geometry.shape(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
            Color::WHITE,
            0.0,
            0.0,
            empty,
        );
        assert!(geometry.shapes.is_empty());
    }

    #[test]
    fn adjacent_shapes_batch_without_crossing_texture_or_clip() {
        let mut geometry = Geometry::default();
        geometry.reset(Size {
            width: 100.0,
            height: 80.0,
        });
        let clip = Clip::viewport(100, 80);
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        geometry.shape(rect, Color::WHITE, 0.0, 0.0, clip);
        geometry.shape(Rect { x: 10.0, ..rect }, Color::WHITE, 0.0, 0.0, clip);
        assert_eq!(geometry.batches.len(), 1);
        assert_eq!(geometry.batches[0].count, 12);
        geometry.shape(rect, Color::WHITE, 0.0, 0.0, clip.intersect(rect));
        assert_eq!(geometry.batches.len(), 2);
    }
}
