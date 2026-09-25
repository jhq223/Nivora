use nivora_platform::{DrawCommand, InputEvent, Key, Size, TextMeasurer, TextStyle};
use nivora_ui::{
    Dropdown, LayoutDimension as Dim, Navigator, ScreenFrame, SpinnerSize, Theme, UiError,
};
use std::time::Duration;
struct Text;
impl TextMeasurer for Text {
    fn measure_text(&self, text: &str, style: TextStyle, _: Option<f32>) -> Size {
        Size {
            width: text.chars().count() as f32 * style.font_size * 0.5,
            height: style.font_size * 1.25,
        }
    }
}
const VIEW: Size = Size {
    width: 960.0,
    height: 544.0,
};

#[test]
fn list_item_keeps_icon_text_separator_and_action_in_one_virtualizable_leaf() -> Result<(), UiError>
{
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let item = ui.insert(
        ui.root(),
        theme
            .list_item("A game", Some("cover".into()), 7_u8)
            .update_layout(|s| {
                s.size.width = Dim::length(400.0);
                s.size.height = Dim::length(60.0);
            }),
    )?;
    ui.layout(VIEW, &Text)?;
    ui.focus(item)?;
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(7));
    let frame = ui.frame();
    let image = frame
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Image { asset, rect, .. } if asset == "cover" => Some(*rect),
            _ => None,
        })
        .unwrap();
    let text = frame
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text { text, bounds, .. } if text == "A game" => Some(*bounds),
            _ => None,
        })
        .unwrap();
    assert!(text.x >= image.x + image.width);
    assert!(text.x + text.width <= 400.0);
    assert!(frame.commands.iter().any(|command| matches!(command, DrawCommand::StrokeLine { from, to, .. } if from.y == to.y && from.y > 58.0 && from.x > 0.0 && to.x < 400.0)));
    let style = nivora_ui::LayoutStyle {
        size: nivora_ui::LayoutSize {
            width: Dim::length(400.0),
            height: Dim::length(90.0),
        },
        ..Default::default()
    };
    ui.set_style(item, style)?;
    ui.layout(VIEW, &Text)?;
    let enlarged = ui.frame();
    let icon = enlarged
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Image { asset, rect, .. } if asset == "cover" => Some(*rect),
            _ => None,
        })
        .unwrap();
    let title = enlarged
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text { text, bounds, .. } if text == "A game" => Some(*bounds),
            _ => None,
        })
        .unwrap();
    assert_eq!(icon.width, 74.0);
    assert!(title.x >= icon.x + icon.width + 16.0);
    ui.set_text(item, "Renamed")?;
    ui.layout(VIEW, &Text)?;
    assert!(
        ui.frame()
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::Text { text, .. } if text == "Renamed"))
    );
    Ok(())
}

#[test]
fn header_slots_and_inset_separators_respect_the_viewport() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut frame = ScreenFrame::<()>::new(theme, "ONSR")?;
    frame.set_separator_inset(48.0)?;
    let trailing = frame.title_trailing();
    let status = frame.header_status();
    let count = frame
        .ui_mut()
        .insert(trailing, theme.label("12 games", 17.0))?;
    let version = frame.ui_mut().insert(status, theme.label("v0.3.0", 18.0))?;
    frame.ui_mut().layout(VIEW, &Text)?;
    let count = frame.ui().rect(count).unwrap();
    let version = frame.ui().rect(version).unwrap();
    assert!(count.x > 120.0 && count.y < 88.0);
    assert!(version.x > 700.0 && version.x + version.width <= 895.0);
    let separators = frame.ui().frame().commands.into_iter().filter(|command| matches!(command, DrawCommand::FillRect { rect, .. } if rect.height == 1.0 && rect.x == 48.0 && rect.width == 864.0)).count();
    assert_eq!(separators, 2);
    assert!(frame.set_separator_inset(f32::NAN).is_err());
    Ok(())
}

#[test]
fn motion_off_settles_controls_and_modal_transitions_but_keeps_spinners() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let a = ui.insert(ui.root(), theme.button("First", 1_u8))?;
    let b = ui.insert(ui.root(), theme.button("Second", 2_u8))?;
    ui.layout(VIEW, &Text)?;
    ui.focus(a)?;
    ui.set_animations_enabled(false);
    ui.focus(b)?;
    ui.handle(InputEvent::KeyDown(Key::Accept));
    let before = ui.frame();
    assert!(!ui.advance(Duration::from_millis(50)));
    assert_eq!(before, ui.frame());
    let mut nav = Navigator::new(ui);
    nav.set_animations_enabled(false);
    nav.push_dropdown(theme, Dropdown::new().option("Option", 3))?;
    nav.layout(VIEW, &Text)?;
    nav.handle(InputEvent::KeyDown(Key::Back));
    assert!(nav.accepts_input());
    assert_eq!(nav.depth(), 1);
    let root = nav.active().root();
    nav.active_mut()
        .insert(root, theme.spinner(SpinnerSize::Normal))?;
    nav.layout(VIEW, &Text)?;
    let before = nav.frame();
    assert!(nav.advance(Duration::from_millis(150)));
    assert_ne!(before, nav.frame());
    Ok(())
}
