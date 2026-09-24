use nivora_platform::{Color, Rect, Size};
use taffy::geometry::{Rect as LayoutRect, Size as LayoutSize};
use taffy::prelude::{AlignItems, Dimension, FlexDirection, JustifyContent, Style};
use taffy::style::{LengthPercentage, LengthPercentageAuto, Position};

use crate::{Appearance, Theme, Ui, UiError, WidgetSpec};

/// A compact choice menu with typed option actions.
///
/// [`Navigator::push_dropdown_at`](crate::Navigator::push_dropdown_at)
/// anchors it beside a widget after the active page has been laid out.
pub struct Dropdown<Action> {
    options: Vec<(String, Action)>,
    selected: usize,
    cancelable: bool,
    anchor: Option<(Rect, Size)>,
}

impl<Action> Dropdown<Action> {
    pub fn new() -> Self {
        Self {
            options: Vec::new(),
            selected: 0,
            cancelable: true,
            anchor: None,
        }
    }

    pub fn option(mut self, label: impl Into<String>, action: Action) -> Self {
        self.options.push((label.into(), action));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn cancelable(mut self, cancelable: bool) -> Self {
        self.cancelable = cancelable;
        self
    }

    pub fn is_cancelable(&self) -> bool {
        self.cancelable
    }

    /// Anchors the menu to a rectangle in logical viewport coordinates.
    pub fn anchored_at(mut self, rect: Rect, viewport: Size) -> Self {
        self.anchor = Some((rect, viewport));
        self
    }
}

impl<Action> Default for Dropdown<Action> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Action: Clone> Dropdown<Action> {
    /// Builds a translucent overlay without a full-width sheet or footer.
    pub fn build(self, theme: Theme) -> Result<Ui<Action>, UiError> {
        if !self.options.is_empty() && self.selected >= self.options.len() {
            return Err(UiError::SelectionIndexOutOfBounds {
                selected: self.selected,
                len: self.options.len(),
            });
        }
        if self.options.is_empty() && !self.cancelable {
            return Err(UiError::UncancelableSelectionWithoutOptions);
        }

        const WIDTH: f32 = 352.0;
        const ROW_HEIGHT: f32 = 60.0;
        const PADDING: f32 = 10.0;
        let mut ui = Ui::new(Color {
            a: 0,
            ..theme.colors.background
        })?;
        let root = ui.root();
        ui.set_style(
            root,
            Style {
                flex_direction: FlexDirection::Column,
                align_items: Some(AlignItems::SAFE_CENTER),
                justify_content: Some(JustifyContent::SAFE_CENTER),
                ..Style::default()
            },
        )?;

        let (width, height, placement) = if let Some((anchor, viewport)) = self.anchor {
            let width = WIDTH.min((viewport.width - 24.0).max(1.0));
            let height = (self.options.len() as f32 * ROW_HEIGHT + PADDING * 2.0)
                .min((viewport.height * 0.65).max(ROW_HEIGHT + PADDING * 2.0));
            let x = (anchor.x + anchor.width - width)
                .max(12.0)
                .min((viewport.width - width - 12.0).max(12.0));
            let y = (anchor.y - self.selected as f32 * ROW_HEIGHT - PADDING)
                .max(12.0)
                .min((viewport.height - height - 12.0).max(12.0));
            (width, height, Some((x, y)))
        } else {
            (
                WIDTH,
                self.options.len() as f32 * ROW_HEIGHT + PADDING * 2.0,
                None,
            )
        };
        let panel = ui.insert(
            root,
            WidgetSpec::column()
                .layout(Style {
                    position: if placement.is_some() {
                        Position::Absolute
                    } else {
                        Position::Relative
                    },
                    inset: if let Some((x, y)) = placement {
                        LayoutRect {
                            left: LengthPercentageAuto::length(x),
                            right: LengthPercentageAuto::auto(),
                            top: LengthPercentageAuto::length(y),
                            bottom: LengthPercentageAuto::auto(),
                        }
                    } else {
                        LayoutRect::auto()
                    },
                    flex_direction: FlexDirection::Column,
                    size: LayoutSize {
                        width: Dimension::length(width),
                        height: Dimension::length(height),
                    },
                    max_size: LayoutSize {
                        width: LengthPercentageAuto::percent(0.9),
                        height: LengthPercentageAuto::percent(0.7),
                    },
                    padding: LayoutRect {
                        left: LengthPercentage::length(PADDING),
                        right: LengthPercentage::length(PADDING),
                        top: LengthPercentage::length(PADDING),
                        bottom: LengthPercentage::length(PADDING),
                    },
                    ..Style::default()
                })
                .appearance(Appearance {
                    background: Some(theme.colors.surface),
                    corner_radius: 14.0,
                    idle_shadow: true,
                    ..Appearance::default()
                }),
        )?;
        let scroll = ui.insert(
            panel,
            WidgetSpec::scroll().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::percent(1.0);
                style.min_size.height = LengthPercentageAuto::length(0.0);
            }),
        )?;
        let content = ui.insert(
            scroll,
            WidgetSpec::column().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::auto();
            }),
        )?;
        let mut selected_id = None;
        for (index, (label, action)) in self.options.into_iter().enumerate() {
            let selected = index == self.selected;
            let id = ui.insert(
                content,
                theme
                    .choice(label, selected, action)
                    .update_layout(|style| {
                        style.size.width = Dimension::percent(1.0);
                        style.size.height = Dimension::length(ROW_HEIGHT);
                        style.flex_shrink = 0.0;
                    }),
            )?;
            if selected {
                selected_id = Some(id);
            }
        }
        if let Some(id) = selected_id {
            ui.focus(id)?;
        }
        Ok(ui)
    }
}
