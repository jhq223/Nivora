mod showcase;

use std::{error::Error, fs};

use nivora_render_wgpu::WgpuRenderer;

pub fn demo_renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> Result<WgpuRenderer, Box<dyn Error>> {
    let mut renderer = match std::env::var("NIVORA_FONT") {
        Ok(path) => Ok(WgpuRenderer::with_body_font(
            device,
            queue,
            format,
            fs::read(path)?,
            std::env::var("NIVORA_FONT_FAMILY")?,
        )),
        Err(_) => {
            #[cfg(windows)]
            if let Ok(font) = fs::read("C:/Windows/Fonts/msyh.ttc") {
                return finish_renderer(
                    WgpuRenderer::with_body_font(device, queue, format, font, "Microsoft YaHei"),
                    device,
                    queue,
                );
            }
            Ok::<_, Box<dyn Error>>(WgpuRenderer::new(device, queue, format))
        }
    }?;
    upload_artwork(&mut renderer, device, queue)?;
    Ok(renderer)
}

fn finish_renderer(
    mut renderer: WgpuRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<WgpuRenderer, Box<dyn Error>> {
    upload_artwork(&mut renderer, device, queue)?;
    Ok(renderer)
}

fn upload_artwork(
    renderer: &mut WgpuRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(), Box<dyn Error>> {
    use nivora_platform::{ImageBackend, RgbaImage};
    use nivora_render_wgpu::WgpuUpload;
    for (variant, asset) in ["meadow", "nightfall", "dunes"].into_iter().enumerate() {
        let (sky, far, near, sun): ([u8; 3], [u8; 3], [u8; 3], [u8; 3]) = match variant {
            0 => (
                [214, 233, 228],
                [113, 165, 145],
                [46, 107, 94],
                [255, 239, 186],
            ),
            1 => ([42, 53, 83], [83, 102, 139], [41, 60, 91], [240, 220, 182]),
            _ => (
                [241, 224, 205],
                [211, 167, 136],
                [171, 119, 105],
                [255, 245, 225],
            ),
        };
        let mix = |from: [u8; 3], to: [u8; 3], amount: f32| -> [u8; 3] {
            std::array::from_fn(|i| {
                (f32::from(from[i])
                    + (f32::from(to[i]) - f32::from(from[i])) * amount.clamp(0.0, 1.0))
                .round() as u8
            })
        };
        let mut pixels = Vec::with_capacity(768 * 320 * 4);
        for y in 0..320 {
            for x in 0..768 {
                let xf = x as f32 * 0.5;
                let yf = y as f32 * 0.5;
                let mut color = sky;
                color = mix(color, sun, (22.25 - (xf - 280.0).hypot(yf - 43.0)) * 2.0);
                color = mix(
                    color,
                    far,
                    (yf - 98.0 - (xf / 61.0 + variant as f32).sin() * 26.0 + 0.25) * 2.0,
                );
                color = mix(
                    color,
                    near,
                    (yf - 130.0 - (xf / 87.0 + 2.1).sin() * 20.0 + 0.25) * 2.0,
                );
                pixels.extend_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
        ImageBackend::upload_image(
            renderer,
            WgpuUpload { device, queue },
            asset,
            RgbaImage::new(768, 320, &pixels)?,
        )?;
    }
    Ok(())
}

pub fn tr(key: &str) -> String {
    let locale = rust_i18n::locale();
    rust_i18n::t!(key, locale = locale.as_ref()).into_owned()
}

pub fn initialize_locale() {
    let locale = std::env::var("NIVORA_LANG").unwrap_or_else(|_| "en-US".into());
    rust_i18n::set_locale(&locale);
}

pub use showcase::{
    component_detail, content_detail, gallery, home, home_with_state, settings,
    settings_with_focus, start, tab_transition_region, virtual_list_page, virtual_row, workflow,
    workflow_with_focus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoAction {
    Components,
    Gallery,
    Start,
    Settings,
    ShowDialog,
    ShowThreeDialog,
    ShowCustomDialog,
    DialogOk,
    DialogCancel,
    Close,
    Toggle,
    Volume,
    PickTheme,
    ToggleAnimatedFocus,
    SelectTheme(nivora_ui::ThemeVariant),
    PickLanguage,
    SelectLanguage(u8),
    OpenDetails,
    OpenContent(usize),
    OpenVirtualList,
    SelectListItem(usize),
    ShowToast,
    AgreementToggle,
    ShowTerms,
    AdvanceProgress,
    ResetProgress,
    BackPage,
}

#[cfg(test)]
mod tests {
    use nivora_platform::{DesignViewport, DrawCommand, InputEvent, Point, Size, TextMeasurer};
    use nivora_ui::{Theme, UiError};

    use super::{
        DemoAction, gallery, home, settings, settings_with_focus, start, workflow,
        workflow_with_focus,
    };

    struct FixedText;

    impl TextMeasurer for FixedText {
        fn measure_text(
            &self,
            text: &str,
            style: nivora_platform::TextStyle,
            _max_width: Option<f32>,
        ) -> Size {
            let size = style.font_size;
            Size {
                width: text.len() as f32 * 8.0,
                height: size * 1.25,
            }
        }
    }

    #[test]
    fn demo_text_keeps_full_line_boxes_and_notification_preview_has_one_entry()
    -> Result<(), UiError> {
        let theme = Theme::light();
        for mut page in [
            home(theme)?,
            gallery(theme, true)?,
            settings(theme, true, 0.5)?,
            start(theme)?,
        ] {
            page.layout(
                Size {
                    width: 1280.0,
                    height: 720.0,
                },
                &FixedText,
            )?;
            for command in page.frame().commands {
                if let DrawCommand::Text {
                    text,
                    bounds,
                    font_size,
                    ..
                } = command
                {
                    assert!(
                        bounds.height + 0.05 >= font_size * 1.25,
                        "clipped line box for {text:?}: {bounds:?}"
                    );
                }
            }
        }
        let mut page = gallery(theme, true)?;
        page.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        assert_eq!(
            page.frame()
                .commands
                .iter()
                .filter(|c| matches!(c,
            DrawCommand::Text { text, .. } if text == "Send preview"))
                .count(),
            1
        );
        Ok(())
    }

    #[test]
    fn tab_pages_keep_sidebar_content_and_footer_on_screen() -> Result<(), UiError> {
        let theme = Theme::dark();
        let pages = [
            (home(theme)?, "Library"),
            (gallery(theme, true)?, "Components"),
            (start(theme)?, "Tasks"),
            (settings(theme, true, 0.5)?, "Settings"),
        ];
        for (mut page, selected_tab) in pages {
            for size in [
                Size {
                    width: 960.0,
                    height: 544.0,
                },
                Size {
                    width: 640.0,
                    height: 360.0,
                },
            ] {
                let viewport = DesignViewport::switch_size(size);
                page.layout(viewport.logical_size(), &FixedText)?;
                let frame = viewport.frame(page.frame());
                let clip = frame.commands.iter().find_map(|command| match command {
                    DrawCommand::PushClip { rect } => Some(rect),
                    _ => None,
                });
                let footer = frame.commands.iter().find_map(|command| match command {
                    DrawCommand::Text { bounds, text, .. } if text == "Back" => Some(bounds),
                    _ => None,
                });
                let accept_hint = frame.commands.iter().find_map(|command| match command {
                    DrawCommand::Text { bounds, text, .. } if text == "OK" => Some(bounds),
                    _ => None,
                });
                let header_height = 0.0;
                let footer_height = 73.0 * viewport.scale();
                assert!(clip.is_some_and(|rect| {
                    rect.x >= 0.0
                        && rect.x + rect.width <= size.width
                        && rect.y >= header_height
                        && rect.y + rect.height <= size.height - footer_height + 1.0
                }));
                assert!(footer.is_some_and(|rect| {
                    rect.x < size.width * 0.25
                        && rect.x + rect.width <= size.width
                        && rect.y >= size.height - footer_height - 1.0
                        && rect.y + rect.height <= size.height + 1.0
                }));
                assert!(accept_hint.is_some_and(|rect| rect.x > size.width * 0.7));
                assert!(frame.commands.iter().any(|command| matches!(
                    command,
                    DrawCommand::Text { bounds, text, .. }
                        if text == selected_tab
                            && bounds.x < 220.0
                            && bounds.y >= header_height
                            && bounds.y + bounds.height <= size.height - footer_height + 1.0
                )));
            }
        }
        Ok(())
    }

    #[test]
    fn settings_page_exposes_the_theme_dropdown_selection() -> Result<(), UiError> {
        let mut page = settings(Theme::dark(), false, 0.7)?;
        page.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        let frame = page.frame();
        let title = frame
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { bounds, text, .. } if text == "Theme" => Some(*bounds),
                _ => None,
            })
            .expect("theme selector is visible on Settings");
        assert!(frame.commands.iter().any(|command| matches!(command,
            DrawCommand::Text { text, .. } if text == "Dark"
        )));
        let point = Point {
            x: title.x + 20.0,
            y: title.y + title.height / 2.0,
        };
        page.handle(InputEvent::PointerDown(point));
        assert_eq!(
            page.handle(InputEvent::PointerUp(point)),
            Some(DemoAction::PickTheme)
        );
        Ok(())
    }

    #[test]
    fn sidebar_focus_exposes_each_page_action_on_direction_input() -> Result<(), UiError> {
        let mut page = home(Theme::light())?;
        page.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        assert_eq!(page.focused_action(), Some(DemoAction::Components));
        page.handle(InputEvent::KeyDown(nivora_platform::Key::Down));
        assert_eq!(page.focused_action(), Some(DemoAction::Start));

        let mut journey = start(Theme::light())?;
        journey.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        journey.handle(InputEvent::KeyDown(nivora_platform::Key::Down));
        assert_eq!(journey.focused_action(), Some(DemoAction::Gallery));
        Ok(())
    }

    #[test]
    fn notification_buttons_and_toggle_labels_are_vertically_centered() -> Result<(), UiError> {
        let mut feedback = gallery(Theme::light(), true)?;
        feedback.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        let frame = feedback.frame();
        let text = frame
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text {
                    bounds,
                    text,
                    font_size,
                    ..
                } if text == "Send preview" => Some((*bounds, *font_size)),
                _ => None,
            })
            .expect("left notification button label");
        let id = feedback
            .focusable_at(text.0.center())
            .expect("button at label");
        let button = feedback.rect(id).unwrap();
        assert!((text.0.y - button.y - (button.height - text.1 * 1.25) * 0.5).abs() < 1.0);

        let mut controls = settings(Theme::light(), true, 0.5)?;
        controls.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        let frame = controls.frame();
        let text = frame
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text {
                    bounds,
                    text,
                    font_size,
                    ..
                } if text == "Notifications" => Some((*bounds, *font_size)),
                _ => None,
            })
            .expect("notification toggle label");
        let id = controls
            .focusable_at(text.0.center())
            .expect("toggle at label");
        let toggle = controls.rect(id).unwrap();
        assert!((text.0.y - toggle.y - (toggle.height - text.1 * 1.25) * 0.5).abs() < 1.0);
        Ok(())
    }

    #[test]
    fn setup_page_requires_consent_and_exposes_progress() -> Result<(), UiError> {
        let mut page = workflow(Theme::light(), false, 0.0)?;
        page.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        let frame = page.frame();
        let continue_bounds = frame
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { bounds, text, .. } if text == "Start setup" => Some(*bounds),
                _ => None,
            })
            .expect("setup action is visible");
        let click = Point {
            x: continue_bounds.x + continue_bounds.width / 2.0,
            y: continue_bounds.y + continue_bounds.height / 2.0,
        };
        page.handle(InputEvent::PointerDown(click));
        assert_eq!(page.handle(InputEvent::PointerUp(click)), None);
        let checkbox_bounds = frame
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { bounds, text, .. } if text == "I agree to the sample terms" => {
                    Some(*bounds)
                }
                _ => None,
            })
            .expect("consent checkbox is visible");
        let click = Point {
            x: checkbox_bounds.x + 10.0,
            y: checkbox_bounds.y + checkbox_bounds.height / 2.0,
        };
        page.handle(InputEvent::PointerDown(click));
        assert_eq!(
            page.handle(InputEvent::PointerUp(click)),
            Some(DemoAction::AgreementToggle)
        );
        assert_eq!(page.focused().and_then(|id| page.checked(id)), Some(true));
        let mut ready = workflow(Theme::light(), true, 0.5)?;
        ready.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        assert!(
            ready
                .frame()
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Text { text, .. } if text == "50%"))
        );
        Ok(())
    }

    #[test]
    fn rebuilding_a_page_keeps_the_next_controller_action_ready() -> Result<(), UiError> {
        let mut setup =
            workflow_with_focus(Theme::light(), true, 0.0, Some(DemoAction::AgreementToggle))?;
        setup.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        assert_eq!(
            setup.handle(InputEvent::KeyDown(nivora_platform::Key::Accept)),
            Some(DemoAction::AdvanceProgress)
        );

        let mut settings =
            settings_with_focus(Theme::light(), true, 0.5, Some(DemoAction::PickLanguage))?;
        settings.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &FixedText,
        )?;
        assert_eq!(
            settings.handle(InputEvent::KeyDown(nivora_platform::Key::Accept)),
            Some(DemoAction::PickLanguage)
        );
        Ok(())
    }
}
