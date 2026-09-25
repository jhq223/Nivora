use nivora_platform::{Color, DrawCommand, InputEvent, Key, Rect, Size, TextMeasurer};
use nivora_ui::{Dropdown, NavigationEvent, Navigator, Theme, Ui, UiError};
use std::time::Duration;

struct Text;

impl TextMeasurer for Text {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        _max_width: Option<f32>,
    ) -> Size {
        let font_size = style.font_size;
        Size {
            width: text.chars().count() as f32 * font_size * 0.5,
            height: font_size * 1.25,
        }
    }
}

#[test]
fn selected_option_receives_focus_and_scrolls_into_view() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut dropdown = Dropdown::new();
    for index in 0_u8..12 {
        dropdown = dropdown.option(format!("Item {index}"), index);
    }
    let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(0, 0, 0))?);
    navigator.push_dropdown(
        theme,
        dropdown.selected(10).anchored_at(
            Rect {
                x: 220.0,
                y: 120.0,
                width: 300.0,
                height: 60.0,
            },
            Size {
                width: 640.0,
                height: 360.0,
            },
        ),
    )?;
    navigator.layout(
        Size {
            width: 640.0,
            height: 360.0,
        },
        &Text,
    )?;
    navigator.advance(Duration::from_millis(200));
    let focused = navigator
        .active()
        .focused()
        .expect("selected choice is focused");
    let selected_rect = navigator.active().rect(focused).unwrap();
    let frame = navigator.frame();
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Text { bounds, text, font_size: 20.0, .. }
            if text == "Item 10" && bounds.x == selected_rect.x + 16.0
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FillRoundedRect { rect, color, .. }
            if *color == theme.colors.surface && rect.width <= 352.0 && rect.x >= 12.0
    )));
    assert!(!frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Text { text, .. } if text == "Back"
    )));
    let clip = frame
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::PushClip { rect } => Some(*rect),
            _ => None,
        })
        .expect("choices are clipped");
    assert!(clip.y >= 0.0 && clip.y + clip.height <= 360.0, "{clip:?}");
    assert!(
        selected_rect.y >= clip.y,
        "{selected_rect:?} outside {clip:?}"
    );
    assert!(
        selected_rect.y + selected_rect.height <= clip.y + clip.height,
        "{selected_rect:?} outside {clip:?}"
    );
    assert_eq!(
        navigator.handle(InputEvent::KeyDown(Key::Accept)),
        Some(NavigationEvent::Action(10))
    );
    assert_eq!(navigator.depth(), 1);
    Ok(())
}

#[test]
fn dropdown_validation_and_back_behavior() -> Result<(), UiError> {
    let theme = Theme::light();
    assert!(matches!(
        Dropdown::new()
            .option("Only", 1_u8)
            .selected(2)
            .build(theme),
        Err(UiError::SelectionIndexOutOfBounds {
            selected: 2,
            len: 1
        })
    ));
    assert!(matches!(
        Dropdown::<u8>::new().cancelable(false).build(theme),
        Err(UiError::UncancelableSelectionWithoutOptions)
    ));
    let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(0, 0, 0))?);
    navigator.push_dropdown(theme, Dropdown::new().option("One", 1))?;
    assert_eq!(
        navigator.handle(InputEvent::KeyDown(Key::Back)),
        Some(NavigationEvent::PagePopped)
    );
    assert_eq!(navigator.depth(), 1);
    Ok(())
}
