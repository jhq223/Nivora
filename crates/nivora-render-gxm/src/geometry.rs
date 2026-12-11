pub(super) mod image;
mod shape;

use self::{
    image::{ImageQuad, TextureVertex, append_quad},
    shape::{Vertex, append_box_shadow, append_line, append_radial_glow, append_shape},
};
use nivora_platform::{Color, ImageInterpolation, Point, Rect, Size};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum ImageId {
    Asset(String),
    GlyphPage(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clip {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

impl Clip {
    pub(super) fn viewport(width: i32, height: i32) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    pub(super) fn intersect(self, rect: Rect) -> Self {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
            || rect.width <= 0.0
            || rect.height <= 0.0
        {
            return Self {
                right: self.left,
                bottom: self.top,
                ..self
            };
        }
        let left = self.left.max(rect.x.floor() as i32).min(self.right);
        let top = self.top.max(rect.y.floor() as i32).min(self.bottom);
        let right = self
            .right
            .min((rect.x + rect.width).ceil() as i32)
            .max(left);
        let bottom = self
            .bottom
            .min((rect.y + rect.height).ceil() as i32)
            .max(top);
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub(super) fn nonempty(self) -> bool {
        self.right > self.left && self.bottom > self.top
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum BatchKind {
    Shape,
    Texture {
        id: ImageId,
        interpolation: ImageInterpolation,
    },
}

pub(super) struct Batch {
    pub(super) kind: BatchKind,
    pub(super) first: usize,
    pub(super) count: usize,
    pub(super) clip: Clip,
}

#[derive(Default)]
pub(super) struct Geometry {
    pub(super) shapes: Vec<Vertex>,
    pub(super) textures: Vec<TextureVertex>,
    pub(super) batches: Vec<Batch>,
    size: Size,
}

impl Geometry {
    pub(super) fn reset(&mut self, size: Size) {
        self.shapes.clear();
        self.textures.clear();
        self.batches.clear();
        self.size = size;
    }

    pub(super) fn shape(&mut self, rect: Rect, color: Color, radius: f32, stroke: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_shape(&mut self.shapes, rect, color, radius, stroke, self.size);
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    pub(super) fn line(&mut self, from: Point, to: Point, color: Color, width: f32, clip: Clip) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_line(&mut self.shapes, from, to, color, width, self.size);
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    pub(super) fn shadow(
        &mut self,
        rect: Rect,
        color: Color,
        radius: f32,
        blur: f32,
        offset_y: f32,
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_box_shadow(
            &mut self.shapes,
            rect,
            color,
            radius,
            blur,
            offset_y,
            self.size,
        );
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn focus_ring(
        &mut self,
        rect: Rect,
        base: Color,
        glow: Color,
        radius: f32,
        width: f32,
        gradient: Point,
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let first = self.shapes.len();
        append_shape(&mut self.shapes, rect, base, radius, width, self.size);
        append_radial_glow(
            &mut self.shapes,
            rect,
            glow,
            gradient,
            radius,
            width,
            self.size,
        );
        append_radial_glow(
            &mut self.shapes,
            rect,
            glow,
            Point {
                x: 1.0 - gradient.x,
                y: 1.0 - gradient.y,
            },
            radius,
            width,
            self.size,
        );
        self.record(BatchKind::Shape, first, self.shapes.len(), clip);
    }

    pub(super) fn image(
        &mut self,
        quad: ImageQuad,
        id: ImageId,
        interpolation: ImageInterpolation,
        color: [f32; 4],
        clip: Clip,
    ) {
        if !clip.nonempty() {
            return;
        }
        let first = self.textures.len();
        append_quad(&mut self.textures, quad, self.size, color);
        self.record(
            BatchKind::Texture { id, interpolation },
            first,
            self.textures.len(),
            clip,
        );
    }

    fn record(&mut self, kind: BatchKind, first: usize, end: usize, clip: Clip) {
        if end == first {
            return;
        }
        if let Some(last) = self.batches.last_mut()
            && last.kind == kind
            && last.clip == clip
            && last.first + last.count == first
        {
            last.count += end - first;
            return;
        }
        self.batches.push(Batch {
            kind,
            first,
            count: end - first,
            clip,
        });
    }
}
