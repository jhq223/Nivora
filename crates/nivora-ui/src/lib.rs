//! Build controller- and touch-friendly interfaces with typed Rust actions.
//!
//! A [`Ui`] owns a persistent widget tree. [`Theme`] constructs styled
//! widgets, while [`Navigator`] optionally adds a page stack, dialogs, menus,
//! and notifications. Layout produces a backend-neutral
//! [`Frame`](nivora_platform::Frame); the host supplies input and rendering.
//!
//! # Quick start
//!
//! ```rust
//! use nivora_ui::{Theme, UiError, WidgetSpec};
//!
//! #[derive(Clone)]
//! enum Action { Continue }
//!
//! # fn main() -> Result<(), UiError> {
//! let theme = Theme::light();
//! let mut ui = theme.page::<Action>()?;
//! let column = ui.insert(ui.root(), WidgetSpec::column())?;
//! ui.insert(column, theme.label("Welcome", 28.0))?;
//! ui.insert(column, theme.primary_button("Continue", Action::Continue))?;
//! # Ok(())
//! # }
//! ```

mod dialog;
mod dropdown;
mod i18n;
mod navigation;
mod notification;
mod screen;
mod theme;
mod ui;
mod virtual_list;
mod widget;

pub use dialog::Dialog;
pub use dropdown::Dropdown;
pub use i18n::Localizer;

rust_i18n::i18n!("locales", fallback = "en-US");
pub use navigation::{BackBehavior, NavigationEvent, Navigator, PageOptions};
pub use nivora_platform::TextAlign;
pub use notification::NotificationSide;
pub use screen::{ControllerButton, ControllerLayout, Hint, HintSide, ScreenFrame};
pub use theme::{ButtonStyle, Palette, Theme, ThemeVariant};
pub use ui::{FocusNavigation, Ui};
pub use virtual_list::VirtualList;
pub use widget::{
    Appearance, SliderColors, SpinnerSize, TextFlow, UiError, WidgetId, WidgetKind, WidgetSpec,
};

pub use taffy::geometry::Rect as LayoutRect;
pub use taffy::geometry::Size as LayoutSize;
pub use taffy::prelude::Style as LayoutStyle;
pub use taffy::prelude::{AlignItems, Dimension as LayoutDimension, FlexDirection, JustifyContent};
pub use taffy::style::LengthPercentage as LayoutLengthPercentage;
pub use taffy::style::LengthPercentageAuto as LayoutLengthPercentageAuto;
