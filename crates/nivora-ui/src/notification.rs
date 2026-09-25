use std::{collections::VecDeque, time::Duration};

use nivora_platform::{Color, DrawCommand, FontRole, Frame, Rect, Size, TextAlign, TextMeasurer};

use crate::Theme;

const MAX_WIDTH: f32 = 320.0;
const EDGE: f32 = 24.0;
const TOP: f32 = 20.0;
const GAP: f32 = 10.0;
const PADDING_X: f32 = 20.0;
const PADDING_Y: f32 = 16.0;
const FONT_SIZE: f32 = 20.0;
const SLIDE: f32 = 24.0;
const SHOW: f32 = 0.24;
const HOLD: f32 = 4.0;
const TOTAL: f32 = SHOW * 2.0 + HOLD;

/// Which edge receives a transient notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationSide {
    Left,
    #[default]
    Right,
}

struct Notification {
    text: String,
    background: Color,
    foreground: Color,
    side: NotificationSide,
    elapsed: f32,
    measured: Option<(f32, f32)>,
}

impl Notification {
    fn offset(&self) -> f32 {
        if self.elapsed < SHOW {
            let t = self.elapsed / SHOW;
            SLIDE * (1.0 - t).powi(2)
        } else if self.elapsed < SHOW + HOLD {
            0.0
        } else {
            let t = (self.elapsed - SHOW - HOLD) / SHOW;
            SLIDE * (1.0 - (1.0 - t).powi(2))
        }
    }

    fn opacity(&self) -> f32 {
        1.0 - self.offset() / SLIDE
    }
}

#[derive(Default)]
pub(crate) struct NotificationCenter {
    entries: VecDeque<Notification>,
}

impl NotificationCenter {
    pub(crate) fn notify(&mut self, theme: Theme, text: String, side: NotificationSide) {
        self.entries.push_front(Notification {
            text,
            background: theme.colors.notification_surface,
            foreground: theme.colors.notification_text,
            side,
            elapsed: 0.0,
            measured: None,
        });
    }

    pub(crate) fn layout(&mut self, viewport: Size, measurer: &impl TextMeasurer) {
        let width = MAX_WIDTH.min((viewport.width - EDGE * 2.0).max(1.0));
        for notification in &mut self.entries {
            if notification
                .measured
                .is_none_or(|(measured_width, _)| measured_width != width)
            {
                let text = measurer.measure_text(
                    &notification.text,
                    nivora_platform::TextStyle::new(FONT_SIZE),
                    Some((width - PADDING_X * 2.0).max(1.0)),
                );
                notification.measured = Some((width, text.height + PADDING_Y * 2.0));
            }
        }
    }

    pub(crate) fn advance(&mut self, delta: Duration) -> bool {
        for notification in &mut self.entries {
            if notification.measured.is_some() {
                notification.elapsed += delta.as_secs_f32();
            }
        }
        self.entries
            .retain(|notification| notification.elapsed < TOTAL);
        !self.entries.is_empty()
    }

    pub(crate) fn paint(&self, frame: &mut Frame) {
        let mut left_y = TOP;
        let mut right_y = TOP;
        for notification in &self.entries {
            // Notifications queued after layout become visible on the next
            // layout pass. Until then they neither paint nor consume their lifetime.
            let Some((width, height)) = notification.measured else {
                continue;
            };
            let margin = EDGE.min((frame.size.width - width).max(0.0) / 2.0);
            let (x, y) = match notification.side {
                NotificationSide::Left => {
                    let x = margin - notification.offset();
                    let y = left_y;
                    left_y += height + GAP;
                    (x, y)
                }
                NotificationSide::Right => {
                    let x = frame.size.width - margin - width + notification.offset();
                    let y = right_y;
                    right_y += height + GAP;
                    (x, y)
                }
            };
            let opacity = notification.opacity();
            let rect = Rect {
                x,
                y,
                width,
                height,
            };
            frame.commands.push(DrawCommand::FillRoundedRect {
                rect,
                color: Color {
                    a: (f32::from(notification.background.a) * opacity).round() as u8,
                    ..notification.background
                },
                radius: 14.0,
            });
            frame.commands.push(DrawCommand::Text {
                bounds: Rect {
                    x: x + PADDING_X,
                    y: y + PADDING_Y,
                    width: width - PADDING_X * 2.0,
                    height: height - PADDING_Y * 2.0,
                },
                text: notification.text.clone(),
                font_size: FONT_SIZE,
                color: Color {
                    a: (255.0 * opacity).round() as u8,
                    ..notification.foreground
                },
                align: TextAlign::Start,
                font: FontRole::Body,
            });
        }
    }
}
