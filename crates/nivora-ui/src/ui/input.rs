use super::*;
use nivora_platform::{InputEvent, Key};

impl<Action: Clone> Ui<Action> {
    /// Returns an action when a control is activated or its value changes.
    pub fn handle(&mut self, event: InputEvent) -> Option<Action> {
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
                let id = self.hit_test(self.root, point);
                self.pointer = Some(PointerGesture {
                    start: point,
                    last: point,
                    scroll: self.scroll_at(point),
                    dragging: false,
                });
                if let Some(id) = id {
                    let _ = self.focus(id);
                    self.focus_visible = false;
                } else {
                    self.clear_focus();
                }
                self.pressed = id;
                id.and_then(|id| self.set_slider_from_point(id, point.x))
            }
            InputEvent::PointerUp(point) => {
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
                if let Some(id) = self.pressed
                    && matches!(self.widgets[id.0].kind, WidgetKind::Slider { .. })
                {
                    return self.set_slider_from_point(id, point.x);
                }
                if let Some(gesture) = &mut self.pointer {
                    let distance = (point.y - gesture.start.y).abs();
                    let was_dragging = gesture.dragging;
                    if gesture.scroll.is_some() && (was_dragging || distance >= 6.0) {
                        gesture.dragging = true;
                        let delta = if was_dragging {
                            gesture.last.y - point.y
                        } else {
                            gesture.start.y - point.y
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
            _ => None,
        }
    }

    fn move_focus(&mut self, direction: Key) {
        let Some(current) = self.focused else { return };
        let from = self.widgets[current.0].rect.center();
        let mut best: Option<(WidgetId, f32)> = None;
        for (index, widget) in self.widgets.iter().enumerate() {
            if index == current.0 || !self.is_focus_candidate(WidgetId(index)) {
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
                best = Some((WidgetId(index), score));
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
            if matches!(self.widgets[parent.0].kind, WidgetKind::Scroll { .. }) {
                let view = self.widgets[parent.0].rect;
                let target = self.widgets[id.0].rect;
                let delta = if target.y < view.y {
                    target.y - view.y
                } else if target.y + target.height > view.y + view.height {
                    target.y + target.height - view.y - view.height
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
