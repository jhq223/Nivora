use std::time::Duration;

use nivora_platform::{DrawCommand, Size, TextMeasurer};
use nivora_ui::{SpinnerSize, Theme, UiError};

struct Text;

impl TextMeasurer for Text {
    fn measure_text(
        &self,
        _text: &str,
        _style: nivora_platform::TextStyle,
        _max_width: Option<f32>,
    ) -> Size {
        Size::default()
    }
}

#[test]
fn spinner_uses_theme_palette_and_one_second_cycle() -> Result<(), UiError> {
    for (theme, size, count) in [
        (Theme::light(), SpinnerSize::Normal, 8),
        (Theme::dark(), SpinnerSize::Large, 12),
    ] {
        let mut ui = theme.page::<()>()?;
        let root = ui.root();
        ui.insert(root, theme.spinner(size))?;
        ui.layout(
            Size {
                width: 200.0,
                height: 200.0,
            },
            &Text,
        )?;
        let lines = |ui: &nivora_ui::Ui<()>| {
            ui.frame()
                .commands
                .into_iter()
                .filter_map(|command| match command {
                    DrawCommand::StrokeLine { from, color, .. } => Some((from, color)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let initial = lines(&ui);
        assert_eq!(initial.len(), count);
        assert_eq!(initial[0].1, theme.colors.spinner_bar);
        assert!(ui.advance(Duration::from_millis(250)));
        assert_ne!(lines(&ui)[0].0, initial[0].0);
        ui.advance(Duration::from_millis(750));
        assert_eq!(lines(&ui)[0].0, initial[0].0);
    }
    Ok(())
}
