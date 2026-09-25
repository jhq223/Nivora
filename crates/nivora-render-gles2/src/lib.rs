//! OpenGL ES 2 renderer for Nivora display lists.
//!
//! The host owns the GL context and keeps it current for a [`Gles2Target`]
//! scope. Renderers borrow that scope and release their GL objects on drop.
//! No windowing library is required by this crate.
//!
//! ```no_run
//! # fn draw(gl: &glow::Context, frame: &nivora_platform::Frame) -> Result<(), nivora_render_gles2::Gles2Error> {
//! use nivora_render_gles2::{Gles2Renderer, Gles2Target};
//! // SAFETY: the host keeps this context current until this scope ends.
//! let target = unsafe { Gles2Target::new(gl) };
//! let mut renderer = Gles2Renderer::new(&target)?;
//! renderer.render(frame)?;
//! // Renderer resources are released here, also when `?` returns early.
//! # Ok(())
//! # }
//! ```
//!
//! A renderer cannot escape its current-context scope:
//!
//! ```compile_fail,E0597
//! # fn draw(gl: &glow::Context, frame: &nivora_platform::Frame) -> Result<(), nivora_render_gles2::Gles2Error> {
//! use nivora_render_gles2::{Gles2Renderer, Gles2Target};
//! let mut renderer = {
//!     let target = unsafe { Gles2Target::new(gl) };
//!     Gles2Renderer::new(&target)?
//! };
//! renderer.render(frame)?;
//! # Ok(())
//! # }
//! ```

mod geometry;
mod image;
mod renderer;
mod text;
mod text_backend;

#[cfg(not(any(feature = "cosmic", feature = "ab-glyph")))]
compile_error!("enable a text backend: cosmic (default) or ab-glyph");

pub use glow;
pub use renderer::{Gles2Error, Gles2Options, Gles2Renderer, Gles2Target};
