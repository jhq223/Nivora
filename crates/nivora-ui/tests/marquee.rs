use std::{cell::Cell, time::Duration};

use nivora_platform::{Color, DrawCommand, Size, TextMeasurer};
use nivora_ui::{
    LayoutDimension as Dimension, LayoutSize, LayoutStyle as Style, Ui, UiError, WidgetSpec,
};

struct Text(Cell<usize>);

impl TextMeasurer for Text {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        _max_width: Option<f32>,
    ) -> Size {
        let font_size = style.font_size;
        self.0.set(self.0.get() + 1);
        Size {
            width: text.chars().count() as f32 * font_size * 0.5,
            height: font_size,
        }
    }
}

#[test]
fn focused_long_label_waits_then_scrolls_without_relayout() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let root = ui.root();
    let style = Style {
        size: LayoutSize {
            width: Dimension::length(120.0),
            height: Dimension::length(40.0),
        },
        ..Style::default()
    };
    let first = ui.insert(
        root,
        WidgetSpec::button("A very long focused menu item", 1_u8)
            .layout(style.clone())
            .update_appearance(|appearance| appearance.text_flow = nivora_ui::TextFlow::SingleLine),
    )?;
    let second = ui.insert(root, WidgetSpec::button("Short", 2_u8).layout(style))?;
    let measurer = Text(Cell::new(0));
    let viewport = Size {
        width: 300.0,
        height: 80.0,
    };
    ui.layout(viewport, &measurer)?;
    let measured = measurer.0.get();
    ui.layout(viewport, &measurer)?;
    assert_eq!(measurer.0.get(), measured);
    let initial = ui.frame();
    assert!(initial.commands.iter().any(|command| matches!(
        command,
        DrawCommand::PushClip { rect } if rect.x == ui.rect(first).unwrap().x && rect.width == 120.0
    )));
    ui.advance(Duration::from_millis(1500));
    let paused = ui.frame();
    assert_eq!(
        paused
            .commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Text { .. }))
            .count(),
        2,
    );
    ui.advance(Duration::from_millis(500));
    let scrolling = ui.frame();
    let visible = scrolling
        .commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text { bounds, text, .. } if text.starts_with("A very") => Some(*bounds),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(visible.len(), 2);
    assert!(visible[0].x < ui.rect(first).unwrap().x);
    ui.focus(second)?;
    ui.layout(viewport, &measurer)?;
    assert_eq!(measurer.0.get(), measured);
    assert!(
        !ui.frame()
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::PushClip { .. }))
    );
    Ok(())
}

#[test]
fn single_line_uses_grapheme_safe_ellipsis_and_restores_full_text_on_focus() -> Result<(), UiError>
{
    use nivora_ui::TextFlow;

    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let root = ui.root();
    let label = ui.insert(
        root,
        WidgetSpec::button("A\u{0301}bcdef", 1_u8)
            .update_layout(|style| {
                style.size.width = Dimension::length(15.0);
                style.size.height = Dimension::length(20.0);
            })
            .update_appearance(|appearance| {
                appearance.font_size = 10.0;
                appearance.text_flow = TextFlow::SingleLine;
            }),
    )?;
    let other = ui.insert(root, WidgetSpec::button("Other", 2_u8))?;
    let measurer = Text(Cell::new(0));
    let viewport = Size {
        width: 100.0,
        height: 50.0,
    };
    ui.focus(other)?;
    ui.layout(viewport, &measurer)?;
    let text = ui
        .frame()
        .commands
        .into_iter()
        .find_map(|command| match command {
            DrawCommand::Text { text, .. } if text.starts_with('A') => Some(text),
            _ => None,
        });
    assert_eq!(text.as_deref(), Some("A\u{0301}…"));
    ui.focus(label)?;
    ui.layout(viewport, &measurer)?;
    let text = ui
        .frame()
        .commands
        .into_iter()
        .find_map(|command| match command {
            DrawCommand::Text { text, .. } if text.starts_with('A') => Some(text),
            _ => None,
        });
    assert_eq!(text.as_deref(), Some("A\u{0301}bcdef"));
    Ok(())
}

struct WrappingText;

impl TextMeasurer for WrappingText {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        max_width: Option<f32>,
    ) -> Size {
        let font_size = style.font_size;
        let full_width = text.chars().count() as f32 * font_size * 0.5;
        let lines = max_width
            .filter(|width| *width > 0.0)
            .map(|width| (full_width / width).ceil())
            .unwrap_or(1.0);
        Size {
            width: full_width,
            height: font_size * lines,
        }
    }
}

#[test]
fn automatic_flow_wraps_only_when_height_fits() -> Result<(), UiError> {
    let mut ui = Ui::<u8>::new(Color::rgb(0, 0, 0))?;
    let root = ui.root();
    for height in [10.0, 40.0] {
        ui.insert(
            root,
            WidgetSpec::label("abcdefghi")
                .update_layout(|style| {
                    style.size.width = Dimension::length(30.0);
                    style.size.height = Dimension::length(height);
                })
                .update_appearance(|appearance| appearance.font_size = 10.0),
        )?;
    }
    ui.layout(
        Size {
            width: 100.0,
            height: 50.0,
        },
        &WrappingText,
    )?;
    let texts: Vec<_> = ui
        .frame()
        .commands
        .into_iter()
        .filter_map(|command| match command {
            DrawCommand::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["abcde…", "abcdefghi"]);
    Ok(())
}
