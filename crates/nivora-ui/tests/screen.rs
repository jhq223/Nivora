use nivora_platform::{DrawCommand, InputEvent, Point, Size, TextMeasurer};
use nivora_ui::{Hint, ScreenFrame, Theme, UiError};

struct FixedText;

impl TextMeasurer for FixedText {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        _max_width: Option<f32>,
    ) -> Size {
        let _size = style.font_size;
        Size {
            width: text.len() as f32 * 8.0,
            height: 20.0,
        }
    }
}

#[test]
fn frame_keeps_content_between_chrome_at_different_viewports() -> Result<(), UiError> {
    let mut screen = ScreenFrame::<u8>::new(Theme::dark(), "Library")?;
    screen.set_subtitle("Browse")?;
    let content = screen.content();
    let hint = screen.add_hint(Hint::new("B", "Back").on_activate(1))?;
    screen.add_hint(Hint::new("A", "Select"))?;

    for (width, height) in [(960.0, 544.0), (320.0, 180.0)] {
        screen.ui_mut().layout(Size { width, height }, &FixedText)?;
        let body = screen.ui().rect(content).unwrap();
        let footer_hint = screen.ui().rect(hint).unwrap();
        assert_eq!(body.y, 88.0);
        assert_eq!(body.height, height - 161.0);
        assert!(footer_hint.y >= body.y + body.height);
        assert!(footer_hint.y + footer_hint.height <= height);
        assert!(footer_hint.x >= 0.0);
        assert!(footer_hint.x + footer_hint.width <= width);
    }
    Ok(())
}

#[test]
fn title_visibility_and_touchable_hint_use_the_regular_ui_tree() -> Result<(), UiError> {
    let mut screen = ScreenFrame::new(Theme::light(), "Old")?;
    screen.set_title("New")?;
    screen.set_subtitle("Details")?;
    let hint = screen.add_hint(Hint::new("B", "Back").on_activate(7_u8))?;
    let size = Size {
        width: 640.0,
        height: 360.0,
    };
    screen.ui_mut().layout(size, &FixedText)?;
    let frame = screen.ui().frame();
    let texts: Vec<_> = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"New"));
    assert!(texts.contains(&"Details"));
    assert!(!texts.contains(&"Old"));

    let rect = screen.ui().rect(hint).unwrap();
    let point = Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    };
    assert_eq!(screen.ui_mut().handle(InputEvent::PointerDown(point)), None);
    assert_eq!(
        screen.ui_mut().handle(InputEvent::PointerUp(point)),
        Some(7)
    );

    screen.clear_subtitle()?;
    screen.set_header_visible(false)?;
    screen.set_footer_visible(false)?;
    screen.ui_mut().layout(size, &FixedText)?;
    assert_eq!(
        screen.ui().rect(screen.content()).unwrap().height,
        size.height
    );
    let frame = screen.ui().frame();
    let texts: Vec<_> = frame
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!texts.contains(&"New"));
    assert!(!texts.contains(&"Details"));
    assert!(!texts.contains(&"B  Back"));
    Ok(())
}
