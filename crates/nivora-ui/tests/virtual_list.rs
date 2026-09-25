use nivora_platform::{DrawCommand, InputEvent, Key, Point, Size, TextMeasurer};
use nivora_ui::{Theme, UiError, VirtualList, WidgetSpec};

struct FixedText;

#[test]
fn rejected_rebind_preserves_actions_and_can_be_retried() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 100, 48.0)?;
    let size = Size {
        width: 800.0,
        height: 480.0,
    };
    let row = |i| theme.button(format!("Item {i}"), i);
    list.update(&mut ui, size, &FixedText, row)?;
    let original = list.mounted_range();
    let ids: Vec<_> = original.clone().map(|i| list.widget_for(i)).collect();
    ui.clear_focus();
    ui.scroll_by(list.scroll_widget(), 480.0)?;
    assert!(matches!(
        list.update(&mut ui, size, &FixedText, |i| {
            if i == 16 {
                WidgetSpec::column()
            } else {
                row(i)
            }
        }),
        Err(UiError::InvalidVirtualListItem)
    ));
    assert_eq!(list.mounted_range(), original);
    for (i, id) in original.zip(ids) {
        assert_eq!(list.widget_for(i), id);
        ui.focus(id.unwrap())?;
        assert_eq!(ui.focused_action(), Some(i));
    }
    ui.clear_focus();
    ui.set_scroll_offset(list.scroll_widget(), 480.0)?;
    list.update(&mut ui, size, &FixedText, row)?;
    for i in list.mounted_range() {
        ui.focus(list.widget_for(i).unwrap())?;
        assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(i));
    }
    Ok(())
}

#[test]
fn scrollbar_drag_reaches_both_ends_without_activating_a_row() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 50_000, 48.0)?;
    let size = Size {
        width: 800.0,
        height: 480.0,
    };
    let row = |i| theme.button(format!("Item {i}"), i);
    list.update(&mut ui, size, &FixedText, row)?;
    let thumb = ui
        .frame()
        .commands
        .iter()
        .rev()
        .find_map(|cmd| match cmd {
            DrawCommand::FillRoundedRect { rect, .. } if rect.width == 6.0 => Some(*rect),
            _ => None,
        })
        .expect("overflowing list has a scrollbar");
    assert_eq!(ui.handle(InputEvent::PointerDown(thumb.center())), None);
    let middle = Point {
        x: size.width + 40.0,
        y: size.height / 2.0,
    };
    ui.handle(InputEvent::PointerMove(middle));
    list.update(&mut ui, size, &FixedText, row)?;
    assert!(list.mounted_range().start > 20_000);
    assert!(list.slot_count() <= 15);
    let bottom = Point {
        x: middle.x,
        y: size.height + 40.0,
    };
    ui.handle(InputEvent::PointerMove(bottom));
    list.update(&mut ui, size, &FixedText, row)?;
    assert_eq!(list.mounted_range().end, 50_000);
    assert_eq!(ui.handle(InputEvent::PointerUp(bottom)), None);
    let end = ui.scroll_offset(list.scroll_widget());
    ui.handle(InputEvent::PointerMove(thumb.center()));
    assert_eq!(ui.scroll_offset(list.scroll_widget()), end);
    // Clicking the track jumps to the clicked position and captures the drag.
    ui.handle(InputEvent::PointerDown(Point {
        x: size.width - 7.0,
        y: 8.0,
    }));
    list.update(&mut ui, size, &FixedText, row)?;
    assert_eq!(ui.scroll_offset(list.scroll_widget()), Some(0.0));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point {
            x: size.width - 7.0,
            y: 8.0
        })),
        None
    );
    assert!(!ui.focus_visible());
    Ok(())
}

#[test]
fn scrolling_one_row_only_binds_the_new_item() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 50_000, 48.0)?;
    let size = Size {
        width: 800.0,
        height: 480.0,
    };
    let row = |i| theme.button(format!("Item {i}"), i);
    list.update(&mut ui, size, &FixedText, row)?;
    ui.scroll_by(list.scroll_widget(), 480.0)?;
    list.update(&mut ui, size, &FixedText, row)?;
    let kept = list.widget_for(12).unwrap();
    for delta in [48.0, -48.0] {
        let mut bound = Vec::new();
        ui.scroll_by(list.scroll_widget(), delta)?;
        list.update(&mut ui, size, &FixedText, |i| {
            bound.push(i);
            row(i)
        })?;
        assert_eq!(bound.len(), 1);
        assert_eq!(list.widget_for(12), Some(kept));
        for i in list.mounted_range() {
            let id = list.widget_for(i).unwrap();
            let rect = ui.rect(id).unwrap();
            assert!(
                (rect.y - (i as f32 * 48.0 - ui.scroll_offset(list.scroll_widget()).unwrap()))
                    .abs()
                    < 0.1
            );
        }
    }
    Ok(())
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
            height: 24.0,
        }
    }
}

#[test]
fn large_list_recycles_rows_and_keeps_item_actions_stable() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 100_000, 48.0)?;
    let viewport = Size {
        width: 800.0,
        height: 480.0,
    };
    let row = |index| theme.button(format!("Item {index}"), index);
    assert!(list.update(&mut ui, viewport, &FixedText, row)?);
    assert!(list.slot_count() <= 15);
    assert_eq!(list.mounted_range().start, 0);
    assert!(!list.update(&mut ui, viewport, &FixedText, row)?);

    let slots = list.slot_count();
    for index in [500, 10_000, 50_000, 99_999] {
        assert!(list.scroll_to_index(&mut ui, index, viewport, &FixedText, row)?);
        assert_eq!(list.slot_count(), slots);
        let id = list.widget_for(index).expect("target row is mounted");
        ui.focus(id)?;
        assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(index));
    }
    assert!(!list.scroll_to_index(&mut ui, 100_000, viewport, &FixedText, row)?);
    Ok(())
}

#[test]
fn directional_navigation_crosses_a_mounted_window() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 200, 50.0)?.with_overscan(1);
    let viewport = Size {
        width: 600.0,
        height: 200.0,
    };
    let row = |index| theme.button(format!("Row {index}"), index);
    list.update(&mut ui, viewport, &FixedText, row)?;
    let first = list.widget_for(0).unwrap();
    ui.focus(first)?;
    for index in 1..30 {
        assert!(list.move_focus(&mut ui, Key::Down, viewport, &FixedText, row)?);
        assert_eq!(ui.focused_action(), Some(index));
    }
    assert!(list.mounted_range().start > 0);
    assert!(list.slot_count() <= 7);
    assert!(list.move_focus(&mut ui, Key::Up, viewport, &FixedText, row)?);
    assert_eq!(ui.focused_action(), Some(28));
    Ok(())
}

#[test]
fn invalid_height_is_rejected() -> Result<(), UiError> {
    let mut ui = Theme::light().page::<usize>()?;
    let root = ui.root();
    assert!(matches!(
        VirtualList::new(&mut ui, root, 10, 0.0),
        Err(UiError::InvalidVirtualList)
    ));
    assert!(matches!(
        VirtualList::new(&mut ui, root, 10, f32::NAN),
        Err(UiError::InvalidVirtualList)
    ));
    Ok(())
}

#[test]
fn rebinding_a_pressed_row_cannot_activate_a_different_item() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 1_000, 48.0)?;
    let viewport = Size {
        width: 800.0,
        height: 240.0,
    };
    let row = |index| theme.button(format!("Item {index}"), index);
    list.update(&mut ui, viewport, &FixedText, row)?;
    let point = ui.rect(list.widget_for(0).unwrap()).unwrap().center();
    ui.handle(InputEvent::PointerDown(point));
    ui.scroll_by(list.scroll_widget(), 48.0 * 500.0)?;
    list.update(&mut ui, viewport, &FixedText, row)?;
    assert_eq!(ui.handle(InputEvent::PointerUp(point)), None);
    Ok(())
}

#[test]
fn viewport_growth_and_data_invalidation_reuse_slots() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 1_000, 50.0)?;
    let small = Size {
        width: 640.0,
        height: 200.0,
    };
    let large = Size {
        width: 640.0,
        height: 500.0,
    };
    list.update(&mut ui, small, &FixedText, |index| {
        theme.button(format!("Old {index}"), index)
    })?;
    let small_slots = list.slot_count();
    list.update(&mut ui, large, &FixedText, |index| {
        theme.button(format!("Old {index}"), index)
    })?;
    assert!(list.slot_count() > small_slots);
    let grown_slots = list.slot_count();
    list.invalidate();
    assert!(list.update(&mut ui, large, &FixedText, |index| {
        theme.button(format!("New {index}"), index + 1_000)
    })?);
    let first = list.widget_for(0).unwrap();
    ui.focus(first)?;
    assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(1_000));
    assert_eq!(list.slot_count(), grown_slots);
    list.set_item_count(3)?;
    list.update(&mut ui, large, &FixedText, |index| {
        theme.button(format!("Short {index}"), index)
    })?;
    assert_eq!(list.mounted_range(), 0..3);
    assert_eq!(list.slot_count(), grown_slots);
    list.set_item_count(1_000)?;
    list.update(&mut ui, large, &FixedText, |index| {
        theme.button(format!("Restored {index}"), index)
    })?;
    assert_eq!(list.slot_count(), grown_slots);
    Ok(())
}

#[test]
fn list_rejects_container_items() -> Result<(), UiError> {
    let mut ui = Theme::light().page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 10, 50.0)?;
    assert!(matches!(
        list.update(
            &mut ui,
            Size {
                width: 640.0,
                height: 200.0
            },
            &FixedText,
            |_| WidgetSpec::column()
        ),
        Err(UiError::InvalidVirtualListItem)
    ));
    Ok(())
}

#[test]
fn touch_scroll_keeps_focus_decoration_hidden() -> Result<(), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 100, 48.0)?;
    let viewport = Size {
        width: 800.0,
        height: 240.0,
    };
    let row = |index| theme.button(format!("Item {index}"), index);
    list.update(&mut ui, viewport, &FixedText, row)?;
    let point = ui.rect(list.widget_for(4).unwrap()).unwrap().center();
    ui.handle(InputEvent::PointerDown(point));
    assert!(!ui.focus_visible());
    ui.scroll_by(list.scroll_widget(), 144.0)?;
    list.update(&mut ui, viewport, &FixedText, row)?;
    assert_eq!(ui.focused_action(), Some(4));
    assert!(!ui.focus_visible());
    Ok(())
}
