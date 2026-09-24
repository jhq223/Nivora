use super::*;
use crate::LayoutSize;
use nivora_platform::TextMeasurer;
use taffy::prelude::{AvailableSpace, Dimension, NodeId};
use taffy::style::LengthPercentageAuto;

impl<Action: Clone> Ui<Action> {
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
        self.tree.set_style(root_node, root_style)?;
        let scroll_contents: Vec<(WidgetId, WidgetId)> = self
            .widgets
            .iter()
            .enumerate()
            .filter_map(|(index, widget)| {
                if matches!(widget.kind, WidgetKind::Scroll { .. }) && widget.visible {
                    widget
                        .children
                        .first()
                        .copied()
                        .map(|child| (WidgetId(index), child))
                } else {
                    None
                }
            })
            .collect();
        for &(_, content) in &scroll_contents {
            if self.widgets[content.0].visible {
                let widget = &self.widgets[content.0];
                self.tree
                    .set_style(widget.layout_node, widget.style.clone())?;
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
            let width = self
                .tree
                .layout(self.widgets[scroll.0].layout_node)?
                .size
                .width;
            let content_node = self.widgets[content.0].layout_node;
            self.compute_layout_node(
                content_node,
                LayoutSize {
                    width: AvailableSpace::Definite(width),
                    height: AvailableSpace::MaxContent,
                },
                measurer,
            )?;
            let content_height = self.tree.layout(content_node)?.size.height;
            let mut content_style = self.widgets[content.0].style.clone();
            content_style.min_size.height = LengthPercentageAuto::length(content_height);
            self.tree.set_style(content_node, content_style)?;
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
                        let measured = context
                            .and_then(|id| widgets.get(id.0))
                            .and_then(|widget| {
                                widget.kind.text().map(|text| {
                                    (
                                        text,
                                        widget.appearance.font_size,
                                        widget.appearance.text_flow,
                                    )
                                })
                            })
                            .map(|(text, size, flow)| {
                                let max_width = match available.width {
                                    AvailableSpace::Definite(width)
                                        if flow != TextFlow::SingleLine =>
                                    {
                                        Some(width)
                                    }
                                    _ => None,
                                };
                                measurer.measure_text(text, size, max_width)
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
            if !matches!(widget.kind, WidgetKind::Scroll { .. }) {
                continue;
            }
            let view_height = self.tree.layout(widget.layout_node)?.size.height;
            let content_height = match widget.children.first() {
                Some(child) => {
                    self.tree
                        .layout(self.widgets[child.0].layout_node)?
                        .size
                        .height
                }
                None => 0.0,
            };
            if let WidgetKind::Scroll { offset_y } = &mut self.widgets[index].kind {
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
        let children = widget.children.clone();
        self.widgets[id.0].rect = rect;
        let child_origin = match &self.widgets[id.0].kind {
            WidgetKind::Scroll { offset_y } => Point {
                x: rect.x,
                y: rect.y - *offset_y,
            },
            _ => Point {
                x: rect.x,
                y: rect.y,
            },
        };
        for child in children {
            self.update_rects(child, child_origin)?;
        }
        Ok(())
    }

    pub fn scroll_by(&mut self, id: WidgetId, delta_y: f32) -> Result<(), UiError> {
        let widget = self
            .widgets
            .get_mut(id.0)
            .ok_or(UiError::UnknownWidget(id))?;
        if let WidgetKind::Scroll { offset_y } = &mut widget.kind {
            *offset_y += delta_y;
            self.clamp_scroll_offsets()?;
            self.update_rects(self.root, Point::default())?;
        }
        Ok(())
    }

    pub fn scroll_offset(&self, id: WidgetId) -> Option<f32> {
        match &self.widgets.get(id.0)?.kind {
            WidgetKind::Scroll { offset_y } => Some(*offset_y),
            _ => None,
        }
    }
}
