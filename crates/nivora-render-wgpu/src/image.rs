use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use nivora_platform::{
    ImageAlignment, ImageInterpolation, ImageOptions, ImageScaling, Rect, RgbaImage,
};

#[derive(Debug)]
pub enum ImageUploadError {
    WidthOverflow,
    ExceedsDeviceLimit {
        width: u32,
        height: u32,
        maximum: u32,
    },
}

impl std::fmt::Display for ImageUploadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WidthOverflow => write!(f, "RGBA8 row width exceeds u32"),
            Self::ExceedsDeviceLimit {
                width,
                height,
                maximum,
            } => {
                write!(f, "image {width}x{height} exceeds device limit {maximum}")
            }
        }
    }
}

impl std::error::Error for ImageUploadError {}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ImageVertex {
    position: [f32; 2],
    uv: [f32; 2],
    opacity: f32,
}

impl ImageVertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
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
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 8,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 16,
                    shader_location: 2,
                },
            ],
        }
    }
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

pub(crate) fn append_image_quad(
    vertices: &mut Vec<ImageVertex>,
    quad: ImageQuad,
    width: f32,
    height: f32,
    opacity: u8,
) {
    let x0 = quad.rect.x / width * 2.0 - 1.0;
    let x1 = (quad.rect.x + quad.rect.width) / width * 2.0 - 1.0;
    let y0 = 1.0 - quad.rect.y / height * 2.0;
    let y1 = 1.0 - (quad.rect.y + quad.rect.height) / height * 2.0;
    let [u0, v0, u1, v1] = quad.uv;
    let v = |x, y, u, v| ImageVertex {
        position: [x, y],
        uv: [u, v],
        opacity: f32::from(opacity) / 255.0,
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

struct ImageResource {
    width: u32,
    height: u32,
    _texture: wgpu::Texture,
    linear: wgpu::BindGroup,
    nearest: wgpu::BindGroup,
}

pub(crate) struct ImagePipeline {
    pub pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    linear_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    images: HashMap<String, ImageResource>,
}

impl ImagePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nivora image bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nivora image pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader_source = format!(
            "const TARGET_SRGB: bool = {};\n{}",
            format.is_srgb(),
            IMAGE_SHADER
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nivora image shader"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nivora image pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(ImageVertex::layout())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nivora linear image sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nivora nearest image sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            linear_sampler,
            nearest_sampler,
            images: HashMap::new(),
        }
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asset: String,
        image: RgbaImage<'_>,
    ) -> Result<(), ImageUploadError> {
        let bytes_per_row = image
            .width()
            .checked_mul(4)
            .ok_or(ImageUploadError::WidthOverflow)?;
        let maximum = device.limits().max_texture_dimension_2d;
        if image.width() > maximum || image.height() > maximum {
            return Err(ImageUploadError::ExceedsDeviceLimit {
                width: image.width(),
                height: image.height(),
                maximum,
            });
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nivora image"),
            size: wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            image.pixels(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(image.height()),
            },
            wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = |sampler: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nivora image bind group"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };
        let linear = bind(&self.linear_sampler);
        let nearest = bind(&self.nearest_sampler);
        self.images.insert(
            asset,
            ImageResource {
                width: image.width(),
                height: image.height(),
                _texture: texture,
                linear,
                nearest,
            },
        );
        Ok(())
    }

    pub fn remove(&mut self, asset: &str) -> bool {
        self.images.remove(asset).is_some()
    }

    pub fn dimensions(&self, asset: &str) -> Option<(u32, u32)> {
        self.images
            .get(asset)
            .map(|image| (image.width, image.height))
    }

    pub fn binding(
        &self,
        asset: &str,
        interpolation: ImageInterpolation,
    ) -> Option<&wgpu::BindGroup> {
        self.images.get(asset).map(|image| match interpolation {
            ImageInterpolation::Linear => &image.linear,
            ImageInterpolation::Nearest => &image.nearest,
        })
    }
}

const IMAGE_SHADER: &str = r#"
struct In { @location(0) position: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) opacity: f32 }
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) opacity: f32 }
@group(0) @binding(0) var image_texture: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;
@vertex fn vs_main(input: In) -> Out {
    var output: Out;
    output.position = vec4<f32>(input.position, 0.0, 1.0);
    output.uv = input.uv;
    output.opacity = input.opacity;
    return output;
}
fn srgb_to_linear(value: vec3<f32>) -> vec3<f32> {
    let low = value / vec3<f32>(12.92);
    let high = pow((value + vec3<f32>(0.055)) / vec3<f32>(1.055), vec3<f32>(2.4));
    return select(high, low, value <= vec3<f32>(0.04045));
}
@fragment fn fs_main(input: Out) -> @location(0) vec4<f32> {
    var color = textureSample(image_texture, image_sampler, input.uv);
    if (TARGET_SRGB) {
        color = vec4<f32>(srgb_to_linear(color.rgb), color.a);
    }
    return vec4<f32>(color.rgb, color.a * input.opacity);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_fill_stretch_and_center_map_pixels() {
        let bounds = Rect {
            x: 10.0,
            y: 20.0,
            width: 200.0,
            height: 100.0,
        };
        let options = ImageOptions::default();
        let fit = image_quad(bounds, 100, 100, options).unwrap();
        assert_eq!(
            fit.rect,
            Rect {
                x: 60.0,
                y: 20.0,
                width: 100.0,
                height: 100.0
            }
        );
        assert_eq!(fit.uv, [0.0, 0.0, 1.0, 1.0]);
        let fill = image_quad(
            bounds,
            100,
            100,
            ImageOptions {
                scaling: ImageScaling::Fill,
                ..options
            },
        )
        .unwrap();
        assert_eq!(fill.rect, bounds);
        assert_eq!(fill.uv, [0.0, 0.25, 1.0, 0.75]);
        let stretch = image_quad(
            bounds,
            100,
            100,
            ImageOptions {
                scaling: ImageScaling::Stretch,
                ..options
            },
        )
        .unwrap();
        assert_eq!(stretch.rect, bounds);
        let center = image_quad(
            bounds,
            400,
            200,
            ImageOptions {
                scaling: ImageScaling::Center,
                ..options
            },
        )
        .unwrap();
        assert_eq!(center.rect, bounds);
        assert_eq!(center.uv, [0.25, 0.25, 0.75, 0.75]);
    }

    #[test]
    fn alignment_selects_crop_edge() {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let right = image_quad(
            bounds,
            200,
            100,
            ImageOptions {
                scaling: ImageScaling::Fill,
                alignment: ImageAlignment::Right,
                ..ImageOptions::default()
            },
        )
        .unwrap();
        assert_eq!(right.uv, [0.5, 0.0, 1.0, 1.0]);
    }
}
