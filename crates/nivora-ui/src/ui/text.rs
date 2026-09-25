use super::*;
use nivora_platform::{DrawCommand, TextInputEvent};

impl<Action> Ui<Action> {
    pub fn text_input_value(&self, id: WidgetId) -> Option<&str> {
        match &self.widget(id)?.kind {
            WidgetKind::TextInput { state, .. } => Some(state.value()),
            _ => None,
        }
    }
    pub fn set_text_input_value(
        &mut self,
        id: WidgetId,
        value: impl Into<String>,
    ) -> Result<(), UiError> {
        self.validate_id(id)?;
        let WidgetKind::TextInput { state, .. } = &mut self.widgets[id.0].kind else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a text input",
            });
        };
        state.set_value(value);
        self.invalidate_text_input(id);
        Ok(())
    }
    pub fn text_input_focused(&self) -> bool {
        self.focused.is_some_and(|id| {
            self.is_focus_candidate(id)
                && matches!(self.widgets[id.0].kind, WidgetKind::TextInput { .. })
        })
    }
    /// Deliver text/IME events only to the focused, enabled input.
    /// Emits its action on value changes or Submit; preedit does not change value.
    pub fn handle_text(&mut self, event: TextInputEvent) -> Option<Action>
    where
        Action: Clone,
    {
        let id = self.focused?;
        if !self.is_focus_candidate(id) {
            return None;
        }
        let WidgetKind::TextInput { state, action } = &mut self.widgets[id.0].kind else {
            return None;
        };
        let submit = event == TextInputEvent::Submit && !state.composing();
        let changed = state.handle(event);
        let action = (changed || submit).then(|| action.clone());
        self.invalidate_text_input(id);
        action
    }
    #[cfg(feature = "ime")]
    pub fn ime_request(&self) -> Option<nivora_platform::ImeRequest> {
        if !self.text_input_focused() {
            return None;
        }
        let widget = &self.widgets[self.focused?.0];
        let WidgetKind::TextInput { state, .. } = &widget.kind else {
            return None;
        };
        let rect = self.text_bounds(self.focused?);
        Some(nivora_platform::ImeRequest {
            target: (self.focused?.1, self.focused?.0),
            cursor: Rect {
                x: rect.x + (state.metrics[0] - state.scroll_x).clamp(0.0, rect.width),
                y: rect.y,
                width: 1.0,
                height: rect.height,
            },
        })
    }
    pub(super) fn cancel_text_composition(&mut self) {
        if let Some(id) = self.focused
            && let WidgetKind::TextInput { state, .. } = &mut self.widgets[id.0].kind
        {
            state.cancel_composition();
            self.invalidate_text_input(id);
        }
    }
    fn invalidate_text_input(&mut self, id: WidgetId) {
        self.widgets[id.0].invalidate_text();
        self.layout_dirty = true;
        let _ = self.tree.mark_dirty(self.widgets[id.0].layout_node);
    }
    pub(super) fn refresh_text_inputs(&mut self, measurer: &impl TextMeasurer) {
        for index in 0..self.widgets.len() {
            let bounds = self.text_bounds(WidgetId(index, self.root.1));
            let style = self.widgets[index].appearance.text_style();
            if let WidgetKind::TextInput { state, .. } = &mut self.widgets[index].kind {
                let display = state.display().to_owned();
                state.metrics = state
                    .display_offsets()
                    .map(|end| measurer.measure_text(&display[..end], style, None).width);
                state.positions = state
                    .value()
                    .grapheme_indices(true)
                    .map(|(index, _)| {
                        (
                            index,
                            measurer
                                .measure_text(&state.value()[..index], style, None)
                                .width,
                        )
                    })
                    .chain(std::iter::once((
                        state.value().len(),
                        measurer.measure_text(state.value(), style, None).width,
                    )))
                    .collect();
                if state.metrics[0] < state.scroll_x {
                    state.scroll_x = state.metrics[0];
                }
                if state.metrics[0] > state.scroll_x + bounds.width - 2.0 {
                    state.scroll_x = (state.metrics[0] - bounds.width + 2.0).max(0.0);
                }
                state.scroll_x = state.scroll_x.min(
                    (measurer.measure_text(&display, style, None).width - bounds.width + 2.0)
                        .max(0.0),
                );
            }
        }
    }
    pub(super) fn place_text_cursor(&mut self, id: WidgetId, point: Point) {
        let bounds = self.text_bounds(id);
        if let WidgetKind::TextInput { state, .. } = &mut self.widgets[id.0].kind {
            let x = point.x - bounds.x + state.scroll_x;
            if let Some((index, _)) = state
                .positions
                .iter()
                .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
                .copied()
            {
                state.set_selection(index, index);
            }
            self.invalidate_text_input(id);
        }
    }
    pub(super) fn paint_text_input(&self, id: WidgetId, commands: &mut Vec<DrawCommand>) {
        let widget = &self.widgets[id.0];
        let WidgetKind::TextInput { state, .. } = &widget.kind else {
            return;
        };
        let bounds = self.text_bounds(id);
        let foreground = if self.is_enabled_in_tree(id) {
            widget.appearance.foreground
        } else {
            widget
                .appearance
                .disabled_foreground
                .unwrap_or(widget.appearance.foreground)
        };
        let x = |offset: f32| bounds.x + offset - state.scroll_x;
        commands.push(DrawCommand::PushClip { rect: bounds });
        if self.focused == Some(id) {
            commands.push(DrawCommand::FillRect {
                rect: Rect {
                    x: x(state.metrics[1]),
                    y: bounds.y,
                    width: state.metrics[2] - state.metrics[1],
                    height: bounds.height,
                },
                color: Color {
                    a: 60,
                    ..widget.appearance.focus_ring
                },
            });
        }
        commands.push(DrawCommand::Text {
            bounds: Rect {
                x: x(0.0),
                width: (widget.full_text_width + 2.0).max(bounds.width + state.scroll_x),
                ..bounds
            },
            text: state.display().into(),
            font_size: widget.appearance.font_size,
            color: foreground,
            align: TextAlign::Start,
            font: widget.appearance.font,
        });
        if self.focused == Some(id) {
            if state.caret_visible() {
                commands.push(DrawCommand::FillRect {
                    rect: Rect {
                        x: x(state.metrics[0]),
                        y: bounds.y + 2.0,
                        width: 1.5,
                        height: (bounds.height - 4.0).max(0.0),
                    },
                    color: foreground,
                });
            }
            if state.composing() {
                commands.push(DrawCommand::FillRect {
                    rect: Rect {
                        x: x(state.metrics[3]),
                        y: bounds.y + bounds.height - 2.0,
                        width: state.metrics[4] - state.metrics[3],
                        height: 1.0,
                    },
                    color: foreground,
                });
            }
        }
        commands.push(DrawCommand::PopClip);
    }
}
