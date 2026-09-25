use super::*;
use nivora_platform::{DrawCommand, FontRole, Frame};

fn slider_pointer_rect(rect: Rect, value: f32) -> Rect {
    Rect {
        x: rect.x + (rect.width - 26.0) * value,
        y: rect.y + (rect.height - 26.0) / 2.0,
        width: 26.0,
        height: 26.0,
    }
}

fn blend_color(from: Color, to: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let blend = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: blend(from.a, to.a),
    }
}

fn intersect(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Rect {
        x,
        y,
        width: (a.x + a.width).min(b.x + b.width).max(x) - x,
        height: (a.y + a.height).min(b.y + b.height).max(y) - y,
    }
}

fn reaches_clip(rect: Rect, clip: Rect) -> bool {
    const SHADOW_MARGIN: f32 = 12.0;
    clip.width > 0.0
        && clip.height > 0.0
        && rect.x - SHADOW_MARGIN < clip.x + clip.width
        && rect.x + rect.width + SHADOW_MARGIN > clip.x
        && rect.y - SHADOW_MARGIN < clip.y + clip.height
        && rect.y + rect.height + SHADOW_MARGIN > clip.y
}

impl<Action> Ui<Action> {
    pub fn rect(&self, id: WidgetId) -> Option<Rect> {
        self.widget(id).map(|widget| widget.rect)
    }

    pub fn frame(&self) -> Frame {
        let mut frame = Frame {
            size: self.viewport,
            commands: Vec::new(),
        };
        self.paint(self.root, None, &mut frame.commands);
        frame
    }

    fn paint(&self, id: WidgetId, clip: Option<Rect>, commands: &mut Vec<DrawCommand>) {
        let widget = &self.widgets[id.0];
        if !widget.visible {
            return;
        }
        let rect = widget.rect;
        if widget.children.is_empty()
            && self.focused != Some(id)
            && clip.is_some_and(|clip| !reaches_clip(rect, clip))
        {
            return;
        }
        let enabled = self.is_enabled_in_tree(id);
        if widget.appearance.idle_shadow && self.focused != Some(id) {
            commands.push(DrawCommand::BoxShadow {
                rect,
                color: Color {
                    a: 64,
                    ..Color::rgb(0, 0, 0)
                },
                radius: widget.appearance.corner_radius,
                blur: 10.0,
                offset_y: 2.0,
            });
        }
        let background = if !enabled {
            widget
                .appearance
                .disabled_background
                .or(widget.appearance.background)
        } else if self.focused == Some(id) && self.focus_visible {
            widget
                .appearance
                .focus_background
                .or(widget.appearance.background)
        } else if self.hovered == Some(id) {
            widget
                .appearance
                .hover_background
                .or(widget.appearance.background)
        } else {
            widget.appearance.background
        };
        if let Some(color) = background {
            if widget.appearance.corner_radius > 0.0 {
                commands.push(DrawCommand::FillRoundedRect {
                    rect,
                    color,
                    radius: widget.appearance.corner_radius,
                });
            } else {
                commands.push(DrawCommand::FillRect { rect, color });
            }
        }
        if widget.appearance.border_width > 0.0 {
            let color = if enabled {
                widget.appearance.border_color
            } else {
                widget
                    .appearance
                    .disabled_border_color
                    .or(widget.appearance.border_color)
            };
            if let Some(color) = color {
                commands.push(DrawCommand::StrokeRoundedRect {
                    rect,
                    color,
                    width: widget.appearance.border_width,
                    radius: widget.appearance.corner_radius,
                });
            }
        }
        if self.pressed == Some(id) && !matches!(widget.kind, WidgetKind::Slider { .. }) {
            commands.push(DrawCommand::FillRoundedRect {
                rect,
                color: Color {
                    a: 28,
                    ..widget.appearance.focus_ring
                },
                radius: widget.appearance.corner_radius.max(4.0),
            });
        }
        if let Some(motion) = self.click_motion.as_ref().filter(|motion| motion.id == id) {
            let mut color = widget.appearance.focus_ring;
            color.a = (38.0 * motion.opacity()).round() as u8;
            commands.push(DrawCommand::FillRoundedRect {
                rect,
                color,
                radius: widget.appearance.corner_radius.max(4.0),
            });
        }
        if let Some(color) = widget.appearance.selection_bar {
            commands.push(DrawCommand::FillRect {
                rect: Rect {
                    x: rect.x + 8.0,
                    y: rect.y + 9.0,
                    width: 4.0,
                    height: (rect.height - 18.0).max(0.0),
                },
                color,
            });
        }
        if let Some(text) = widget
            .kind
            .text()
            .filter(|text| !text.is_empty())
            .filter(|_| {
                !matches!(widget.kind, WidgetKind::PromptHint { .. })
                    && !widget.kind.is_text_input()
            })
        {
            let bounds = self.text_bounds(id);
            let color = if enabled {
                match &widget.kind {
                    WidgetKind::Choice { selected: true, .. } => widget
                        .appearance
                        .selection_color
                        .unwrap_or(widget.appearance.foreground),
                    _ => widget.appearance.foreground,
                }
            } else {
                widget.appearance.disabled_foreground.unwrap_or(Color {
                    a: widget.appearance.foreground.a / 2,
                    ..widget.appearance.foreground
                })
            };
            if let Some(marquee) = self.marquee.as_ref().filter(|marquee| marquee.id == id) {
                let offset = marquee.offset();
                let text_bounds = Rect {
                    x: bounds.x - offset,
                    width: marquee.full_width + 1.0,
                    ..bounds
                };
                commands.push(DrawCommand::PushClip { rect: bounds });
                commands.push(DrawCommand::Text {
                    bounds: text_bounds,
                    text: text.to_owned(),
                    font_size: widget.appearance.font_size,
                    align: widget.appearance.text_align,
                    font: widget.appearance.font,
                    color,
                });
                if offset > 0.0 {
                    commands.push(DrawCommand::Text {
                        bounds: Rect {
                            x: text_bounds.x + marquee.full_width + 50.0,
                            ..text_bounds
                        },
                        text: text.to_owned(),
                        font_size: widget.appearance.font_size,
                        align: widget.appearance.text_align,
                        font: widget.appearance.font,
                        color,
                    });
                }
                commands.push(DrawCommand::PopClip);
            } else {
                commands.push(DrawCommand::Text {
                    bounds,
                    text: widget.display_text.as_deref().unwrap_or(text).to_owned(),
                    font_size: widget.appearance.font_size,
                    align: widget.appearance.text_align,
                    font: widget.appearance.font,
                    color,
                });
            }
        }
        match &widget.kind {
            #[cfg(feature = "text-input")]
            WidgetKind::TextInput { .. } => self.paint_text_input(id, commands),
            WidgetKind::Spinner { size } => {
                let height = rect.width.min(rect.height);
                let count = size.bar_count();
                let (gap, width_multiplier) = match size {
                    crate::SpinnerSize::Normal => (0.2, 0.06),
                    crate::SpinnerSize::Large => (0.207, 0.034),
                };
                let stroke = height * width_multiplier;
                let inner = height * gap - stroke * 0.5;
                let outer = height * (0.5 - gap) + stroke * 0.5;
                let center = rect.center();
                let first = (self.spinner_phase * count as f32).floor() as usize;
                let base = f32::from(widget.appearance.foreground.a) / 255.0;
                for index in 0..count {
                    let angle = (first + index) as f32 * std::f32::consts::TAU / count as f32;
                    let (sin, cos) = angle.sin_cos();
                    let mut color = widget.appearance.foreground;
                    color.a = (255.0 * (index as f32 / count as f32).max(base)).round() as u8;
                    commands.push(DrawCommand::StrokeLine {
                        from: Point {
                            x: center.x + inner * cos,
                            y: center.y + inner * sin,
                        },
                        to: Point {
                            x: center.x + outer * cos,
                            y: center.y + outer * sin,
                        },
                        color,
                        width: stroke,
                    });
                }
            }
            WidgetKind::PromptHint { icon, label, .. } => {
                let color = widget.appearance.foreground;
                commands.push(DrawCommand::Text {
                    bounds: Rect {
                        x: rect.x + 16.0,
                        y: rect.y + 4.0,
                        width: 28.0,
                        height: rect.height - 8.0,
                    },
                    text: icon.to_string(),
                    font_size: 25.5,
                    color,
                    align: nivora_platform::TextAlign::Center,
                    font: FontRole::PromptIcon,
                });
                commands.push(DrawCommand::Text {
                    bounds: Rect {
                        x: rect.x + 52.0,
                        y: rect.y + 5.0,
                        width: (rect.width - 68.0).max(0.0),
                        height: rect.height - 10.0,
                    },
                    text: label.clone(),
                    font_size: widget.appearance.font_size,
                    color,
                    align: widget.appearance.text_align,
                    font: widget.appearance.font,
                });
            }
            WidgetKind::Choice { selected, .. } => {
                let indicator = Rect {
                    x: rect.x + rect.width - 44.0,
                    y: rect.y + (rect.height - 28.0) / 2.0,
                    width: 28.0,
                    height: 28.0,
                };
                if *selected {
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: indicator,
                        color: widget
                            .appearance
                            .selection_color
                            .unwrap_or(widget.appearance.focus_ring),
                        radius: 14.0,
                    });
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            x: indicator.x + 9.0,
                            y: indicator.y + 9.0,
                            width: 10.0,
                            height: 10.0,
                        },
                        color: widget
                            .appearance
                            .selection_mark_color
                            .unwrap_or(Color::WHITE),
                        radius: 5.0,
                    });
                } else {
                    commands.push(DrawCommand::StrokeRoundedRect {
                        rect: indicator,
                        color: widget
                            .appearance
                            .border_color
                            .unwrap_or(widget.appearance.foreground),
                        width: 1.5,
                        radius: 14.0,
                    });
                }
            }
            WidgetKind::Toggle { checked, .. } => {
                let position = self
                    .toggle_motion
                    .as_ref()
                    .filter(|motion| motion.id == id)
                    .map_or(f32::from(*checked as u8), ToggleMotion::value);
                let track = Rect {
                    x: rect.x + rect.width - 64.0,
                    y: rect.y + (rect.height - 24.0) / 2.0,
                    width: 48.0,
                    height: 24.0,
                };
                commands.push(DrawCommand::FillRoundedRect {
                    rect: track,
                    color: blend_color(
                        widget
                            .appearance
                            .border_color
                            .unwrap_or(widget.appearance.foreground),
                        widget
                            .appearance
                            .selection_color
                            .unwrap_or(widget.appearance.focus_ring),
                        position,
                    ),
                    radius: 12.0,
                });
                commands.push(DrawCommand::FillRoundedRect {
                    rect: Rect {
                        x: track.x + 3.0 + 24.0 * position,
                        y: track.y + 3.0,
                        width: 18.0,
                        height: 18.0,
                    },
                    color: widget
                        .appearance
                        .selection_mark_color
                        .unwrap_or(Color::WHITE),
                    radius: 9.0,
                });
            }
            WidgetKind::Checkbox { checked, .. } => {
                let square = Rect {
                    x: rect.x + 16.0,
                    y: rect.y + (rect.height - 28.0) / 2.0,
                    width: 28.0,
                    height: 28.0,
                };
                if *checked {
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: square,
                        color: widget
                            .appearance
                            .selection_color
                            .unwrap_or(widget.appearance.focus_ring),
                        radius: 3.0,
                    });
                    let mark = widget
                        .appearance
                        .selection_mark_color
                        .unwrap_or(Color::WHITE);
                    commands.push(DrawCommand::StrokeLine {
                        from: Point {
                            x: square.x + 6.0,
                            y: square.y + 14.0,
                        },
                        to: Point {
                            x: square.x + 12.0,
                            y: square.y + 20.0,
                        },
                        color: mark,
                        width: 2.5,
                    });
                    commands.push(DrawCommand::StrokeLine {
                        from: Point {
                            x: square.x + 12.0,
                            y: square.y + 20.0,
                        },
                        to: Point {
                            x: square.x + 22.0,
                            y: square.y + 8.0,
                        },
                        color: mark,
                        width: 2.5,
                    });
                } else {
                    commands.push(DrawCommand::StrokeRoundedRect {
                        rect: square,
                        color: widget
                            .appearance
                            .border_color
                            .unwrap_or(widget.appearance.foreground),
                        width: 1.5,
                        radius: 3.0,
                    });
                }
            }
            WidgetKind::Progress { value } => {
                let track = Rect {
                    x: rect.x,
                    y: rect.y + (rect.height - 8.0) / 2.0,
                    width: rect.width,
                    height: 8.0,
                };
                commands.push(DrawCommand::FillRoundedRect {
                    rect: track,
                    color: widget
                        .appearance
                        .border_color
                        .unwrap_or(widget.appearance.foreground),
                    radius: 4.0,
                });
                if *value > 0.0 {
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            width: track.width * value,
                            ..track
                        },
                        color: widget
                            .appearance
                            .selection_color
                            .unwrap_or(widget.appearance.focus_ring),
                        radius: 4.0,
                    });
                }
            }
            WidgetKind::ListItem { icon, .. } => {
                if let Some(asset) = icon {
                    let side = widget.list_item_icon_size();
                    commands.push(DrawCommand::Image {
                        rect: Rect {
                            x: rect.x + 12.0,
                            y: rect.y + (rect.height - side) / 2.0,
                            width: side,
                            height: side,
                        },
                        asset: asset.clone(),
                        options: nivora_platform::ImageOptions::default(),
                    });
                }
                if let Some(color) = widget.appearance.separator_color {
                    commands.push(DrawCommand::StrokeLine {
                        from: Point {
                            x: rect.x + 12.0,
                            y: rect.y + rect.height - 0.5,
                        },
                        to: Point {
                            x: rect.x + (rect.width - 12.0).max(12.0),
                            y: rect.y + rect.height - 0.5,
                        },
                        color,
                        width: 1.0,
                    });
                }
            }
            WidgetKind::SelectorCell { detail, .. } => {
                commands.push(DrawCommand::Text {
                    bounds: Rect {
                        x: rect.x + rect.width * 0.55,
                        y: rect.y
                            + ((rect.height - widget.appearance.font_size * 1.25) * 0.5).max(0.0),
                        width: (rect.width * 0.45 - 16.0).max(0.0),
                        height: (widget.appearance.font_size * 1.25).min(rect.height),
                    },
                    text: detail.clone(),
                    font_size: widget.appearance.font_size,
                    color: widget
                        .appearance
                        .detail_on_color
                        .unwrap_or(widget.appearance.foreground),
                    align: nivora_platform::TextAlign::End,
                    font: FontRole::Body,
                });
            }
            WidgetKind::Slider { value, .. } => {
                if let Some(colors) = widget.appearance.slider_colors {
                    let slider = themed_slider_track(rect);
                    let line = Rect {
                        x: slider.x + 13.0,
                        y: slider.y + (slider.height - 5.0) / 2.0,
                        width: (slider.width - 26.0).max(0.0),
                        height: 5.0,
                    };
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            width: line.width * *value,
                            ..line
                        },
                        color: colors.filled,
                        radius: 2.5,
                    });
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            x: line.x + line.width * *value,
                            width: line.width * (1.0 - *value),
                            ..line
                        },
                        color: colors.empty,
                        radius: 2.5,
                    });
                    let pointer = slider_pointer_rect(slider, *value);
                    if self.pressed == Some(id) {
                        commands.push(DrawCommand::FillRoundedRect {
                            rect: Rect {
                                x: pointer.x - 6.0,
                                y: pointer.y - 6.0,
                                width: pointer.width + 12.0,
                                height: pointer.height + 12.0,
                            },
                            color: Color {
                                a: 38,
                                ..widget.appearance.focus_ring
                            },
                            radius: 19.0,
                        });
                    }
                    commands.push(DrawCommand::BoxShadow {
                        rect: pointer,
                        color: Color {
                            a: if self.focused == Some(id) && self.focus_visible {
                                36
                            } else {
                                24
                            },
                            ..Color::rgb(0, 0, 0)
                        },
                        radius: 13.0,
                        blur: 5.0,
                        offset_y: 1.0,
                    });
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: pointer,
                        color: colors.pointer,
                        radius: 13.0,
                    });
                    commands.push(DrawCommand::StrokeRoundedRect {
                        rect: pointer,
                        color: colors.border,
                        width: 1.5,
                        radius: 13.0,
                    });
                } else {
                    let track = Rect {
                        x: rect.x + 12.0,
                        y: rect.y + rect.height - 16.0,
                        width: (rect.width - 24.0).max(0.0),
                        height: 4.0,
                    };
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: track,
                        color: Color {
                            a: 96,
                            ..widget.appearance.foreground
                        },
                        radius: 2.0,
                    });
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            width: track.width * value,
                            ..track
                        },
                        color: widget.appearance.focus_ring,
                        radius: 2.0,
                    });
                    commands.push(DrawCommand::FillRoundedRect {
                        rect: Rect {
                            x: track.x + track.width * value - 6.0,
                            y: track.y - 4.0,
                            width: 12.0,
                            height: 12.0,
                        },
                        color: widget.appearance.foreground,
                        radius: 6.0,
                    });
                }
            }
            _ => {}
        }
        if let WidgetKind::Image { asset, options } = &widget.kind {
            commands.push(DrawCommand::Image {
                rect,
                asset: asset.clone(),
                options: *options,
            });
        }
        if self.focused == Some(id) && self.focus_visible {
            let mut focus_rect = rect;
            let outset = widget.appearance.focus_outset;
            focus_rect.x -= outset;
            focus_rect.y -= outset;
            focus_rect.width += outset * 2.0;
            focus_rect.height += outset * 2.0;
            if let Some(shake) = self.focus_shake.as_ref().filter(|shake| shake.id == id) {
                let offset = shake.offset();
                focus_rect.x += offset.x;
                focus_rect.y += offset.y;
            }
            let mut focus_color = widget.appearance.focus_ring;
            focus_color.a =
                (f32::from(focus_color.a) * (1.0 - (1.0 - self.focus_fade).powi(2))).round() as u8;
            commands.push(DrawCommand::BoxShadow {
                rect: focus_rect,
                color: Color {
                    a: (18.0 * (1.0 - (1.0 - self.focus_fade).powi(2))).round() as u8,
                    ..Color::rgb(0, 0, 0)
                },
                radius: widget.appearance.corner_radius,
                blur: 7.0,
                offset_y: 1.0,
            });
            if let Some(mut glow) = widget
                .appearance
                .focus_glow
                .filter(|_| self.animations_enabled)
            {
                glow.a =
                    (f32::from(glow.a) * (1.0 - (1.0 - self.focus_fade).powi(2))).round() as u8;
                commands.push(DrawCommand::FocusRing {
                    rect: focus_rect,
                    base: focus_color,
                    glow,
                    width: widget.appearance.focus_ring_width,
                    radius: widget.appearance.corner_radius,
                    gradient: Point {
                        x: (self.focus_phase / 0.375).cos().mul_add(0.5, 0.5),
                        y: (self.focus_phase / 0.375).sin().mul_add(0.5, 0.5),
                    },
                });
            } else if widget.appearance.corner_radius > 0.0 {
                commands.push(DrawCommand::StrokeRoundedRect {
                    rect: focus_rect,
                    color: focus_color,
                    width: widget.appearance.focus_ring_width,
                    radius: widget.appearance.corner_radius,
                });
            } else {
                commands.push(DrawCommand::StrokeRect {
                    rect: focus_rect,
                    color: focus_color,
                    width: widget.appearance.focus_ring_width,
                });
            }
        }
        let clipped = matches!(
            widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        );
        let child_clip = if clipped {
            Some(clip.map_or(rect, |parent| intersect(parent, rect)))
        } else {
            clip
        };
        if clipped {
            commands.push(DrawCommand::PushClip { rect });
        }
        for child in &widget.children {
            self.paint(*child, child_clip, commands);
        }
        if clipped {
            commands.push(DrawCommand::PopClip);
            if let Some(bar) = self.scrollbar(id) {
                let dragging = self.scrollbar_drag.is_some_and(|drag| drag.id == id);
                commands.push(DrawCommand::FillRoundedRect {
                    rect: bar.thumb,
                    color: Color {
                        a: if dragging { 230 } else { 148 },
                        ..widget.appearance.foreground
                    },
                    radius: 3.0,
                });
            }
        }
    }

    pub(super) fn hit_test(&self, id: WidgetId, point: Point) -> Option<WidgetId> {
        let widget = &self.widgets[id.0];
        if !widget.visible {
            return None;
        }
        if matches!(
            widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) && !widget.rect.contains(point)
        {
            return None;
        }
        for child in widget.children.iter().rev() {
            if let Some(hit) = self.hit_test(*child, point) {
                return Some(hit);
            }
        }
        (self.is_focus_candidate(id) && widget.rect.contains(point)).then_some(id)
    }

    pub(super) fn scroll_at(&self, point: Point) -> Option<WidgetId> {
        self.scroll_at_in(self.root, point)
    }

    fn scroll_at_in(&self, id: WidgetId, point: Point) -> Option<WidgetId> {
        let widget = &self.widgets[id.0];
        if !widget.visible || !widget.enabled {
            return None;
        }
        let scroll = matches!(
            widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        );
        if scroll && !widget.rect.contains(point) {
            return None;
        }
        widget
            .children
            .iter()
            .rev()
            .find_map(|&child| self.scroll_at_in(child, point))
            .or_else(|| (scroll && widget.rect.contains(point)).then_some(id))
    }
}
