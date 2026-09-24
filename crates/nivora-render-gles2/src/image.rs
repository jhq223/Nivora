use bytemuck::{Pod, Zeroable};
use nivora_platform::{ImageAlignment, ImageOptions, ImageScaling, Rect, Size};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct TextureVertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ImageQuad {
    pub rect: Rect,
    pub uv: [f32; 4],
}

pub(crate) fn image_quad(
    bounds: Rect,
    width: u32,
    height: u32,
    options: ImageOptions,
) -> Option<ImageQuad> {
    if bounds.width <= 0.0 || bounds.height <= 0.0 || width == 0 || height == 0 {
        return None;
    }
    let source_width = width as f32;
    let source_height = height as f32;
    let x_factor = match options.alignment {
        ImageAlignment::Left => 0.0,
        ImageAlignment::Right => 1.0,
        _ => 0.5,
    };
    let y_factor = match options.alignment {
        ImageAlignment::Top => 0.0,
        ImageAlignment::Bottom => 1.0,
        _ => 0.5,
    };
    match options.scaling {
        ImageScaling::Stretch => Some(ImageQuad {
            rect: bounds,
            uv: [0.0, 0.0, 1.0, 1.0],
        }),
        ImageScaling::Fit => {
            let scale = (bounds.width / source_width).min(bounds.height / source_height);
            let width = source_width * scale;
            let height = source_height * scale;
            Some(ImageQuad {
                rect: Rect {
                    x: bounds.x + (bounds.width - width) * x_factor,
                    y: bounds.y + (bounds.height - height) * y_factor,
                    width,
                    height,
                },
                uv: [0.0, 0.0, 1.0, 1.0],
            })
        }
        ImageScaling::Fill => {
            let scale = (bounds.width / source_width).max(bounds.height / source_height);
            let u_span = bounds.width / (source_width * scale);
            let v_span = bounds.height / (source_height * scale);
            let u0 = (1.0 - u_span) * x_factor;
            let v0 = (1.0 - v_span) * y_factor;
            Some(ImageQuad {
                rect: bounds,
                uv: [u0, v0, u0 + u_span, v0 + v_span],
            })
        }
        ImageScaling::Center => {
            let x = bounds.x + (bounds.width - source_width) * 0.5;
            let y = bounds.y + (bounds.height - source_height) * 0.5;
            let x0 = x.max(bounds.x);
            let y0 = y.max(bounds.y);
            let x1 = (x + source_width).min(bounds.x + bounds.width);
            let y1 = (y + source_height).min(bounds.y + bounds.height);
            (x1 > x0 && y1 > y0).then_some(ImageQuad {
                rect: Rect {
                    x: x0,
                    y: y0,
                    width: x1 - x0,
                    height: y1 - y0,
                },
                uv: [
                    (x0 - x) / source_width,
                    (y0 - y) / source_height,
                    (x1 - x) / source_width,
                    (y1 - y) / source_height,
                ],
            })
        }
    }
}

pub(crate) fn append_quad(
    vertices: &mut Vec<TextureVertex>,
    quad: ImageQuad,
    size: Size,
    color: [f32; 4],
) {
    if quad.rect.width <= 0.0 || quad.rect.height <= 0.0 {
        return;
    }
    let x0 = quad.rect.x / size.width * 2.0 - 1.0;
    let x1 = (quad.rect.x + quad.rect.width) / size.width * 2.0 - 1.0;
    let y0 = 1.0 - quad.rect.y / size.height * 2.0;
    let y1 = 1.0 - (quad.rect.y + quad.rect.height) / size.height * 2.0;
    let [u0, v0, u1, v1] = quad.uv;
    let v = |x, y, u, v| TextureVertex {
        position: [x, y],
        uv: [u, v],
        color,
    };
    vertices.extend_from_slice(&[
        v(x0, y0, u0, v0),
        v(x1, y0, u1, v0),
        v(x1, y1, u1, v1),
        v(x0, y0, u0, v0),
        v(x1, y1, u1, v1),
        v(x0, y1, u0, v1),
    ]);
}

pub(crate) const TEXTURE_VERTEX_SHADER: &str = r#"
attribute vec2 a_position;
attribute vec2 a_uv;
attribute vec4 a_color;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    gl_Position = vec4(a_position, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
}
"#;

pub(crate) const TEXTURE_FRAGMENT_SHADER: &str = r#"
precision mediump float;
uniform sampler2D u_texture;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    gl_FragColor = texture2D(u_texture, v_uv) * v_color;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use nivora_platform::{ImageInterpolation, ImageScaling};

    #[test]
    fn fit_fill_and_center_match_image_contract() {
        let bounds = Rect {
            x: 10.0,
            y: 20.0,
            width: 200.0,
            height: 100.0,
        };
        let fit = image_quad(bounds, 100, 100, ImageOptions::default()).unwrap();
        assert_eq!(
            fit.rect,
            Rect {
                x: 60.0,
                y: 20.0,
                width: 100.0,
                height: 100.0
            }
        );
        let fill = image_quad(
            bounds,
            100,
            100,
            ImageOptions {
                scaling: ImageScaling::Fill,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(fill.uv, [0.0, 0.25, 1.0, 0.75]);
        let center = image_quad(
            bounds,
            20,
            20,
            ImageOptions {
                scaling: ImageScaling::Center,
                interpolation: ImageInterpolation::Nearest,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            center.rect,
            Rect {
                x: 100.0,
                y: 60.0,
                width: 20.0,
                height: 20.0
            }
        );
    }
}
