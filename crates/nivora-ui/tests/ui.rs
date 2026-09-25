use nivora_platform::{
    Color, DrawCommand, ImageAlignment, ImageInterpolation, ImageOptions, ImageScaling, InputEvent,
    Key, Point, Size, TextMeasurer,
};
use nivora_ui::{
    Appearance, ButtonStyle, FlexDirection, FocusNavigation, LayoutDimension as Dimension,
    LayoutSize, LayoutStyle as Style, Theme, Ui, UiError, WidgetKind, WidgetSpec,
};
use std::{cell::Cell, time::Duration};
struct FixedText;

#[test]
fn vertical_text_insets_preserve_a_full_line_and_selector_values_stay_inside_short_rows()
-> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<()>()?;
    let label = ui.insert(
        ui.root(),
        theme
            .label("中文 Agjp", 21.0)
            .layout(Style {
                size: LayoutSize {
                    width: Dimension::length(400.0),
                    height: Dimension::length(48.0),
                },
                ..Style::default()
            })
            .update_appearance(|a| a.text_inset.y = 14.0),
    )?;
    let selector = ui.insert(
        ui.root(),
        theme.selector_cell("语言", "简体中文", ()).layout(Style {
            size: LayoutSize {
                width: Dimension::length(320.0),
                height: Dimension::length(44.0),
            },
            ..Style::default()
        }),
    )?;
    ui.layout(
        Size {
            width: 800.0,
            height: 120.0,
        },
        &FixedText,
    )?;
    for command in ui.frame().commands {
        if let DrawCommand::Text {
            bounds,
            font_size,
            text,
            ..
        } = command
            && (text == "中文 Agjp" || text == "简体中文")
        {
            let rect = ui
                .rect(if text == "简体中文" {
                    selector
                } else {
                    label
                })
                .unwrap();
            assert!(bounds.height + 0.01 >= font_size * 1.25);
            assert!(bounds.y >= rect.y && bounds.y + bounds.height <= rect.y + rect.height + 0.01);
        }
    }
    Ok(())
}

#[test]
fn composed_button_hits_children_and_static_focus_becomes_idle() -> Result<(), UiError> {
    let theme = Theme::light().with_animated_focus(false);
    let mut ui = theme.page::<u8>()?;
    let card = ui.insert(
        ui.root(),
        theme.button("", 7).update_layout(|style| {
            style.flex_direction = FlexDirection::Column;
            style.size.width = Dimension::length(300.0);
            style.size.height = Dimension::length(120.0);
        }),
    )?;
    let title = ui.insert(card, theme.label("Card title", 24.0))?;
    ui.layout(
        Size {
            width: 500.0,
            height: 300.0,
        },
        &FixedText,
    )?;
    ui.focus(card)?;
    assert!(!ui.advance(Duration::from_secs(1)));
    let point = ui.rect(title).unwrap().center();
    ui.handle(InputEvent::PointerMove(point));
    assert_eq!(ui.hovered(), Some(card));
    ui.handle(InputEvent::PointerDown(point));
    assert_eq!(ui.handle(InputEvent::PointerUp(point)), Some(7));
    ui.handle(InputEvent::PointerDown(point));
    ui.cancel_pointer();
    assert_eq!(ui.handle(InputEvent::PointerUp(point)), None);
    ui.set_enabled(card, false)?;
    ui.handle(InputEvent::PointerDown(point));
    assert_eq!(ui.handle(InputEvent::PointerUp(point)), None);
    Ok(())
}

#[test]
fn changing_one_label_preserves_other_text_measurements() -> Result<(), UiError> {
    use std::cell::RefCell;
    struct Measurer(RefCell<Vec<String>>);
    impl TextMeasurer for Measurer {
        fn measure_text(
            &self,
            text: &str,
            _style: nivora_platform::TextStyle,
            _: Option<f32>,
        ) -> Size {
            self.0.borrow_mut().push(text.into());
            Size {
                width: text.len() as f32 * 8.0,
                height: 24.0,
            }
        }
    }
    let measurer = Measurer(RefCell::new(Vec::new()));
    let mut ui = Theme::light().page::<()>()?;
    let column = ui.insert(ui.root(), WidgetSpec::column())?;
    let mut labels = Vec::new();
    for i in 0..100 {
        labels.push(ui.insert(
            column,
            WidgetSpec::label(format!("Label {i}")).update_layout(|s| {
                s.size.width = Dimension::length(400.0);
                s.size.height = Dimension::length(32.0);
                s.flex_shrink = 0.0;
            }),
        )?);
    }
    let size = Size {
        width: 600.0,
        height: 480.0,
    };
    ui.layout(size, &measurer)?;
    measurer.0.borrow_mut().clear();
    ui.set_text(labels[20], "Updated")?;
    ui.layout(size, &measurer)?;
    assert!(!measurer.0.borrow().is_empty());
    assert!(measurer.0.borrow().iter().all(|text| text == "Updated"));
    measurer.0.borrow_mut().clear();
    ui.invalidate_layout()?;
    ui.layout(size, &measurer)?;
    assert!(measurer.0.borrow().iter().any(|text| text == "Label 99"));
    Ok(())
}

struct CountedText(Cell<usize>);

#[test]
fn appearance_updates_keep_measurements_for_color_changes_and_invalidate_font_changes()
-> Result<(), UiError> {
    let mut ui = Theme::light().page::<()>()?;
    let label = ui.insert(ui.root(), WidgetSpec::label("Text"))?;
    let measurer = CountedText(Cell::new(0));
    let size = Size {
        width: 400.0,
        height: 200.0,
    };
    ui.layout(size, &measurer)?;
    let mut appearance = ui.appearance(label).unwrap();
    appearance.foreground = Color::rgb(255, 0, 0);
    measurer.0.set(0);
    ui.set_appearance(label, appearance)?;
    ui.layout(size, &measurer)?;
    assert_eq!(measurer.0.get(), 0);
    appearance.font_size = 30.0;
    ui.set_appearance(label, appearance)?;
    ui.layout(size, &measurer)?;
    assert!(measurer.0.get() > 0);
    Ok(())
}

impl TextMeasurer for CountedText {
    fn measure_text(
        &self,
        text: &str,
        style: nivora_platform::TextStyle,
        _max_width: Option<f32>,
    ) -> Size {
        let _size = style.font_size;
        self.0.set(self.0.get() + 1);
        Size {
            width: text.len() as f32 * 8.0,
            height: 20.0,
        }
    }
}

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
fn button_roles_and_disabled_palette_render() -> Result<(), UiError> {
    let theme = Theme::dark();
    let primary = theme.styled_button("Primary", 1_u8, ButtonStyle::Primary);
    assert_eq!(primary.appearance.background, Some(theme.colors.accent));
    assert_eq!(
        primary.appearance.text_align,
        nivora_platform::TextAlign::Center
    );
    let secondary = theme.styled_button("Secondary", 2_u8, ButtonStyle::Secondary);
    assert_eq!(secondary.appearance.background, Some(theme.colors.surface));
    assert_eq!(
        secondary.appearance.border_color,
        Some(theme.colors.muted_text)
    );
    let text = theme.styled_button("Text", 3_u8, ButtonStyle::Text);
    assert_eq!(text.appearance.border_width, 0.0);
    assert_eq!(text.appearance.background, None);
    assert_eq!(text.appearance.foreground, theme.colors.accent);

    let mut ui = theme.page()?;
    let root = ui.root();
    let id = ui.insert(root, primary)?;
    ui.set_enabled(id, false)?;
    ui.layout(
        Size {
            width: 200.0,
            height: 80.0,
        },
        &FixedText,
    )?;
    let frame = ui.frame();
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::FillRoundedRect { color, .. } if *color == theme.colors.separator
    )));
    assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::Text { text, color, .. }
            if text == "Primary" && *color == theme.colors.disabled_text
    )));
    Ok(())
}

#[test]
fn button_focus_and_flat_secondary_style() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let root = ui.root();
    let primary = ui.insert(
        root,
        theme.styled_button("Primary", 1_u8, ButtonStyle::Primary),
    )?;
    let regular = ui.insert(root, theme.button("Regular", 2_u8))?;
    let secondary = ui.insert(
        root,
        theme.styled_button("Secondary", 3_u8, ButtonStyle::Secondary),
    )?;
    ui.layout(
        Size {
            width: 600.0,
            height: 80.0,
        },
        &FixedText,
    )?;
    let primary_rect = ui.rect(primary).unwrap();
    let regular_rect = ui.rect(regular).unwrap();
    let secondary_rect = ui.rect(secondary).unwrap();
    let frame = ui.frame();
    assert!(frame.commands.iter().any(|command| matches!(command,
        DrawCommand::FocusRing { rect, .. }
            if rect.x == primary_rect.x - 2.0 && rect.width == primary_rect.width + 4.0
    )));
    assert!(!frame.commands.iter().any(|command| matches!(command,
        DrawCommand::BoxShadow { rect, .. } if *rect == regular_rect || *rect == secondary_rect
    )));
    Ok(())
}

#[test]
fn focus_ring_shakes_at_navigation_boundary_without_moving_layout() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let root = ui.root();
    let id = ui.insert(root, theme.button("Only", 1_u8))?;
    ui.layout(
        Size {
            width: 240.0,
            height: 80.0,
        },
        &FixedText,
    )?;
    let original = ui.rect(id).unwrap();
    ui.handle(InputEvent::KeyDown(Key::Right));
    ui.advance(Duration::from_millis(30));
    let focus = ui
        .frame()
        .commands
        .into_iter()
        .find_map(|command| match command {
            DrawCommand::FocusRing { rect, .. } => Some(rect),
            _ => None,
        })
        .expect("focused button has a ring");
    assert!(focus.x > original.x);
    assert_eq!(ui.rect(id), Some(original));
    ui.advance(Duration::from_millis(120));
    let settled = ui
        .frame()
        .commands
        .into_iter()
        .find_map(|command| match command {
            DrawCommand::FocusRing { rect, .. } => Some(rect),
            _ => None,
        })
        .expect("focused button has a ring");
    assert_eq!(settled.x, original.x);
    Ok(())
}

#[test]
fn controller_and_touch_select_the_expected_button() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    ui.set_style(
        ui.root(),
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let button_style = Style {
        size: LayoutSize {
            width: Dimension::length(120.0),
            height: Dimension::length(40.0),
        },
        ..Style::default()
    };
    let first = ui.add(
        ui.root(),
        WidgetKind::Button {
            label: "First".into(),
            action: 1_u8,
        },
        button_style.clone(),
        Appearance::default(),
    )?;
    let second = ui.add(
        ui.root(),
        WidgetKind::Button {
            label: "Second".into(),
            action: 2_u8,
        },
        button_style,
        Appearance::default(),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 200.0,
        },
        &FixedText,
    )?;
    assert_eq!(ui.focused(), Some(first));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Down)), None);
    assert_eq!(ui.focused(), Some(second));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 10.0 })),
        None
    );
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 10.0, y: 10.0 })),
        Some(1)
    );
    assert_eq!(ui.focused(), Some(first));
    ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 10.0 }));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 190.0, y: 190.0 })),
        None
    );
    Ok(())
}

#[test]
fn explicit_focus_navigation_leaves_arrow_keys_to_the_page() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    ui.set_focus_navigation(FocusNavigation::Explicit);
    ui.set_style(
        ui.root(),
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let first = ui.insert(ui.root(), WidgetSpec::button("First", 1_u8))?;
    let second = ui.insert(ui.root(), WidgetSpec::button("Second", 2_u8))?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    ui.focus(first)?;
    ui.handle(InputEvent::KeyDown(Key::Down));
    assert_eq!(ui.focused(), Some(first));
    ui.focus(second)?;
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    Ok(())
}

#[test]
fn focused_sidebar_emits_moving_gradient_without_relayout() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    ui.insert(ui.root(), theme.sidebar_item("Library", true, 1_u8))?;
    ui.layout(
        Size {
            width: 410.0,
            height: 70.0,
        },
        &FixedText,
    )?;
    let gradient = |ui: &Ui<u8>| {
        ui.frame()
            .commands
            .into_iter()
            .find_map(|command| match command {
                DrawCommand::FocusRing { gradient, .. } => Some(gradient),
                _ => None,
            })
    };
    let first = gradient(&ui).expect("focused sidebar ring");
    assert!(ui.advance(Duration::from_millis(100)));
    assert_ne!(gradient(&ui), Some(first));
    Ok(())
}

#[test]
fn themed_slider_has_one_track_and_controller_focus_rectangle() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let root = ui.root();
    let slider = ui.insert(
        root,
        theme
            .slider("Volume", 0.5, 0.1, 1_u8)
            .update_layout(|style| {
                style.size.width = Dimension::length(500.0);
            }),
    )?;
    ui.layout(
        Size {
            width: 500.0,
            height: 70.0,
        },
        &FixedText,
    )?;
    ui.focus(slider)?;
    let frame = ui.frame();
    assert!(frame.commands.iter().any(|command| {
        matches!(command, DrawCommand::FillRoundedRect { rect, color, .. }
            if rect.height == 5.0 && *color == theme.colors.slider.filled)
    }));
    assert!(frame.commands.iter().any(|command| {
        matches!(command, DrawCommand::StrokeRoundedRect { rect, color, width: 1.5, .. }
            if rect.width == 26.0 && *color == theme.colors.slider.border)
    }));
    assert!(frame.commands.iter().any(|command| matches!(
        command, DrawCommand::FocusRing { rect, .. } if *rect == ui.rect(slider).unwrap()
    )));
    let label = frame
        .commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text { bounds, text, .. } if text == "Volume" => Some(*bounds),
            _ => None,
        })
        .expect("slider label shares the focused row");
    ui.handle(InputEvent::PointerDown(label.center()));
    assert_eq!(ui.slider_value(slider), Some(0.5));
    assert!(
        !ui.frame()
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FocusRing { .. }))
    );
    ui.handle(InputEvent::PointerUp(label.center()));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Right)), Some(1));
    assert_eq!(ui.slider_value(slider), Some(0.6));
    Ok(())
}

#[test]
fn selector_cell_keeps_title_and_selected_value_separate() -> Result<(), UiError> {
    let theme = Theme::dark();
    let mut ui = theme.page()?;
    let selector = ui.insert(ui.root(), theme.selector_cell("Difficulty", "Normal", 3_u8))?;
    ui.layout(
        Size {
            width: 500.0,
            height: 70.0,
        },
        &FixedText,
    )?;
    assert_eq!(ui.selector_detail(selector), Some("Normal"));
    assert!(ui.frame().commands.iter().any(|command| {
        matches!(command, DrawCommand::Text { text, color, .. }
            if text == "Normal" && *color == theme.colors.list_value)
    }));
    ui.set_selector_detail(selector, "Hard")?;
    assert_eq!(ui.selector_detail(selector), Some("Hard"));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(3));
    Ok(())
}

#[test]
fn focus_and_toggle_effects_advance_without_relayout() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    ui.set_style(
        ui.root(),
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let control_style = Style {
        size: LayoutSize {
            width: Dimension::length(180.0),
            height: Dimension::length(48.0),
        },
        ..Style::default()
    };
    ui.insert(
        ui.root(),
        WidgetSpec::button("First", 1_u8)
            .layout(control_style.clone())
            .appearance(Appearance {
                corner_radius: 8.0,
                ..Appearance::default()
            }),
    )?;
    let toggle = ui.insert(
        ui.root(),
        WidgetSpec::toggle("Switch", false, 2_u8)
            .layout(control_style)
            .appearance(Appearance {
                corner_radius: 8.0,
                ..Appearance::default()
            }),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 120.0,
        },
        &FixedText,
    )?;
    ui.handle(InputEvent::KeyDown(Key::Down));
    let ring_alpha = |ui: &Ui<u8>| {
        ui.frame()
            .commands
            .into_iter()
            .find_map(|command| match command {
                DrawCommand::StrokeRoundedRect { rect, color, .. }
                    if Some(rect) == ui.rect(toggle) =>
                {
                    Some(color.a)
                }
                _ => None,
            })
    };
    assert_eq!(ring_alpha(&ui), Some(0));
    assert!(ui.advance(Duration::from_millis(100)));
    assert!(ring_alpha(&ui).is_some_and(|alpha| alpha > 0 && alpha < 255));
    assert!(!ui.advance(Duration::from_millis(100)));
    assert_eq!(ring_alpha(&ui), Some(255));

    let knob_x = |ui: &Ui<u8>| {
        ui.frame()
            .commands
            .into_iter()
            .find_map(|command| match command {
                DrawCommand::FillRoundedRect { rect, .. }
                    if rect.width == 18.0 && rect.height == 18.0 =>
                {
                    Some(rect.x)
                }
                _ => None,
            })
    };
    let start = knob_x(&ui).unwrap();
    let pulse_alpha = |ui: &Ui<u8>| {
        ui.frame()
            .commands
            .into_iter()
            .find_map(|command| match command {
                DrawCommand::FillRoundedRect { rect, color, .. }
                    if Some(rect) == ui.rect(toggle) =>
                {
                    Some(color.a)
                }
                _ => None,
            })
    };
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    assert_eq!(pulse_alpha(&ui), Some(0));
    assert_eq!(knob_x(&ui), Some(start));
    assert!(ui.advance(Duration::from_millis(90)));
    assert!(knob_x(&ui).is_some_and(|x| x > start && x < start + 24.0));
    assert!(ui.advance(Duration::from_millis(90)));
    assert_eq!(knob_x(&ui), Some(start + 24.0));
    assert_eq!(pulse_alpha(&ui), Some(31));
    assert!(ui.advance(Duration::from_millis(150)));
    assert!(pulse_alpha(&ui).is_some_and(|alpha| alpha > 0 && alpha < 31));
    assert!(!ui.advance(Duration::from_millis(70)));
    assert_eq!(pulse_alpha(&ui), None);
    Ok(())
}

#[test]
fn text_change_invalidates_layout_measurement() -> Result<(), UiError> {
    let mut ui = Ui::<()>::new(Color::rgb(0, 0, 0))?;
    let label = ui.add(
        ui.root(),
        WidgetKind::Label("a".into()),
        Style::default(),
        Appearance::default(),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    let before = ui.rect(label).unwrap().width;
    ui.set_text(label, "longer")?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert!(ui.rect(label).unwrap().width > before);
    Ok(())
}

#[test]
fn hidden_and_disabled_buttons_do_not_activate() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let first = ui.insert(ui.root(), WidgetSpec::button("first", 1_u8))?;
    let second = ui.insert(ui.root(), WidgetSpec::button("second", 2_u8))?;
    ui.set_visible(first, false)?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert_eq!(ui.focused(), Some(second));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    ui.set_enabled(second, false)?;
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), None);
    ui.set_visible(first, true)?;
    ui.set_focusable(second, false)?;
    assert_eq!(ui.focused(), Some(first));
    Ok(())
}

#[test]
fn scrolling_clips_content_and_reveals_keyboard_focus() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let root = ui.root();
    ui.set_style(
        root,
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let scroll = ui.insert(
        root,
        WidgetSpec::scroll().layout(Style {
            size: LayoutSize {
                width: Dimension::length(120.0),
                height: Dimension::length(60.0),
            },
            ..Style::default()
        }),
    )?;
    let content = ui.insert(scroll, WidgetSpec::column())?;
    for action in 1_u8..=3 {
        ui.insert(
            content,
            WidgetSpec::button(format!("item {action}"), action).layout(Style {
                size: LayoutSize {
                    width: Dimension::length(120.0),
                    height: Dimension::length(40.0),
                },
                ..Style::default()
            }),
        )?;
    }
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert_eq!(ui.scroll_offset(scroll), Some(0.0));
    assert!(
        ui.frame()
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::PushClip { .. }))
    );
    assert!(!ui.frame().commands.iter().any(|command| matches!(command,
        DrawCommand::Text { text, .. } if text == "item 3"
    )));
    ui.handle(InputEvent::KeyDown(Key::Down));
    assert_eq!(ui.scroll_offset(scroll), Some(20.0));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
    ui.handle(InputEvent::Scroll {
        position: Point { x: 10.0, y: 10.0 },
        delta_y: 500.0,
    });
    assert_eq!(ui.scroll_offset(scroll), Some(60.0));
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert_eq!(ui.scroll_offset(scroll), Some(60.0));
    let visible = ui.frame();
    assert!(!visible.commands.iter().any(|command| matches!(command,
        DrawCommand::Text { text, .. } if text == "item 1"
    )));
    assert!(visible.commands.iter().any(|command| matches!(command,
        DrawCommand::Text { text, .. } if text == "item 3"
    )));
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 80.0 })),
        None
    );
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 10.0, y: 80.0 })),
        None
    );
    Ok(())
}

#[test]
fn toggle_and_slider_support_controller_and_pointer_input() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    ui.set_style(
        ui.root(),
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let control = |height| Style {
        size: LayoutSize {
            width: Dimension::length(180.0),
            height: Dimension::length(height),
        },
        ..Style::default()
    };
    let toggle = ui.insert(
        ui.root(),
        WidgetSpec::toggle("Enabled", false, 1_u8).layout(control(50.0)),
    )?;
    let slider = ui.insert(
        ui.root(),
        WidgetSpec::slider("Level", 0.5, 0.25, 2_u8).layout(control(70.0)),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 140.0,
        },
        &FixedText,
    )?;

    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(1));
    assert_eq!(ui.checked(toggle), Some(true));
    ui.handle(InputEvent::KeyDown(Key::Down));
    assert_eq!(ui.focused(), Some(slider));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Right)), Some(2));
    assert_eq!(ui.slider_value(slider), Some(0.75));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Right)), Some(2));
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Right)), None);
    assert_eq!(ui.focused(), Some(slider));
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 12.0, y: 80.0 })),
        Some(2)
    );
    assert_eq!(ui.slider_value(slider), Some(0.0));
    assert_eq!(
        ui.handle(InputEvent::PointerMove(Point { x: 168.0, y: 80.0 })),
        Some(2)
    );
    assert_eq!(ui.slider_value(slider), Some(1.0));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 168.0, y: 80.0 })),
        None
    );
    assert!(ui.frame().commands.iter().any(|command| matches!(command, DrawCommand::FillRoundedRect { color, .. } if *color == Appearance::default().focus_ring)));

    ui.set_enabled(slider, false)?;
    assert_eq!(ui.focused(), Some(toggle));
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 12.0, y: 80.0 })),
        None
    );
    assert_eq!(ui.slider_value(slider), Some(1.0));
    Ok(())
}

#[test]
fn pointer_release_outside_scroll_clip_does_not_activate() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let scroll = ui.insert(
        ui.root(),
        WidgetSpec::scroll().layout(Style {
            size: LayoutSize {
                width: Dimension::length(120.0),
                height: Dimension::length(30.0),
            },
            ..Style::default()
        }),
    )?;
    let content = ui.insert(scroll, WidgetSpec::column())?;
    ui.insert(
        content,
        WidgetSpec::button("Action", 7_u8).layout(Style {
            size: LayoutSize {
                width: Dimension::length(120.0),
                height: Dimension::length(50.0),
            },
            ..Style::default()
        }),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 10.0 }));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 10.0, y: 40.0 })),
        None
    );
    Ok(())
}

#[test]
fn touch_drag_scrolls_without_activating_a_button() -> Result<(), UiError> {
    let mut ui = Ui::new(Color::rgb(0, 0, 0))?;
    let scroll = ui.insert(
        ui.root(),
        WidgetSpec::scroll().layout(Style {
            size: LayoutSize {
                width: Dimension::length(120.0),
                height: Dimension::length(60.0),
            },
            ..Style::default()
        }),
    )?;
    let content = ui.insert(scroll, WidgetSpec::column())?;
    for action in 1_u8..=3 {
        ui.insert(
            content,
            WidgetSpec::button("Item", action).layout(Style {
                size: LayoutSize {
                    width: Dimension::length(120.0),
                    height: Dimension::length(40.0),
                },
                ..Style::default()
            }),
        )?;
    }
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 30.0 })),
        None
    );
    assert_eq!(
        ui.handle(InputEvent::PointerMove(Point { x: 10.0, y: 10.0 })),
        None
    );
    assert_eq!(ui.scroll_offset(scroll), Some(20.0));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 10.0, y: 10.0 })),
        None
    );
    assert_eq!(ui.scroll_offset(scroll), Some(20.0));
    assert_eq!(
        ui.handle(InputEvent::PointerDown(Point { x: 10.0, y: 10.0 })),
        None
    );
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 10.0, y: 10.0 })),
        Some(1)
    );
    Ok(())
}

#[test]
fn image_widget_emits_backend_neutral_options() -> Result<(), UiError> {
    let mut ui = Ui::<()>::new(Color::rgb(0, 0, 0))?;
    let options = ImageOptions {
        scaling: ImageScaling::Fill,
        alignment: ImageAlignment::Right,
        interpolation: ImageInterpolation::Nearest,
        opacity: 255,
    };
    ui.insert(
        ui.root(),
        WidgetSpec::image_with_options("cover", options).layout(Style {
            size: LayoutSize {
                width: Dimension::length(100.0),
                height: Dimension::length(80.0),
            },
            ..Style::default()
        }),
    )?;
    ui.layout(
        Size {
            width: 200.0,
            height: 100.0,
        },
        &FixedText,
    )?;
    assert!(ui.frame().commands.iter().any(|command| {
        matches!(command, DrawCommand::Image { asset, options: actual, .. }
            if asset == "cover" && *actual == options)
    }));
    Ok(())
}

#[test]
fn unchanged_layout_skips_measurement_until_invalidated() -> Result<(), UiError> {
    let mut ui = Ui::<()>::new(Color::rgb(0, 0, 0))?;
    let label = ui.insert(ui.root(), WidgetSpec::label("first"))?;
    let size = Size {
        width: 320.0,
        height: 180.0,
    };
    let measurer = CountedText(Cell::new(0));
    ui.layout(size, &measurer)?;
    let first_count = measurer.0.get();
    assert!(first_count > 0);
    ui.layout(size, &measurer)?;
    assert_eq!(measurer.0.get(), first_count);

    ui.set_text(label, "second")?;
    ui.layout(size, &measurer)?;
    assert!(measurer.0.get() > first_count);
    let after_change = measurer.0.get();
    ui.invalidate_layout()?;
    ui.layout(size, &measurer)?;
    assert!(measurer.0.get() > after_change);
    Ok(())
}

#[test]
fn layout_updates_preserve_container_defaults() {
    let column = WidgetSpec::<()>::column().update_layout(|style| style.flex_grow = 1.0);
    assert_eq!(column.layout.flex_direction, FlexDirection::Column);
    assert_eq!(column.layout.flex_grow, 1.0);

    let original_scroll = WidgetSpec::<()>::scroll();
    let scroll = WidgetSpec::<()>::scroll().update_layout(|style| style.flex_grow = 1.0);
    assert_eq!(
        scroll.layout.flex_direction,
        original_scroll.layout.flex_direction
    );
    assert_eq!(scroll.layout.overflow, original_scroll.layout.overflow);
}
