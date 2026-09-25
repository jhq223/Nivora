use nivora_platform::{TextInputEvent, TextMotion};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Single-line UTF-8 text editing. Cursor and selection positions use byte offsets
/// at grapheme boundaries. IME composition is kept separate from committed text.
#[derive(Clone, Debug)]
pub struct TextInputState {
    value: String,
    cursor: usize,
    anchor: usize,
    display: String,
    #[cfg(feature = "ime")]
    preedit: Option<(String, Option<(usize, usize)>)>,
    pub(crate) metrics: [f32; 5],
    pub(crate) positions: Vec<(usize, f32)>,
    pub(crate) scroll_x: f32,
}

impl TextInputState {
    pub fn new(value: impl Into<String>) -> Self {
        let value = single_line(&value.into());
        let end = value.len();
        Self {
            display: value.clone(),
            value,
            cursor: end,
            anchor: end,
            #[cfg(feature = "ime")]
            preedit: None,
            metrics: [0.0; 5],
            positions: Vec::new(),
            scroll_x: 0.0,
        }
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    pub fn set_value(&mut self, value: impl Into<String>) {
        *self = Self::new(value);
    }
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) -> bool {
        if !boundary(&self.value, anchor) || !boundary(&self.value, cursor) {
            return false;
        }
        self.cancel_composition();
        self.anchor = anchor;
        self.cursor = cursor;
        self.refresh();
        true
    }
    pub(crate) fn display(&self) -> &str {
        &self.display
    }
    pub(crate) fn composing(&self) -> bool {
        #[cfg(feature = "ime")]
        {
            self.preedit.is_some()
        }
        #[cfg(not(feature = "ime"))]
        {
            false
        }
    }
    pub(crate) fn caret_visible(&self) -> bool {
        #[cfg(feature = "ime")]
        {
            self.preedit
                .as_ref()
                .is_none_or(|(_, cursor)| cursor.is_some())
        }
        #[cfg(not(feature = "ime"))]
        {
            true
        }
    }
    pub(crate) fn cancel_composition(&mut self) {
        #[cfg(feature = "ime")]
        {
            self.preedit = None;
        }
        self.refresh();
    }
    pub(crate) fn display_offsets(&self) -> [usize; 5] {
        let selection = self.selection();
        #[cfg(feature = "ime")]
        if let Some((text, cursor)) = &self.preedit {
            let end = selection.start + text.len();
            let caret = selection.start + cursor.map_or(text.len(), |(start, _)| start);
            return [
                caret,
                selection.start,
                selection.start,
                selection.start,
                end,
            ];
        }
        [
            self.cursor,
            selection.start,
            selection.end,
            self.cursor,
            self.cursor,
        ]
    }
    /// Returns true only if the committed value changed.
    pub fn handle(&mut self, event: TextInputEvent) -> bool {
        let before = self.value.clone();
        match event {
            #[cfg(feature = "ime")]
            TextInputEvent::Preedit { text, cursor } => {
                let text = single_line(&text);
                let cursor = cursor.filter(|(a, b)| {
                    *a <= *b && text.is_char_boundary(*a) && text.is_char_boundary(*b)
                });
                self.preedit = (!text.is_empty()).then_some((text, cursor));
            }
            #[cfg(feature = "ime")]
            TextInputEvent::Commit(value) => {
                self.cancel_composition();
                self.replace(&single_line(&value));
            }
            TextInputEvent::Insert(value) => {
                if !self.composing() {
                    self.replace(&single_line(&value));
                }
            }
            TextInputEvent::Cancel => self.cancel_composition(),
            TextInputEvent::Submit => {}
            TextInputEvent::SelectAll => {
                self.cancel_composition();
                self.anchor = 0;
                self.cursor = self.value.len();
            }
            TextInputEvent::Move { motion, select } => {
                if self.composing() {
                    return false;
                }
                let range = self.selection();
                self.cursor = match motion {
                    TextMotion::Home => 0,
                    TextMotion::End => self.value.len(),
                    TextMotion::Left if !select && !range.is_empty() => range.start,
                    TextMotion::Right if !select && !range.is_empty() => range.end,
                    TextMotion::Left => self.value[..self.cursor]
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(i, _)| i),
                    TextMotion::Right => self.value[self.cursor..]
                        .graphemes(true)
                        .next()
                        .map_or(self.cursor, |g| self.cursor + g.len()),
                };
                if !select {
                    self.anchor = self.cursor;
                }
            }
            TextInputEvent::Backspace | TextInputEvent::Delete => {
                if self.composing() {
                    return false;
                }
                if self.selection().is_empty() {
                    if event == TextInputEvent::Backspace {
                        self.anchor = self.value[..self.cursor]
                            .grapheme_indices(true)
                            .next_back()
                            .map_or(0, |(i, _)| i);
                    } else {
                        self.anchor = self.value[self.cursor..]
                            .graphemes(true)
                            .next()
                            .map_or(self.cursor, |g| self.cursor + g.len());
                    }
                }
                self.replace("");
            }
            // Another dependency can enable platform IME events while this UI
            // has only text-input enabled. Ignore unsupported event kinds.
            _ => return false,
        }
        self.refresh();
        self.value != before
    }
    fn replace(&mut self, text: &str) {
        let range = self.selection();
        self.cursor = range.start + text.len();
        self.value.replace_range(range, text);
        self.cursor = self
            .value
            .grapheme_indices(true)
            .map(|(offset, _)| offset)
            .find(|&offset| offset >= self.cursor)
            .unwrap_or(self.value.len());
        self.anchor = self.cursor;
    }
    fn refresh(&mut self) {
        self.display = self.value.clone();
        #[cfg(feature = "ime")]
        if let Some((text, _)) = &self.preedit {
            self.display.replace_range(self.selection(), text);
        }
    }
}
fn single_line(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}'))
        .collect()
}
fn boundary(value: &str, index: usize) -> bool {
    index == value.len() || value.grapheme_indices(true).any(|(i, _)| i == index)
}
