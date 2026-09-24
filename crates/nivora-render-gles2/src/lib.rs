//! OpenGL ES 2 renderer for Nivora display lists.
//!
//! The host owns the GL context and makes it current before construction,
//! uploads, rendering, and [`Gles2Renderer::destroy`]. No windowing library is
//! required by this crate. A single renderer must be used with the context
//! that created it.

mod geometry;
mod image;
mod renderer;
mod text;

pub use glow;
pub use renderer::{Gles2Error, Gles2Options, Gles2Renderer, Gles2Target};
