use nivora_platform::{Color, DrawCommand, InputEvent, Key, Point, Size, TextAlign, TextMeasurer};
use nivora_ui::{Dialog, NavigationEvent, Navigator, Theme, Ui, UiError};
use std::time::Duration;

struct Text;

#[test]
fn dialog_content_actions_stay_open_and_footer_actions_close() -> Result<(), UiError> {
    use std::{cell::RefCell, rc::Rc};
    let theme = Theme::light();
    let ids = Rc::new(RefCell::new(Vec::new()));
    let capture = ids.clone();
    let mut nav = Navigator::new(theme.page::<u8>()?);
    nav.push_dialog(
        theme,
        Dialog::new("Settings")
            .content(move |ui, parent| {
                capture
                    .borrow_mut()
                    .push(ui.insert(parent, theme.toggle("Toggle", false, 1))?);
                capture
                    .borrow_mut()
                    .push(ui.insert(parent, theme.slider("Slider", 0.5, 0.1, 2))?);
                capture
                    .borrow_mut()
                    .push(ui.insert(parent, theme.button("Preview", 3))?);
                Ok(())
            })
            .button("OK", 4),
    )?;
    nav.layout(
        Size {
            width: 800.0,
            height: 480.0,
        },
        &Text,
    )?;
    let footer = nav.active().focused().unwrap();
    let ids = ids.borrow();
    for (id, key, action) in [
        (ids[0], Key::Accept, 1),
        (ids[1], Key::Right, 2),
        (ids[2], Key::Accept, 3),
    ] {
        nav.active_mut().focus(id)?;
        assert_eq!(
            nav.handle(InputEvent::KeyDown(key)),
            Some(NavigationEvent::Action(action))
        );
        assert_eq!(nav.depth(), 2);
    }
    let point = nav.active().rect(ids[0]).unwrap().center();
    nav.handle(InputEvent::PointerDown(point));
    assert_eq!(
        nav.handle(InputEvent::PointerUp(point)),
        Some(NavigationEvent::Action(1))
    );
    assert_eq!(nav.depth(), 2);
    nav.active_mut().focus(footer)?;
    assert_eq!(
        nav.handle(InputEvent::KeyDown(Key::Accept)),
        Some(NavigationEvent::Action(4))
    );
    assert_eq!(nav.depth(), 1);
    Ok(())
}

#[test]
fn a_modal_scrollbar_captures_drag_without_dismissing_the_dialog() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut navigator = Navigator::<u8>::new(theme.page()?);
    navigator.push_dialog(
        theme,
        Dialog::new("A long paragraph. ".repeat(100)).button("OK", 1),
    )?;
    navigator.layout(
        Size {
            width: 800.0,
            height: 500.0,
        },
        &Text,
    )?;
    navigator.advance(Duration::from_secs(1));
    let thumb = navigator
        .frame()
        .commands
        .iter()
        .rev()
        .find_map(|command| match command {
            DrawCommand::FillRoundedRect { rect, .. } if rect.width == 6.0 => Some(*rect),
            _ => None,
        })
        .expect("long dialog has a scrollbar");
    let scroll = navigator
        .active()
        .pointer_target_at(thumb.center())
        .unwrap();
    assert_eq!(navigator.active().scroll_offset(scroll), Some(0.0));
    assert!(
        navigator
            .handle(InputEvent::PointerDown(thumb.center()))
            .is_none()
    );
    let point = Point {
        x: thumb.x + 30.0,
        y: thumb.y + 150.0,
    };
    assert!(navigator.handle(InputEvent::PointerMove(point)).is_none());
    assert!(navigator.active().scroll_offset(scroll).unwrap() > 0.0);
    assert!(navigator.handle(InputEvent::PointerUp(point)).is_none());
    assert_eq!(navigator.depth(), 2);
    Ok(())
}

impl TextMeasurer for Text {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        max_width: Option<f32>,
    ) -> Size {
        let font_size = style.font_size;
        let width = text.chars().count() as f32 * font_size * 0.5;
        let lines = max_width
            .filter(|width| *width > 0.0)
            .map_or(1.0, |max_width| (width / max_width).ceil().max(1.0));
        Size {
            width: width.min(max_width.unwrap_or(width)),
            height: lines * font_size * 1.25,
        }
    }
}

#[test]
fn dialog_is_modal_and_selection_dismisses_it() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut root = theme.page()?;
    root.insert(root.root(), theme.button("Behind", 1_u8))?;
    let mut navigator = Navigator::new(root);
    navigator.push_dialog(
        theme,
        Dialog::new("Choose an option")
            .title("Question")
            .button("No", 2_u8)
            .button("Yes", 3_u8),
    )?;
    navigator.layout(
        Size {
            width: 960.0,
            height: 544.0,
        },
        &Text,
    )?;
    assert_eq!(navigator.depth(), 2);
    assert!(navigator.advance(Duration::from_millis(200)));
    let frame = navigator.frame();
    assert!(frame.commands.iter().any(|command| {
        matches!(command, DrawCommand::FillRect { color, .. } if color.a == 178)
    }));
    assert_eq!(
        navigator.handle(InputEvent::PointerDown(Point { x: 4.0, y: 4.0 })),
        None
    );
    assert_eq!(
        navigator.handle(InputEvent::PointerUp(Point { x: 4.0, y: 4.0 })),
        None
    );
    assert_eq!(navigator.depth(), 2);
    assert_eq!(navigator.handle(InputEvent::KeyDown(Key::Right)), None);
    assert_eq!(
        navigator.handle(InputEvent::KeyDown(Key::Accept)),
        Some(NavigationEvent::Action(3))
    );
    assert_eq!(navigator.depth(), 1);
    Ok(())
}

#[test]
fn custom_dialog_can_focus_the_right_action() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = Dialog::new("Preview")
        .content(move |ui, parent| {
            ui.insert(parent, theme.progress::<u8>(0.68))?;
            Ok(())
        })
        .button("Cancel", 1_u8)
        .button("Continue", 2_u8)
        .default_button(1)
        .build(theme)?;
    ui.layout(
        Size {
            width: 1280.0,
            height: 720.0,
        },
        &Text,
    )?;
    assert!(
        ui.rect(ui.focused().unwrap())
            .is_some_and(|rect| rect.x >= 640.0)
    );
    assert!(ui.frame().commands.iter().any(|command| matches!(command, DrawCommand::FillRoundedRect { color, .. } if *color == theme.colors.accent)));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    Ok(())
}

#[test]
fn dialog_uses_rounded_panel_and_button_geometry() -> Result<(), UiError> {
    let theme = Theme::dark();
    for buttons in 1..=3 {
        let mut dialog = Dialog::new("Choose an action");
        for (label, action) in [("Cancel", 1_u8), ("Save", 2), ("More", 3)]
            .into_iter()
            .take(buttons)
        {
            dialog = dialog.button(label, action);
        }
        let mut ui = dialog.build(theme)?;
        ui.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &Text,
        )?;
        let frame = ui.frame();
        let panel = frame.commands.iter().find_map(|command| match command {
            DrawCommand::FillRoundedRect { rect, radius, .. } if *radius == 16.0 => Some(rect),
            _ => None,
        });
        assert!(panel.is_some_and(|rect| rect.x == 280.0 && rect.width == 720.0));
        let focus = ui.rect(ui.focused().unwrap()).unwrap();
        assert_eq!(focus.height, 68.0);
        let text_bounds = |label: &str| {
            frame.commands.iter().find_map(|command| match command {
                DrawCommand::Text {
                    bounds,
                    text,
                    align: TextAlign::Center,
                    ..
                } if text == label => Some(bounds),
                _ => None,
            })
        };
        assert!(text_bounds("Cancel").is_some());
        if buttons >= 2 {
            assert!(text_bounds("Cancel").unwrap().x < text_bounds("Save").unwrap().x);
        }
        if buttons == 3 {
            assert!(text_bounds("More").unwrap().y < text_bounds("Cancel").unwrap().y);
        }
    }
    Ok(())
}

#[test]
fn dialog_back_respects_cancelable_flag() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(0, 0, 0))?);
    navigator.push_dialog(
        theme,
        Dialog::new("Wait").button("Continue", 7).cancelable(false),
    )?;
    navigator.layout(
        Size {
            width: 640.0,
            height: 360.0,
        },
        &Text,
    )?;
    assert_eq!(navigator.handle(InputEvent::KeyDown(Key::Back)), None);
    assert_eq!(navigator.depth(), 2);
    assert_eq!(
        navigator.handle(InputEvent::KeyDown(Key::Accept)),
        Some(NavigationEvent::Action(7))
    );
    assert_eq!(navigator.depth(), 1);
    navigator.push_dialog(theme, Dialog::new("Cancel me"))?;
    assert_eq!(
        navigator.handle(InputEvent::KeyDown(Key::Back)),
        Some(NavigationEvent::PagePopped)
    );
    assert_eq!(navigator.depth(), 1);
    Ok(())
}

#[test]
fn dialog_validates_button_count_and_small_layout() -> Result<(), UiError> {
    let theme = Theme::light();
    let too_many = Dialog::new("Choices")
        .button("One", 1_u8)
        .button("Two", 2)
        .button("Three", 3)
        .button("Four", 4)
        .build(theme);
    assert!(matches!(too_many, Err(UiError::TooManyDialogButtons)));
    assert!(matches!(
        Dialog::<u8>::new("No exit").cancelable(false).build(theme),
        Err(UiError::UncancelableDialogWithoutButtons)
    ));

    let mut ui = Dialog::new("Message")
        .title("Title")
        .button("OK", 1_u8)
        .build(theme)?;
    ui.layout(
        Size {
            width: 320.0,
            height: 180.0,
        },
        &Text,
    )?;
    let focus = ui
        .rect(ui.focused().expect("dialog button is focusable"))
        .unwrap();
    assert!(focus.x >= 0.0 && focus.x + focus.width <= 320.0);
    assert!(
        focus.y >= 0.0 && focus.y + focus.height <= 180.0,
        "{focus:?}"
    );
    Ok(())
}

#[test]
fn long_dialog_message_scrolls_while_button_stays_visible() -> Result<(), UiError> {
    let message = "A longer message for the dialog. ".repeat(40);
    let mut ui = Dialog::new(message.clone())
        .title("Long message")
        .button("OK", 1_u8)
        .build(Theme::dark())?;
    ui.layout(
        Size {
            width: 640.0,
            height: 360.0,
        },
        &Text,
    )?;
    let focus = ui.rect(ui.focused().unwrap()).unwrap();
    assert!(
        focus.y >= 0.0 && focus.y + focus.height <= 360.0,
        "{focus:?}"
    );
    let before = ui.frame();
    let clip = before
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::PushClip { rect } => Some(*rect),
            _ => None,
        })
        .expect("message is scrollable");
    assert!(
        clip.height >= 30.0 && clip.y + clip.height <= 360.0,
        "{clip:?}"
    );
    let text_y = |commands: &[DrawCommand]| {
        commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { bounds, text, .. } if text == &message => Some(bounds.y),
                _ => None,
            })
            .unwrap()
    };
    ui.handle(InputEvent::Scroll {
        position: Point {
            x: clip.x + 2.0,
            y: clip.y + 2.0,
        },
        delta_y: 60.0,
    });
    assert!(text_y(&ui.frame().commands) < text_y(&before.commands));
    Ok(())
}
