use bytemuck::{Pod, Zeroable};
use nivora_platform::{Color, Point, Rect, Size};

fn color_components(color: Color) -> [f32; 4] {
    [
        color.r as f32 / 255.0,
        color.g as f32 / 255.0,
        color.b as f32 / 255.0,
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

pub(crate) fn append_shape(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    radius: f32,
    stroke: f32,
    size: Size,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let x0 = rect.x / size.width * 2.0 - 1.0;
    let x1 = (rect.x + rect.width) / size.width * 2.0 - 1.0;
    let y0 = 1.0 - rect.y / size.height * 2.0;
    let y1 = 1.0 - (rect.y + rect.height) / size.height * 2.0;
    let c = color_components(color);
    let radius = radius.max(0.0).min(rect.width.min(rect.height) / 2.0);
    let stroke = stroke.max(0.0).min(rect.width.min(rect.height) / 2.0);
    if radius > 0.0 {
        append_rounded_shape(vertices, rect, c, radius, stroke, size);
        return;
    }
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

// Rounded fills/strokes use contours with a one-pixel alpha fringe. Their
// interiors take the plain-color shader path, including narrow capsules and
// circles whose radius reaches half the shorter side.
fn append_rounded_shape(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: [f32; 4],
    radius: f32,
    stroke: f32,
    viewport: Size,
) {
    let steps = if radius <= 4.0 {
        4
    } else if radius <= 24.0 {
        8
    } else {
        16
    };
    let count = 4 * (steps + 1);
    let half = rect.width.min(rect.height) * 0.5;
    let contour = |index: usize, inset: f32| {
        let inset = inset.min(half);
        let r = (radius - inset).max(0.0);
        let [cos, sin] = QUARTER_CIRCLE[(index % (steps + 1)) * (16 / steps)];
        let left = rect.x + inset + r;
        let top = rect.y + inset + r;
        let right = rect.x + rect.width - inset - r;
        let bottom = rect.y + rect.height - inset - r;
        match index / (steps + 1) {
            0 => [right + r * sin, top - r * cos],
            1 => [right + r * cos, bottom + r * sin],
            2 => [left - r * sin, bottom + r * cos],
            _ => [left - r * cos, top - r * sin],
        }
    };
    let vertex = |point: [f32; 2], coverage: f32| {
        let mut color = color;
        color[3] *= coverage;
        Vertex {
            position: [
                point[0] / viewport.width * 2.0 - 1.0,
                1.0 - point[1] / viewport.height * 2.0,
            ],
            color,
            local: [0.0; 2],
            size: [0.0; 2],
            radius: 0.0,
            stroke: 0.0,
        }
    };
    let mut band = |outside: f32, inside: f32, outer_alpha: f32, inner_alpha: f32| {
        for i in 0..count {
            let next = (i + 1) % count;
            let a = vertex(contour(i, outside), outer_alpha);
            let b = vertex(contour(next, outside), outer_alpha);
            let c = vertex(contour(next, inside), inner_alpha);
            let d = vertex(contour(i, inside), inner_alpha);
            vertices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    };
    if stroke > 0.0 && stroke < half {
        let layers = [
            -0.5,
            0.5_f32.min(stroke - 0.5),
            0.5_f32.max(stroke - 0.5),
            stroke + 0.5,
        ];
        let coverage =
            |inset: f32| (inset + 0.5).clamp(0.0, 1.0) - (inset + 0.5 - stroke).clamp(0.0, 1.0);
        for pair in layers.windows(2) {
            band(pair[0], pair[1], coverage(pair[0]), coverage(pair[1]));
        }
    } else {
        band(-0.5, 0.5, 0.0, 1.0);
        let center = vertex([rect.x + rect.width * 0.5, rect.y + rect.height * 0.5], 1.0);
        for i in 0..count {
            vertices.extend_from_slice(&[
                center,
                vertex(contour(i, 0.5), 1.0),
                vertex(contour((i + 1) % count, 0.5), 1.0),
            ]);
        }
    }
}

// Quarter-circle samples shared by every rounded contour; no per-frame trigonometry.
const QUARTER_CIRCLE: [[f32; 2]; 17] = [
    [1.00000000, 0.00000000],
    [0.995_184_7, 0.09801714],
    [0.98078528, 0.19509032],
    [0.95694034, 0.290_284_7],
    [0.923_879_5, 0.38268343],
    [0.88192126, 0.47139674],
    [0.831_469_6, 0.55557023],
    [0.77301045, 0.634_393_3],
    [
        std::f32::consts::FRAC_1_SQRT_2,
        std::f32::consts::FRAC_1_SQRT_2,
    ],
    [0.634_393_3, 0.77301045],
    [0.55557023, 0.831_469_6],
    [0.47139674, 0.88192126],
    [0.38268343, 0.923_879_5],
    [0.290_284_7, 0.95694034],
    [0.19509032, 0.98078528],
    [0.09801714, 0.995_184_7],
    [0.00000000, 1.00000000],
];

pub(crate) fn append_radial_glow(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    center: Point,
    radius: f32,
    stroke: f32,
    size: Size,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 || stroke <= 0.0 {
        return;
    }
    let cols = (rect.width / 24.0).ceil().clamp(4.0, 32.0) as usize;
    let rows = (rect.height / 24.0).ceil().clamp(4.0, 32.0) as usize;
    let color = color_components(color);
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
    let color = color_components(color);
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

pub(crate) fn append_box_shadow(
    vertices: &mut Vec<Vertex>,
    rect: Rect,
    color: Color,
    radius: f32,
    blur: f32,
    offset_y: f32,
    size: Size,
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
    let color = color_components(color);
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

// Nivora colors are encoded as sRGB. Ordinary ES 2 surfaces are generally
// unorm targets, so shaders use the encoded values directly.
pub(crate) const SHAPE_VERTEX_SHADER: &str = r#"
attribute vec2 a_position;
attribute vec4 a_color;
attribute vec2 a_local;
attribute vec2 a_size;
attribute float a_radius;
attribute float a_stroke;
varying vec4 v_color;
varying vec2 v_local;
varying vec2 v_size;
varying float v_radius;
varying float v_stroke;
void main() {
    gl_Position = vec4(a_position, 0.0, 1.0);
    v_color = a_color;
    v_local = a_local;
    v_size = a_size;
    v_radius = a_radius;
    v_stroke = a_stroke;
}
"#;

pub(crate) const SHAPE_FRAGMENT_SHADER: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec4 v_color;
varying vec2 v_local;
varying vec2 v_size;
varying float v_radius;
varying float v_stroke;
void main() {
    if (v_radius < 0.0) {
        float corner = -v_radius - 1.0;
        vec2 half_size = v_size * 0.5;
        vec2 q = abs(v_local - half_size) - (half_size - vec2(corner));
        float distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - corner;
        float fade = clamp(1.0 - max(distance, 0.0) / v_stroke, 0.0, 1.0);
        float exterior = clamp(distance + 0.5, 0.0, 1.0);
        gl_FragColor = vec4(v_color.rgb, v_color.a * fade * exterior);
    } else if (v_stroke < 0.0) {
        float coverage = clamp(-v_stroke * 0.5 + 0.5 - abs(v_local.y), 0.0, 1.0);
        gl_FragColor = vec4(v_color.rgb, v_color.a * coverage);
    } else if (v_radius <= 0.0 && v_stroke <= 0.0) {
        gl_FragColor = v_color;
    } else {
        vec2 half_size = v_size * 0.5;
        vec2 q = abs(v_local - half_size) - (half_size - vec2(v_radius));
        float distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - v_radius;
        float outer = clamp(0.5 - distance, 0.0, 1.0);
        float coverage = outer;
        if (v_stroke > 0.0) {
            float inner = clamp(0.5 - distance - v_stroke, 0.0, 1.0);
            coverage = outer - inner;
        }
        gl_FragColor = vec4(v_color.rgb, v_color.a * coverage);
    }
}
"#;
