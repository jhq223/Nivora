use std::collections::HashMap;

use nivora_text::{AbGlyphKey, AbGlyphText};
use vita_native::graphics::{Context, Texture, TextureFormat, TextureMemory};

use crate::GxmError;

const PAGE_SIZE: u32 = 512;
const RETAINED_PAGES: usize = 2;

#[derive(Clone, Copy)]
pub(super) struct Glyph {
    pub page: usize,
    pub uv: [f32; 4],
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

struct Page {
    texture: Texture,
    next_x: u32,
    next_y: u32,
    row_height: u32,
    last_used: u64,
}

impl Page {
    fn reserve(&mut self, width: u32, height: u32, frame: u64) -> Option<[u32; 2]> {
        let (x, y, row_height) = if self.next_x + width > PAGE_SIZE {
            (0, self.next_y + self.row_height, 0)
        } else {
            (self.next_x, self.next_y, self.row_height)
        };
        if y + height > PAGE_SIZE {
            return None;
        }
        self.next_x = x + width;
        self.next_y = y;
        self.row_height = row_height.max(height);
        self.last_used = frame;
        Some([x + 1, y + 1])
    }
}

#[derive(Default)]
pub(super) struct Atlas {
    glyphs: HashMap<AbGlyphKey, Glyph>,
    pages: Vec<Page>,
    frame: u64,
}

impl Atlas {
    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        while self.pages.len() > RETAINED_PAGES {
            let index = self
                .oldest_page()
                .expect("previous frame has retired atlas slots");
            let last = self.pages.len() - 1;
            self.pages.swap_remove(index);
            self.glyphs.retain(|_, glyph| {
                if glyph.page == index {
                    return false;
                }
                if glyph.page == last {
                    glyph.page = index;
                }
                true
            });
        }
    }

    fn oldest_page(&self) -> Option<usize> {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, page)| page.last_used != self.frame)
            .min_by_key(|(_, page)| page.last_used)
            .map(|(index, _)| index)
    }

    pub fn texture(&self, page: usize) -> &Texture {
        &self.pages[page].texture
    }

    pub fn glyph(
        &mut self,
        context: &Context,
        layout: &AbGlyphText,
        key: AbGlyphKey,
    ) -> Result<Option<Glyph>, GxmError> {
        if let Some(&glyph) = self.glyphs.get(&key) {
            self.pages[glyph.page].last_used = self.frame;
            return Ok(Some(glyph));
        }
        let Some(bitmap) = layout.rasterize(key) else {
            return Ok(None);
        };
        let width = bitmap.width;
        let height = bitmap.height;
        if width == 0 || height == 0 {
            return Ok(None);
        }
        if width > PAGE_SIZE - 2 || height > PAGE_SIZE - 2 {
            return Err(GxmError::GlyphTooLarge);
        }
        let slot = self.pages.iter_mut().enumerate().find_map(|(index, page)| {
            page.reserve(width + 2, height + 2, self.frame)
                .map(|origin| (index, origin))
        });
        let (page, origin) = if let Some(slot) = slot {
            slot
        } else {
            let size = [PAGE_SIZE; 2];
            let texture =
                context.create_texture(size, TextureFormat::Coverage8, TextureMemory::Main)?;
            let zero = vec![0; (PAGE_SIZE * PAGE_SIZE) as usize];
            context.upload(&texture, [0, 0], size, &zero, PAGE_SIZE as usize)?;
            let mut page = Page {
                texture,
                next_x: 0,
                next_y: 0,
                row_height: 0,
                last_used: self.frame,
            };
            let origin = page
                .reserve(width + 2, height + 2, self.frame)
                .expect("validated glyph size");
            let reusable = (self.pages.len() >= RETAINED_PAGES)
                .then(|| self.oldest_page())
                .flatten();
            let index = if let Some(index) = reusable {
                self.glyphs.retain(|_, glyph| glyph.page != index);
                self.pages[index] = page;
                index
            } else {
                let index = self.pages.len();
                self.pages.push(page);
                index
            };
            (index, origin)
        };
        context.upload(
            self.texture(page),
            origin,
            [width, height],
            &bitmap.coverage,
            width as usize,
        )?;
        let [x, y] = origin;
        let glyph = Glyph {
            page,
            uv: [x, y, x + width, y + height].map(|value| value as f32 / PAGE_SIZE as f32),
            left: bitmap.left,
            top: bitmap.top,
            width,
            height,
        };
        self.glyphs.insert(key, glyph);
        Ok(Some(glyph))
    }
}
