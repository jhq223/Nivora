use std::{sync::mpsc, time::Duration};

use nivora_platform::{Color, DrawCommand, FontRole, Frame, Rect, Size, TextAlign};
use nivora_render_wgpu::WgpuRenderer;

#[test]
fn batched_text_preserves_clipping_order_and_repeated_frames() {
    let instance = wgpu::Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("No adapter; skipping text readback");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("text order readback"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64 * 256,
        mapped_at_creation: false,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    });
    let mut renderer = WgpuRenderer::new(&device, &queue, format);
    let full = Rect {
        x: 0.0,
        y: 0.0,
        width: 64.0,
        height: 64.0,
    };
    let mut first = None;
    for value in ["MMMM", "WWWW", "MMMM"] {
        let text = |x, color| DrawCommand::Text {
            bounds: Rect {
                x,
                y: 0.0,
                width: 64.0 - x,
                height: 40.0,
            },
            text: value.into(),
            font_size: 28.0,
            color,
            align: TextAlign::Start,
            font: FontRole::Body,
        };
        let frame = Frame {
            size: Size {
                width: 64.0,
                height: 64.0,
            },
            commands: vec![
                DrawCommand::FillRect {
                    rect: full,
                    color: Color::WHITE,
                },
                DrawCommand::PushClip {
                    rect: Rect {
                        width: 16.0,
                        ..full
                    },
                },
                text(0.0, Color::rgb(255, 0, 0)),
                DrawCommand::PopClip,
                text(20.0, Color::rgb(0, 0, 255)),
                DrawCommand::FillRect {
                    rect: Rect {
                        height: 16.0,
                        ..full
                    },
                    color: Color::rgb(0, 255, 0),
                },
            ],
        };
        renderer.render(&device, &queue, &view, &frame).unwrap();
        let mut encoder = device.create_command_encoder(&Default::default());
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
                    rows_per_image: Some(64),
                },
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let (send, receive) = mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            send.send(result).unwrap()
        });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(10)),
            })
            .unwrap();
        receive
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .unwrap();
        let pixels = readback.get_mapped_range(..).unwrap().to_vec();
        readback.unmap();
        let mut red = 0;
        let mut blue = 0;
        for y in 0..64 {
            for x in 0..64 {
                let px = &pixels[(y * 64 + x) * 4..][..4];
                if y < 16 {
                    assert_eq!(px, &[0, 255, 0, 255]);
                }
                if px[0] > 200 && px[1] < 100 && px[2] < 100 {
                    assert!(x < 16);
                    red += 1;
                }
                if px[2] > 200 && px[0] < 100 && px[1] < 100 {
                    assert!(x >= 20);
                    blue += 1;
                }
            }
        }
        assert!(
            red > 5 && blue > 5,
            "both text areas must remain visible below the overlay"
        );
        if value == "MMMM" {
            if let Some(first) = &first {
                assert_eq!(first, &pixels);
            } else {
                first = Some(pixels);
            }
        }
    }
}
