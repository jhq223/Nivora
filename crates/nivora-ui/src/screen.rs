use nivora_platform::{Key, Point};
use taffy::geometry::{Rect, Size};
use taffy::prelude::{AlignItems, Dimension, FlexDirection, JustifyContent, Style};
use taffy::style::{LengthPercentage, LengthPercentageAuto};

#[cfg(feature = "i18n")]
use crate::Localizer;
use crate::{Appearance, Theme, Ui, UiError, WidgetId, WidgetSpec};

/// A controller hint shown in a screen footer. An action makes it touchable.
pub struct Hint<Action> {
    key: HintKey,
    label: String,
    action: Option<Action>,
    side: HintSide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HintSide {
    Left,
    #[default]
    Right,
}

enum HintKey {
    Text(String),
    Controller(char),
}

/// The glyph family to use for controller prompts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControllerLayout {
    #[default]
    Switch,
    Xbox,
    PlayStation,
}

impl ControllerLayout {
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "xbox" => Self::Xbox,
            "ps" | "playstation" => Self::PlayStation,
            _ => Self::Switch,
        }
    }

    pub const fn prompt_glyph(self, button: ControllerButton) -> char {
        use ControllerButton as Button;
        match button {
            Button::Accept => match self {
                Self::Switch => '\u{21d3}',
                Self::Xbox => '\u{21d3}',
                Self::PlayStation => '\u{21e3}',
            },
            Button::Back => match self {
                Self::Switch => '\u{21d2}',
                Self::Xbox => '\u{21d2}',
                Self::PlayStation => '\u{21e2}',
            },
            Button::FaceSouth => match self {
                Self::Switch => '\u{21d2}',
                Self::Xbox => '\u{21d3}',
                Self::PlayStation => '\u{21e3}',
            },
            Button::FaceEast => match self {
                Self::Switch => '\u{21d3}',
                Self::Xbox => '\u{21d2}',
                Self::PlayStation => '\u{21e2}',
            },
            Button::FaceWest => match self {
                Self::Switch => '\u{21d1}',
                Self::Xbox => '\u{21d0}',
                Self::PlayStation => '\u{21e0}',
            },
            Button::FaceNorth => match self {
                Self::Switch => '\u{21d0}',
                Self::Xbox => '\u{21d1}',
                Self::PlayStation => '\u{21e1}',
            },
            Button::Up => '\u{219f}',
            Button::Down => '\u{21a1}',
            Button::Left => '\u{219e}',
            Button::Right => '\u{21a0}',
            Button::LeftStick => '\u{21cb}',
            Button::RightStick => '\u{21cc}',
            Button::LeftShoulder => match self {
                Self::Switch => '\u{219c}',
                Self::Xbox => '\u{2198}',
                Self::PlayStation => '\u{21b0}',
            },
            Button::RightShoulder => match self {
                Self::Switch => '\u{219d}',
                Self::Xbox => '\u{2199}',
                Self::PlayStation => '\u{21b1}',
            },
            Button::LeftTrigger => match self {
                Self::Switch => '\u{219a}',
                Self::Xbox => '\u{2196}',
                Self::PlayStation => '\u{21b2}',
            },
            Button::RightTrigger => match self {
                Self::Switch => '\u{219b}',
                Self::Xbox => '\u{2197}',
                Self::PlayStation => '\u{21b3}',
            },
            Button::Start => '\u{21f8}',
            Button::Select => '\u{21f7}',
        }
    }
    /// Maps a physical face button to Nivora's navigation input.
    pub const fn navigation_key(self, button: ControllerButton) -> Option<Key> {
        match (self, button) {
            (Self::Switch, ControllerButton::FaceEast)
            | (Self::Xbox | Self::PlayStation, ControllerButton::FaceSouth) => Some(Key::Accept),
            (Self::Switch, ControllerButton::FaceSouth)
            | (Self::Xbox | Self::PlayStation, ControllerButton::FaceEast) => Some(Key::Back),
            _ => None,
        }
    }
}

/// Logical and positional buttons rendered with PromptFont.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerButton {
    Accept,
    Back,
    FaceSouth,
    FaceEast,
    FaceWest,
    FaceNorth,
    Up,
    Down,
    Left,
    Right,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Start,
    Select,
}

impl<Action> Hint<Action> {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: HintKey::Text(key.into()),
            label: label.into(),
            action: None,
            side: HintSide::Right,
        }
    }

    pub fn controller(
        layout: ControllerLayout,
        button: ControllerButton,
        label: impl Into<String>,
    ) -> Self {
        Self {
            key: HintKey::Controller(layout.prompt_glyph(button)),
            label: label.into(),
            action: None,
            side: HintSide::Right,
        }
    }

    #[cfg(feature = "i18n")]
    pub fn localized(
        layout: ControllerLayout,
        button: ControllerButton,
        key: &str,
        localizer: &Localizer,
    ) -> Self {
        Self::controller(layout, button, localizer.text(key))
    }

    pub fn on_activate(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }

    pub fn side(mut self, side: HintSide) -> Self {
        self.side = side;
        self
    }
}

/// A page with a title, optional subtitle, content area and controller hints.
///
/// The frame owns ordinary widgets. Hosts may place their own status widgets in
/// `status`, and can pass the completed `Ui` to a `Navigator` via `into_ui`.
pub struct ScreenFrame<Action> {
    ui: Ui<Action>,
    theme: Theme,
    header: WidgetId,
    title: WidgetId,
    subtitle: WidgetId,
    title_trailing: WidgetId,
    header_status: WidgetId,
    separators: [WidgetId; 2],
    content: WidgetId,
    footer: WidgetId,
    hints: WidgetId,
    right_hints: WidgetId,
    status: WidgetId,
}

impl<Action> ScreenFrame<Action> {
    pub fn new(theme: Theme, title: impl Into<String>) -> Result<Self, UiError> {
        let mut ui = theme.page()?;
        let root = ui.root();
        ui.set_style(
            root,
            Style {
                flex_direction: FlexDirection::Column,
                ..Style::default()
            },
        )?;

        let header = ui.insert(
            root,
            WidgetSpec::column().layout(Style {
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(88.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            }),
        )?;
        let header_row = ui.insert(
            header,
            WidgetSpec::row().layout(Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(87.0),
                },
                align_items: Some(AlignItems::SAFE_CENTER),
                padding: Rect {
                    left: LengthPercentage::length(65.0),
                    right: LengthPercentage::length(65.0),
                    top: LengthPercentage::length(0.0),
                    bottom: LengthPercentage::length(0.0),
                },
                ..Style::default()
            }),
        )?;
        let heading = ui.insert(
            header_row,
            WidgetSpec::column().layout(Style {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::auto(),
                },
                justify_content: Some(JustifyContent::SAFE_CENTER),
                padding: Rect {
                    left: LengthPercentage::length(0.0),
                    right: LengthPercentage::length(0.0),
                    top: LengthPercentage::length(0.0),
                    bottom: LengthPercentage::length(0.0),
                },
                ..Style::default()
            }),
        )?;
        let title_row = ui.insert(
            heading,
            WidgetSpec::row().update_layout(|s| {
                s.align_items = Some(AlignItems::BASELINE);
                s.gap.width = LengthPercentage::length(16.0);
            }),
        )?;
        let title = ui.insert(title_row, theme.label(title, 28.0))?;
        let title_trailing = ui.insert(title_row, WidgetSpec::row())?;
        let header_status = ui.insert(
            header_row,
            WidgetSpec::row().update_layout(|s| {
                s.align_items = Some(AlignItems::CENTER);
            }),
        )?;
        let subtitle = ui.insert(
            heading,
            theme.label("", 15.0).appearance(Appearance {
                foreground: theme.colors.muted_text,
                font_size: 15.0,
                ..Appearance::default()
            }),
        )?;
        ui.set_visible(subtitle, false)?;
        let header_separator = separator(&mut ui, header, theme)?;

        let content = ui.insert(
            root,
            WidgetSpec::column().layout(Style {
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::auto(),
                },
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::length(0.0),
                },
                flex_grow: 1.0,
                flex_shrink: 1.0,
                align_items: Some(AlignItems::STRETCH),
                ..Style::default()
            }),
        )?;

        let footer = ui.insert(
            root,
            WidgetSpec::column().layout(Style {
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(73.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            }),
        )?;
        let footer_separator = separator(&mut ui, footer, theme)?;
        let footer_row = ui.insert(
            footer,
            WidgetSpec::row().layout(Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(72.0),
                },
                align_items: Some(AlignItems::SAFE_CENTER),
                padding: Rect {
                    left: LengthPercentage::length(55.0),
                    right: LengthPercentage::length(55.0),
                    top: LengthPercentage::length(0.0),
                    bottom: LengthPercentage::length(0.0),
                },
                ..Style::default()
            }),
        )?;
        let hints = ui.insert(
            footer_row,
            WidgetSpec::row().layout(Style {
                flex_grow: 1.0,
                align_items: Some(AlignItems::SAFE_CENTER),
                min_size: Size {
                    width: LengthPercentageAuto::length(0.0),
                    height: LengthPercentageAuto::auto(),
                },
                ..Style::default()
            }),
        )?;
        let status = ui.insert(
            footer_row,
            WidgetSpec::row().layout(Style {
                align_items: Some(AlignItems::SAFE_CENTER),
                ..Style::default()
            }),
        )?;
        let right_hints = ui.insert(
            footer_row,
            WidgetSpec::row().layout(Style {
                align_items: Some(AlignItems::SAFE_CENTER),
                ..Style::default()
            }),
        )?;
        Ok(Self {
            ui,
            theme,
            header,
            title,
            subtitle,
            title_trailing,
            header_status,
            separators: [header_separator, footer_separator],
            content,
            footer,
            hints,
            right_hints,
            status,
        })
    }

    pub fn ui(&self) -> &Ui<Action> {
        &self.ui
    }

    pub fn ui_mut(&mut self) -> &mut Ui<Action> {
        &mut self.ui
    }

    pub fn into_ui(self) -> Ui<Action> {
        self.ui
    }

    pub fn content(&self) -> WidgetId {
        self.content
    }

    /// Inline content after the title (for example, an item count).
    pub fn title_trailing(&self) -> WidgetId {
        self.title_trailing
    }

    /// Right-aligned header content.
    pub fn header_status(&self) -> WidgetId {
        self.header_status
    }

    /// Insets both horizontal separators without changing content layout.
    pub fn set_separator_inset(&mut self, inset: f32) -> Result<(), UiError> {
        if !inset.is_finite() || inset < 0.0 {
            return Err(UiError::InvalidWidgetValue {
                property: "separator inset",
            });
        }
        for id in self.separators {
            self.ui.set_style(
                id,
                Style {
                    size: Size {
                        width: Dimension::auto(),
                        height: Dimension::length(1.0),
                    },
                    margin: Rect {
                        left: LengthPercentageAuto::length(inset),
                        right: LengthPercentageAuto::length(inset),
                        ..Rect::zero()
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                },
            )?;
        }
        Ok(())
    }

    pub fn status(&self) -> WidgetId {
        self.status
    }

    pub fn set_title(&mut self, title: impl Into<String>) -> Result<(), UiError> {
        self.ui.set_text(self.title, title)
    }

    pub fn set_subtitle(&mut self, subtitle: impl Into<String>) -> Result<(), UiError> {
        self.ui.set_text(self.subtitle, subtitle)?;
        self.ui.set_visible(self.subtitle, true)
    }

    pub fn clear_subtitle(&mut self) -> Result<(), UiError> {
        self.ui.set_visible(self.subtitle, false)
    }

    pub fn set_header_visible(&mut self, visible: bool) -> Result<(), UiError> {
        self.ui.set_visible(self.header, visible)
    }

    pub fn set_footer_visible(&mut self, visible: bool) -> Result<(), UiError> {
        self.ui.set_visible(self.footer, visible)
    }

    pub fn add_hint(&mut self, hint: Hint<Action>) -> Result<WidgetId, UiError> {
        let parent = match hint.side {
            HintSide::Left => self.hints,
            HintSide::Right => self.right_hints,
        };
        let key = match hint.key {
            HintKey::Controller(icon) => {
                return self.add_controller_hint(parent, icon, hint.label, hint.action);
            }
            HintKey::Text(key) => key,
        };
        let text = format!("{key}  {}", hint.label);
        let appearance = Appearance {
            foreground: self.theme.colors.text,
            focus_ring: self.theme.colors.focus,
            focus_glow: Some(self.theme.colors.focus_glow),
            focus_ring_width: 3.0,
            focus_background: Some(self.theme.colors.highlight),
            corner_radius: 8.0,
            font_size: 18.0,
            text_inset: Point { x: 0.0, y: 0.0 },
            ..Appearance::default()
        };
        let style = Style {
            size: Size {
                width: Dimension::auto(),
                height: Dimension::length(40.0),
            },
            padding: Rect {
                left: LengthPercentage::length(8.0),
                right: LengthPercentage::length(16.0),
                top: LengthPercentage::length(0.0),
                bottom: LengthPercentage::length(0.0),
            },
            margin: Rect {
                left: LengthPercentageAuto::length(0.0),
                right: LengthPercentageAuto::length(20.0),
                top: LengthPercentageAuto::length(0.0),
                bottom: LengthPercentageAuto::length(0.0),
            },
            ..Style::default()
        };
        let spec = match hint.action {
            Some(action) => WidgetSpec::button(text, action),
            None => WidgetSpec::label(text),
        };
        self.ui
            .insert(parent, spec.layout(style).appearance(appearance))
    }

    fn add_controller_hint(
        &mut self,
        parent: WidgetId,
        icon: char,
        label: String,
        action: Option<Action>,
    ) -> Result<WidgetId, UiError> {
        self.ui
            .insert(parent, self.theme.controller_hint(icon, label, action))
    }
}

fn separator<Action>(
    ui: &mut Ui<Action>,
    parent: WidgetId,
    theme: Theme,
) -> Result<WidgetId, UiError> {
    ui.insert(
        parent,
        WidgetSpec::row()
            .layout(Style {
                size: Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(1.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .appearance(Appearance {
                background: Some(theme.colors.applet_separator),
                ..Appearance::default()
            }),
    )
}
