use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};

use nivora_platform::{Color, FontRole, ImageOptions, Point, Rect, Size, TextAlign, TextMeasurer};
use taffy::geometry::Point as LayoutPoint;
use taffy::prelude::{Dimension, FlexDirection, NodeId, Style};
use taffy::style::Overflow;

/// An opaque handle belonging to the `Ui` that created it.
/// Rebuilding a page creates a new identity; handles cannot cross UI trees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetId(pub(crate) usize, pub(crate) usize);

impl WidgetId {
    pub(crate) fn root() -> Self {
        static NEXT_TREE: AtomicUsize = AtomicUsize::new(1);
        let tree = NEXT_TREE
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("UI identity space exhausted");
        Self(0, tree)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SliderColors {
    pub filled: Color,
    pub empty: Color,
    pub pointer: Color,
    pub border: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinnerSize {
    Normal,
    Large,
}

/// How text behaves when its content is wider than its widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFlow {
    /// Wrap when the available height fits the wrapped lines; otherwise use an ellipsis.
    #[default]
    Auto,
    /// Keep one line and use an ellipsis when it overflows.
    SingleLine,
    /// Wrap into the available width.
    Wrap,
}

impl SpinnerSize {
    pub const fn bar_count(self) -> usize {
        match self {
            Self::Normal => 8,
            Self::Large => 12,
        }
    }
}

#[derive(Clone, Debug)]
pub enum WidgetKind<Action> {
    Container,
    Scroll {
        offset_y: f32,
    },
    Label(String),
    PromptHint {
        icon: char,
        label: String,
        action: Option<Action>,
    },
    Button {
        label: String,
        action: Action,
    },
    Choice {
        label: String,
        selected: bool,
        action: Action,
    },
    Toggle {
        label: String,
        checked: bool,
        action: Action,
    },
    Checkbox {
        label: String,
        checked: bool,
        action: Action,
    },
    SelectorCell {
        label: String,
        detail: String,
        action: Action,
    },
    Slider {
        label: String,
        value: f32,
        step: f32,
        action: Action,
    },
    Image {
        asset: String,
        options: ImageOptions,
    },
    Spinner {
        size: SpinnerSize,
    },
    Progress {
        value: f32,
    },
}

impl<Action> WidgetKind<Action> {
    pub(crate) fn validate(&self) -> Result<(), UiError> {
        let invalid = |property| Err(UiError::InvalidWidgetValue { property });
        match self {
            Self::Scroll { offset_y } if !offset_y.is_finite() || *offset_y < 0.0 => {
                invalid("offset_y")
            }
            Self::Slider { value, .. } | Self::Progress { value }
                if !value.is_finite() || !(0.0..=1.0).contains(value) =>
            {
                invalid("value")
            }
            Self::Slider { step, .. } if !step.is_finite() || *step <= 0.0 => invalid("step"),
            _ => Ok(()),
        }
    }

    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::Label(text) => Some(text),
            Self::PromptHint { label, .. } => Some(label),
            Self::Button { label, .. } | Self::Choice { label, .. } => Some(label),
            Self::Toggle { label, .. }
            | Self::Checkbox { label, .. }
            | Self::SelectorCell { label, .. }
            | Self::Slider { label, .. } => Some(label),
            _ => None,
        }
    }

    pub(crate) fn action(&self) -> Option<&Action> {
        match self {
            Self::Button { action, .. } | Self::Choice { action, .. } => Some(action),
            Self::Toggle { action, .. }
            | Self::Checkbox { action, .. }
            | Self::SelectorCell { action, .. }
            | Self::Slider { action, .. } => Some(action),
            Self::PromptHint { action, .. } => action.as_ref(),
            _ => None,
        }
    }
}

/// A widget and its styling, ready to insert into a UI tree.
pub struct WidgetSpec<Action> {
    pub kind: WidgetKind<Action>,
    pub layout: Style,
    pub appearance: Appearance,
}

impl<Action> WidgetSpec<Action> {
    pub fn prompt_hint(icon: char, label: impl Into<String>, action: Option<Action>) -> Self {
        Self {
            kind: WidgetKind::PromptHint {
                icon,
                label: label.into(),
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }
    pub fn column() -> Self {
        Self {
            kind: WidgetKind::Container,
            layout: Style {
                flex_direction: FlexDirection::Column,
                ..Style::default()
            },
            appearance: Appearance::default(),
        }
    }

    pub fn row() -> Self {
        Self {
            kind: WidgetKind::Container,
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    pub fn scroll() -> Self {
        Self {
            kind: WidgetKind::Scroll { offset_y: 0.0 },
            layout: Style {
                flex_direction: FlexDirection::Column,
                overflow: LayoutPoint {
                    x: Overflow::Hidden,
                    y: Overflow::Scroll,
                },
                ..Style::default()
            },
            appearance: Appearance::default(),
        }
    }

    pub fn label(text: impl Into<String>) -> Self {
        Self {
            kind: WidgetKind::Label(text.into()),
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    pub fn button(label: impl Into<String>, action: Action) -> Self {
        Self {
            kind: WidgetKind::Button {
                label: label.into(),
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A selectable row with a visible selected indicator.
    pub fn choice(label: impl Into<String>, selected: bool, action: Action) -> Self {
        Self {
            kind: WidgetKind::Choice {
                label: label.into(),
                selected,
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A focusable on/off control. Its action is emitted after the value changes.
    pub fn toggle(label: impl Into<String>, checked: bool, action: Action) -> Self {
        Self {
            kind: WidgetKind::Toggle {
                label: label.into(),
                checked,
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A square consent checkbox; unlike a switch it represents a discrete choice.
    pub fn checkbox(label: impl Into<String>, checked: bool, action: Action) -> Self {
        Self {
            kind: WidgetKind::Checkbox {
                label: label.into(),
                checked,
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A passive, determinate progress bar in the inclusive range 0.0..=1.0.
    pub fn progress(value: f32) -> Self {
        Self {
            kind: WidgetKind::Progress {
                value: if value.is_finite() {
                    value.clamp(0.0, 1.0)
                } else {
                    0.0
                },
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A list row whose action can open an application-defined choice menu.
    pub fn selector_cell(
        label: impl Into<String>,
        detail: impl Into<String>,
        action: Action,
    ) -> Self {
        Self {
            kind: WidgetKind::SelectorCell {
                label: label.into(),
                detail: detail.into(),
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// A focusable value control in the inclusive range 0.0..=1.0.
    pub fn slider(label: impl Into<String>, value: f32, step: f32, action: Action) -> Self {
        Self {
            kind: WidgetKind::Slider {
                label: label.into(),
                value: if value.is_finite() {
                    value.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                step: if step.is_finite() && step > 0.0 {
                    step
                } else {
                    0.1
                },
                action,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    pub fn image(asset: impl Into<String>) -> Self {
        Self::image_with_options(asset, ImageOptions::default())
    }

    pub fn spinner(size: SpinnerSize) -> Self {
        let length = match size {
            SpinnerSize::Normal => 48.0,
            SpinnerSize::Large => 96.0,
        };
        Self {
            kind: WidgetKind::Spinner { size },
            layout: Style {
                size: taffy::geometry::Size {
                    width: Dimension::length(length),
                    height: Dimension::length(length),
                },
                ..Style::default()
            },
            appearance: Appearance::default(),
        }
    }

    pub fn image_with_options(asset: impl Into<String>, options: ImageOptions) -> Self {
        Self {
            kind: WidgetKind::Image {
                asset: asset.into(),
                options,
            },
            layout: Style::default(),
            appearance: Appearance::default(),
        }
    }

    /// Replaces the entire layout style, including a column's direction or a
    /// scroll view's overflow settings.
    pub fn layout(mut self, layout: Style) -> Self {
        self.layout = layout;
        self
    }

    /// Edits the default layout while preserving the widget's other settings.
    pub fn update_layout(mut self, edit: impl FnOnce(&mut Style)) -> Self {
        edit(&mut self.layout);
        self
    }

    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn update_appearance(mut self, edit: impl FnOnce(&mut Appearance)) -> Self {
        edit(&mut self.appearance);
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Appearance {
    pub background: Option<Color>,
    pub disabled_background: Option<Color>,
    pub focus_background: Option<Color>,
    pub hover_background: Option<Color>,
    pub foreground: Color,
    pub disabled_foreground: Option<Color>,
    pub border_color: Option<Color>,
    pub disabled_border_color: Option<Color>,
    pub border_width: f32,
    pub focus_ring: Color,
    pub focus_glow: Option<Color>,
    pub focus_ring_width: f32,
    /// Extra space outside the widget for its focus border.
    pub focus_outset: f32,
    pub corner_radius: f32,
    /// Draw a soft shadow while this widget is not focused.
    pub idle_shadow: bool,
    pub font_size: f32,
    pub text_inset: Point,
    pub text_align: TextAlign,
    pub text_flow: TextFlow,
    pub font: FontRole,
    pub selection_color: Option<Color>,
    pub selection_mark_color: Option<Color>,
    pub detail_on_color: Option<Color>,
    pub slider_colors: Option<SliderColors>,
    /// Accent strip for a selected sidebar row.
    pub selection_bar: Option<Color>,
    /// Whether a scroll container paints its position indicator.
    pub scroll_indicator: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            background: None,
            disabled_background: None,
            focus_background: None,
            hover_background: None,
            foreground: Color::WHITE,
            disabled_foreground: None,
            border_color: None,
            disabled_border_color: None,
            border_width: 0.0,
            focus_ring: Color::rgb(86, 195, 255),
            focus_glow: None,
            focus_ring_width: 2.0,
            focus_outset: 0.0,
            corner_radius: 0.0,
            idle_shadow: false,
            font_size: 20.0,
            text_inset: Point { x: 0.0, y: 0.0 },
            text_align: TextAlign::Start,
            text_flow: TextFlow::Auto,
            font: FontRole::Body,
            selection_color: None,
            selection_mark_color: None,
            detail_on_color: None,
            slider_colors: None,
            selection_bar: None,
            scroll_indicator: true,
        }
    }
}

impl Appearance {
    pub fn text_style(&self) -> nivora_platform::TextStyle {
        nivora_platform::TextStyle {
            font_size: self.font_size,
            font: self.font,
            align: self.text_align,
        }
    }
}

#[derive(Debug)]
pub enum UiError {
    UnknownWidget(WidgetId),
    WrongWidgetKind {
        id: WidgetId,
        expected: &'static str,
    },
    InvalidWidgetValue {
        property: &'static str,
    },
    NotContainer(WidgetId),
    NotLeaf(WidgetId),
    ScrollAlreadyHasContent(WidgetId),
    NotFocusable(WidgetId),
    InvalidVirtualList,
    InvalidVirtualListItem,
    TooManyDialogButtons,
    UncancelableDialogWithoutButtons,
    SelectionIndexOutOfBounds {
        selected: usize,
        len: usize,
    },
    UncancelableSelectionWithoutOptions,
    Layout(taffy::TaffyError),
}

impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownWidget(id) => write!(f, "unknown widget {}", id.0),
            Self::WrongWidgetKind { id, expected } => write!(f, "widget {id:?} must be {expected}"),
            Self::InvalidWidgetValue { property } => write!(f, "invalid widget {property}"),
            Self::NotContainer(id) => write!(f, "widget {} is not a container", id.0),
            Self::NotLeaf(id) => write!(f, "widget {} is not a replaceable leaf", id.0),
            Self::ScrollAlreadyHasContent(id) => {
                write!(f, "scroll widget {} already has content", id.0)
            }
            Self::NotFocusable(id) => write!(f, "widget {} cannot receive focus", id.0),
            Self::InvalidVirtualList => {
                write!(
                    f,
                    "virtual list requires a positive finite row height and representable extent"
                )
            }
            Self::InvalidVirtualListItem => write!(f, "virtual list items must be leaf widgets"),
            Self::TooManyDialogButtons => write!(f, "a dialog supports at most three buttons"),
            Self::UncancelableDialogWithoutButtons => {
                write!(f, "a dialog without buttons must be cancelable")
            }
            Self::SelectionIndexOutOfBounds { selected, len } => {
                write!(f, "selection index {selected} is outside {len} options")
            }
            Self::UncancelableSelectionWithoutOptions => {
                write!(f, "a selection without options must be cancelable")
            }
            Self::Layout(error) => write!(f, "layout error: {error}"),
        }
    }
}

impl std::error::Error for UiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Layout(error) => Some(error),
            _ => None,
        }
    }
}

impl From<taffy::TaffyError> for UiError {
    fn from(value: taffy::TaffyError) -> Self {
        Self::Layout(value)
    }
}

pub(crate) struct Widget<Action> {
    pub(crate) layout_node: NodeId,
    pub(crate) kind: WidgetKind<Action>,
    pub(crate) style: Style,
    pub(crate) appearance: Appearance,
    pub(crate) parent: Option<WidgetId>,
    pub(crate) children: Vec<WidgetId>,
    pub(crate) rect: Rect,
    pub(crate) visible: bool,
    pub(crate) enabled: bool,
    pub(crate) focusable: bool,
    pub(crate) display_text: Option<String>,
    pub(crate) text_wraps: bool,
    pub(crate) full_text_width: f32,
    pub(crate) text_display_size: Option<Size>,
    pub(crate) measurements: RefCell<Vec<(Option<u32>, Size)>>,
}

impl<Action> Widget<Action> {
    pub(crate) fn measure_text(&self, measurer: &impl TextMeasurer, width: Option<f32>) -> Size {
        let key = width.map(f32::to_bits);
        {
            let measurements = self.measurements.borrow();
            if let Some((_, size)) = measurements.iter().find(|(cached, _)| *cached == key) {
                return *size;
            }
            // A wider constraint cannot reflow text that already fits without wrapping.
            if let Some(width) = width
                && let Some((_, size)) = measurements
                    .iter()
                    .find(|(cached, size)| cached.is_none() && size.width <= width)
            {
                return *size;
            }
        }
        let size = measurer.measure_text(
            self.kind.text().unwrap_or_default(),
            self.appearance.text_style(),
            width,
        );
        let mut cache = self.measurements.borrow_mut();
        // Bound per-widget storage during continuous window resizing.
        if cache.len() == 8 {
            cache.remove(0);
        }
        cache.push((key, size));
        size
    }

    pub(crate) fn invalidate_text(&mut self) {
        self.measurements.get_mut().clear();
        self.text_display_size = None;
    }
}
