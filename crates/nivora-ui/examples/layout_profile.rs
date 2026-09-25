//! Measure layout work without GPU or window event overhead.
use std::{cell::Cell, hint::black_box, time::Instant};

use nivora_platform::{Color, Size, TextMeasurer};
use nivora_ui::{
    FlexDirection, LayoutDimension, LayoutSize, LayoutStyle, Theme, Ui, VirtualList, WidgetSpec,
};

struct FixedText(Cell<usize>);

impl TextMeasurer for FixedText {
    fn measure_text(
        &self,
        text: &str,
        _style: nivora_platform::TextStyle,
        _width: Option<f32>,
    ) -> Size {
        self.0.set(self.0.get() + 1);
        Size {
            width: text.len() as f32 * 9.0,
            height: 25.0,
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const ROWS: usize = 500;
    const FRAMES: usize = 100_000;
    let measurer = FixedText(Cell::new(0));
    let mut labels = Vec::new();
    let mut ui = Ui::<usize>::new(Color::rgb(45, 45, 45))?;
    ui.set_style(
        ui.root(),
        LayoutStyle {
            flex_direction: FlexDirection::Column,
            ..LayoutStyle::default()
        },
    )?;
    for row in 0..ROWS {
        labels.push(ui.insert(
            ui.root(),
            WidgetSpec::button(format!("Row {row}"), row).layout(LayoutStyle {
                size: LayoutSize {
                    width: LayoutDimension::percent(1.0),
                    height: LayoutDimension::length(48.0),
                },
                ..LayoutStyle::default()
            }),
        )?);
    }
    let viewport = Size {
        width: 960.0,
        height: 544.0,
    };
    ui.layout(viewport, &measurer)?;
    measurer.0.set(0);
    let start = Instant::now();
    for _ in 0..FRAMES {
        ui.layout(black_box(viewport), &measurer)?;
        black_box(ui.rect(ui.root()));
    }
    let elapsed = start.elapsed();
    println!(
        "{ROWS} rows, {FRAMES} unchanged layouts: {:.3} ms total, {:.3} ms/frame",
        elapsed.as_secs_f64() * 1_000.0,
        elapsed.as_secs_f64() * 1_000.0 / FRAMES as f64
    );
    println!("unchanged measurement calls: {}", measurer.0.get());
    measurer.0.set(0);
    ui.set_text(labels[ROWS / 2], "Updated row")?;
    ui.layout(viewport, &measurer)?;
    println!(
        "one changed label among {ROWS}: {} measurement calls",
        measurer.0.get()
    );

    let theme = Theme::light();
    let mut ui = theme.page::<usize>()?;
    let root = ui.root();
    let mut list = VirtualList::new(&mut ui, root, 50_000, 48.0)?;
    list.update(&mut ui, viewport, &measurer, |i| {
        theme.button(format!("Row {i}"), i)
    })?;
    ui.scroll_by(list.scroll_widget(), 480.0)?;
    list.update(&mut ui, viewport, &measurer, |i| {
        theme.button(format!("Row {i}"), i)
    })?;
    measurer.0.set(0);
    let mut rebound = 0;
    ui.scroll_by(list.scroll_widget(), 48.0)?;
    list.update(&mut ui, viewport, &measurer, |i| {
        rebound += 1;
        theme.button(format!("Row {i}"), i)
    })?;
    println!(
        "50,000 items, {} mounted slots, one-row scroll: {rebound} rebound, {} measurement calls",
        list.slot_count(),
        measurer.0.get()
    );
    Ok(())
}
