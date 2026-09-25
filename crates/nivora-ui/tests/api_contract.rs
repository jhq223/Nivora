use nivora_platform::{Color, InputEvent, Key, Size, TextMeasurer};
use nivora_ui::{Appearance, LayoutStyle, Navigator, Theme, Ui, UiError, WidgetKind, WidgetSpec};

struct Text;
impl TextMeasurer for Text {
    fn measure_text(&self, text: &str, _style: nivora_platform::TextStyle, _: Option<f32>) -> Size {
        Size {
            width: text.len() as f32 * 8.0,
            height: 24.0,
        }
    }
}

#[test]
fn foreign_ids_cannot_read_or_change_another_page() -> Result<(), UiError> {
    let mut a = Ui::<()>::new(Color::WHITE)?;
    let id = a.insert(a.root(), WidgetSpec::toggle("A", false, ()))?;
    let mut b = Ui::<()>::new(Color::WHITE)?;
    let own = b.insert(b.root(), WidgetSpec::toggle("B", false, ()))?;
    assert_ne!(id, own);
    assert_eq!(b.checked(id), None);
    assert_eq!(b.rect(id), None);
    assert!(b.appearance(id).is_none());
    for result in [
        b.set_checked(id, true),
        b.set_enabled(id, false),
        b.set_visible(id, false),
        b.set_style(id, LayoutStyle::default()),
        b.set_appearance(id, Appearance::default()),
        b.set_text(id, "wrong"),
        b.set_focusable(id, false),
        b.focus(id),
        b.replace_leaf(id, WidgetSpec::button("wrong", ())),
    ] {
        assert!(matches!(result, Err(UiError::UnknownWidget(_))));
    }
    assert!(matches!(
        b.insert(a.root(), WidgetSpec::label("wrong")),
        Err(UiError::UnknownWidget(_))
    ));
    assert_eq!(b.checked(own), Some(false));
    b.focus(own)?;
    assert_eq!(b.handle(InputEvent::KeyDown(Key::Accept)), Some(()));
    Ok(())
}

#[test]
fn wrong_widget_types_and_nonfinite_values_return_errors() -> Result<(), UiError> {
    let mut ui = Theme::light().page::<()>()?;
    let label = ui.insert(ui.root(), WidgetSpec::label("label"))?;
    for result in [
        ui.set_checked(label, true),
        ui.set_selected(label, true),
        ui.set_selector_detail(label, "detail"),
        ui.set_slider_value(label, 0.5),
        ui.set_progress_value(label, 0.5),
        ui.set_scroll_offset(label, 10.0),
    ] {
        assert!(matches!(result, Err(UiError::WrongWidgetKind { .. })));
    }
    assert!(matches!(
        ui.set_text(ui.root(), "text"),
        Err(UiError::WrongWidgetKind { .. })
    ));
    let slider = ui.insert(ui.root(), WidgetSpec::slider("slider", 0.5, 0.1, ()))?;
    assert!(matches!(
        ui.set_slider_value(slider, f32::NAN),
        Err(UiError::InvalidWidgetValue { .. })
    ));
    assert_eq!(ui.slider_value(slider), Some(0.5));
    for value in [f32::NAN, -1.0, 2.0] {
        assert!(matches!(
            ui.add(
                ui.root(),
                WidgetKind::Progress { value },
                LayoutStyle::default(),
                Appearance::default()
            ),
            Err(UiError::InvalidWidgetValue { .. })
        ));
    }
    let spec = WidgetSpec {
        kind: WidgetKind::Slider {
            label: "bad".into(),
            value: 0.5,
            step: -0.2,
            action: (),
        },
        layout: LayoutStyle::default(),
        appearance: Appearance::default(),
    };
    assert!(matches!(
        ui.replace_leaf(slider, spec),
        Err(UiError::InvalidWidgetValue { .. })
    ));
    assert_eq!(ui.slider_value(slider), Some(0.5));
    Ok(())
}

#[test]
fn building_layout_and_state_access_do_not_require_clone_actions() -> Result<(), UiError> {
    struct NonClone;
    let mut ui = Theme::light().page::<NonClone>()?;
    let toggle = ui.insert(ui.root(), WidgetSpec::toggle("Toggle", false, NonClone))?;
    ui.set_checked(toggle, true)?;
    assert_eq!(ui.checked(toggle), Some(true));
    let mut nav = Navigator::new(ui);
    nav.layout(
        Size {
            width: 300.0,
            height: 200.0,
        },
        &Text,
    )?;
    assert!(!nav.frame().commands.is_empty());
    Ok(())
}

#[test]
fn font_role_is_used_for_layout_and_ellipsis() -> Result<(), UiError> {
    use nivora_platform::{DrawCommand, FontRole, TextStyle};
    use nivora_ui::{LayoutDimension, TextFlow};
    struct Fonts;
    impl TextMeasurer for Fonts {
        fn measure_text(&self, text: &str, style: TextStyle, _: Option<f32>) -> Size {
            let advance = if style.font == FontRole::PromptIcon {
                20.0
            } else {
                10.0
            };
            Size {
                width: text.chars().count() as f32 * advance,
                height: 25.0,
            }
        }
    }
    let mut ui = Theme::light().page::<()>()?;
    let label = ui.insert(
        ui.root(),
        WidgetSpec::label("ABCDEF")
            .update_layout(|style| {
                style.size.width = LayoutDimension::length(60.0);
                style.size.height = LayoutDimension::length(30.0);
            })
            .update_appearance(|appearance| {
                appearance.font = FontRole::PromptIcon;
                appearance.text_flow = TextFlow::SingleLine;
            }),
    )?;
    let size = Size {
        width: 200.0,
        height: 100.0,
    };
    ui.layout(size, &Fonts)?;
    assert!(ui.frame().commands.iter().any(
        |c| matches!(c, DrawCommand::Text { text, font: FontRole::PromptIcon, .. } if text == "AB…")
    ));
    let hint = ui.insert(
        ui.root(),
        WidgetSpec::prompt_hint('A', "Hint", None).update_appearance(|appearance| {
            appearance.font = FontRole::PromptIcon;
            appearance.font_size = 30.0;
        }),
    )?;
    ui.set_text(hint, "Updated hint")?;
    ui.layout(size, &Fonts)?;
    assert!(ui.frame().commands.iter().any(|command| matches!(
        command,
        DrawCommand::Text { text, font: FontRole::PromptIcon, font_size: 30.0, .. }
            if text == "Updated hint"
    )));
    let mut appearance = ui.appearance(label).unwrap();
    appearance.font = FontRole::Body;
    ui.set_appearance(label, appearance)?;
    ui.layout(size, &Fonts)?;
    assert!(ui.frame().commands.iter().any(
        |c| matches!(c, DrawCommand::Text { text, font: FontRole::Body, .. } if text == "ABCDEF")
    ));
    Ok(())
}

#[test]
fn layout_errors_preserve_their_source() {
    use std::error::Error;
    let cause = taffy::TaffyError::InvalidInputNode(taffy::prelude::NodeId::from(42_u64));
    let error = UiError::from(cause.clone());
    assert_eq!(
        error.source().unwrap().downcast_ref::<taffy::TaffyError>(),
        Some(&cause)
    );
}
