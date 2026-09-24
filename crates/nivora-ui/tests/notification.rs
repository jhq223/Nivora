use std::{cell::Cell, time::Duration};

use nivora_platform::{Color, DrawCommand, Size, TextMeasurer};
use nivora_ui::{Navigator, NotificationSide, Theme, Ui, UiError};

struct Text(Cell<usize>);

impl TextMeasurer for Text {
    fn measure_text(&self, _text: &str, _font_size: f32, _max_width: Option<f32>) -> Size {
        self.0.set(self.0.get() + 1);
        Size {
            width: 120.0,
            height: 24.0,
        }
    }
}

#[test]
fn notifications_use_separate_rounded_edge_stacks() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut navigator = Navigator::new(Ui::<()>::new(theme.colors.background)?);
    let measurer = Text(Cell::new(0));
    let viewport = Size {
        width: 1280.0,
        height: 720.0,
    };
    navigator.notify(theme, "Right one");
    navigator.notify_on(theme, "Left one", NotificationSide::Left);
    navigator.notify(theme, "Right two");
    navigator.layout(viewport, &measurer)?;
    navigator.layout(viewport, &measurer)?;
    assert_eq!(measurer.0.get(), 3);
    navigator.advance(Duration::from_millis(300));
    let frame = navigator.frame();
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::BoxShadow { .. }))
    );
    let cards: Vec<_> = frame
        .commands
        .into_iter()
        .filter_map(|command| match command {
            DrawCommand::FillRoundedRect {
                rect, radius: 14.0, ..
            } => Some(rect),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0].x, 936.0);
    assert_eq!(cards[0].y, 20.0);
    assert_eq!(cards[1].x, 24.0);
    assert_eq!(cards[1].y, 20.0);
    assert_eq!(cards[2].y, 86.0);
    assert!(!navigator.advance(Duration::from_secs(5)));
    assert_eq!(navigator.frame().commands.len(), 1);
    Ok(())
}

#[test]
fn notifications_follow_an_application_palette() -> Result<(), UiError> {
    let mut palette = Theme::light().colors;
    palette.notification_surface = Color::rgb(18, 52, 86);
    palette.notification_text = Color::rgb(240, 230, 210);
    let theme = Theme::light().with_palette(palette);
    let mut navigator = Navigator::new(theme.page::<()>()?);
    navigator.notify(theme, "Palette preview");
    navigator.layout(
        Size {
            width: 640.0,
            height: 360.0,
        },
        &Text(Cell::new(0)),
    )?;
    navigator.advance(Duration::from_millis(240));
    let frame = navigator.frame();
    assert!(frame.commands.iter().any(|command| {
        matches!(command, DrawCommand::FillRoundedRect { color, radius, .. }
            if *radius == 14.0 && *color == palette.notification_surface)
    }));
    assert!(frame.commands.iter().any(|command| {
        matches!(command, DrawCommand::Text { text, color, .. }
            if text == "Palette preview" && *color == palette.notification_text)
    }));
    Ok(())
}
