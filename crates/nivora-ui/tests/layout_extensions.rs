use nivora_platform::{Color, InputEvent, Key, Point, Size, TextMeasurer, TextStyle};
use nivora_ui::{
    LayoutDimension as D, LayoutLengthPercentage as L, LayoutSize, ListIndex, ListSection, Theme,
    Ui, VirtualList, WidgetSpec,
};
struct Measure;
impl TextMeasurer for Measure {
    fn measure_text(&self, text: &str, style: TextStyle, _: Option<f32>) -> Size {
        Size {
            width: text.chars().count() as f32 * style.font_size / 2.0,
            height: style.font_size * 1.25,
        }
    }
}
fn size(width: f32, height: f32) -> Size {
    Size { width, height }
}

#[test]
fn grids_span_resize_and_navigate() {
    let mut ui = Ui::new(Color::WHITE).unwrap();
    let grid = ui
        .insert(
            ui.root(),
            WidgetSpec::grid(3).update_layout(|s| {
                s.size.width = D::percent(1.0);
                s.gap = LayoutSize {
                    width: L::length(12.0),
                    height: L::length(10.0),
                };
            }),
        )
        .unwrap();
    let mut ids = Vec::new();
    for i in 0..7 {
        ids.push(
            ui.insert(
                grid,
                Theme::light()
                    .button(format!("{i}"), i)
                    .update_layout(|s| s.size.height = D::length(40.0)),
            )
            .unwrap(),
        );
    }
    ui.layout(size(624.0, 200.0), &Measure).unwrap();
    assert_eq!(ui.rect(ids[0]).unwrap().width, 200.0);
    assert_eq!(
        ui.rect(ids[3]).unwrap().y,
        ui.rect(ids[0]).unwrap().height + 10.0
    );
    ui.focus(ids[0]).unwrap();
    ui.handle(InputEvent::KeyDown(Key::Right));
    assert_eq!(ui.focused(), Some(ids[1]));
    ui.handle(InputEvent::KeyDown(Key::Down));
    assert_eq!(ui.focused(), Some(ids[4]));
    ui.layout(size(324.0, 200.0), &Measure).unwrap();
    assert_eq!(ui.rect(ids[0]).unwrap().width, 100.0);
    let mut auto = Ui::<()>::new(Color::WHITE).unwrap();
    let grid = auto
        .insert(
            auto.root(),
            WidgetSpec::grid_auto(150.0).update_layout(|s| s.size.width = D::percent(1.0)),
        )
        .unwrap();
    let first = auto
        .insert(grid, WidgetSpec::label("span").grid_span(2, 1))
        .unwrap();
    let last = auto.insert(grid, WidgetSpec::label("last")).unwrap();
    auto.layout(size(450.0, 200.0), &Measure).unwrap();
    assert_eq!(auto.rect(first).unwrap().width, 300.0);
    assert_eq!(auto.rect(last).unwrap().x, 300.0);
    auto.layout(size(300.0, 200.0), &Measure).unwrap();
    assert!(auto.rect(last).unwrap().y > 0.0);
}

#[test]
fn horizontal_scroll_clamps_drags_clips_and_reveals_focus() {
    let mut ui = Ui::new(Color::WHITE).unwrap();
    let scroll = ui
        .insert(
            ui.root(),
            WidgetSpec::horizontal_scroll().update_layout(|s| {
                s.size = LayoutSize {
                    width: D::length(300.0),
                    height: D::length(100.0),
                }
            }),
        )
        .unwrap();
    let row = ui.insert(scroll, WidgetSpec::row()).unwrap();
    let mut ids = Vec::new();
    for i in 0..5 {
        ids.push(
            ui.insert(
                row,
                Theme::light().button(format!("{i}"), i).update_layout(|s| {
                    s.size.width = D::length(150.0);
                    s.flex_shrink = 0.0;
                }),
            )
            .unwrap(),
        );
    }
    ui.layout(size(300.0, 100.0), &Measure).unwrap();
    ui.clear_focus();
    ui.set_scroll_offset(scroll, 9999.0).unwrap();
    assert_eq!(ui.scroll_offset(scroll), Some(450.0));
    ui.focus(ids[0]).unwrap();
    assert_eq!(ui.scroll_offset(scroll), Some(0.0));
    ui.focus(ids[4]).unwrap();
    assert_eq!(ui.scroll_offset(scroll), Some(450.0));
    ui.clear_focus();
    ui.set_scroll_offset(scroll, 0.0).unwrap();
    ui.handle(InputEvent::PointerDown(Point { x: 220.0, y: 30.0 }));
    ui.handle(InputEvent::PointerMove(Point { x: 100.0, y: 30.0 }));
    assert_eq!(ui.scroll_offset(scroll), Some(120.0));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 100.0, y: 30.0 })),
        None
    );
    assert_eq!(ui.focusable_at(Point { x: 350.0, y: 30.0 }), None);
    ui.handle(InputEvent::Scroll2D {
        position: Point { x: 100.0, y: 30.0 },
        delta_x: 30.0,
        delta_y: 500.0,
    });
    assert_eq!(ui.scroll_offset(scroll), Some(150.0));
    ui.handle(InputEvent::PointerDown(Point { x: 290.0, y: 94.0 }));
    assert_eq!(ui.scroll_offset(scroll), Some(450.0));
    ui.handle(InputEvent::PointerMove(Point { x: 6.0, y: 94.0 }));
    assert_eq!(ui.scroll_offset(scroll), Some(0.0));
    assert_eq!(
        ui.handle(InputEvent::PointerUp(Point { x: 6.0, y: 94.0 })),
        None
    );
}

#[test]
fn variable_and_grouped_lists_recycle_actual_heights() {
    let mut ui = Ui::<usize>::new(Color::WHITE).unwrap();
    let root = ui.root();
    let heights: Vec<_> = (0..1000)
        .map(|i| if i % 2 == 0 { 20.0 } else { 60.0 })
        .collect();
    let mut list = VirtualList::new_variable(&mut ui, root, heights).unwrap();
    let item = |i| Theme::light().button(format!("Row {i}"), i);
    list.update(&mut ui, size(400.0, 200.0), &Measure, item)
        .unwrap();
    assert!(list.slot_count() < 20);
    assert_eq!(ui.rect(list.widget_for(0).unwrap()).unwrap().height, 20.0);
    assert_eq!(ui.rect(list.widget_for(1).unwrap()).unwrap().height, 60.0);
    ui.clear_focus();
    list.scroll_to_index(&mut ui, 900, size(400.0, 200.0), &Measure, item)
        .unwrap();
    assert!(list.widget_for(900).is_some());
    assert!(list.slot_count() < 20);
    list.set_sections(&[
        ListSection {
            header_height: 32.0,
            row_heights: vec![40.0, 80.0],
        },
        ListSection {
            header_height: 24.0,
            row_heights: vec![60.0],
        },
    ])
    .unwrap();
    list.update(&mut ui, size(400.0, 200.0), &Measure, item)
        .unwrap();
    assert_eq!(list.index_path(3), Some(ListIndex::Header { section: 1 }));
    assert_eq!(
        list.index_path(4),
        Some(ListIndex::Item { section: 1, row: 0 })
    );
    assert!(list.set_row_heights(vec![f32::NAN]).is_err());
    assert_eq!(list.item_count(), 5);
}

#[test]
fn grouped_list_focus_skips_noninteractive_headers() {
    let mut ui = Ui::<usize>::new(Color::WHITE).unwrap();
    let root = ui.root();
    let sections = [
        ListSection {
            header_height: 32.0,
            row_heights: vec![40.0, 80.0],
        },
        ListSection {
            header_height: 24.0,
            row_heights: vec![60.0],
        },
    ];
    let mut list = VirtualList::new_grouped(&mut ui, root, &sections).unwrap();
    let item = |index| {
        if matches!(index, 0 | 3) {
            Theme::light().label("Header", 20.0)
        } else {
            Theme::light().button(format!("Row {index}"), index)
        }
    };
    let viewport = size(400.0, 100.0);
    list.update(&mut ui, viewport, &Measure, item).unwrap();
    ui.focus(list.widget_for(2).unwrap()).unwrap();
    assert!(
        list.move_focus(&mut ui, Key::Down, viewport, &Measure, item)
            .unwrap()
    );
    assert_eq!(ui.focused_action(), Some(4));
    assert!(
        list.move_focus(&mut ui, Key::Up, viewport, &Measure, item)
            .unwrap()
    );
    assert_eq!(ui.focused_action(), Some(2));
}
