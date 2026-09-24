use std::{sync::mpsc, time::Duration};

use nivora_platform::{
    Color, DrawCommand, Frame, ImageBackend, ImageOptions, ImageScaling, Rect, RenderBackend,
    RgbaImage, Size,
};
use nivora_render_wgpu::{WgpuRenderer, WgpuTarget, WgpuUpload};

fn render_image(
    format: wgpu::TextureFormat,
    pixel: [u8; 4],
    overlay: Option<Color>,
) -> Option<[u8; 16]> {
    render_image_opacity(format, pixel, overlay, 255)
}

fn render_image_opacity(
    format: wgpu::TextureFormat,
    pixel: [u8; 4],
    overlay: Option<Color>,
    opacity: u8,
) -> Option<[u8; 16]> {
    let instance = wgpu::Instance::default();
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        eprintln!("No wgpu adapter available; skipping GPU image test");
        return None;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("nivora image test target"),
        size: wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer = WgpuRenderer::new(&device, &queue, format);
    let pixels = pixel.repeat(4);
    ImageBackend::upload_image(
        &mut renderer,
        WgpuUpload {
            device: &device,
            queue: &queue,
        },
        "image",
        RgbaImage::new(2, 2, &pixels).unwrap(),
    )
    .unwrap();
    let mut commands = vec![DrawCommand::Image {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            width: 4.0,
            height: 4.0,
        },
        asset: "image".into(),
        options: ImageOptions {
            scaling: ImageScaling::Stretch,
            opacity,
            ..Default::default()
        },
    }];
    if let Some(color) = overlay {
        commands.push(DrawCommand::FillRect {
            rect: Rect {
                x: 2.0,
                y: 0.0,
                width: 2.0,
                height: 4.0,
            },
            color,
        });
    }
    let frame = Frame {
        size: Size {
            width: 4.0,
            height: 4.0,
        },
        commands,
    };
    RenderBackend::render(
        &mut renderer,
        WgpuTarget {
            device: &device,
            queue: &queue,
            view: &view,
        },
        &frame,
    )
    .unwrap();

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("nivora image test readback"),
        size: 256 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(4),
            },
        },
        wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        sender.send(result).unwrap()
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })
        .unwrap();
    receiver
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let data = readback.get_mapped_range(..).unwrap();
    let mut first_row = [0; 16];
    first_row.copy_from_slice(&data[..16]);
    drop(data);
    readback.unmap();
    Some(first_row)
}

#[test]
fn image_opacity_fades_every_pixel_including_full_transparency() {
    for opacity in [0, 128, 255] {
        let Some(row) = render_image_opacity(
            wgpu::TextureFormat::Rgba8Unorm,
            [255, 0, 0, 255],
            None,
            opacity,
        ) else {
            return;
        };
        assert!((i16::from(row[0]) - i16::from(opacity)).abs() <= 1);
        assert_eq!(&row[1..4], &[0, 0, 255]);
    }
}

#[test]
fn uploaded_image_respects_display_list_order() {
    let Some(row) = render_image(
        wgpu::TextureFormat::Rgba8Unorm,
        [255, 0, 0, 255],
        Some(Color {
            r: 0,
            g: 255,
            b: 0,
            a: 128,
        }),
    ) else {
        return;
    };
    assert_eq!(&row[0..4], &[255, 0, 0, 255]);
    assert!((row[8] as i16 - 127).abs() <= 1, "right red = {}", row[8]);
    assert!((row[9] as i16 - 128).abs() <= 1, "right green = {}", row[9]);
}

#[test]
fn srgb_target_preserves_mid_gray_image_values() {
    let Some(row) = render_image(
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [128, 128, 128, 255],
        None,
    ) else {
        return;
    };
    for channel in &row[0..3] {
        assert!(
            (*channel as i16 - 128).abs() <= 1,
            "sRGB channel = {channel}"
        );
    }
}
