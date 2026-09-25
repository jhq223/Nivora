use super::*;
use crate::LayoutSize;
use nivora_platform::TextMeasurer;
use taffy::prelude::{AvailableSpace, Dimension, NodeId};
use taffy::style::LengthPercentageAuto;

impl<Action> Ui<Action> {
    pub fn layout(&mut self, viewport: Size, measurer: &impl TextMeasurer) -> Result<(), UiError> {
        let viewport_changed = self.viewport != viewport;
        if !viewport_changed && !self.layout_dirty {
            self.refresh_marquee();
            return Ok(());
        }
        self.viewport = viewport;
        let root_node = self.widgets[self.root.0].layout_node;
        let mut root_style = self.tree.style(root_node)?.clone();
        root_style.size = LayoutSize {
            width: Dimension::length(viewport.width),
            height: Dimension::length(viewport.height),
        };
        if self.tree.style(root_node)? != &root_style {
            self.tree.set_style(root_node, root_style)?;
        }
        let scroll_contents: Vec<(WidgetId, WidgetId)> = self
            .widgets
            .iter()
            .enumerate()
            .filter_map(|(index, widget)| {
                if matches!(
                    widget.kind,
                    WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
                ) && widget.visible
                {
                    widget
                        .children
                        .first()
                        .copied()
                        .map(|child| (WidgetId(index, self.root.1), child))
                } else {
                    None
                }
            })
            .collect();
        for &(_, content) in &scroll_contents {
            if self.widgets[content.0].visible {
                let widget = &self.widgets[content.0];
                if self.tree.style(widget.layout_node)? != &widget.style {
                    self.tree
                        .set_style(widget.layout_node, widget.style.clone())?;
                }
            }
        }
        self.compute_layout_node(
            root_node,
            LayoutSize {
                width: AvailableSpace::Definite(viewport.width),
                height: AvailableSpace::Definite(viewport.height),
            },
            measurer,
        )?;
        for (scroll, content) in scroll_contents {
            if !self.widgets[content.0].visible {
                continue;
            }
            let view = self.tree.layout(self.widgets[scroll.0].layout_node)?.size;
            let horizontal = self.scroll_horizontal(scroll);
            let content_node = self.widgets[content.0].layout_node;
            self.compute_layout_node(
                content_node,
                LayoutSize {
                    width: if horizontal {
                        AvailableSpace::MaxContent
                    } else {
                        AvailableSpace::Definite(view.width)
                    },
                    height: if horizontal {
                        AvailableSpace::Definite(view.height)
                    } else {
                        AvailableSpace::MaxContent
                    },
                },
                measurer,
            )?;
            let content_size = self.tree.layout(content_node)?.size;
            let mut content_style = self.widgets[content.0].style.clone();
            if horizontal {
                content_style.min_size.width = LengthPercentageAuto::length(content_size.width);
            } else {
                content_style.min_size.height = LengthPercentageAuto::length(content_size.height);
            }
            if self.tree.style(content_node)? != &content_style {
                self.tree.set_style(content_node, content_style)?;
            }
        }
        self.compute_layout_node(
            root_node,
            LayoutSize {
                width: AvailableSpace::Definite(viewport.width),
                height: AvailableSpace::Definite(viewport.height),
            },
            measurer,
        )?;
        self.clamp_scroll_offsets()?;
        self.update_rects(self.root, Point::default())?;
        if let Some(focused) = self.focused {
            self.ensure_focus_visible(focused);
        }
        self.layout_dirty = false;
        self.refresh_text_display(measurer);
        #[cfg(feature = "text-input")]
        self.refresh_text_inputs(measurer);
        self.marquee_checked = None;
        self.refresh_marquee();
        Ok(())
    }

    fn compute_layout_node(
        &mut self,
        node: NodeId,
        available: LayoutSize<AvailableSpace>,
        measurer: &impl TextMeasurer,
    ) -> Result<(), UiError> {
        let widgets = &self.widgets;
        self.tree.compute_layout_with_measure(
            node,
            available,
            |inputs, _node, context, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, available| {
                        if let (Some(width), Some(height)) = (known.width, known.height) {
                            return LayoutSize { width, height };
                        }
                        let measured = context
                            .and_then(|id| widgets.get(id.0))
                            .filter(|widget| widget.kind.text().is_some())
                            .map(|widget| {
                                let max_width = match available.width {
                                    AvailableSpace::Definite(width)
                                        if widget.appearance.text_flow != TextFlow::SingleLine =>
                                    {
                                        Some(width)
                                    }
                                    _ => None,
                                };
                                widget.measure_text(measurer, max_width)
                            })
                            .unwrap_or_default();
                        LayoutSize {
                            width: known.width.unwrap_or(measured.width),
                            height: known.height.unwrap_or(measured.height),
                        }
                    },
                )
            },
        )?;
        Ok(())
    }

    fn clamp_scroll_offsets(&mut self) -> Result<(), UiError> {
        for index in 0..self.widgets.len() {
            let widget = &self.widgets[index];
            if !matches!(
                widget.kind,
                WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
            ) {
                continue;
            }
            let horizontal = self.scroll_horizontal(WidgetId(index, self.root.1));
            let size = self.tree.layout(widget.layout_node)?.size;
            let view_height = if horizontal { size.width } else { size.height };
            let content_height = match widget.children.first() {
                Some(child) => {
                    let size = self.tree.layout(self.widgets[child.0].layout_node)?.size;
                    if horizontal { size.width } else { size.height }
                }
                None => 0.0,
            };
            if let WidgetKind::Scroll { offset_y }
            | WidgetKind::HorizontalScroll { offset_x: offset_y } = &mut self.widgets[index].kind
            {
                *offset_y = offset_y.clamp(0.0, (content_height - view_height).max(0.0));
            }
        }
        Ok(())
    }

    fn update_rects(&mut self, id: WidgetId, origin: Point) -> Result<(), UiError> {
        let widget = &self.widgets[id.0];
        let layout = self.tree.layout(widget.layout_node)?;
        let rect = Rect {
            x: origin.x + layout.location.x,
            y: origin.y + layout.location.y,
            width: layout.size.width,
            height: layout.size.height,
        };
        self.widgets[id.0].rect = rect;
        let child_origin = match &self.widgets[id.0].kind {
            WidgetKind::HorizontalScroll { offset_x } => Point {
                x: rect.x - *offset_x,
                y: rect.y,
            },
            WidgetKind::Scroll { offset_y } => Point {
                x: rect.x,
                y: rect.y - *offset_y,
            },
            _ => Point {
                x: rect.x,
                y: rect.y,
            },
        };
        for index in 0..self.widgets[id.0].children.len() {
            let child = self.widgets[id.0].children[index];
            self.update_rects(child, child_origin)?;
        }
        Ok(())
    }

    pub fn scroll_by(&mut self, id: WidgetId, delta_y: f32) -> Result<(), UiError> {
        let offset = self.scroll_offset(id).unwrap_or(0.0);
        self.set_scroll_offset(id, offset + delta_y)
    }

    /// Sets the offset on this container's axis, clamped to the laid-out content.
    pub fn set_scroll_offset(&mut self, id: WidgetId, offset: f32) -> Result<(), UiError> {
        let widget = self.widget(id).ok_or(UiError::UnknownWidget(id))?;
        if !matches!(
            widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a scroll container",
            });
        }
        if !offset.is_finite() {
            return Err(UiError::InvalidWidgetValue {
                property: "scroll_offset",
            });
        }
        let rect = widget.rect;
        let horizontal = self.scroll_horizontal(id);
        let content_height = widget.children.first().map_or(0.0, |child| {
            let rect = self.widgets[child.0].rect;
            if horizontal { rect.width } else { rect.height }
        });
        let view_extent = if horizontal { rect.width } else { rect.height };
        let offset = offset.clamp(0.0, (content_height - view_extent).max(0.0));
        if let WidgetKind::Scroll { offset_y }
        | WidgetKind::HorizontalScroll { offset_x: offset_y } = &mut self.widgets[id.0].kind
        {
            if *offset_y == offset {
                return Ok(());
            }
            *offset_y = offset;
        }
        for index in 0..self.widgets[id.0].children.len() {
            let child = self.widgets[id.0].children[index];
            self.update_rects(
                child,
                Point {
                    x: rect.x - if horizontal { offset } else { 0.0 },
                    y: rect.y - if horizontal { 0.0 } else { offset },
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn scrollbar(&self, id: WidgetId) -> Option<Scrollbar> {
        let widget = &self.widgets[id.0];
        let offset_y = self.scroll_offset(id)?;
        let horizontal = self.scroll_horizontal(id);
        let actual = widget.rect;
        let rect = if horizontal {
            Rect {
                x: actual.y,
                y: actual.x,
                width: actual.height,
                height: actual.width,
            }
        } else {
            actual
        };
        let content = self.widgets[widget.children.first()?.0].rect;
        let content_height = if horizontal {
            content.width
        } else {
            content.height
        };
        if !widget.appearance.scroll_indicator
            || content_height <= rect.height + 1.0
            || rect.height < 48.0
            || rect.width < 20.0
        {
            return None;
        }
        let track = Rect {
            x: rect.x + rect.width - 20.0,
            y: rect.y + 8.0,
            width: 20.0,
            height: rect.height - 16.0,
        };
        let thumb_height = (track.height * rect.height / content_height).clamp(24.0, track.height);
        let max_offset = content_height - rect.height;
        let progress = (offset_y / max_offset).clamp(0.0, 1.0);
        let thumb = Rect {
            x: rect.x + rect.width - 10.0,
            y: track.y + (track.height - thumb_height) * progress,
            width: 6.0,
            height: thumb_height,
        };
        let transpose = |r: Rect| {
            if horizontal {
                Rect {
                    x: r.y,
                    y: r.x,
                    width: r.height,
                    height: r.width,
                }
            } else {
                r
            }
        };
        Some(Scrollbar {
            horizontal,
            track: transpose(track),
            thumb: transpose(thumb),
            max_offset,
        })
    }

    pub fn scroll_offset(&self, id: WidgetId) -> Option<f32> {
        match &self.widget(id)?.kind {
            WidgetKind::Scroll { offset_y }
            | WidgetKind::HorizontalScroll { offset_x: offset_y } => Some(*offset_y),
            _ => None,
        }
    }

    pub(super) fn scroll_horizontal(&self, id: WidgetId) -> bool {
        matches!(self.widgets[id.0].kind, WidgetKind::HorizontalScroll { .. })
    }
}
