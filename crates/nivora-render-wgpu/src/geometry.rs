use bytemuck::{Pod, Zeroable};
use nivora_platform::{Color, Point, Rect, Size};

fn color_components(color: Color, srgb_target: bool) -> [f32; 4] {
    let linear = |channel: u8| {
        let value = channel as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let component = |channel: u8| {
        if srgb_target {
            linear(channel)
        } else {
            channel as f32 / 255.0
        }
    };
    [
        component(color.r),
        component(color.g),
        component(color.b),
        color.a as f32 / 255.0,
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
    local: [f32; 2],
    size: [f32; 2],
    radius: f32,
    stroke: f32,
}

impl Vertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 8,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 32,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 40,
                    shader_location: 4,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 44,
                    shader_location: 5,
                },
            ],
        }
    }
}

pub(crate) fn append_shape(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    radius: f32,
    stroke: f32,
    size: Size,
    srgb_target: bool,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let x0 = rect.x / size.width * 2.0 - 1.0;
    let x1 = (rect.x + rect.width) / size.width * 2.0 - 1.0;
    let y0 = 1.0 - rect.y / size.height * 2.0;
    let y1 = 1.0 - (rect.y + rect.height) / size.height * 2.0;
    // Nivora colors are sRGB; an sRGB surface encodes the shader's linear output.
    let c = color_components(color, srgb_target);
    let radius = radius.max(0.0).min(rect.width.min(rect.height) / 2.0);
    let stroke = stroke.max(0.0).min(rect.width.min(rect.height) / 2.0);
    let v = |x, y, lx, ly| Vertex {
        position: [x, y],
        color: c,
        local: [lx, ly],
        size: [rect.width, rect.height],
        radius,
        stroke,
    };
    vertices.extend_from_slice(&[
        v(x0, y0, 0.0, 0.0),
        v(x1, y0, rect.width, 0.0),
        v(x1, y1, rect.width, rect.height),
        v(x0, y0, 0.0, 0.0),
        v(x1, y1, rect.width, rect.height),
        v(x0, y1, 0.0, rect.height),
    ]);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_radial_glow(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    center: Point,
    radius: f32,
    stroke: f32,
    size: Size,
    srgb_target: bool,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 || stroke <= 0.0 {
        return;
    }
    let cols = (rect.width / 24.0).ceil().clamp(4.0, 32.0) as usize;
    let rows = (rect.height / 24.0).ceil().clamp(4.0, 32.0) as usize;
    let color = color_components(color, srgb_target);
    let radius = radius.max(0.0).min(rect.width.min(rect.height) / 2.0);
    let stroke = stroke.min(rect.width.min(rect.height) / 2.0);
    let inner = stroke * 10.0;
    let outer = stroke * 40.0;
    let focus = Point {
        x: rect.width * center.x,
        y: rect.height * center.y,
    };
    let vertex = |column: usize, row: usize| {
        let local = [
            rect.width * column as f32 / cols as f32,
            rect.height * row as f32 / rows as f32,
        ];
        let distance = (local[0] - focus.x).hypot(local[1] - focus.y);
        let fade = ((outer - distance) / (outer - inner)).clamp(0.0, 1.0);
        let mut color = color;
        color[3] *= 0.5 * fade;
        Vertex {
            position: [
                (rect.x + local[0]) / size.width * 2.0 - 1.0,
                1.0 - (rect.y + local[1]) / size.height * 2.0,
            ],
            color,
            local,
            size: [rect.width, rect.height],
            radius,
            stroke,
        }
    };
    for row in 0..rows {
        for column in 0..cols {
            vertices.extend_from_slice(&[
                vertex(column, row),
                vertex(column + 1, row),
                vertex(column + 1, row + 1),
                vertex(column, row),
                vertex(column + 1, row + 1),
                vertex(column, row + 1),
            ]);
        }
    }
}

pub(crate) fn append_line(
    vertices: &mut Vec<Vertex>,
    from: Point,
    to: Point,
    color: Color,
    width: f32,
    size: Size,
    srgb_target: bool,
) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let length = dx.hypot(dy);
    if length == 0.0 || width <= 0.0 {
        return;
    }
    let half = width * 0.5 + 0.5;
    let normal = Point {
        x: -dy / length * half,
        y: dx / length * half,
    };
    let color = color_components(color, srgb_target);
    let vertex = |point: Point, along: f32, across: f32| Vertex {
        position: [
            point.x / size.width * 2.0 - 1.0,
            1.0 - point.y / size.height * 2.0,
        ],
        color,
        local: [along, across],
        size: [length, width],
        radius: 0.0,
        stroke: -width,
    };
    let a = vertex(
        Point {
            x: from.x - normal.x,
            y: from.y - normal.y,
        },
        0.0,
        -half,
    );
    let b = vertex(
        Point {
            x: to.x - normal.x,
            y: to.y - normal.y,
        },
        length,
        -half,
    );
    let c = vertex(
        Point {
            x: to.x + normal.x,
            y: to.y + normal.y,
        },
        length,
        half,
    );
    let d = vertex(
        Point {
            x: from.x + normal.x,
            y: from.y + normal.y,
        },
        0.0,
        half,
    );
    vertices.extend_from_slice(&[a, b, c, a, c, d]);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn append_box_shadow(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    radius: f32,
    blur: f32,
    offset_y: f32,
    size: Size,
    srgb_target: bool,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 || blur <= 0.0 {
        return;
    }
    let radius = radius.max(0.0).min(rect.width.min(rect.height) * 0.5);
    let shadow_y = rect.y + offset_y;
    let x0 = rect.x - blur;
    let x1 = rect.x + rect.width + blur;
    let y0 = shadow_y - blur;
    let y1 = shadow_y + rect.height + blur;
    let color = color_components(color, srgb_target);
    let vertex = |x: f32, y: f32| Vertex {
        position: [x / size.width * 2.0 - 1.0, 1.0 - y / size.height * 2.0],
        color,
        local: [x - rect.x, y - shadow_y],
        size: [rect.width, rect.height],
        // Negative radius selects the shadow branch of the shared shader.
        radius: -radius - 1.0,
        stroke: blur,
    };
    vertices.extend_from_slice(&[
        vertex(x0, y0),
        vertex(x1, y0),
        vertex(x1, y1),
        vertex(x0, y0),
        vertex(x1, y1),
        vertex(x0, y1),
    ]);
}

pub(crate) const SHADER: &str = r#"
struct In {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) local: vec2<f32>,
    @location(3) size: vec2<f32>,
    @location(4) radius: f32,
    @location(5) stroke: f32,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) local: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) radius: f32,
    @location(4) stroke: f32,
}
@vertex fn vs_main(input: In) -> Out {
    var output: Out;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.color = input.color;
    output.local = input.local;
    output.size = input.size;
    output.radius = input.radius;
    output.stroke = input.stroke;
    return output;
}
@fragment fn fs_main(input: Out) -> @location(0) vec4<f32> {
    if input.radius < 0.0 {
        let corner = -input.radius - 1.0;
        let half_size = input.size * 0.5;
        let q = abs(input.local - half_size) - (half_size - vec2<f32>(corner));
        let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - corner;
        let fade = clamp(1.0 - max(distance, 0.0) / input.stroke, 0.0, 1.0);
        let exterior = clamp(distance + 0.5, 0.0, 1.0);
        return vec4<f32>(input.color.rgb, input.color.a * fade * exterior);
    }
    if input.stroke < 0.0 {
        let coverage = clamp(-input.stroke * 0.5 + 0.5 - abs(input.local.y), 0.0, 1.0);
        return vec4<f32>(input.color.rgb, input.color.a * coverage);
    }
    if input.radius <= 0.0 && input.stroke <= 0.0 {
        return input.color;
    }
    let half_size = input.size * 0.5;
    let q = abs(input.local - half_size) - (half_size - vec2<f32>(input.radius));
    let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - input.radius;
    let outer = clamp(0.5 - distance, 0.0, 1.0);
    var coverage = outer;
    if input.stroke > 0.0 {
        let inner = clamp(0.5 - distance - input.stroke, 0.0, 1.0);
        coverage = outer - inner;
    }
    return vec4<f32>(input.color.rgb, input.color.a * coverage);
}
"#;
