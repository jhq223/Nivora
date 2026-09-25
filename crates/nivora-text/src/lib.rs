//! CPU text backends shared by graphics renderers.
#[cfg(feature = "cosmic")]
mod cosmic;
#[cfg(feature = "cosmic")]
pub use cosmic::TextLayout;
#[cfg(feature = "ab-glyph")]
mod ab;
#[cfg(feature = "ab-glyph")]
pub use ab::{AbGlyphBitmap, AbGlyphBuffer, AbGlyphKey, AbGlyphText, PositionedAbGlyph};
