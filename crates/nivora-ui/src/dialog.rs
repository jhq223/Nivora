use nivora_platform::{Point, TextAlign};
use taffy::geometry::{Rect, Size};
use taffy::prelude::{AlignItems, Dimension, FlexDirection, JustifyContent, Style};
use taffy::style::{LengthPercentage, LengthPercentageAuto};

use crate::{Appearance, Theme, Ui, UiError, WidgetId, WidgetSpec};

type DialogContent<Action> = Box<dyn FnOnce(&mut Ui<Action>, WidgetId) -> Result<(), UiError>>;

/// A message dialog with up to three typed actions.
///
/// Build it with [`Navigator::push_dialog`](crate::Navigator::push_dialog).
/// Selecting a footer button starts its exit animation and returns the action.
/// Controls added through `content` emit actions while keeping the dialog open.
/// [`content`](Self::content) can insert application widgets above the actions.
pub struct Dialog<Action> {
    title: Option<String>,
    message: String,
    buttons: Vec<(String, Action)>,
    cancelable: bool,
    default_button: usize,
    content: Option<DialogContent<Action>>,
}

impl<Action> Dialog<Action> {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            title: None,
            message: message.into(),
            buttons: Vec::new(),
            cancelable: true,
            default_button: 0,
            content: None,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn button(mut self, label: impl Into<String>, action: Action) -> Self {
        self.buttons.push((label.into(), action));
        self
    }

    /// Selects the initial controller action by insertion order.
    pub fn default_button(mut self, index: usize) -> Self {
        self.default_button = index;
        self
    }

    /// Adds application widgets below the message and above the action buttons.
    pub fn content(
        mut self,
        build: impl FnOnce(&mut Ui<Action>, WidgetId) -> Result<(), UiError> + 'static,
    ) -> Self {
        self.content = Some(Box::new(build));
        self
    }

    pub fn cancelable(mut self, cancelable: bool) -> Self {
        self.cancelable = cancelable;
        self
    }

    pub fn is_cancelable(&self) -> bool {
        self.cancelable
    }
}

fn separator<Action>(
    ui: &mut Ui<Action>,
    parent: WidgetId,
    theme: Theme,
    vertical: bool,
) -> Result<(), UiError> {
    ui.insert(
        parent,
        WidgetSpec::row()
            .layout(Style {
                size: if vertical {
                    Size {
                        width: Dimension::length(1.0),
                        height: Dimension::percent(1.0),
                    }
                } else {
                    Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::length(1.0),
                    }
                },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .appearance(Appearance {
                background: Some(theme.colors.separator),
                ..Appearance::default()
            }),
    )?;
    Ok(())
}

fn button<Action>(
    ui: &mut Ui<Action>,
    parent: WidgetId,
    theme: Theme,
    label: String,
    action: Action,
) -> Result<WidgetId, UiError> {
    ui.insert(
        parent,
        WidgetSpec::button(label, action)
            .layout(Style {
                size: Size {
                    width: Dimension::length(0.0),
                    height: Dimension::percent(1.0),
                },
                flex_grow: 1.0,
                ..Style::default()
            })
            .appearance(Appearance {
                background: None,
                focus_background: Some(theme.colors.highlight),
                foreground: theme.colors.accent,
                focus_ring: theme.colors.focus,
                focus_glow: theme.animated_focus.then_some(theme.colors.focus_glow),
                focus_ring_width: 3.0,
                corner_radius: 10.0,
                font_size: 22.0,
                text_inset: Point { x: 0.0, y: 19.0 },
                text_align: TextAlign::Center,
                ..Appearance::default()
            }),
    )
}

impl<Action> Dialog<Action> {
    /// Builds a translucent UI page. Use `Navigator::push_dialog` for automatic dismissal.
    pub fn build(self, theme: Theme) -> Result<Ui<Action>, UiError> {
        self.build_with_buttons(theme).map(|(ui, _)| ui)
    }

    pub(crate) fn build_with_buttons(
        self,
        theme: Theme,
    ) -> Result<(Ui<Action>, Vec<WidgetId>), UiError> {
        if self.buttons.len() > 3 {
            return Err(UiError::TooManyDialogButtons);
        }
        if self.buttons.is_empty() && !self.cancelable {
            return Err(UiError::UncancelableDialogWithoutButtons);
        }

        let mut ui = Ui::new(theme.colors.backdrop)?;
        let root = ui.root();
        ui.set_style(
            root,
            Style {
                flex_direction: FlexDirection::Column,
                align_items: Some(AlignItems::SAFE_CENTER),
                justify_content: Some(JustifyContent::SAFE_CENTER),
                padding: Rect {
                    left: LengthPercentage::length(12.0),
                    right: LengthPercentage::length(12.0),
                    top: LengthPercentage::length(12.0),
                    bottom: LengthPercentage::length(12.0),
                },
                ..Style::default()
            },
        )?;

        let panel = ui.insert(
            root,
            WidgetSpec::column()
                .layout(Style {
                    flex_direction: FlexDirection::Column,
                    size: Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::auto(),
                    },
                    max_size: Size {
                        width: LengthPercentageAuto::length(720.0),
                        height: LengthPercentageAuto::percent(0.9),
                    },
                    ..Style::default()
                })
                .appearance(Appearance {
                    background: Some(theme.colors.surface),
                    corner_radius: 16.0,
                    idle_shadow: true,
                    ..Appearance::default()
                }),
        )?;

        let content = ui.insert(
            panel,
            WidgetSpec::column().layout(Style {
                flex_direction: FlexDirection::Column,
                align_items: Some(AlignItems::SAFE_CENTER),
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::auto(),
                },
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::length(0.0),
                },
                padding: Rect {
                    left: LengthPercentage::percent(0.1),
                    right: LengthPercentage::percent(0.1),
                    top: LengthPercentage::percent(0.05),
                    bottom: LengthPercentage::percent(0.05),
                },
                flex_shrink: 1.0,
                ..Style::default()
            }),
        )?;

        ui.insert(
            content,
            WidgetSpec::row().layout(Style {
                size: Size {
                    width: Dimension::length(0.0),
                    height: Dimension::length(32.0),
                },
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::length(0.0),
                },
                flex_shrink: 100.0,
                ..Style::default()
            }),
        )?;
        if let Some(title) = self.title {
            ui.insert(
                content,
                theme
                    .label(title, 28.0)
                    .update_layout(|style| {
                        style.size.width = Dimension::percent(1.0);
                        style.flex_shrink = 0.0;
                        style.margin.bottom = LengthPercentageAuto::length(16.0);
                    })
                    .update_appearance(|appearance| appearance.text_align = TextAlign::Center),
            )?;
        }
        let message_scroll = ui.insert(
            content,
            WidgetSpec::scroll().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::auto();
                style.max_size.height = LengthPercentageAuto::length(300.0);
                style.min_size.height = LengthPercentageAuto::length(12.0);
                style.flex_shrink = 1.0;
            }),
        )?;
        let message_content = ui.insert(
            message_scroll,
            WidgetSpec::column().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::auto();
            }),
        )?;
        ui.insert(
            message_content,
            theme
                .label(self.message, 22.0)
                .update_layout(|style| style.size.width = Dimension::percent(1.0))
                .update_appearance(|appearance| appearance.text_align = TextAlign::Center),
        )?;
        if let Some(build) = self.content {
            build(&mut ui, content)?;
        }
        ui.insert(
            content,
            WidgetSpec::row().layout(Style {
                size: Size {
                    width: Dimension::length(0.0),
                    height: Dimension::length(32.0),
                },
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::length(0.0),
                },
                flex_shrink: 100.0,
                ..Style::default()
            }),
        )?;

        let mut buttons = self.buttons;
        let mut dismissal_buttons = Vec::with_capacity(buttons.len());
        let third = (buttons.len() == 3).then(|| buttons.pop().unwrap());
        let mut third_id = None;
        if let Some((label, action)) = third {
            separator(&mut ui, panel, theme, false)?;
            let row = ui.insert(
                panel,
                WidgetSpec::row().layout(Style {
                    size: Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::length(68.0),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                }),
            )?;
            third_id = Some(button(&mut ui, row, theme, label, action)?);
            dismissal_buttons.extend(third_id);
        }
        if !buttons.is_empty() {
            separator(&mut ui, panel, theme, false)?;
            let row = ui.insert(
                panel,
                WidgetSpec::row().layout(Style {
                    size: Size {
                        width: Dimension::percent(1.0),
                        height: Dimension::length(68.0),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                }),
            )?;
            let mut button_ids = Vec::with_capacity(buttons.len());
            for (index, (label, action)) in buttons.into_iter().enumerate() {
                if index > 0 {
                    separator(&mut ui, row, theme, true)?;
                }
                let id = button(&mut ui, row, theme, label, action)?;
                button_ids.push(id);
                dismissal_buttons.push(id);
            }
            let selected = if self.default_button == 2 {
                third_id
            } else {
                button_ids.get(self.default_button).copied()
            };
            if let Some(selected) = selected
                .or_else(|| button_ids.first().copied())
                .or(third_id)
            {
                ui.focus(selected)?;
            }
        } else if let Some(third_id) = third_id {
            ui.focus(third_id)?;
        }
        Ok((ui, dismissal_buttons))
    }
}
