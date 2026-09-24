//! Measure layout work without GPU or window event overhead.
use std::{hint::black_box, time::Instant};

use nivora_platform::{Color, Size, TextMeasurer};
use nivora_ui::{FlexDirection, LayoutDimension, LayoutSize, LayoutStyle, Ui, WidgetSpec};

struct FixedText;

impl TextMeasurer for FixedText {
    fn measure_text(&self, text: &str, _font_size: f32, _width: Option<f32>) -> Size {
        Size {
            width: text.len() as f32 * 9.0,
            height: 25.0,
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const ROWS: usize = 500;
    const FRAMES: usize = 100_000;
    let mut ui = Ui::<usize>::new(Color::rgb(45, 45, 45))?;
    ui.set_style(
        ui.root(),
        LayoutStyle {
            flex_direction: FlexDirection::Column,
            ..LayoutStyle::default()
        },
    )?;
    for row in 0..ROWS {
        ui.insert(
            ui.root(),
            WidgetSpec::button(format!("Row {row}"), row).layout(LayoutStyle {
                size: LayoutSize {
                    width: LayoutDimension::percent(1.0),
                    height: LayoutDimension::length(48.0),
                },
                ..LayoutStyle::default()
            }),
        )?;
    }
    let viewport = Size {
        width: 960.0,
        height: 544.0,
    };
    ui.layout(viewport, &FixedText)?;
    let start = Instant::now();
    for _ in 0..FRAMES {
        ui.layout(black_box(viewport), &FixedText)?;
        black_box(ui.rect(ui.root()));
    }
    let elapsed = start.elapsed();
    println!(
        "{ROWS} rows, {FRAMES} unchanged layouts: {:.3} ms total, {:.3} ms/frame",
        elapsed.as_secs_f64() * 1_000.0,
        elapsed.as_secs_f64() * 1_000.0 / FRAMES as f64
    );
    Ok(())
}
