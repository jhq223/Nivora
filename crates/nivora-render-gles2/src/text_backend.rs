//! CPU text backend selection; the GL atlas only consumes glyph bitmaps.
use nivora_platform::{Point, Size, TextMeasurer, TextStyle};

use crate::Gles2Error;

pub(crate) enum TextEngine {
    #[cfg(feature = "cosmic")]
    Cosmic(Box<CosmicEngine>),
    #[cfg(feature = "ab-glyph")]
    Ab(nivora_text::AbGlyphText),
}

#[cfg(feature = "cosmic")]
pub(crate) struct CosmicEngine {
    layout: nivora_text::TextLayout,
    swash: cosmic_text::SwashCache,
}

pub(crate) enum TextBuffer {
    #[cfg(feature = "cosmic")]
    Cosmic(cosmic_text::Buffer),
    #[cfg(feature = "ab-glyph")]
    Ab(nivora_text::AbGlyphBuffer),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GlyphKey {
    #[cfg(feature = "cosmic")]
    Cosmic(cosmic_text::CacheKey),
    #[cfg(feature = "ab-glyph")]
    Ab(nivora_text::AbGlyphKey),
}

pub(crate) struct PlacedGlyph {
    pub key: GlyphKey,
    pub x: f32,
    pub y: f32,
}

pub(crate) struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub rgba: Vec<u8>,
    pub color: bool,
}

impl TextEngine {
    pub fn system() -> Result<Self, Gles2Error> {
        #[cfg(feature = "cosmic")]
        {
            Ok(Self::Cosmic(Box::new(CosmicEngine {
                layout: nivora_text::TextLayout::new(),
                swash: cosmic_text::SwashCache::new(),
            })))
        }
        #[cfg(not(feature = "cosmic"))]
        {
            Err(Gles2Error::Font(
                "ab-glyph requires an explicit body font; use with_ab_glyph_font".into(),
            ))
        }
    }

    pub fn with_body_font(data: Vec<u8>, family: impl Into<String>) -> Result<Self, Gles2Error> {
        #[cfg(feature = "cosmic")]
        {
            Ok(Self::Cosmic(Box::new(CosmicEngine {
                layout: nivora_text::TextLayout::with_body_font(data, family),
                swash: cosmic_text::SwashCache::new(),
            })))
        }
        #[cfg(all(feature = "ab-glyph", not(feature = "cosmic")))]
        {
            let _ = family;
            Self::ab(data)
        }
    }

    #[cfg(feature = "ab-glyph")]
    pub fn ab(data: Vec<u8>) -> Result<Self, Gles2Error> {
        nivora_text::AbGlyphText::new(data)
            .map(Self::Ab)
            .map_err(|e| Gles2Error::Font(e.to_string()))
    }

    pub fn prepare(&self, text: &str, style: TextStyle, width: f32) -> TextBuffer {
        match self {
            #[cfg(feature = "cosmic")]
            Self::Cosmic(engine) => TextBuffer::Cosmic(nivora_text::TextLayout::buffer(
                &mut engine.layout.font_system_mut(),
                text,
                style,
                Some(width),
            )),
            #[cfg(feature = "ab-glyph")]
            Self::Ab(layout) => TextBuffer::Ab(layout.prepare(text, style, Some(width))),
        }
    }

    pub fn rasterize(&mut self, key: GlyphKey) -> Option<GlyphBitmap> {
        match (self, key) {
            #[cfg(feature = "cosmic")]
            (Self::Cosmic(engine), GlyphKey::Cosmic(key)) => {
                let image = engine
                    .swash
                    .get_image_uncached(&mut engine.layout.font_system_mut(), key)?;
                let color = image.content == cosmic_text::SwashContent::Color;
                let rgba = match image.content {
                    cosmic_text::SwashContent::Mask => mask_rgba(&image.data),
                    cosmic_text::SwashContent::SubpixelMask => image
                        .data
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|p| [255, 255, 255, p[0].max(p[1]).max(p[2])])
                        .collect(),
                    cosmic_text::SwashContent::Color => image.data,
                };
                Some(GlyphBitmap {
                    width: image.placement.width,
                    height: image.placement.height,
                    left: image.placement.left,
                    top: image.placement.top,
                    rgba,
                    color,
                })
            }
            #[cfg(feature = "ab-glyph")]
            (Self::Ab(layout), GlyphKey::Ab(key)) => {
                let bitmap = layout.rasterize(key)?;
                Some(GlyphBitmap {
                    width: bitmap.width,
                    height: bitmap.height,
                    left: bitmap.left,
                    top: bitmap.top,
                    rgba: mask_rgba(&bitmap.coverage),
                    color: false,
                })
            }
            #[cfg(all(feature = "cosmic", feature = "ab-glyph"))]
            _ => None,
        }
    }
}

impl TextMeasurer for TextEngine {
    fn measure_text(&self, text: &str, style: TextStyle, max_width: Option<f32>) -> Size {
        match self {
            #[cfg(feature = "cosmic")]
            Self::Cosmic(engine) => engine.layout.measure_text(text, style, max_width),
            #[cfg(feature = "ab-glyph")]
            Self::Ab(layout) => layout.measure_text(text, style, max_width),
        }
    }
}

impl TextBuffer {
    pub fn for_each_glyph(
        &self,
        origin: Point,
        mut visit: impl FnMut(PlacedGlyph) -> Result<(), Gles2Error>,
    ) -> Result<(), Gles2Error> {
        match self {
            #[cfg(feature = "cosmic")]
            Self::Cosmic(buffer) => {
                for run in buffer.layout_runs() {
                    for glyph in run.glyphs {
                        let physical = glyph.physical((origin.x, origin.y + run.line_y), 1.0);
                        visit(PlacedGlyph {
                            key: GlyphKey::Cosmic(physical.cache_key),
                            x: physical.x as f32,
                            y: physical.y as f32,
                        })?;
                    }
                }
            }
            #[cfg(feature = "ab-glyph")]
            Self::Ab(buffer) => {
                for glyph in &buffer.glyphs {
                    visit(PlacedGlyph {
                        key: GlyphKey::Ab(glyph.key),
                        x: origin.x + glyph.x,
                        y: origin.y + glyph.y,
                    })?;
                }
            }
        }
        Ok(())
    }
}

fn mask_rgba(mask: &[u8]) -> Vec<u8> {
    mask.iter()
        .flat_map(|alpha| [255, 255, 255, *alpha])
        .collect()
}
