use nivora_platform::{Color, Point, TextAlign};
use taffy::geometry::Rect;
use taffy::prelude::{Dimension, Style};
use taffy::style::{LengthPercentage, LengthPercentageAuto};

use crate::{Appearance, SliderColors, SpinnerSize, Ui, UiError, WidgetSpec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeVariant {
    Light,
    Dark,
}

/// Reusable button roles in the Nivora theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Text,
}

/// Colors shared by themed controls and page chrome.
///
/// Start from [`Theme::light`] or [`Theme::dark`], copy its palette, change
/// selected fields, and pass it to [`Theme::with_palette`].
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Color,
    pub backdrop: Color,
    pub surface: Color,
    pub sidebar: Color,
    pub separator: Color,
    pub applet_separator: Color,
    pub sidebar_separator: Color,
    pub highlight: Color,
    pub text: Color,
    pub muted_text: Color,
    pub disabled_text: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub focus: Color,
    pub focus_glow: Color,
    pub list_value: Color,
    pub spinner_bar: Color,
    pub notification_surface: Color,
    pub notification_text: Color,
    pub slider: SliderColors,
}

/// Reusable control styling and a light or dark palette.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub variant: ThemeVariant,
    pub colors: Palette,
    /// Animated focus is enabled by default. Disable it to let idle pages stop drawing.
    pub animated_focus: bool,
}

impl Theme {
    pub fn with_animated_focus(mut self, enabled: bool) -> Self {
        self.animated_focus = enabled;
        self
    }

    /// Uses an application palette while retaining light/dark behavior rules.
    pub fn with_palette(mut self, colors: Palette) -> Self {
        self.colors = colors;
        self
    }

    /// Creates the built-in light theme.
    pub fn light() -> Self {
        Self {
            variant: ThemeVariant::Light,
            animated_focus: true,
            colors: Palette {
                background: Color::rgb(244, 245, 247),
                backdrop: Color {
                    a: 164,
                    ..Color::rgb(0, 0, 0)
                },
                surface: Color::rgb(255, 255, 255),
                sidebar: Color::rgb(248, 249, 251),
                separator: Color::rgb(218, 222, 229),
                applet_separator: Color::rgb(218, 222, 229),
                sidebar_separator: Color::rgb(218, 222, 229),
                highlight: Color::rgb(246, 249, 255),
                text: Color::rgb(37, 42, 50),
                muted_text: Color::rgb(109, 117, 128),
                disabled_text: Color::rgb(160, 167, 177),
                accent: Color::rgb(35, 101, 187),
                on_accent: Color::WHITE,
                focus: Color::rgb(63, 118, 205),
                focus_glow: Color {
                    a: 238,
                    ..Color::rgb(221, 176, 214)
                },
                list_value: Color::rgb(35, 101, 187),
                spinner_bar: Color {
                    a: 80,
                    ..Color::rgb(131, 140, 152)
                },
                notification_surface: Color::rgb(39, 46, 58),
                notification_text: Color::WHITE,
                slider: SliderColors {
                    filled: Color::rgb(35, 101, 187),
                    empty: Color::rgb(205, 211, 219),
                    pointer: Color::WHITE,
                    border: Color::rgb(198, 204, 213),
                },
            },
        }
    }

    /// Creates the built-in dark theme.
    pub fn dark() -> Self {
        Self {
            variant: ThemeVariant::Dark,
            animated_focus: true,
            colors: Palette {
                background: Color::rgb(31, 35, 43),
                backdrop: Color {
                    a: 178,
                    ..Color::rgb(0, 0, 0)
                },
                surface: Color::rgb(48, 54, 65),
                sidebar: Color::rgb(36, 41, 50),
                separator: Color::rgb(72, 80, 93),
                applet_separator: Color::rgb(72, 80, 93),
                sidebar_separator: Color::rgb(72, 80, 93),
                highlight: Color::rgb(53, 64, 83),
                text: Color::rgb(246, 248, 252),
                muted_text: Color::rgb(166, 177, 190),
                disabled_text: Color::rgb(117, 128, 143),
                accent: Color::rgb(111, 169, 245),
                on_accent: Color::rgb(24, 34, 49),
                focus: Color::rgb(104, 165, 241),
                focus_glow: Color {
                    a: 224,
                    ..Color::rgb(218, 160, 217)
                },
                list_value: Color::rgb(128, 184, 248),
                spinner_bar: Color {
                    a: 80,
                    ..Color::rgb(183, 192, 204)
                },
                notification_surface: Color::rgb(58, 67, 82),
                notification_text: Color::WHITE,
                slider: SliderColors {
                    filled: Color::rgb(111, 169, 245),
                    empty: Color::rgb(91, 101, 116),
                    pointer: Color::rgb(231, 237, 246),
                    border: Color::rgb(112, 124, 141),
                },
            },
        }
    }

    /// Creates an empty page with this theme's background.
    pub fn page<Action>(&self) -> Result<Ui<Action>, UiError> {
        let mut ui = Ui::new(self.colors.background)?;
        ui.set_appearance(
            ui.root(),
            Appearance {
                background: Some(self.colors.background),
                foreground: self.colors.text,
                ..Appearance::default()
            },
        )?;
        Ok(ui)
    }

    pub fn label<Action>(&self, text: impl Into<String>, font_size: f32) -> WidgetSpec<Action> {
        WidgetSpec::label(text).appearance(Appearance {
            foreground: self.colors.text,
            focus_ring: self.colors.focus,
            font_size,
            ..Appearance::default()
        })
    }

    pub fn spinner<Action>(&self, size: SpinnerSize) -> WidgetSpec<Action> {
        WidgetSpec::spinner(size).update_appearance(|appearance| {
            appearance.foreground = self.colors.spinner_bar;
        })
    }

    pub fn button<Action>(&self, text: impl Into<String>, action: Action) -> WidgetSpec<Action> {
        self.styled_button(text, action, ButtonStyle::Secondary)
    }

    /// A compact controller action used in toolbars and screen footers.
    pub fn controller_hint<Action>(
        &self,
        icon: char,
        label: impl Into<String>,
        action: Option<Action>,
    ) -> WidgetSpec<Action> {
        WidgetSpec::prompt_hint(icon, label, action)
            .layout(Style {
                size: taffy::geometry::Size {
                    width: Dimension::auto(),
                    height: Dimension::length(44.0),
                },
                padding: Rect {
                    left: LengthPercentage::length(52.0),
                    right: LengthPercentage::length(16.0),
                    top: LengthPercentage::length(4.0),
                    bottom: LengthPercentage::length(4.0),
                },
                margin: Rect {
                    left: LengthPercentageAuto::length(0.0),
                    right: LengthPercentageAuto::length(8.0),
                    top: LengthPercentageAuto::length(0.0),
                    bottom: LengthPercentageAuto::length(0.0),
                },
                ..Style::default()
            })
            .appearance(Appearance {
                foreground: self.colors.text,
                focus_background: Some(self.colors.highlight),
                hover_background: Some(self.colors.highlight),
                focus_ring: self.colors.focus,
                focus_glow: self.animated_focus.then_some(self.colors.focus_glow),
                focus_ring_width: 3.0,
                corner_radius: 6.0,
                font_size: 21.5,
                ..Appearance::default()
            })
    }

    pub fn styled_button<Action>(
        &self,
        text: impl Into<String>,
        action: Action,
        style: ButtonStyle,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.control_appearance();
        match style {
            ButtonStyle::Primary => {
                appearance.focus_outset = 2.0;
                appearance.background = Some(self.colors.accent);
                appearance.disabled_background = Some(self.colors.separator);
                appearance.focus_background = Some(self.colors.accent);
                appearance.hover_background = Some(self.colors.accent);
                appearance.foreground = self.colors.on_accent;
                appearance.disabled_foreground = Some(self.colors.disabled_text);
            }
            ButtonStyle::Secondary => {
                appearance.border_color = Some(self.colors.muted_text);
                appearance.border_width = 1.0;
            }
            ButtonStyle::Text => {
                appearance.background = None;
                appearance.disabled_background = None;
                appearance.focus_background = Some(self.colors.highlight);
                appearance.foreground = self.colors.accent;
            }
        }
        WidgetSpec::button(text, action)
            .layout(Self::control_layout(52.0))
            .appearance(appearance)
    }

    #[cfg(feature = "text-input")]
    pub fn text_input<Action>(
        &self,
        value: impl Into<String>,
        action: Action,
    ) -> WidgetSpec<Action> {
        WidgetSpec::text_input(value, action)
            .layout(Self::control_layout(52.0))
            .appearance(Appearance {
                background: Some(self.colors.background),
                border_color: Some(self.colors.muted_text),
                border_width: 1.0,
                text_flow: crate::TextFlow::SingleLine,
                text_align: TextAlign::Start,
                text_inset: nivora_platform::Point { x: 12.0, y: 4.0 },
                ..self.control_appearance()
            })
    }

    /// A sidebar row. Selection and keyboard focus are separate.
    pub fn sidebar_item<Action>(
        &self,
        text: impl Into<String>,
        selected: bool,
        action: Action,
    ) -> WidgetSpec<Action> {
        WidgetSpec::button(text, action)
            .layout(Style {
                size: taffy::geometry::Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(70.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .appearance(Appearance {
                foreground: if selected {
                    self.colors.accent
                } else {
                    self.colors.text
                },
                focus_ring: self.colors.focus,
                focus_glow: self.animated_focus.then_some(self.colors.focus_glow),
                focus_ring_width: 3.0,
                corner_radius: 6.0,
                font_size: 22.0,
                text_inset: Point { x: 20.0, y: 20.0 },
                selection_bar: selected.then_some(self.colors.accent),
                background: selected.then_some(self.colors.highlight),
                hover_background: Some(self.colors.highlight),
                ..Appearance::default()
            })
    }

    pub fn primary_button<Action>(
        &self,
        text: impl Into<String>,
        action: Action,
    ) -> WidgetSpec<Action> {
        self.styled_button(text, action, ButtonStyle::Primary)
    }

    pub fn choice<Action>(
        &self,
        text: impl Into<String>,
        selected: bool,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.font_size = 20.0;
        appearance.text_inset = Point { x: 16.0, y: 12.5 };
        appearance.selection_color = Some(self.colors.list_value);
        appearance.selection_mark_color = Some(self.colors.surface);
        appearance.border_color = Some(self.colors.muted_text);
        WidgetSpec::choice(text, selected, action)
            .layout(Self::control_layout(48.0))
            .appearance(appearance)
    }

    pub fn toggle<Action>(
        &self,
        text: impl Into<String>,
        checked: bool,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.selection_color = Some(self.colors.accent);
        appearance.selection_mark_color = Some(Color::WHITE);
        appearance.border_color = Some(self.colors.disabled_text);
        WidgetSpec::toggle(text, checked, action)
            .layout(Self::control_layout(48.0))
            .appearance(appearance)
    }

    /// Square consent control for forms and agreements.
    pub fn checkbox<Action>(
        &self,
        text: impl Into<String>,
        checked: bool,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.background = None;
        appearance.focus_background = Some(self.colors.highlight);
        appearance.selection_color = Some(self.colors.accent);
        appearance.selection_mark_color = Some(self.colors.on_accent);
        appearance.border_color = Some(self.colors.muted_text);
        appearance.text_inset = Point { x: 56.0, y: 13.0 };
        WidgetSpec::checkbox(text, checked, action)
            .layout(Self::control_layout(54.0))
            .appearance(appearance)
    }

    pub fn progress<Action>(&self, value: f32) -> WidgetSpec<Action> {
        WidgetSpec::progress(value)
            .layout(Style {
                size: taffy::geometry::Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(20.0),
                },
                ..Style::default()
            })
            .appearance(Appearance {
                selection_color: Some(self.colors.accent),
                border_color: Some(self.colors.separator),
                ..Appearance::default()
            })
    }

    /// A focusable list row with an optional image and an inset separator.
    pub fn list_item<Action>(
        &self,
        label: impl Into<String>,
        icon: Option<String>,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.font_size = 22.0;
        appearance.text_flow = crate::TextFlow::SingleLine;
        appearance.separator_color = Some(self.colors.separator);
        WidgetSpec::list_item(label, icon, action)
            .layout(Self::control_layout(60.0))
            .appearance(appearance)
    }

    /// A detail row whose typed action can open a dropdown.
    pub fn selector_cell<Action>(
        &self,
        title: impl Into<String>,
        value: impl Into<String>,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.font_size = 22.0;
        appearance.text_inset = Point { x: 16.0, y: 20.0 };
        appearance.detail_on_color = Some(self.colors.list_value);
        WidgetSpec::selector_cell(title, value, action)
            .layout(Self::control_layout(70.0))
            .appearance(appearance)
    }

    pub fn slider<Action>(
        &self,
        label: impl Into<String>,
        value: f32,
        step: f32,
        action: Action,
    ) -> WidgetSpec<Action> {
        let mut appearance = self.cell_appearance();
        appearance.background = None;
        appearance.focus_background = Some(self.colors.highlight);
        appearance.corner_radius = 8.0;
        appearance.font_size = 22.0;
        appearance.text_inset = Point { x: 16.0, y: 0.0 };
        appearance.slider_colors = Some(self.colors.slider);
        WidgetSpec::slider(label, value, step, action)
            .layout(Style {
                size: taffy::geometry::Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(70.0),
                },
                min_size: taffy::geometry::Size {
                    width: taffy::style::LengthPercentageAuto::length(160.0),
                    height: taffy::style::LengthPercentageAuto::length(70.0),
                },
                ..Style::default()
            })
            .appearance(appearance)
    }

    fn control_layout(height: f32) -> Style {
        Style {
            min_size: taffy::geometry::Size {
                width: taffy::style::LengthPercentageAuto::auto(),
                height: taffy::style::LengthPercentageAuto::length(height),
            },
            ..Style::default()
        }
    }

    fn control_appearance(&self) -> Appearance {
        Appearance {
            background: Some(self.colors.surface),
            disabled_background: Some(self.colors.surface),
            focus_background: Some(self.colors.surface),
            hover_background: Some(self.colors.highlight),
            foreground: self.colors.text,
            disabled_foreground: Some(self.colors.text),
            focus_ring: self.colors.focus,
            focus_glow: self.animated_focus.then_some(self.colors.focus_glow),
            focus_ring_width: 3.0,
            corner_radius: 8.0,
            font_size: 18.0,
            text_inset: Point { x: 25.0, y: 15.0 },
            text_align: TextAlign::Center,
            ..Appearance::default()
        }
    }

    fn cell_appearance(&self) -> Appearance {
        Appearance {
            background: None,
            focus_background: Some(self.colors.highlight),
            hover_background: Some(self.colors.highlight),
            foreground: self.colors.text,
            focus_ring: self.colors.focus,
            focus_glow: self.animated_focus.then_some(self.colors.focus_glow),
            focus_ring_width: 3.0,
            corner_radius: 8.0,
            font_size: 19.0,
            text_inset: Point { x: 12.0, y: 12.0 },
            text_align: TextAlign::Start,
            ..Appearance::default()
        }
    }

    pub fn panel<Action>(&self) -> WidgetSpec<Action> {
        WidgetSpec::column().appearance(Appearance {
            background: Some(self.colors.surface),
            foreground: self.colors.text,
            focus_ring: self.colors.focus,
            corner_radius: 16.0,
            ..Appearance::default()
        })
    }
}
