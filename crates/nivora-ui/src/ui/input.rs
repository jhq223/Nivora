use super::*;
use nivora_platform::{InputEvent, Key};

impl<Action> Ui<Action> {
    pub(crate) fn handle_with_source(&mut self, event: InputEvent) -> Option<(WidgetId, Action)>
    where
        Action: Clone,
    {
        let source = match event {
            InputEvent::KeyDown(_) => self.focused,
            InputEvent::PointerDown(point) => self.hit_test(self.root, point),
            InputEvent::PointerUp(_) | InputEvent::PointerMove(_) => self.pressed,
            _ => None,
        };
        let action = self.handle(event)?;
        source.map(|source| (source, action))
    }

    /// Returns an action when a control is activated or its value changes.
    pub fn handle(&mut self, event: InputEvent) -> Option<Action>
    where
        Action: Clone,
    {
        if matches!(event, InputEvent::KeyDown(_)) {
            self.hovered = None;
        }
        match event {
            InputEvent::KeyDown(Key::Accept) => {
                self.focus_visible = true;
                if self.focused.is_none() {
                    if let Some(id) = self.first_focusable() {
                        let _ = self.focus(id);
                    }
                    return None;
                }
                self.focused.and_then(|id| self.activate(id))
            }
            InputEvent::KeyDown(Key::Up | Key::Down | Key::Left | Key::Right) => {
                self.focus_visible = true;
                if self.focused.is_none() {
                    if let Some(id) = self.first_focusable() {
                        let _ = self.focus(id);
                    }
                    return None;
                }
                if self.focus_navigation == FocusNavigation::Explicit {
                    return None;
                }
                if let InputEvent::KeyDown(key) = event {
                    if let Some(id) = self.focused {
                        let delta = match key {
                            Key::Left => Some(-1.0),
                            Key::Right => Some(1.0),
                            _ => None,
                        };
                        if let Some(delta) = delta
                            && matches!(self.widgets[id.0].kind, WidgetKind::Slider { .. })
                        {
                            return self.adjust_slider(id, delta);
                        }
                    }
                    self.move_focus(key);
                }
                None
            }
            InputEvent::PointerDown(point) => {
                self.hovered = self.hit_test(self.root, point);
                self.scrollbar_drag = None;
                if let Some(id) = self.scrollbar_at(self.root, point)
                    && let Some(bar) = self.scrollbar(id)
                {
                    let (position, start, extent) = if bar.horizontal {
                        (point.x, bar.thumb.x, bar.thumb.width)
                    } else {
                        (point.y, bar.thumb.y, bar.thumb.height)
                    };
                    let grab_y = if position >= start && position <= start + extent {
                        position - start
                    } else {
                        extent * 0.5
                    };
                    self.pressed = None;
                    self.pointer = None;
                    self.focus_visible = false;
                    self.scrollbar_drag = Some(ScrollbarDrag { id, grab_y });
                    self.drag_scrollbar(point);
                    return None;
                }
                let id = self.hit_test(self.root, point);
                self.pointer = Some(PointerGesture {
                    start: point,
                    last: point,
                    scroll: self.scroll_at(point),
                    dragging: false,
                });
                if let Some(id) = id {
                    let _ = self.focus(id);
                    #[cfg(feature = "text-input")]
                    self.place_text_cursor(id, point);
                    self.focus_visible = false;
                } else {
                    self.clear_focus();
                }
                self.pressed = id;
                id.and_then(|id| self.set_slider_from_point(id, point.x))
            }
            InputEvent::PointerUp(point) => {
                if self.scrollbar_drag.is_some() {
                    self.drag_scrollbar(point);
                    self.scrollbar_drag = None;
                    return None;
                }
                if self.pointer.take().is_some_and(|gesture| gesture.dragging) {
                    self.pressed = None;
                    return None;
                }
                let id = self.pressed.take()?;
                if self.hit_test(self.root, point) == Some(id)
                    && !matches!(self.widgets[id.0].kind, WidgetKind::Slider { .. })
                {
                    self.activate(id)
                } else {
                    None
                }
            }
            InputEvent::PointerMove(point) => {
                self.hovered = self.hit_test(self.root, point);
                if self.scrollbar_drag.is_some() {
                    self.drag_scrollbar(point);
                    return None;
                }
                if let Some(id) = self.pressed
                    && matches!(self.widgets[id.0].kind, WidgetKind::Slider { .. })
                {
                    return self.set_slider_from_point(id, point.x);
                }
                let horizontal = self
                    .pointer
                    .as_ref()
                    .and_then(|gesture| gesture.scroll)
                    .is_some_and(|id| self.scroll_horizontal(id));
                let coordinate = |point: Point| if horizontal { point.x } else { point.y };
                if let Some(gesture) = &mut self.pointer {
                    let distance = (coordinate(point) - coordinate(gesture.start)).abs();
                    let was_dragging = gesture.dragging;
                    if gesture.scroll.is_some() && (was_dragging || distance >= 6.0) {
                        gesture.dragging = true;
                        let delta = if was_dragging {
                            coordinate(gesture.last) - coordinate(point)
                        } else {
                            coordinate(gesture.start) - coordinate(point)
                        };
                        self.pressed = None;
                        let scroll = gesture.scroll;
                        gesture.last = point;
                        if let Some(scroll) = scroll {
                            let _ = self.scroll_by(scroll, delta);
                        }
                    } else {
                        gesture.last = point;
                    }
                }
                None
            }
            InputEvent::Scroll { position, delta_y } => {
                if let Some(id) = self.scroll_at(position) {
                    let _ = self.scroll_by(id, delta_y);
                }
                None
            }
            InputEvent::Scroll2D {
                position,
                delta_x,
                delta_y,
            } => {
                if let Some(id) = self.scroll_at(position) {
                    let delta = if self.scroll_horizontal(id) {
                        delta_x
                    } else {
                        delta_y
                    };
                    let _ = self.scroll_by(id, delta);
                }
                None
            }
            _ => None,
        }
    }

    pub(super) fn scrollbar_at(&self, id: WidgetId, point: Point) -> Option<WidgetId> {
        let widget = &self.widgets[id.0];
        if !widget.visible || !widget.enabled {
            return None;
        }
        if matches!(
            widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) {
            if !widget.rect.contains(point) {
                return None;
            }
            if self
                .scrollbar(id)
                .is_some_and(|bar| bar.track.contains(point))
            {
                return Some(id);
            }
        }
        widget
            .children
            .iter()
            .rev()
            .find_map(|&child| self.scrollbar_at(child, point))
    }

    fn drag_scrollbar(&mut self, point: Point) {
        let Some(drag) = self.scrollbar_drag else {
            return;
        };
        if !self.is_visible_in_tree(drag.id) || !self.is_enabled_in_tree(drag.id) {
            self.scrollbar_drag = None;
            return;
        }
        let Some(bar) = self.scrollbar(drag.id) else {
            self.scrollbar_drag = None;
            return;
        };
        let (position, start, travel) = if bar.horizontal {
            (point.x, bar.track.x, bar.track.width - bar.thumb.width)
        } else {
            (point.y, bar.track.y, bar.track.height - bar.thumb.height)
        };
        if travel > 0.0 {
            let progress = ((position - start - drag.grab_y) / travel).clamp(0.0, 1.0);
            let _ = self.set_scroll_offset(drag.id, progress * bar.max_offset);
        }
    }

    fn move_focus(&mut self, direction: Key) {
        let Some(current) = self.focused else { return };
        let from = self.widgets[current.0].rect.center();
        let mut best: Option<(WidgetId, f32)> = None;
        for (index, widget) in self.widgets.iter().enumerate() {
            if index == current.0 || !self.is_focus_candidate(WidgetId(index, self.root.1)) {
                continue;
            }
            let to = widget.rect.center();
            let (primary, secondary) = match direction {
                Key::Right => (to.x - from.x, to.y - from.y),
                Key::Left => (from.x - to.x, to.y - from.y),
                Key::Down => (to.y - from.y, to.x - from.x),
                Key::Up => (from.y - to.y, to.x - from.x),
                _ => return,
            };
            if primary <= 0.0 {
                continue;
            }
            let score = primary * primary + 4.0 * secondary * secondary;
            if best.is_none_or(|(_, best_score)| score < best_score) {
                best = Some((WidgetId(index, self.root.1), score));
            }
        }
        if let Some((id, _)) = best {
            let _ = self.focus(id);
        } else {
            self.shake_focus(current, direction);
        }
    }

    pub(super) fn ensure_focus_visible(&mut self, id: WidgetId) {
        let mut ancestor = self.widgets[id.0].parent;
        while let Some(parent) = ancestor {
            let next = self.widgets[parent.0].parent;
            if matches!(
                self.widgets[parent.0].kind,
                WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
            ) {
                let view = self.widgets[parent.0].rect;
                let target = self.widgets[id.0].rect;
                let (start, end, view_start, view_end) = if self.scroll_horizontal(parent) {
                    (
                        target.x,
                        target.x + target.width,
                        view.x,
                        view.x + view.width,
                    )
                } else {
                    (
                        target.y,
                        target.y + target.height,
                        view.y,
                        view.y + view.height,
                    )
                };
                let delta = if start < view_start {
                    start - view_start
                } else if end > view_end {
                    end - view_end
                } else {
                    0.0
                };
                if delta != 0.0 {
                    let _ = self.scroll_by(parent, delta);
                }
            }
            ancestor = next;
        }
    }
}
