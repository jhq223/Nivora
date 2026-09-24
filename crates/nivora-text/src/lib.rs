//! CPU text layout shared by graphics backends.

use std::cell::{RefCell, RefMut};

use cosmic_text::{Align, Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use nivora_platform::{FontRole, Size, TextAlign, TextMeasurer};

const PROMPT_FONT: &[u8] = include_bytes!("../../../assets/fonts/promptfont-subset.ttf");

/// CPU text shaper and measurer shared by graphics backends.
///
/// A bundled prompt glyph subset is loaded at construction. Use
/// [`with_body_font`](Self::with_body_font) to supply an application font
/// before laying out UI text.
pub struct TextLayout {
    fonts: RefCell<FontSystem>,
}

impl Default for TextLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl TextLayout {
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        fonts.db_mut().load_font_data(PROMPT_FONT.to_vec());
        Self {
            fonts: RefCell::new(fonts),
        }
    }

    /// Uses application-provided font bytes as the default body face.
    /// Construct this before measuring any UI layout.
    pub fn with_body_font(data: Vec<u8>, family: impl Into<String>) -> Self {
        let layout = Self::new();
        {
            let mut fonts = layout.fonts.borrow_mut();
            fonts.db_mut().load_font_data(data);
            fonts.db_mut().set_sans_serif_family(family);
        }
        layout
    }

    pub fn font_system_mut(&self) -> RefMut<'_, FontSystem> {
        self.fonts.borrow_mut()
    }

    pub fn buffer(
        fonts: &mut FontSystem,
        text: &str,
        size: f32,
        width: Option<f32>,
        align: TextAlign,
        font: FontRole,
    ) -> Buffer {
        let size = size.max(1.0);
        let mut buffer = Buffer::new(fonts, Metrics::new(size, size * 1.25));
        buffer.set_size(width.filter(|width| *width > 0.0), None);
        let attrs = match font {
            FontRole::Body => Attrs::new(),
            FontRole::PromptIcon => Attrs::new().family(Family::Name("Nivora Prompt Icons")),
        };
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        let align = match align {
            TextAlign::Start => None,
            TextAlign::Center => Some(Align::Center),
            TextAlign::End => Some(Align::End),
        };
        for line in &mut buffer.lines {
            line.set_align(align);
        }
        buffer.shape_until_scroll(fonts, false);
        buffer
    }
}

impl TextMeasurer for TextLayout {
    fn measure_text(&self, text: &str, font_size: f32, max_width: Option<f32>) -> Size {
        if text.is_empty() {
            return Size::default();
        }
        let mut fonts = self.font_system_mut();
        let buffer = Self::buffer(
            &mut fonts,
            text,
            font_size,
            max_width,
            TextAlign::Start,
            FontRole::Body,
        );
        let mut width = 0.0_f32;
        let mut lines = 0;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            lines += 1;
        }
        Size {
            width: width.ceil() + 2.0,
            height: lines as f32 * font_size.max(1.0) * 1.25,
        }
    }
}
