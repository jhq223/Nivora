use std::collections::HashMap;

use cosmic_text::{CacheKey, FontSystem, SwashCache, SwashContent};
use glow::HasContext;
use nivora_platform::{FontRole, TextAlign};

use crate::renderer::{Gles2Error, Gles2Options};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct TextKey {
    pub text: String,
    pub size: u32,
    pub width: u32,
    pub align: TextAlign,
    pub font: FontRole,
}

pub(crate) struct CachedText {
    pub buffer: cosmic_text::Buffer,
    pub last_used: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct Glyph {
    pub texture: glow::Texture,
    page_index: usize,
    pub uv: [f32; 4],
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub color_bitmap: bool,
}

struct AtlasPage {
    texture: glow::Texture,
    next_x: u32,
    next_y: u32,
    row_height: u32,
    last_used: u64,
}

/// RGBA8 pages keep mask and color glyphs on the same GLES2-compatible path.
pub(crate) struct GlyphAtlas {
    page_size: u32,
    cached_pages: usize,
    pages: Vec<AtlasPage>,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    frame_index: u64,
}

impl GlyphAtlas {
    pub fn new(max_texture_size: i32, options: Gles2Options) -> Result<Self, Gles2Error> {
        if max_texture_size < 64 {
            return Err(Gles2Error::UnsupportedTextureSize(max_texture_size));
        }
        if options.glyph_page_size < 64 || options.cached_glyph_pages == 0 {
            return Err(Gles2Error::InvalidAtlasOptions);
        }
        Ok(Self {
            page_size: options.glyph_page_size.min(max_texture_size as u32),
            cached_pages: options.cached_glyph_pages,
            pages: Vec::new(),
            glyphs: HashMap::new(),
            frame_index: 0,
        })
    }

    pub fn begin_frame(&mut self, frame_index: u64) {
        self.frame_index = frame_index;
    }

    pub fn get_or_upload(
        &mut self,
        gl: &glow::Context,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
        key: CacheKey,
    ) -> Result<Option<Glyph>, Gles2Error> {
        if let Some(glyph) = self.glyphs.get(&key) {
            if let Some(glyph) = glyph {
                self.pages[glyph.page_index].last_used = self.frame_index;
            }
            return Ok(*glyph);
        }
        let Some(image) = swash.get_image_uncached(fonts, key) else {
            self.glyphs.insert(key, None);
            return Ok(None);
        };
        let width = image.placement.width;
        let height = image.placement.height;
        if width == 0 || height == 0 {
            self.glyphs.insert(key, None);
            return Ok(None);
        }
        let (texture, x, y, page_index) = self.allocate(gl, width, height)?;
        let count = (width as usize) * (height as usize);
        let mut pixels = Vec::with_capacity(count * 4);
        match image.content {
            SwashContent::Mask => {
                for alpha in image.data {
                    pixels.extend_from_slice(&[255, 255, 255, alpha]);
                }
            }
            SwashContent::SubpixelMask => {
                for rgba in image.data.as_chunks::<4>().0 {
                    pixels.extend_from_slice(&[255, 255, 255, rgba[0].max(rgba[1]).max(rgba[2])]);
                }
            }
            SwashContent::Color => pixels = image.data,
        }
        debug_assert_eq!(pixels.len(), count * 4);
        // SAFETY: the host guarantees this context is current. The atlas owns
        // `texture`, and the RGBA8 slice remains alive during the upload.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x as i32,
                y as i32,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&pixels)),
            );
        }
        let page_size = self.page_size as f32;
        let glyph = Glyph {
            texture,
            page_index,
            uv: [
                x as f32 / page_size,
                y as f32 / page_size,
                (x + width) as f32 / page_size,
                (y + height) as f32 / page_size,
            ],
            left: image.placement.left,
            top: image.placement.top,
            width,
            height,
            color_bitmap: image.content == SwashContent::Color,
        };
        self.glyphs.insert(key, Some(glyph));
        Ok(Some(glyph))
    }

    fn allocate(
        &mut self,
        gl: &glow::Context,
        width: u32,
        height: u32,
    ) -> Result<(glow::Texture, u32, u32, usize), Gles2Error> {
        let padded_width = width.checked_add(2).ok_or(Gles2Error::GlyphTooLarge)?;
        let padded_height = height.checked_add(2).ok_or(Gles2Error::GlyphTooLarge)?;
        if padded_width > self.page_size || padded_height > self.page_size {
            return Err(Gles2Error::GlyphTooLarge);
        }
        for (index, page) in self.pages.iter_mut().enumerate() {
            let (next_x, next_y, row_height) = if page.next_x + padded_width > self.page_size {
                (0, page.next_y + page.row_height, 0)
            } else {
                (page.next_x, page.next_y, page.row_height)
            };
            if next_y + padded_height <= self.page_size {
                let (x, y) = (next_x + 1, next_y + 1);
                page.next_x = next_x + padded_width;
                page.next_y = next_y;
                page.row_height = row_height.max(padded_height);
                page.last_used = self.frame_index;
                return Ok((page.texture, x, y, index));
            }
        }
        let reuse = (self.pages.len() >= self.cached_pages)
            .then(|| {
                self.pages
                    .iter()
                    .enumerate()
                    .filter(|(_, page)| page.last_used != self.frame_index)
                    .min_by_key(|(_, page)| page.last_used)
                    .map(|(index, _)| index)
            })
            .flatten();
        // SAFETY: the context is current, and the returned texture is owned by
        // this atlas until `destroy` is called with the same context.
        let texture = unsafe { gl.create_texture().map_err(Gles2Error::Resource)? };
        let clear = vec![0; self.page_size as usize * self.page_size as usize * 4];
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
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
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                self.page_size as i32,
                self.page_size as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&clear)),
            );
        }
        let code = unsafe { gl.get_error() };
        if code != glow::NO_ERROR {
            unsafe { gl.delete_texture(texture) };
            return Err(Gles2Error::GlOperation {
                operation: "glyph atlas allocation",
                code,
            });
        }
        let page = AtlasPage {
            texture,
            next_x: padded_width,
            next_y: 0,
            row_height: padded_height,
            last_used: self.frame_index,
        };
        let index = if let Some(index) = reuse {
            let old = self.pages[index].texture;
            // This page has not contributed to the current frame, so no
            // current draw batch references the old texture.
            unsafe { gl.delete_texture(old) };
            self.glyphs
                .retain(|_, glyph| glyph.is_none_or(|glyph| glyph.page_index != index));
            self.pages[index] = page;
            index
        } else {
            let index = self.pages.len();
            self.pages.push(page);
            index
        };
        Ok((texture, 1, 1, index))
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn trim(&mut self, gl: &glow::Context) {
        while self.pages.len() > self.cached_pages {
            let Some(index) = self
                .pages
                .iter()
                .enumerate()
                .filter(|(_, page)| page.last_used != self.frame_index)
                .min_by_key(|(_, page)| page.last_used)
                .map(|(index, _)| index)
            else {
                break;
            };
            let last = self.pages.len() - 1;
            let removed = self.pages.swap_remove(index);
            // No batch in the current frame uses this page. Update references
            // to the last page moved into its slot by swap_remove.
            self.glyphs.retain(|_, entry| {
                if let Some(glyph) = entry {
                    if glyph.page_index == index {
                        return false;
                    }
                    if glyph.page_index == last {
                        glyph.page_index = index;
                    }
                }
                true
            });
            unsafe { gl.delete_texture(removed.texture) };
        }
    }

    pub fn destroy(&mut self, gl: &glow::Context) {
        // SAFETY: only textures created by this atlas are deleted, on the
        // original current context.
        for page in self.pages.drain(..) {
            unsafe { gl.delete_texture(page.texture) };
        }
        self.glyphs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_options_validate_and_follow_device_limit() {
        let atlas = GlyphAtlas::new(512, Gles2Options::default()).unwrap();
        assert_eq!(atlas.page_size, 512);
        assert_eq!(atlas.cached_pages, 4);
        assert!(matches!(
            GlyphAtlas::new(
                4096,
                Gles2Options {
                    glyph_page_size: 32,
                    ..Gles2Options::default()
                }
            ),
            Err(Gles2Error::InvalidAtlasOptions)
        ));
        assert!(matches!(
            GlyphAtlas::new(
                4096,
                Gles2Options {
                    cached_glyph_pages: 0,
                    ..Gles2Options::default()
                }
            ),
            Err(Gles2Error::InvalidAtlasOptions)
        ));
    }
}
