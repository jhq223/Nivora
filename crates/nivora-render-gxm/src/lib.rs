#![cfg(target_os = "vita")]

mod atlas;
mod geometry;

use std::collections::HashMap;
use std::fmt;

use atlas::Atlas;
use geometry::image::{ImageQuad, image_quad};
use geometry::{BatchKind, Clip, Geometry, ImageId};
use nivora_platform::{
    Color, DrawCommand, Frame, ImageBackend, ImageInterpolation, Rect, RenderBackend, RgbaImage,
    Size, TextMeasurer, TextStyle,
};
use nivora_text::AbGlyphText;
use vita_native::graphics::{
    AttributeBinding, Blend, BlendEquation, BlendFactor, BlendState, Context, Draw, FragmentOutput,
    Program, ProgramDescriptor, ShaderCode, Target, Texture, TextureFilter, TextureFormat,
    TextureMemory, Uniform, UniformValue, VertexAttribute,
};

#[derive(Debug)]
pub enum GxmError {
    Device(vita_native::graphics::Error),
    Font,
    InvalidFrameSize,
    GlyphTooLarge,
    VertexBufferTooLarge,
    MissingMaskUniform,
}

impl From<vita_native::graphics::Error> for GxmError {
    fn from(value: vita_native::graphics::Error) -> Self {
        Self::Device(value)
    }
}

impl fmt::Display for GxmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(error) => write!(f, "{error}"),
            Self::Font => write!(f, "invalid body font"),
            Self::InvalidFrameSize => write!(f, "frame does not fit the GXM target"),
            Self::GlyphTooLarge => write!(f, "glyph exceeds the atlas page size"),
            Self::VertexBufferTooLarge => write!(f, "frame contains too many vertices"),
            Self::MissingMaskUniform => {
                write!(f, "GXM texture program is missing its mask uniform")
            }
        }
    }
}
impl std::error::Error for GxmError {}

const SHAPE: [VertexAttribute; 6] = [
    VertexAttribute {
        location: 0,
        components: 2,
        offset: 0,
    },
    VertexAttribute {
        location: 1,
        components: 4,
        offset: 2,
    },
    VertexAttribute {
        location: 2,
        components: 2,
        offset: 6,
    },
    VertexAttribute {
        location: 3,
        components: 2,
        offset: 8,
    },
    VertexAttribute {
        location: 4,
        components: 1,
        offset: 10,
    },
    VertexAttribute {
        location: 5,
        components: 1,
        offset: 11,
    },
];
const QUAD: [VertexAttribute; 3] = [
    VertexAttribute {
        location: 0,
        components: 2,
        offset: 0,
    },
    VertexAttribute {
        location: 1,
        components: 2,
        offset: 2,
    },
    VertexAttribute {
        location: 2,
        components: 4,
        offset: 4,
    },
];
const ALPHA: Blend = Blend::Custom(BlendState {
    color: BlendEquation::Add,
    alpha: BlendEquation::Add,
    color_source: BlendFactor::SourceAlpha,
    color_destination: BlendFactor::OneMinusSourceAlpha,
    alpha_source: BlendFactor::One,
    alpha_destination: BlendFactor::OneMinusSourceAlpha,
    write: [true; 4],
});

macro_rules! gxp {
    ($name:literal) => {
        ShaderCode::GxpBinary(include_bytes!(concat!("../shaders/", $name, ".gxp")))
    };
}

/// Draws Nivora frames through the application's native graphics context.
/// The caller chooses the target and presents the screen after rendering.
pub struct GxmRenderer {
    context: Context,
    shape: Program,
    quad: Program,
    mask: Uniform,
    layout: AbGlyphText,
    atlas: Atlas,
    images: HashMap<String, Texture>,
    geometry: Geometry,
}

impl GxmRenderer {
    /// Uses an explicit body font. Button prompts use Nivora's bundled font.
    pub fn new(context: &Context, font: Vec<u8>) -> Result<Self, GxmError> {
        let create = |vertex, fragment, attributes: &[VertexAttribute], names: &[&str], stride| {
            let bindings: Vec<_> = attributes
                .iter()
                .zip(names)
                .map(|(attribute, name)| AttributeBinding {
                    location: attribute.location,
                    name,
                })
                .collect();
            context.create_program_variants(
                ProgramDescriptor {
                    output: FragmentOutput::Patched,
                    vertex,
                    fragment,
                    bindings: &bindings,
                    stride,
                    attributes,
                    instance: None,
                    clip_uniform: Some("u_clip"),
                },
                &[ALPHA],
            )
        };
        let shape = create(
            gxp!("shape.vert"),
            gxp!("shape.frag"),
            &SHAPE,
            &[
                "a_position",
                "a_color",
                "a_local",
                "a_size",
                "a_radius",
                "a_stroke",
            ],
            12,
        )?;
        let quad = create(
            gxp!("quad.vert"),
            gxp!("quad.frag"),
            &QUAD,
            &["a_position", "a_uv", "a_color"],
            8,
        )?;
        let mask = quad.uniform("u_mask").ok_or(GxmError::MissingMaskUniform)?;
        Ok(Self {
            context: context.clone(),
            shape,
            quad,
            mask,
            layout: AbGlyphText::new(font).map_err(|_| GxmError::Font)?,
            atlas: Atlas::default(),
            images: HashMap::new(),
            geometry: Geometry::default(),
        })
    }

    pub fn upload_image(&mut self, asset: &str, image: RgbaImage<'_>) -> Result<(), GxmError> {
        let size = [image.width(), image.height()];
        let texture =
            self.context
                .create_texture(size, TextureFormat::Rgba8, TextureMemory::Main)?;
        self.context
            .upload(&texture, [0, 0], size, image.pixels(), size[0] as usize * 4)?;
        self.images.insert(asset.to_owned(), texture);
        Ok(())
    }

    pub fn remove_image(&mut self, asset: &str) -> bool {
        self.images.remove(asset).is_some()
    }

    pub fn render(&mut self, target: Target<'_>, frame: &Frame) -> Result<(), GxmError> {
        let limit = match target {
            Target::Screen => self.context.output_size(),
            Target::Framebuffer(framebuffer) => framebuffer.size(),
        };
        let width = frame.size.width.ceil();
        let height = frame.size.height.ceil();
        if !width.is_finite()
            || !height.is_finite()
            || frame.size.width < 0.0
            || frame.size.height < 0.0
            || width > limit[0] as f32
            || height > limit[1] as f32
        {
            return Err(GxmError::InvalidFrameSize);
        }
        let size = [width as u32, height as u32];
        if size.contains(&0) {
            return Ok(());
        }
        self.geometry.reset(frame.size);
        self.atlas.begin_frame();
        self.build_geometry(frame, size)?;
        self.draw_geometry(target, size, limit)
    }

    fn build_geometry(&mut self, frame: &Frame, size: [u32; 2]) -> Result<(), GxmError> {
        let geometry = &mut self.geometry;
        let mut clips = vec![Clip::viewport(size[0] as i32, size[1] as i32)];
        for command in &frame.commands {
            let clip = *clips.last().expect("viewport clip");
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
                } => {
                    geometry.shape(*rect, *color, *radius, 0.0, clip);
                }
                DrawCommand::StrokeRect { rect, color, width } if *width > 0.0 => {
                    geometry.shape(*rect, *color, 0.0, *width, clip);
                }
                DrawCommand::StrokeRoundedRect {
                    rect,
                    color,
                    radius,
                    width,
                } if *width > 0.0 => {
                    geometry.shape(*rect, *color, *radius, *width, clip);
                }
                DrawCommand::StrokeLine {
                    from,
                    to,
                    color,
                    width,
                } => {
                    geometry.line(*from, *to, *color, *width, clip);
                }
                DrawCommand::BoxShadow {
                    rect,
                    color,
                    radius,
                    blur,
                    offset_y,
                } => {
                    geometry.shadow(*rect, *color, *radius, *blur, *offset_y, clip);
                }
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
                        let [width, height] = image.size();
                        if let Some(quad) = image_quad(*rect, width, height, *options) {
                            geometry.image(
                                quad,
                                ImageId::Asset(asset.clone()),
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
                } => {
                    let clip = clip.intersect(*bounds);
                    if !clip.nonempty() || text.is_empty() {
                        continue;
                    }
                    let style = TextStyle {
                        font_size: *font_size,
                        font: *font,
                        align: *align,
                    };
                    let text = self.layout.prepare(text, style, Some(bounds.width));
                    let tint =
                        [color.r, color.g, color.b, color.a].map(|value| f32::from(value) / 255.0);
                    for glyph in text.glyphs {
                        let Some(raster) =
                            self.atlas.glyph(&self.context, &self.layout, glyph.key)?
                        else {
                            continue;
                        };
                        let quad = ImageQuad {
                            rect: Rect {
                                x: bounds.x + glyph.x + raster.left as f32,
                                y: bounds.y + glyph.y - raster.top as f32,
                                width: raster.width as f32,
                                height: raster.height as f32,
                            },
                            uv: raster.uv,
                        };
                        geometry.image(
                            quad,
                            ImageId::GlyphPage(raster.page),
                            ImageInterpolation::Linear,
                            tint,
                            clip,
                        );
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn draw_geometry(
        &self,
        target: Target<'_>,
        size: [u32; 2],
        target_size: [u32; 2],
    ) -> Result<(), GxmError> {
        let geometry = &self.geometry;
        if geometry.shapes.len().max(geometry.textures.len()) > 1_048_576 {
            return Err(GxmError::VertexBufferTooLarge);
        }
        let shapes = (!geometry.shapes.is_empty())
            .then(|| {
                self.context
                    .vertex_buffer(bytemuck::cast_slice(&geometry.shapes), 12, &SHAPE)
            })
            .transpose()?;
        let textures = (!geometry.textures.is_empty())
            .then(|| {
                self.context
                    .vertex_buffer(bytemuck::cast_slice(&geometry.textures), 8, &QUAD)
            })
            .transpose()?;
        let black = [0.0, 0.0, 0.0, 1.0];
        if size == target_size {
            self.context.clear(target, black)?;
        } else {
            self.context
                .clear_rect(target, [0, 0, size[0], size[1]], black)?;
        }
        for batch in &geometry.batches {
            let texture_refs;
            let uniforms;
            let (program, buffer, sampled, values, filter) = match &batch.kind {
                BatchKind::Shape => (
                    &self.shape,
                    shapes.as_ref().expect("shape batch geometry"),
                    &[][..],
                    &[][..],
                    TextureFilter::Linear,
                ),
                BatchKind::Texture { id, interpolation } => {
                    let (texture, mask) = match id {
                        ImageId::Asset(asset) => (&self.images[asset], 0.0),
                        ImageId::GlyphPage(page) => (self.atlas.texture(*page), 1.0),
                    };
                    texture_refs = [texture];
                    uniforms = [UniformValue::Float(&self.mask, mask)];
                    let filter = match interpolation {
                        ImageInterpolation::Linear => TextureFilter::Linear,
                        ImageInterpolation::Nearest => TextureFilter::Nearest,
                    };
                    (
                        &self.quad,
                        textures.as_ref().expect("texture batch geometry"),
                        &texture_refs[..],
                        &uniforms[..],
                        filter,
                    )
                }
            };
            let clip = batch.clip;
            self.context.draw_filtered(
                Draw {
                    target,
                    size,
                    program,
                    vertices: buffer,
                    instances: None,
                    indices: None,
                    range: batch.first as u32..(batch.first + batch.count) as u32,
                    textures: sampled,
                    uniforms: values,
                    blend: ALPHA,
                    scissor: Some([
                        clip.left as u32,
                        clip.top as u32,
                        (clip.right - clip.left) as u32,
                        (clip.bottom - clip.top) as u32,
                    ]),
                },
                filter,
            )?;
        }
        Ok(())
    }
}

impl TextMeasurer for GxmRenderer {
    fn measure_text(&self, text: &str, style: TextStyle, max_width: Option<f32>) -> Size {
        self.layout.measure_text(text, style, max_width)
    }
}

impl<'a> RenderBackend<Target<'a>> for GxmRenderer {
    type Error = GxmError;

    fn render(&mut self, target: Target<'a>, frame: &Frame) -> Result<(), Self::Error> {
        GxmRenderer::render(self, target, frame)
    }
}

impl ImageBackend<()> for GxmRenderer {
    type Error = GxmError;

    fn upload_image(
        &mut self,
        _: (),
        asset: &str,
        image: RgbaImage<'_>,
    ) -> Result<(), Self::Error> {
        GxmRenderer::upload_image(self, asset, image)
    }

    fn remove_image(&mut self, _: (), asset: &str) -> bool {
        GxmRenderer::remove_image(self, asset)
    }
}
