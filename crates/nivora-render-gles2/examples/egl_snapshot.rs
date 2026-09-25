//! Offscreen GLES2 snapshot using a host-owned EGL pbuffer.
//!
//! Set `NIVORA_EGL_LIBRARY` to the path of an EGL library if it is not on the
//! system search path. This example has no role in the library's runtime API.

use std::{env, error::Error, ffi::c_void, fs};

use glow::HasContext;
use khronos_egl as egl;
use nivora_platform::{DesignViewport, ImageBackend, RenderBackend, RgbaImage, Size};
use nivora_render_gles2::{Gles2Renderer, Gles2Target};
use nivora_ui::{
    FlexDirection, LayoutDimension as Dimension, LayoutLengthPercentage as Length, LayoutRect,
    LayoutSize, LayoutStyle, Theme, WidgetSpec,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let output = args
        .next()
        .unwrap_or_else(|| "target/gles2-snapshot.bmp".into());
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
    if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
        return Err("snapshot dimensions must fit a nonzero GLES2 viewport".into());
    }
    with_egl_context(width, height, |gl| snapshot(gl, &output, width, height))?;
    println!("{output}");
    Ok(())
}

fn with_egl_context<T>(
    width: u32,
    height: u32,
    body: impl FnOnce(&glow::Context) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    // EGL_DEFAULT_DISPLAY is shared; one test must not terminate another's display.
    #[cfg(test)]
    static EGL_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[cfg(test)]
    let _guard = EGL_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let egl_path = env::var("NIVORA_EGL_LIBRARY").unwrap_or_else(|_| {
        if cfg!(windows) {
            "libEGL.dll".into()
        } else {
            "libEGL.so.1".into()
        }
    });
    let egl = unsafe { egl::DynamicInstance::load_from_filename(egl_path)? };
    let egl = egl.upcast::<egl::EGL1_4>().ok_or("EGL 1.4 is required")?;
    let display = unsafe { egl.get_display(egl::DEFAULT_DISPLAY) }.ok_or("no EGL display")?;
    egl.initialize(display)?;
    egl.bind_api(egl::OPENGL_ES_API)?;
    let config = egl
        .choose_first_config(
            display,
            &[
                egl::SURFACE_TYPE,
                egl::PBUFFER_BIT,
                egl::RENDERABLE_TYPE,
                egl::OPENGL_ES2_BIT,
                egl::RED_SIZE,
                8,
                egl::GREEN_SIZE,
                8,
                egl::BLUE_SIZE,
                8,
                egl::ALPHA_SIZE,
                8,
                egl::NONE,
            ],
        )?
        .ok_or("no EGL pbuffer configuration")?;
    let surface = egl.create_pbuffer_surface(
        display,
        config,
        &[
            egl::WIDTH,
            width as i32,
            egl::HEIGHT,
            height as i32,
            egl::NONE,
        ],
    )?;
    let mut context_attributes = vec![egl::CONTEXT_CLIENT_VERSION, 2];
    let extensions = egl
        .query_string(Some(display), egl::EXTENSIONS)?
        .to_string_lossy();
    if extensions
        .split_whitespace()
        .any(|name| name == "EGL_ANGLE_create_context_backwards_compatible")
    {
        // Request exactly ES 2.0, rather than ANGLE's default compatible ES 3 context.
        // https://chromium.googlesource.com/angle/angle/+/main/extensions/EGL_ANGLE_create_context_backwards_compatible.txt
        const EGL_CONTEXT_OPENGL_BACKWARDS_COMPATIBLE_ANGLE: i32 = 0x3483;
        context_attributes.extend([
            EGL_CONTEXT_OPENGL_BACKWARDS_COMPATIBLE_ANGLE,
            egl::FALSE as i32,
        ]);
    }
    context_attributes.push(egl::NONE);
    let context = egl.create_context(display, config, None, &context_attributes)?;
    egl.make_current(display, Some(surface), Some(surface), Some(context))?;
    let gl = unsafe {
        glow::Context::from_loader_function(|name| {
            egl.get_proc_address(name)
                .map(|function| function as *const c_void)
                .unwrap_or(std::ptr::null())
        })
    };
    let version = unsafe { gl.get_parameter_string(glow::VERSION) };
    eprintln!("GL_VERSION: {version}");
    eprintln!("GL_RENDERER: {}", unsafe {
        gl.get_parameter_string(glow::RENDERER)
    });
    eprintln!("GLSL: {}", unsafe {
        gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION)
    });
    let result =
        if env::var_os("NIVORA_REQUIRE_ES2").is_some() && !version.starts_with("OpenGL ES 2.0") {
            Err(format!("strict ES2 required, got {version}").into())
        } else {
            body(&gl)
        };
    egl.make_current(display, None, None, None)?;
    egl.destroy_context(display, context)?;
    egl.destroy_surface(display, surface)?;
    egl.terminate(display)?;
    result
}

fn snapshot(
    gl: &glow::Context,
    output: &str,
    width: u32,
    height: u32,
) -> Result<(), Box<dyn Error>> {
    let target = unsafe { Gles2Target::new(gl) };
    let mut renderer = if let Ok(path) = env::var("NIVORA_FONT") {
        let family = env::var("NIVORA_FONT_FAMILY").unwrap_or_else(|_| "Nivora Body".into());
        Gles2Renderer::with_body_font(&target, fs::read(path)?, family)?
    } else {
        Gles2Renderer::new(&target)?
    };
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            pixels.extend_from_slice(if (x / 8 + y / 8) % 2 == 0 {
                &[69, 157, 219, 255]
            } else {
                &[40, 85, 133, 255]
            });
        }
    }
    ImageBackend::upload_image(
        &mut renderer,
        (),
        "checker",
        RgbaImage::new(32, 32, &pixels)?,
    )?;
    let theme = Theme::light();
    let mut ui = theme.page::<u8>()?;
    let column = ui.insert(
        ui.root(),
        WidgetSpec::column().layout(LayoutStyle {
            flex_direction: FlexDirection::Column,
            size: LayoutSize {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: LayoutRect {
                left: Length::length(54.0),
                right: Length::length(54.0),
                top: Length::length(34.0),
                bottom: Length::length(28.0),
            },
            gap: LayoutSize {
                width: Length::length(0.0),
                height: Length::length(14.0),
            },
            ..LayoutStyle::default()
        }),
    )?;
    ui.insert(column, theme.label("Nivora · OpenGL ES 2", 30.0))?;
    ui.insert(column, theme.toggle("Notifications", true, 1))?;
    ui.insert(column, theme.slider("Volume", 0.45, 0.05, 2))?;
    let button = ui.insert(column, theme.primary_button("Continue", 3))?;
    ui.insert(
        column,
        WidgetSpec::image("checker").layout(LayoutStyle {
            size: LayoutSize {
                width: Dimension::length(96.0),
                height: Dimension::length(96.0),
            },
            ..LayoutStyle::default()
        }),
    )?;
    ui.focus(button)?;
    let viewport = DesignViewport::switch_size(Size {
        width: width as f32,
        height: height as f32,
    });
    ui.layout(viewport.logical_size(), &renderer)?;
    let frame = viewport.frame(ui.frame());
    RenderBackend::render(&mut renderer, (), &frame)?;
    let mut rgba = vec![0; width as usize * height as usize * 4];
    unsafe {
        gl.read_pixels(
            0,
            0,
            width as i32,
            height as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut rgba)),
        );
    }
    let error = unsafe { gl.get_error() };
    if error != glow::NO_ERROR {
        return Err(format!("GL error after readback: 0x{error:x}").into());
    }
    write_bmp(output, width, height, &rgba)?;
    drop(renderer);
    Ok(())
}

fn write_bmp(path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), Box<dyn Error>> {
    let file_size = 54_usize + rgba.len();
    let mut bmp = Vec::with_capacity(file_size);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(file_size as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54_u32.to_le_bytes());
    bmp.extend_from_slice(&40_u32.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    // GL readback and a positive-height BMP both start at the bottom row.
    bmp.extend_from_slice(&(height as i32).to_le_bytes());
    bmp.extend_from_slice(&1_u16.to_le_bytes());
    bmp.extend_from_slice(&32_u16.to_le_bytes());
    bmp.extend_from_slice(&[0; 24]);
    for pixel in rgba.as_chunks::<4>().0 {
        bmp.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    fs::write(path, bmp)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nivora_platform::{Color, DrawCommand, FontRole, Frame, ImageOptions, Rect, TextAlign};

    #[cfg(feature = "ab-glyph")]
    #[test]
    #[ignore = "requires an EGL/GLES2 implementation"]
    fn egl_ab_glyph_uses_explicit_font_and_reuses_the_atlas() -> Result<(), Box<dyn Error>> {
        with_egl_context(128, 64, |gl| {
            let target = unsafe { Gles2Target::new(gl) };
            let font = include_bytes!("../../../assets/fonts/promptfont-subset.ttf").to_vec();
            let mut renderer = Gles2Renderer::with_ab_glyph_font(&target, font)?;
            assert!(Gles2Renderer::with_ab_glyph_font(&target, vec![0; 8]).is_err());
            let frame = Frame {
                size: Size {
                    width: 128.0,
                    height: 64.0,
                },
                commands: vec![DrawCommand::Text {
                    bounds: Rect {
                        x: 8.0,
                        y: 8.0,
                        width: 112.0,
                        height: 48.0,
                    },
                    text: "\u{21e3}\u{21e2}".into(),
                    font_size: 28.0,
                    color: Color::WHITE,
                    align: TextAlign::Center,
                    font: FontRole::PromptIcon,
                }],
            };
            renderer.render(&frame)?;
            assert_eq!(renderer.glyph_atlas_pages(), 1);
            for _ in 0..3 {
                renderer.render(&frame)?;
            }
            assert_eq!(renderer.glyph_atlas_pages(), 1);
            let mut pixels = vec![0; 128 * 64 * 4];
            unsafe {
                gl.read_pixels(
                    0,
                    0,
                    128,
                    64,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixels)),
                );
            }
            assert!(pixels.chunks_exact(4).filter(|p| p[0] > 128).count() > 50);
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires NIVORA_EGL_LIBRARY and an EGL/GLES2 implementation"]
    fn egl_drop_releases_resources_on_error_and_unwind() -> Result<(), Box<dyn Error>> {
        with_egl_context(64, 64, |gl| {
            use std::{cell::Cell, num::NonZeroU32};
            let texture = Cell::new(None);
            let target = unsafe { Gles2Target::new(gl) };
            let failing = || -> Result<(), Box<dyn Error>> {
                let mut renderer = Gles2Renderer::new(&target)?;
                renderer.upload_image("tile", RgbaImage::new(1, 1, &[255; 4])?)?;
                texture.set(NonZeroU32::new(unsafe {
                    gl.get_parameter_i32(glow::TEXTURE_BINDING_2D)
                } as u32));
                renderer.render(&Frame {
                    size: Size {
                        width: f32::NAN,
                        height: 64.0,
                    },
                    commands: vec![],
                })?;
                Ok(())
            };
            assert!(failing().is_err());
            assert!(!unsafe { gl.is_texture(glow::NativeTexture(texture.get().unwrap())) });
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut renderer = Gles2Renderer::new(&target).unwrap();
                renderer
                    .upload_image("tile", RgbaImage::new(1, 1, &[255; 4]).unwrap())
                    .unwrap();
                texture.set(NonZeroU32::new(unsafe {
                    gl.get_parameter_i32(glow::TEXTURE_BINDING_2D)
                } as u32));
                panic!("exercise renderer cleanup during unwinding");
            }));
            assert!(result.is_err());
            assert!(!unsafe { gl.is_texture(glow::NativeTexture(texture.get().unwrap())) });
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires NIVORA_EGL_LIBRARY and an EGL/GLES2 implementation"]
    fn egl_atlas_returns_to_budget_after_a_large_frame() -> Result<(), Box<dyn Error>> {
        with_egl_context(512, 128, |gl| {
            let target = unsafe { Gles2Target::new(gl) };
            let mut renderer = Gles2Renderer::new_with_options(
                &target,
                nivora_render_gles2::Gles2Options {
                    glyph_page_size: 64,
                    cached_glyph_pages: 1,
                },
            )?;
            let frame = |text: &str| Frame {
                size: Size {
                    width: 512.0,
                    height: 128.0,
                },
                commands: vec![DrawCommand::Text {
                    bounds: Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 512.0,
                        height: 128.0,
                    },
                    text: text.into(),
                    font_size: 26.0,
                    color: Color::WHITE,
                    align: TextAlign::Start,
                    font: FontRole::Body,
                }],
            };
            renderer.render(&frame(
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
            ))?;
            assert!(renderer.glyph_atlas_pages() > 1);
            for text in ["Z", "A", "9", "Z"] {
                renderer.render(&frame(text))?;
                assert_eq!(renderer.glyph_atlas_pages(), 1);
                let mut pixels = vec![0; 512 * 128 * 4];
                unsafe {
                    gl.read_pixels(
                        0,
                        0,
                        512,
                        128,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut pixels)),
                    )
                };
                assert!(pixels.chunks_exact(4).any(|pixel| pixel[0] > 128));
            }
            drop(renderer);
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires NIVORA_EGL_LIBRARY and an EGL/GLES2 implementation"]
    fn egl_recycles_glyph_pages_and_replaces_image_assets() -> Result<(), Box<dyn Error>> {
        with_egl_context(128, 64, |gl| {
            let target = unsafe { Gles2Target::new(gl) };
            let mut renderer = Gles2Renderer::new_with_options(
                &target,
                nivora_render_gles2::Gles2Options {
                    glyph_page_size: 64,
                    cached_glyph_pages: 1,
                },
            )?;
            let mut first = None;
            for (index, text) in ["ABCDEFGH", "ijklmnop", "QRSTUVWX", "01234567", "ABCDEFGH"]
                .iter()
                .enumerate()
            {
                let color = if index % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                };
                ImageBackend::upload_image(
                    &mut renderer,
                    (),
                    "tile",
                    RgbaImage::new(1, 1, &color)?,
                )?;
                let frame = Frame {
                    size: Size {
                        width: 128.0,
                        height: 64.0,
                    },
                    commands: vec![
                        DrawCommand::FillRect {
                            rect: Rect {
                                x: 0.0,
                                y: 0.0,
                                width: 128.0,
                                height: 64.0,
                            },
                            color: Color::WHITE,
                        },
                        DrawCommand::Text {
                            bounds: Rect {
                                x: 0.0,
                                y: 0.0,
                                width: 128.0,
                                height: 40.0,
                            },
                            text: (*text).into(),
                            font_size: 22.0,
                            color: Color::rgb(0, 0, 0),
                            align: TextAlign::Start,
                            font: FontRole::Body,
                        },
                        DrawCommand::Image {
                            rect: Rect {
                                x: 0.0,
                                y: 48.0,
                                width: 16.0,
                                height: 16.0,
                            },
                            asset: "tile".into(),
                            options: ImageOptions::default(),
                        },
                    ],
                };
                RenderBackend::render(&mut renderer, (), &frame)?;
                let mut pixels = vec![0; 128 * 64 * 4];
                unsafe {
                    gl.read_pixels(
                        0,
                        0,
                        128,
                        64,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut pixels)),
                    );
                }
                assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
                assert_eq!(&pixels[(8 * 128 + 8) * 4..][..4], &color);
                let ink = pixels[24 * 128 * 4..]
                    .chunks_exact(4)
                    .filter(|p| p[0] < 180)
                    .count();
                assert!(ink > 30, "glyphs must survive atlas recycling");
                if index == 0 {
                    first = Some(pixels);
                } else if index == 4 {
                    assert_eq!(first.as_ref().unwrap(), &pixels);
                }
            }
            for opacity in [0, 128, 255] {
                let frame = Frame {
                    size: Size {
                        width: 128.0,
                        height: 64.0,
                    },
                    commands: vec![DrawCommand::Image {
                        rect: Rect {
                            x: 0.0,
                            y: 0.0,
                            width: 128.0,
                            height: 64.0,
                        },
                        asset: "tile".into(),
                        options: ImageOptions {
                            opacity,
                            ..Default::default()
                        },
                    }],
                };
                RenderBackend::render(&mut renderer, (), &frame)?;
                let mut pixel = [0; 4];
                unsafe {
                    gl.read_pixels(
                        64,
                        32,
                        1,
                        1,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut pixel)),
                    );
                }
                assert!((i16::from(pixel[0]) - i16::from(opacity)).abs() <= 1);
                assert_eq!(&pixel[1..4], &[0, 0, 255]);
            }
            assert!(ImageBackend::remove_image(&mut renderer, (), "tile"));
            assert!(!ImageBackend::remove_image(&mut renderer, (), "tile"));
            drop(renderer);
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires NIVORA_EGL_LIBRARY and an EGL/GLES2 implementation"]
    fn egl_readback_checks_order_alpha_clip_shapes_and_text() -> Result<(), Box<dyn Error>> {
        with_egl_context(64, 64, |gl| {
            let target = unsafe { Gles2Target::new(gl) };
            let mut renderer = Gles2Renderer::new(&target)?;
            let red = [255, 0, 0, 255].repeat(4);
            ImageBackend::upload_image(&mut renderer, (), "red", RgbaImage::new(2, 2, &red)?)?;
            let full = Rect {
                x: 0.0,
                y: 0.0,
                width: 64.0,
                height: 64.0,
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
                            width: 32.0,
                            ..full
                        },
                    },
                    DrawCommand::Image {
                        rect: full,
                        asset: "red".into(),
                        options: ImageOptions::default(),
                    },
                    DrawCommand::PopClip,
                    DrawCommand::FillRect {
                        rect: Rect {
                            x: 16.0,
                            y: 0.0,
                            width: 16.0,
                            height: 64.0,
                        },
                        color: Color {
                            r: 0,
                            g: 255,
                            b: 0,
                            a: 128,
                        },
                    },
                    DrawCommand::FillRoundedRect {
                        rect: Rect {
                            x: 40.0,
                            y: 36.0,
                            width: 20.0,
                            height: 20.0,
                        },
                        color: Color::rgb(0, 0, 255),
                        radius: 6.0,
                    },
                    DrawCommand::Text {
                        bounds: Rect {
                            x: 36.0,
                            y: 4.0,
                            width: 26.0,
                            height: 30.0,
                        },
                        text: "A".into(),
                        font_size: 22.0,
                        color: Color::rgb(0, 0, 0),
                        align: TextAlign::Start,
                        font: FontRole::Body,
                    },
                ],
            };
            // A host may leave color writes disabled after its own pass.
            unsafe {
                gl.color_mask(false, false, false, false);
            }
            RenderBackend::render(&mut renderer, (), &frame)?;
            let mut rgba = vec![0; 64 * 64 * 4];
            unsafe {
                gl.read_pixels(
                    0,
                    0,
                    64,
                    64,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut rgba)),
                )
            };
            let error = unsafe { gl.get_error() };
            drop(renderer);
            assert_eq!(error, glow::NO_ERROR);
            let pixel = |x: usize, y: usize| -> &[u8] { &rgba[((63 - y) * 64 + x) * 4..][..4] };
            assert_eq!(pixel(8, 20), &[255, 0, 0, 255]);
            assert_eq!(pixel(34, 40), &[255, 255, 255, 255]);
            let blended = pixel(20, 20);
            assert!(
                (blended[0] as i16 - 127).abs() <= 1
                    && (blended[1] as i16 - 128).abs() <= 1
                    && blended[2] == 0
            );
            assert_eq!(pixel(50, 46), &[0, 0, 255, 255]);
            assert_eq!(pixel(40, 36), &[255, 255, 255, 255]);
            let ink = (4..34)
                .flat_map(|y| (36..62).map(move |x| (x, y)))
                .filter(|&(x, y)| pixel(x, y)[0] < 180)
                .count();
            assert!(ink > 20, "text glyph was not drawn");
            Ok(())
        })
    }
    #[cfg(feature = "ab-glyph")]
    #[test]
    #[ignore = "requires an EGL/GLES2 implementation"]
    fn egl_round_controls_and_modal_surfaces_preserve_coverage_and_alpha()
    -> Result<(), Box<dyn Error>> {
        use nivora_ui::{Dialog, Dropdown, Navigator, Ui};
        with_egl_context(960, 544, |gl| {
            let target = unsafe { Gles2Target::new(gl) };
            let font = include_bytes!("../../../assets/fonts/promptfont-subset.ttf").to_vec();
            let mut renderer = Gles2Renderer::with_ab_glyph_font(&target, font)?;
            let view = Size {
                width: 960.0,
                height: 544.0,
            };
            let background = Color::rgb(30, 40, 50);
            let rect = |x, y, width, height| Rect {
                x,
                y,
                width,
                height,
            };
            let pixel = |x, y| {
                let mut rgba = [0; 4];
                unsafe {
                    gl.read_pixels(
                        x,
                        543 - y,
                        1,
                        1,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut rgba)),
                    );
                }
                rgba
            };
            let close = |actual: [u8; 4], expected: [u8; 4]| {
                assert!(
                    actual
                        .iter()
                        .zip(expected)
                        .all(|(&a, b)| a.abs_diff(b) <= 2),
                    "pixel {actual:?}, expected {expected:?}"
                );
            };
            let commands = vec![
                DrawCommand::FillRect {
                    rect: rect(0.0, 0.0, 960.0, 544.0),
                    color: background,
                },
                DrawCommand::FillRoundedRect {
                    rect: rect(824.0, 300.0, 48.0, 24.0),
                    color: Color::rgb(64, 128, 224),
                    radius: 12.0,
                },
                DrawCommand::FillRoundedRect {
                    rect: rect(851.0, 303.0, 18.0, 18.0),
                    color: Color::WHITE,
                    radius: 9.0,
                },
                DrawCommand::FillRoundedRect {
                    rect: rect(885.0, 108.0, 6.0, 72.0),
                    color: Color {
                        a: 148,
                        ..Color::WHITE
                    },
                    radius: 3.0,
                },
                DrawCommand::StrokeRoundedRect {
                    rect: rect(830.0, 350.0, 28.0, 28.0),
                    color: Color::WHITE,
                    radius: 14.0,
                    width: 1.5,
                },
                DrawCommand::FillRoundedRect {
                    rect: rect(50.0, 100.0, 700.0, 200.0),
                    color: Color {
                        a: 128,
                        ..Color::rgb(230, 100, 70)
                    },
                    radius: 16.0,
                },
            ];
            renderer.render(&Frame {
                size: view,
                commands,
            })?;
            close(pixel(831, 312), [64, 128, 224, 255]);
            close(pixel(860, 312), [255; 4]);
            close(pixel(824, 300), [30, 40, 50, 255]);
            for y in [110, 125, 145, 175] {
                close(pixel(888, y), [161, 165, 169, 255]);
            }
            assert!(
                pixel(830, 364)[0] >= 230,
                "rounded outline must remain visible"
            );
            close(pixel(844, 364), [30, 40, 50, 255]);
            // A single alpha blend throughout the fan, including shared triangle edges.
            for y in [125, 150, 175, 200, 225, 250, 275] {
                for x in [75, 150, 300, 400, 500, 650, 725] {
                    close(pixel(x, y), [130, 70, 60, 255]);
                }
            }
            for theme in [Theme::dark(), Theme::light()] {
                let red = Color::rgb(200, 40, 60);
                let mut nav = Navigator::new(Ui::new(red)?);
                nav.set_animations_enabled(false);
                for dropdown in [true, false] {
                    if dropdown {
                        nav.push_dropdown(
                            theme,
                            Dropdown::new().option("First", 0_u8).option("Second", 1),
                        )?;
                    } else {
                        nav.push_dialog(
                            theme,
                            Dialog::new("Quit?").button("Cancel", 0).button("Exit", 1),
                        )?;
                    }
                    nav.layout(view, &renderer)?;
                    let frame = nav.frame();
                    let panel = frame
                        .commands
                        .iter()
                        .find_map(|command| match command {
                            DrawCommand::FillRoundedRect { rect, color, .. }
                                if *color == theme.colors.surface && rect.width > 300.0 =>
                            {
                                Some(*rect)
                            }
                            _ => None,
                        })
                        .expect("opaque modal surface");
                    renderer.render(&frame)?;
                    close(
                        pixel((panel.x + 6.0) as i32, (panel.y + 24.0) as i32),
                        [
                            theme.colors.surface.r,
                            theme.colors.surface.g,
                            theme.colors.surface.b,
                            255,
                        ],
                    );
                    let scrim = if dropdown {
                        0.0
                    } else {
                        f32::from(theme.colors.backdrop.a) / 255.0
                    };
                    close(
                        pixel(10, 10),
                        [
                            (200.0 * (1.0 - scrim)).round() as u8,
                            (40.0 * (1.0 - scrim)).round() as u8,
                            (60.0 * (1.0 - scrim)).round() as u8,
                            255,
                        ],
                    );
                    nav.pop();
                }
            }
            assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
            Ok(())
        })
    }
}
