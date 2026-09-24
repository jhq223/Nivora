//! Render a demo page offscreen for visual review.
use std::{error::Error, fs, sync::mpsc, time::Duration};

#[allow(dead_code, unused_imports)]
mod common;

rust_i18n::i18n!("examples/locales", fallback = "en-US");

use common::{
    DemoAction, component_detail, content_detail, demo_renderer, gallery, home, initialize_locale,
    settings, start, tab_transition_region, tr, virtual_list_page, virtual_row, workflow,
};
use nivora_platform::{DesignViewport, InputEvent, Key, Point, RenderBackend, Size};
use nivora_render_wgpu::WgpuTarget;
use nivora_ui::{
    AlignItems, Dialog, Dropdown, JustifyContent, LayoutDimension as Dimension, LayoutSize,
    LayoutStyle, Navigator, SpinnerSize, Theme,
};

fn main() -> Result<(), Box<dyn Error>> {
    initialize_locale();
    let mut args = std::env::args().skip(1);
    let page = args.next().unwrap_or_else(|| "home".into());
    let output = args
        .next()
        .unwrap_or_else(|| "target/nivora-snapshot.bmp".into());
    let width = args
        .next()
        .map(|value| value.parse())
        .transpose()?
        .unwrap_or(1280_u32);
    let height = args
        .next()
        .map(|value| value.parse())
        .transpose()?
        .unwrap_or(720_u32);
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("nivora snapshot"),
        size: wgpu::Extent3d {
            width,
            height,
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
    let mut renderer = demo_renderer(&device, &queue, format)?;
    let theme = if std::env::var("NIVORA_THEME").as_deref() == Ok("dark") {
        Theme::dark()
    } else {
        Theme::light()
    };
    let viewport = DesignViewport::switch_size(Size {
        width: width as f32,
        height: height as f32,
    });
    let mut virtual_list = None;
    let mut navigator = Navigator::new(match page.as_str() {
        "home" | "transition" | "dialog" | "dialog2" | "dialog3" | "dialog-custom"
        | "dialog-long" | "dialog-exit" | "notification" => home(theme)?,
        "gallery" | "components-bottom" => gallery(theme, true)?,
        "settings" | "settings-slider" | "dropdown" => settings(theme, true, 0.5)?,
        "details" => content_detail(theme, 0)?,
        "component-details" => component_detail(theme)?,
        "virtual-list" => {
            let (ui, list) = virtual_list_page(theme)?;
            virtual_list = Some(list);
            ui
        }
        "start" => start(theme)?,
        "workflow-ready" => workflow(theme, true, 0.5)?,
        "feedback" => gallery(theme, true)?,
        "spinner" => {
            let mut ui = theme.page::<DemoAction>()?;
            let root = ui.root();
            ui.set_style(
                root,
                LayoutStyle {
                    align_items: Some(AlignItems::CENTER),
                    justify_content: Some(JustifyContent::CENTER),
                    ..LayoutStyle::default()
                },
            )?;
            ui.insert(root, theme.spinner(SpinnerSize::Large))?;
            ui
        }
        "marquee" => {
            let mut ui = theme.page::<DemoAction>()?;
            let root = ui.root();
            ui.set_style(
                root,
                LayoutStyle {
                    align_items: Some(AlignItems::CENTER),
                    justify_content: Some(JustifyContent::CENTER),
                    ..LayoutStyle::default()
                },
            )?;
            ui.insert(
                root,
                theme
                    .sidebar_item(
                        "A very long focused sidebar item that scrolls after a short pause",
                        false,
                        DemoAction::Components,
                    )
                    .layout(LayoutStyle {
                        size: LayoutSize {
                            width: Dimension::length(260.0),
                            height: Dimension::length(70.0),
                        },
                        ..LayoutStyle::default()
                    }),
            )?;
            ui
        }
        _ => return Err(format!("unknown page: {page}").into()),
    });
    match page.as_str() {
        "transition" => navigator.replace_animated(settings(theme, true, 0.5)?),
        "dialog" => navigator.push_dialog(
            theme,
            Dialog::new("Nivora uses Rust widgets and typed actions.")
                .button("OK", DemoAction::DialogOk),
        )?,
        "dialog2" => navigator.push_dialog(
            theme,
            Dialog::new("Save changes?")
                .button("Cancel", DemoAction::Close)
                .button("Save", DemoAction::DialogOk),
        )?,
        "dialog3" => navigator.push_dialog(
            theme,
            Dialog::new("Choose an action")
                .button("Cancel", DemoAction::Close)
                .button("Save", DemoAction::DialogOk)
                .button("More", DemoAction::ShowDialog),
        )?,
        "dialog-custom" => navigator.push_dialog(
            theme,
            Dialog::new(tr("dialog.custom_message"))
                .title(tr("dialog.custom_title"))
                .content(move |ui, parent| {
                    ui.insert(parent, theme.progress(0.68))?;
                    ui.insert(parent, theme.label("68%", 18.0))?;
                    Ok(())
                })
                .button(tr("dialog.cancel"), DemoAction::DialogCancel)
                .button(tr("dialog.confirm"), DemoAction::DialogOk)
                .default_button(1),
        )?,
        "dialog-long" => navigator.push_dialog(
            theme,
            Dialog::new("A long message for the dialog. ".repeat(40))
                .title("Long message")
                .button("OK", DemoAction::DialogOk),
        )?,
        "dialog-exit" => navigator.push_dialog(
            theme,
            Dialog::new("Close this dialog?").button("OK", DemoAction::DialogOk),
        )?,
        "dropdown" => {
            navigator.layout(viewport.logical_size(), &renderer)?;
            let label = tr("settings.theme");
            let point = navigator
                .frame()
                .commands
                .iter()
                .find_map(|command| match command {
                    nivora_platform::DrawCommand::Text { bounds, text, .. } if text == &label => {
                        Some(bounds.center())
                    }
                    _ => None,
                })
                .expect("theme selector is visible");
            let anchor = navigator
                .active()
                .focusable_at(point)
                .expect("theme selector is interactive");
            navigator.push_dropdown_at(
                theme,
                anchor,
                Dropdown::new()
                    .option(
                        tr("settings.theme_light"),
                        DemoAction::SelectTheme(nivora_ui::ThemeVariant::Light),
                    )
                    .option(
                        tr("settings.theme_dark"),
                        DemoAction::SelectTheme(nivora_ui::ThemeVariant::Dark),
                    )
                    .selected(usize::from(theme.variant == nivora_ui::ThemeVariant::Dark)),
            )?;
        }
        "notification" => navigator.notify(theme, tr("notification.enabled")),
        _ => {}
    }
    navigator.layout(viewport.logical_size(), &renderer)?;
    if page == "transition" {
        navigator.set_screen_transition_region(tab_transition_region(viewport.logical_size()));
    }
    if let Some(list) = &mut virtual_list {
        list.update(
            navigator.active_mut(),
            viewport.logical_size(),
            &renderer,
            |index| virtual_row(theme, index),
        )?;
        if let Some(first) = list.widget_for(0) {
            navigator.active_mut().focus(first)?;
        }
    }
    if page == "settings-slider" {
        let label = tr("home.volume");
        let point = navigator
            .frame()
            .commands
            .iter()
            .find_map(|command| match command {
                nivora_platform::DrawCommand::Text { bounds, text, .. } if text == &label => {
                    Some(bounds.center())
                }
                _ => None,
            })
            .expect("volume slider is visible");
        navigator.handle(InputEvent::PointerDown(point));
        navigator.handle(InputEvent::PointerUp(point));
        navigator.handle(InputEvent::KeyDown(Key::Right));
    }
    if page == "components-bottom" {
        navigator.handle(InputEvent::Scroll {
            position: Point { x: 900.0, y: 400.0 },
            delta_y: 1000.0,
        });
    }
    match page.as_str() {
        "transition" => {
            let millis = std::env::var("NIVORA_TRANSITION_MS")
                .unwrap_or_else(|_| "90".into())
                .parse()?;
            navigator.advance(Duration::from_millis(millis));
        }
        "dialog-exit" => {
            navigator.advance(Duration::from_millis(200));
            navigator.handle(InputEvent::KeyDown(Key::Back));
            navigator.advance(Duration::from_millis(100));
        }
        "marquee" => {
            navigator.advance(Duration::from_millis(2000));
        }
        _ => {
            navigator.advance(Duration::from_millis(200));
        }
    }
    let ui_frame = viewport.frame(navigator.frame());
    RenderBackend::render(
        &mut renderer,
        WgpuTarget {
            device: &device,
            queue: &queue,
            view: &view,
        },
        &ui_frame,
    )?;
    let row_bytes = width * 4;
    let padded_row_bytes = row_bytes.div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("nivora snapshot readback"),
        size: u64::from(padded_row_bytes) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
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
                bytes_per_row: Some(padded_row_bytes),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(Duration::from_secs(10)),
    })?;
    receiver.recv_timeout(Duration::from_secs(10))??;
    let pixels = readback.get_mapped_range(..)?;
    let file_size = 54 + row_bytes as usize * height as usize;
    let mut bmp = Vec::with_capacity(file_size);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(file_size as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54_u32.to_le_bytes());
    bmp.extend_from_slice(&40_u32.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(-(height as i32)).to_le_bytes());
    bmp.extend_from_slice(&1_u16.to_le_bytes());
    bmp.extend_from_slice(&32_u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    for row in pixels.chunks_exact(padded_row_bytes as usize) {
        for pixel in row[..row_bytes as usize].as_chunks::<4>().0 {
            bmp.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    fs::write(&output, bmp)?;
    drop(pixels);
    readback.unmap();
    println!("{output}");
    Ok(())
}
