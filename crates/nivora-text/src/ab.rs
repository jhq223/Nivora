//! Explicit-font, left-to-right text for devices without a system font service.
use std::collections::HashSet;
use std::ops::Range;

use ab_glyph::{Font, FontVec, GlyphId, PxScale, ScaleFont};
use nivora_platform::{FontRole, Size, TextAlign, TextMeasurer, TextStyle};
use unicode_segmentation::UnicodeSegmentation;

const PROMPT_FONT: &[u8] = include_bytes!("../../../assets/fonts/promptfont-subset.ttf");

/// Glyph identity within one immutable [`AbGlyphText`] instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AbGlyphKey {
    font: FontRole,
    id: u16,
    size: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct PositionedAbGlyph {
    pub key: AbGlyphKey,
    /// Baseline position relative to the text bounds.
    pub x: f32,
    pub y: f32,
}

pub struct AbGlyphBuffer {
    pub glyphs: Vec<PositionedAbGlyph>,
    pub size: Size,
}

/// Coverage mask, with offsets from the glyph's baseline.
pub struct AbGlyphBitmap {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub coverage: Vec<u8>,
}

/// A portable text backend using caller-supplied font bytes and PromptFont.
///
/// Supports kerning, Unicode line-break opportunities, grapheme-safe emergency
/// wrapping, alignment and grayscale outlines. It does not shape complex scripts,
/// reorder bidirectional text, discover system fonts or render color emoji.
pub struct AbGlyphText {
    body: FontVec,
    prompt: FontVec,
}

impl AbGlyphText {
    pub fn new(body: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        Ok(Self {
            body: FontVec::try_from_vec(body)?,
            prompt: FontVec::try_from_vec(PROMPT_FONT.to_vec())?,
        })
    }

    fn font(&self, role: FontRole) -> &FontVec {
        match role {
            FontRole::Body => &self.body,
            FontRole::PromptIcon => &self.prompt,
        }
    }

    fn scale(&self, style: TextStyle) -> PxScale {
        let font = self.font(style.font);
        // Nivora font sizes are em sizes; ab_glyph's scale is ascent - descent.
        let em = font
            .units_per_em()
            .unwrap_or(font.height_unscaled())
            .max(1.0);
        PxScale::from(style.font_size.max(1.0) * font.height_unscaled() / em)
    }

    fn glyph_id(&self, role: FontRole, c: char) -> GlyphId {
        let font = self.font(role);
        let id = font.glyph_id(c);
        if id.0 != 0 || c.is_whitespace() {
            return id;
        }
        let replacement = font.glyph_id('\u{fffd}');
        if replacement.0 != 0 {
            replacement
        } else {
            font.glyph_id('?')
        }
    }

    fn width(&self, text: &str, style: TextStyle) -> f32 {
        let scaled = self.font(style.font).as_scaled(self.scale(style));
        let mut previous = None;
        let mut x = 0.0;
        for c in text.chars() {
            let id = self.glyph_id(style.font, if c == '\t' { ' ' } else { c });
            if let Some(left) = previous {
                x += scaled.kern(left, id);
            }
            x += scaled.h_advance(id) * if c == '\t' { 4.0 } else { 1.0 };
            previous = Some(id);
        }
        x.max(0.0)
    }

    fn lines(&self, text: &str, style: TextStyle, width: Option<f32>) -> Vec<Range<usize>> {
        if text.is_empty() {
            return Vec::new();
        }
        let limit = width.filter(|w| w.is_finite() && *w > 0.0);
        let mut lines = Vec::new();
        let mut offset = 0;
        for paragraph in text.split('\n') {
            let paragraph = paragraph.trim_end_matches('\r');
            if let Some(limit) = limit {
                let breaks: HashSet<_> = unicode_linebreak::linebreaks(paragraph)
                    .map(|(i, _)| i)
                    .collect();
                let clusters: Vec<_> = paragraph.grapheme_indices(true).collect();
                let mut start = 0;
                while start < clusters.len() {
                    let byte_start = clusters[start].0;
                    let mut end = start;
                    let mut last_break = None;
                    while end < clusters.len() {
                        let byte_end = clusters[end].0 + clusters[end].1.len();
                        if end > start
                            && self.width(&paragraph[byte_start..byte_end], style) > limit
                        {
                            break;
                        }
                        end += 1;
                        if breaks.contains(&byte_end) {
                            last_break = Some(end);
                        }
                    }
                    if end < clusters.len() {
                        end = last_break.unwrap_or(end).max(start + 1);
                    }
                    let byte_end = clusters.get(end).map_or(paragraph.len(), |c| c.0);
                    let line = paragraph[byte_start..byte_end].trim_end_matches([' ', '\t']);
                    lines.push(offset + byte_start..offset + byte_start + line.len());
                    start = end;
                }
                if clusters.is_empty() {
                    lines.push(offset..offset);
                }
            } else {
                lines.push(offset..offset + paragraph.len());
            }
            // Include a possible CR so ranges remain offsets into the original string.
            offset += text[offset..]
                .find('\n')
                .map_or(text.len() - offset, |i| i + 1);
        }
        lines
    }

    /// Uses the same line breaking and metrics as [`TextMeasurer`].
    pub fn prepare(&self, text: &str, style: TextStyle, max_width: Option<f32>) -> AbGlyphBuffer {
        let lines = self.lines(text, style, max_width);
        let line_height = style.font_size.max(1.0) * 1.25;
        let scaled = self.font(style.font).as_scaled(self.scale(style));
        let baseline = (line_height - scaled.height()) * 0.5 + scaled.ascent();
        let mut glyphs = Vec::new();
        let mut width = 0.0_f32;
        for (line_index, range) in lines.iter().enumerate() {
            let line = &text[range.clone()];
            let line_width = self.width(line, style);
            width = width.max(line_width);
            let available = max_width.filter(|w| w.is_finite()).unwrap_or(line_width);
            let mut x = match style.align {
                TextAlign::Start => 0.0,
                TextAlign::Center => (available - line_width).max(0.0) * 0.5,
                TextAlign::End => (available - line_width).max(0.0),
            };
            let mut previous = None;
            for c in line.chars() {
                let id = self.glyph_id(style.font, if c == '\t' { ' ' } else { c });
                if let Some(left) = previous {
                    x += scaled.kern(left, id);
                }
                if !c.is_whitespace() {
                    glyphs.push(PositionedAbGlyph {
                        key: AbGlyphKey {
                            font: style.font,
                            id: id.0,
                            size: style.font_size.max(1.0).to_bits(),
                        },
                        x,
                        y: baseline + line_index as f32 * line_height,
                    });
                }
                x += scaled.h_advance(id) * if c == '\t' { 4.0 } else { 1.0 };
                previous = Some(id);
            }
        }
        AbGlyphBuffer {
            glyphs,
            size: Size {
                width: if text.is_empty() {
                    0.0
                } else {
                    width.ceil() + 2.0
                },
                height: lines.len() as f32 * line_height,
            },
        }
    }

    /// Rasterizes only on an atlas miss; no system font database is involved.
    pub fn rasterize(&self, key: AbGlyphKey) -> Option<AbGlyphBitmap> {
        let style = TextStyle {
            font_size: f32::from_bits(key.size),
            font: key.font,
            align: TextAlign::Start,
        };
        let glyph = GlyphId(key.id).with_scale(self.scale(style));
        let outline = self.font(key.font).outline_glyph(glyph)?;
        let bounds = outline.px_bounds();
        let width = bounds.width() as u32;
        let height = bounds.height() as u32;
        let mut coverage = vec![0; (width as usize).checked_mul(height as usize)?];
        outline
            .draw(|x, y, value| coverage[(y * width + x) as usize] = (value * 255.0).round() as u8);
        Some(AbGlyphBitmap {
            width,
            height,
            left: bounds.min.x as i32,
            top: -bounds.min.y as i32,
            coverage,
        })
    }
}

impl TextMeasurer for AbGlyphText {
    fn measure_text(&self, text: &str, style: TextStyle, max_width: Option<f32>) -> Size {
        let lines = self.lines(text, style, max_width);
        let width = lines
            .iter()
            .map(|r| self.width(&text[r.clone()], style))
            .fold(0.0_f32, f32::max);
        Size {
            width: if text.is_empty() {
                0.0
            } else {
                width.ceil() + 2.0
            },
            height: lines.len() as f32 * style.font_size.max(1.0) * 1.25,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> AbGlyphText {
        AbGlyphText::new(PROMPT_FONT.to_vec()).unwrap()
    }
    fn style() -> TextStyle {
        TextStyle {
            font_size: 24.0,
            font: FontRole::PromptIcon,
            align: TextAlign::Start,
        }
    }

    #[test]
    fn prompt_glyph_measurement_matches_wrapping_and_rasterization() {
        let font = font();
        let text = "\u{21e3}\u{21e2}\u{21e0}\u{21e1}";
        let one = font.measure_text("\u{21e3}", style(), None).width;
        let layout = font.prepare(text, style(), Some(one));
        assert_eq!(font.measure_text(text, style(), Some(one)), layout.size);
        assert!(layout.size.height >= 60.0);
        assert_eq!(layout.glyphs.len(), 4);
        for g in &layout.glyphs {
            let bitmap = font.rasterize(g.key).unwrap();
            assert!(bitmap.coverage.iter().any(|v| *v != 0));
            assert_eq!(
                bitmap.coverage.len(),
                bitmap.width as usize * bitmap.height as usize
            );
        }
    }

    #[test]
    fn explicit_newlines_alignment_and_invalid_fonts() {
        let font = font();
        let text = "\u{21e3}\r\n\n\u{21e2}\n";
        let left = font.prepare(text, style(), Some(200.0));
        assert_eq!(left.size.height, 120.0);
        let right = font.prepare(
            text,
            TextStyle {
                align: TextAlign::End,
                ..style()
            },
            Some(200.0),
        );
        assert!(right.glyphs[0].x > left.glyphs[0].x);
        assert_eq!(font.measure_text("", style(), None), Size::default());
        assert!(AbGlyphText::new(vec![0; 12]).is_err());
    }

    #[test]
    fn wrapping_does_not_split_graphemes_or_crlf() {
        let font = font();
        let text = "a\u{301}bc\r\n游戏。";
        let lines = font.lines(text, style(), Some(1.0));
        assert_eq!(&text[lines[0].clone()], "a\u{301}");
        assert!(lines.iter().all(|r| !text[r.clone()].contains('\r')));
        assert_eq!(
            lines.iter().map(|r| &text[r.clone()]).collect::<String>(),
            "a\u{301}bc游戏。"
        );
    }
}
