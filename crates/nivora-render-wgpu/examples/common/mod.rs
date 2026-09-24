mod showcase;

use std::{error::Error, fs};

use nivora_render_wgpu::WgpuRenderer;

pub fn demo_renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> Result<WgpuRenderer, Box<dyn Error>> {
    match std::env::var("NIVORA_FONT") {
        Ok(path) => Ok(WgpuRenderer::with_body_font(
            device,
            queue,
            format,
            fs::read(path)?,
            std::env::var("NIVORA_FONT_FAMILY")?,
        )),
        Err(_) => Ok(WgpuRenderer::new(device, queue, format)),
    }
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
    component_detail, detail, home, home_with_state, settings, settings_with_focus, start,
    virtual_list_page, virtual_row, workflow, workflow_with_focus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoAction {
    Components,
    Start,
    Settings,
    About,
    ShowDialog,
    ShowThreeDialog,
    ShowCustomDialog,
    DialogOk,
    DialogCancel,
    Close,
    Toggle,
    Volume,
    PickTheme,
    SelectTheme(nivora_ui::ThemeVariant),
    PickLanguage,
    SelectLanguage(u8),
    OpenDetails,
    OpenVirtualList,
    SelectListItem(usize),
    ShowToast,
    ShowToastLeft,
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
        DemoAction, detail, home, settings, settings_with_focus, start, workflow,
        workflow_with_focus,
    };

    struct FixedText;

    impl TextMeasurer for FixedText {
        fn measure_text(&self, text: &str, _size: f32, _max_width: Option<f32>) -> Size {
            Size {
                width: text.len() as f32 * 8.0,
                height: 20.0,
            }
        }
    }

    #[test]
    fn tab_pages_keep_sidebar_content_and_footer_on_screen() -> Result<(), UiError> {
        let theme = Theme::dark();
        let pages = [
            (home(theme)?, "Controls"),
            (detail(theme, "Feedback", "Nivora")?, "Feedback"),
            (start(theme)?, "Journey"),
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
                let header_height = 88.0 * viewport.scale();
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
        assert_eq!(journey.focused_action(), Some(DemoAction::About));
        Ok(())
    }

    #[test]
    fn notification_buttons_and_toggle_labels_are_vertically_centered() -> Result<(), UiError> {
        let mut feedback = detail(Theme::light(), "Feedback", "Nivora")?;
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
                } if text == "Left notification" => Some((*bounds, *font_size)),
                _ => None,
            })
            .expect("left notification button label");
        let id = feedback
            .focusable_at(text.0.center())
            .expect("button at label");
        let button = feedback.rect(id).unwrap();
        assert!((text.0.y - button.y - (button.height - text.1 * 1.25) * 0.5).abs() < 1.0);

        let mut controls = home(Theme::light())?;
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
