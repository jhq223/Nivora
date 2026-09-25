use std::time::Duration;

use nivora_platform::{DrawCommand, Frame, InputEvent, Key, Rect, Size, TextMeasurer};

use crate::notification::{NotificationCenter, NotificationSide};
use crate::{Dialog, Dropdown, Theme, Ui, UiError, WidgetId};

#[derive(Clone, Copy)]
enum PageMode {
    Screen {
        back: BackBehavior,
    },
    Modal {
        cancelable: bool,
        dismiss_on_outside_tap: bool,
    },
}

/// What the navigator does when Back is pressed on a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackBehavior {
    #[default]
    Pop,
    Ignore,
}

/// Options for a regular page; layout and focus behavior belong to its `Ui`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageOptions {
    pub translucent: bool,
    pub back: BackBehavior,
}

struct Page<Action> {
    ui: Ui<Action>,
    dismiss_controls: Option<Vec<WidgetId>>,
    translucent: bool,
    mode: PageMode,
    entrance: Option<Entrance>,
    exit_duration: Duration,
}

struct ExitingPage<Action> {
    page: Page<Action>,
    progress: f32,
}

struct Entrance {
    progress: f32,
    offset_y: f32,
    duration: Duration,
    region: Option<Rect>,
}

impl Entrance {
    fn eased(&self) -> f32 {
        1.0 - (1.0 - self.progress).powi(2)
    }
}

fn animate_command(command: &mut DrawCommand, opacity: f32, offset_y: f32) {
    match command {
        DrawCommand::PushClip { rect } => {
            rect.y += offset_y;
        }
        DrawCommand::Image { rect, options, .. } => {
            rect.y += offset_y;
            options.opacity = (f32::from(options.opacity) * opacity).round() as u8;
        }
        DrawCommand::FillRect { rect, color }
        | DrawCommand::FillRoundedRect { rect, color, .. }
        | DrawCommand::StrokeRect { rect, color, .. }
        | DrawCommand::StrokeRoundedRect { rect, color, .. } => {
            rect.y += offset_y;
            color.a = (f32::from(color.a) * opacity).round() as u8;
        }
        DrawCommand::FocusRing {
            rect, base, glow, ..
        } => {
            rect.y += offset_y;
            base.a = (f32::from(base.a) * opacity).round() as u8;
            glow.a = (f32::from(glow.a) * opacity).round() as u8;
        }
        DrawCommand::BoxShadow { rect, color, .. } => {
            rect.y += offset_y;
            color.a = (f32::from(color.a) * opacity).round() as u8;
        }
        DrawCommand::Text { bounds, color, .. } => {
            bounds.y += offset_y;
            color.a = (f32::from(color.a) * opacity).round() as u8;
        }
        DrawCommand::StrokeLine {
            from, to, color, ..
        } => {
            from.y += offset_y;
            to.y += offset_y;
            color.a = (f32::from(color.a) * opacity).round() as u8;
        }
        DrawCommand::PopClip => {}
    }
}

fn moves_in_region(command: &DrawCommand, region: Option<Rect>) -> bool {
    let bounds = match command {
        // Keep viewport clips anchored while their contents settle into place.
        DrawCommand::PushClip { .. } | DrawCommand::PopClip => return false,
        DrawCommand::Text { bounds, .. } => *bounds,
        DrawCommand::StrokeLine { from, to, .. } => Rect {
            x: from.x.min(to.x),
            y: from.y.min(to.y),
            width: (to.x - from.x).abs().max(1.0),
            height: (to.y - from.y).abs().max(1.0),
        },
        DrawCommand::FillRect { rect, .. }
        | DrawCommand::FillRoundedRect { rect, .. }
        | DrawCommand::StrokeRect { rect, .. }
        | DrawCommand::StrokeRoundedRect { rect, .. }
        | DrawCommand::FocusRing { rect, .. }
        | DrawCommand::BoxShadow { rect, .. }
        | DrawCommand::Image { rect, .. } => *rect,
    };
    region.is_none_or(|region| {
        bounds.x >= region.x
            && bounds.x + bounds.width <= region.x + region.width + 0.01
            && bounds.y < region.y + region.height
            && bounds.y + bounds.height > region.y
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum NavigationEvent<Action> {
    Action(Action),
    PagePopped,
    BackAtRoot,
}

/// A page stack with modal overlays and timed notifications.
///
/// Only the top page receives input. Call [`layout`](Self::layout) before
/// obtaining a frame or anchoring a dropdown; call [`advance`](Self::advance)
/// while transitions or notifications are active.
pub struct Navigator<Action> {
    pages: Vec<Page<Action>>,
    exiting: Option<ExitingPage<Action>>,
    outside_press: bool,
    notifications: NotificationCenter,
    animations_enabled: bool,
}

impl<Action> Navigator<Action> {
    /// Creates a navigator with one root page.
    pub fn new(root: Ui<Action>) -> Self {
        Self::with_root_options(root, PageOptions::default())
    }

    pub fn with_root_options(root: Ui<Action>, options: PageOptions) -> Self {
        Self {
            pages: vec![Page {
                ui: root,
                dismiss_controls: None,
                translucent: options.translucent,
                mode: PageMode::Screen { back: options.back },
                entrance: None,
                exit_duration: Duration::from_millis(200),
            }],
            exiting: None,
            outside_press: false,
            notifications: NotificationCenter::default(),
            animations_enabled: true,
        }
    }

    /// Enables decorative control and page motion; spinners remain active.
    pub fn set_animations_enabled(&mut self, enabled: bool) {
        self.animations_enabled = enabled;
        for page in &mut self.pages {
            page.ui.set_animations_enabled(enabled);
            if !enabled {
                page.entrance = None;
            }
        }
        if !enabled {
            self.exiting = None;
        }
    }

    /// Queues a noninteractive message above the current page and modal.
    /// It becomes visible and starts its timer at the next layout.
    pub fn notify(&mut self, theme: Theme, text: impl Into<String>) {
        self.notify_on(theme, text, NotificationSide::Right);
    }

    /// Queues a notification at the chosen edge, with a separate stack per edge.
    /// It becomes visible and starts its timer at the next layout.
    pub fn notify_on(&mut self, theme: Theme, text: impl Into<String>, side: NotificationSide) {
        self.notifications.notify(theme, text.into(), side);
    }

    pub fn depth(&self) -> usize {
        self.pages.len()
    }

    /// Whether a modal owns the active input layer. Host shortcuts should not
    /// dispatch screen actions while this is true.
    pub fn is_modal_active(&self) -> bool {
        matches!(
            self.pages.last().map(|page| page.mode),
            Some(PageMode::Modal { .. })
        )
    }

    /// False while a dismissed modal still covers the underlying page. Hosts
    /// can use this for shortcuts and virtual-list navigation before `handle`.
    pub fn accepts_input(&self) -> bool {
        !self
            .exiting
            .as_ref()
            .is_some_and(|page| matches!(page.page.mode, PageMode::Modal { .. }))
    }

    pub fn active(&self) -> &Ui<Action> {
        &self
            .pages
            .last()
            .expect("navigator always has a root page")
            .ui
    }

    pub fn active_mut(&mut self) -> &mut Ui<Action> {
        &mut self
            .pages
            .last_mut()
            .expect("navigator always has a root page")
            .ui
    }

    pub fn push(&mut self, ui: Ui<Action>, translucent: bool) {
        self.push_with_options(
            ui,
            PageOptions {
                translucent,
                ..PageOptions::default()
            },
        );
    }

    pub fn push_screen(&mut self, ui: Ui<Action>) {
        self.push_with_options(ui, PageOptions::default());
    }

    /// Slides a fully opaque screen into place over 140 ms without drawing old content.
    pub fn push_screen_animated(&mut self, ui: Ui<Action>) {
        self.push_screen(ui);
        if !self.animations_enabled {
            return;
        }
        self.pages.last_mut().expect("screen was pushed").entrance = Some(Entrance {
            progress: 0.0,
            offset_y: 8.0,
            duration: Duration::from_millis(140),
            region: None,
        });
    }

    pub fn push_with_options(&mut self, mut ui: Ui<Action>, options: PageOptions) {
        self.exiting = None;
        ui.set_animations_enabled(self.animations_enabled);
        if !self.active().focus_visible() {
            ui.set_focus_visible(false);
        }
        self.pages.push(Page {
            ui,
            dismiss_controls: None,
            translucent: options.translucent,
            mode: PageMode::Screen { back: options.back },
            entrance: None,
            exit_duration: Duration::from_millis(200),
        });
    }

    /// Replaces the active screen without increasing stack depth.
    pub fn replace(&mut self, ui: Ui<Action>) -> Ui<Action> {
        self.replace_with_options(ui, PageOptions::default())
    }

    /// Replaces a screen with a 140 ms slide, keeping its content fully opaque.
    pub fn replace_animated(&mut self, ui: Ui<Action>) {
        self.replace(ui);
        if !self.animations_enabled {
            return;
        }
        self.pages.last_mut().expect("screen exists").entrance = Some(Entrance {
            progress: 0.0,
            offset_y: 8.0,
            duration: Duration::from_millis(140),
            region: None,
        });
    }

    /// Limits the current screen entrance to this content area, keeping surrounding
    /// navigation and chrome still. Call after layout; viewport clips stay fixed.
    pub fn set_screen_transition_region(&mut self, region: Rect) {
        let page = self.pages.last_mut().expect("root page exists");
        if matches!(page.mode, PageMode::Screen { .. })
            && let Some(entrance) = &mut page.entrance
        {
            entrance.region = Some(region);
        }
    }

    pub fn replace_with_options(&mut self, mut ui: Ui<Action>, options: PageOptions) -> Ui<Action> {
        self.exiting = None;
        ui.set_animations_enabled(self.animations_enabled);
        if !self.active().focus_visible() {
            ui.set_focus_visible(false);
        }
        let top = self
            .pages
            .last_mut()
            .expect("navigator always has a root page");
        std::mem::replace(
            top,
            Page {
                ui,
                dismiss_controls: None,
                translucent: options.translucent,
                mode: PageMode::Screen { back: options.back },
                entrance: None,
                exit_duration: Duration::from_millis(200),
            },
        )
        .ui
    }

    /// Adds a modal dialog above the active page.
    pub fn push_dialog(&mut self, theme: Theme, dialog: Dialog<Action>) -> Result<(), UiError> {
        let cancelable = dialog.is_cancelable();
        let (ui, buttons) = dialog.build_with_buttons(theme)?;
        self.push_modal(ui, cancelable, false, 0.0, Duration::from_millis(200));
        self.pages
            .last_mut()
            .expect("dialog was pushed")
            .dismiss_controls = Some(buttons);
        Ok(())
    }

    /// Adds a compact choice menu above the active page.
    pub fn push_dropdown(
        &mut self,
        theme: Theme,
        dropdown: Dropdown<Action>,
    ) -> Result<(), UiError> {
        let cancelable = dropdown.is_cancelable();
        let ui = dropdown.build(theme)?;
        self.push_modal(ui, cancelable, true, 8.0, Duration::from_millis(120));
        Ok(())
    }

    /// Places the menu beside a laid-out widget on the active page.
    pub fn push_dropdown_at(
        &mut self,
        theme: Theme,
        anchor: WidgetId,
        dropdown: Dropdown<Action>,
    ) -> Result<(), UiError> {
        let rect = self
            .active()
            .rect(anchor)
            .ok_or(UiError::UnknownWidget(anchor))?;
        let viewport = self.active().viewport_size();
        let cancelable = dropdown.is_cancelable();
        let ui = dropdown.anchored_at(rect, viewport).build(theme)?;
        self.push_modal(ui, cancelable, true, 8.0, Duration::from_millis(120));
        Ok(())
    }

    fn push_modal(
        &mut self,
        mut ui: Ui<Action>,
        cancelable: bool,
        dismiss_on_outside_tap: bool,
        offset_y: f32,
        duration: Duration,
    ) {
        self.exiting = None;
        self.outside_press = false;
        ui.set_animations_enabled(self.animations_enabled);
        if !self.active().focus_visible() {
            ui.set_focus_visible(false);
        }
        self.pages.push(Page {
            ui,
            dismiss_controls: None,
            translucent: true,
            mode: PageMode::Modal {
                cancelable,
                dismiss_on_outside_tap,
            },
            entrance: self.animations_enabled.then_some(Entrance {
                progress: 0.0,
                offset_y,
                duration,
                region: None,
            }),
            exit_duration: duration,
        });
    }

    /// Removes the top page. Opaque screens reveal the retained page with an
    /// entrance; modal and translucent pages remain visible during their exit fade.
    pub fn dismiss(&mut self) -> bool {
        if self.pages.len() <= 1 || self.exiting.is_some() {
            return false;
        }
        let mut page = self.pages.pop().expect("checked above");
        if !self.animations_enabled {
            return true;
        }
        if matches!(page.mode, PageMode::Screen { .. }) && !page.translucent {
            self.pages.last_mut().expect("root remains").entrance = Some(Entrance {
                progress: 0.0,
                offset_y: -8.0,
                duration: Duration::from_millis(140),
                region: None,
            });
            return true;
        }
        page.entrance = None;
        self.exiting = Some(ExitingPage {
            page,
            progress: 0.0,
        });
        true
    }

    /// Returns the removed page. The root page cannot be popped.
    pub fn pop(&mut self) -> Option<Ui<Action>> {
        self.exiting = None;
        if self.pages.len() > 1 {
            self.pages.pop().map(|page| page.ui)
        } else {
            None
        }
    }

    /// Lays out visible pages and notifications in logical coordinates.
    pub fn layout(&mut self, size: Size, measurer: &impl TextMeasurer) -> Result<(), UiError> {
        for page in &mut self.pages {
            page.ui.layout(size, measurer)?;
        }
        if let Some(exiting) = &mut self.exiting {
            exiting.page.ui.layout(size, measurer)?;
        }
        self.notifications.layout(size, measurer);
        Ok(())
    }

    /// Combines visible pages, transitions, and notifications into a display list.
    pub fn frame(&self) -> Frame {
        let top = self.pages.len() - 1;
        let mut first = top;
        while first > 0 && self.pages[first].translucent {
            first -= 1;
        }
        let mut frame = Frame::default();
        for page in &self.pages[first..=top] {
            let mut layer = page.ui.frame();
            if let Some(entrance) = &page.entrance {
                let eased = entrance.eased();
                let opaque_screen =
                    !page.translucent && matches!(page.mode, PageMode::Screen { .. });
                if !opaque_screen && let Some(backdrop) = layer.commands.first_mut() {
                    animate_command(backdrop, eased, 0.0);
                }
                for command in layer.commands.iter_mut().skip(1) {
                    if opaque_screen {
                        if moves_in_region(command, entrance.region) {
                            animate_command(command, 1.0, entrance.offset_y * (1.0 - eased));
                        }
                    } else {
                        animate_command(command, eased, entrance.offset_y * (1.0 - eased));
                    }
                }
            }
            frame.size = layer.size;
            frame.commands.extend(layer.commands);
        }
        if let Some(exiting) = &self.exiting {
            let mut layer = exiting.page.ui.frame();
            let opacity = (1.0 - exiting.progress).powi(2);
            for command in &mut layer.commands {
                animate_command(command, opacity, 0.0);
            }
            frame.commands.extend(layer.commands);
        }
        self.notifications.paint(&mut frame);
        frame
    }

    /// Advances animations on the active page and reports whether to redraw.
    /// Advances animations; returns whether another redraw is useful.
    pub fn advance(&mut self, delta: Duration) -> bool {
        let page = self
            .pages
            .last_mut()
            .expect("navigator always has a root page");
        let active = page.ui.advance(delta);
        let entrance_active = page.entrance.is_some();
        if let Some(entrance) = &mut page.entrance {
            entrance.progress = (entrance.progress
                + delta.as_secs_f32() / entrance.duration.as_secs_f32())
            .min(1.0);
            if entrance.progress >= 1.0 {
                page.entrance = None;
            }
        }
        let exiting_active = if let Some(exiting) = &mut self.exiting {
            exiting.progress = (exiting.progress
                + delta.as_secs_f32() / exiting.page.exit_duration.as_secs_f32())
            .min(1.0);
            if exiting.progress >= 1.0 {
                self.exiting = None;
            }
            true
        } else {
            false
        };
        let notifications_active = self.notifications.advance(delta);
        active || entrance_active || exiting_active || notifications_active
    }

    /// Dispatches input to the top page and handles modal or Back behavior.
    pub fn handle(&mut self, event: InputEvent) -> Option<NavigationEvent<Action>>
    where
        Action: Clone,
    {
        if !self.accepts_input() {
            return None;
        }
        if let PageMode::Modal {
            cancelable,
            dismiss_on_outside_tap,
        } = self.pages.last()?.mode
        {
            match event {
                InputEvent::PointerDown(point) => {
                    self.outside_press = self.active().pointer_target_at(point).is_none();
                    if self.outside_press {
                        return None;
                    }
                }
                InputEvent::PointerUp(point) if std::mem::take(&mut self.outside_press) => {
                    if cancelable
                        && dismiss_on_outside_tap
                        && self.active().pointer_target_at(point).is_none()
                    {
                        self.dismiss();
                        return Some(NavigationEvent::PagePopped);
                    }
                    return None;
                }
                _ => {}
            }
        }
        if event == InputEvent::KeyDown(Key::Back) {
            match self.pages.last()?.mode {
                PageMode::Modal {
                    cancelable: false, ..
                }
                | PageMode::Screen {
                    back: BackBehavior::Ignore,
                } => return None,
                PageMode::Modal {
                    cancelable: true, ..
                }
                | PageMode::Screen {
                    back: BackBehavior::Pop,
                } => {}
            }
            return if self.dismiss() {
                Some(NavigationEvent::PagePopped)
            } else {
                Some(NavigationEvent::BackAtRoot)
            };
        }
        let (source, action) = self.active_mut().handle_with_source(event)?;
        let page = self.pages.last()?;
        if matches!(page.mode, PageMode::Modal { .. })
            && page
                .dismiss_controls
                .as_ref()
                .is_none_or(|buttons| buttons.contains(&source))
        {
            self.dismiss();
        }
        Some(NavigationEvent::Action(action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nivora_platform::{Color, DrawCommand, Point};
    use taffy::prelude::{Dimension, Style};

    struct NoText;

    impl TextMeasurer for NoText {
        fn measure_text(
            &self,
            _text: &str,
            _style: nivora_platform::TextStyle,
            _max_width: Option<f32>,
        ) -> Size {
            Size::default()
        }
    }

    #[test]
    fn screen_motion_preserves_opacity_and_keeps_surrounding_navigation_still()
    -> Result<(), UiError> {
        let mut incoming = Ui::<u8>::new(Color::rgb(240, 240, 240))?;
        let style = Style {
            size: taffy::prelude::Size {
                width: Dimension::length(100.0),
                height: Dimension::length(60.0),
            },
            ..Style::default()
        };
        incoming.insert(
            incoming.root(),
            Theme::light().label("Sidebar", 18.0).layout(style.clone()),
        )?;
        incoming.insert(
            incoming.root(),
            crate::WidgetSpec::image("content").layout(style),
        )?;
        let mut navigator = Navigator::new(Ui::new(Color::rgb(0, 0, 0))?);
        navigator.replace_animated(incoming);
        navigator.layout(
            Size {
                width: 320.0,
                height: 180.0,
            },
            &NoText,
        )?;
        navigator.set_screen_transition_region(Rect {
            x: 100.0,
            y: 0.0,
            width: 100.0,
            height: 180.0,
        });
        let sidebar = |frame: &Frame| {
            frame
                .commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Text {
                        text,
                        bounds,
                        color,
                        ..
                    } if text == "Sidebar" => Some((*bounds, *color)),
                    _ => None,
                })
                .expect("sidebar text")
        };
        let content = |frame: &Frame| {
            frame
                .commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Image { rect, options, .. } => Some((*rect, options.opacity)),
                    _ => None,
                })
                .expect("content image")
        };
        let resting = navigator.active().frame();
        let first = navigator.frame();
        assert_eq!(sidebar(&first), sidebar(&resting));
        assert_eq!(content(&first).1, 255);
        assert!(content(&first).0.y > content(&resting).0.y);
        navigator.advance(Duration::from_millis(70));
        let middle = navigator.frame();
        assert_eq!(sidebar(&middle), sidebar(&resting));
        assert_eq!(content(&middle).1, 255);
        assert!(content(&middle).0.y < content(&first).0.y);
        assert!(content(&middle).0.y > content(&resting).0.y);
        navigator.advance(Duration::from_millis(70));
        assert_eq!(content(&navigator.frame()), content(&resting));
        Ok(())
    }

    #[test]
    fn translucent_page_keeps_previous_page_visible_and_back_pops() -> Result<(), UiError> {
        let root = Ui::<u8>::new(Color::rgb(10, 20, 30))?;
        let overlay = Ui::<u8>::new(Color::TRANSPARENT)?;
        let mut navigator = Navigator::new(root);
        navigator.push(overlay, true);
        navigator.layout(
            Size {
                width: 320.0,
                height: 180.0,
            },
            &NoText,
        )?;
        let frame = navigator.frame();
        assert_eq!(frame.commands.len(), 2);
        assert!(
            matches!(frame.commands[0], DrawCommand::FillRect { color, .. } if color == Color::rgb(10, 20, 30))
        );
        assert_eq!(
            navigator.handle(InputEvent::KeyDown(Key::Back)),
            Some(NavigationEvent::PagePopped)
        );
        assert_eq!(navigator.depth(), 1);
        navigator.advance(Duration::from_millis(200));
        assert_eq!(
            navigator.handle(InputEvent::KeyDown(Key::Back)),
            Some(NavigationEvent::BackAtRoot)
        );
        Ok(())
    }

    #[test]
    fn replace_keeps_one_active_screen() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(10, 20, 30))?);
        let old = navigator.replace(Ui::new(Color::rgb(40, 50, 60))?);
        assert_eq!(navigator.depth(), 1);
        assert!(matches!(
            old.frame().commands[0],
            DrawCommand::FillRect { color, .. } if color == Color::rgb(10, 20, 30)
        ));
        navigator.layout(
            Size {
                width: 100.0,
                height: 80.0,
            },
            &NoText,
        )?;
        assert!(matches!(
            navigator.frame().commands[0],
            DrawCommand::FillRect { color, .. } if color == Color::rgb(40, 50, 60)
        ));
        Ok(())
    }

    #[test]
    fn plain_page_can_ignore_back_without_chrome_or_focus() -> Result<(), UiError> {
        let root = Ui::<u8>::new(Color::rgb(10, 20, 30))?;
        let plain = Ui::<u8>::new(Color::rgb(40, 50, 60))?;
        let mut navigator = Navigator::new(root);
        navigator.push_with_options(
            plain,
            PageOptions {
                back: BackBehavior::Ignore,
                ..PageOptions::default()
            },
        );
        assert_eq!(navigator.active().focused(), None);
        assert_eq!(navigator.handle(InputEvent::KeyDown(Key::Back)), None);
        assert_eq!(navigator.depth(), 2);
        assert!(navigator.pop().is_some());
        let root = Ui::<u8>::new(Color::rgb(10, 20, 30))?;
        let mut navigator = Navigator::with_root_options(
            root,
            PageOptions {
                back: BackBehavior::Ignore,
                ..PageOptions::default()
            },
        );
        assert_eq!(navigator.handle(InputEvent::KeyDown(Key::Back)), None);
        Ok(())
    }

    #[test]
    fn modal_entrance_fades_without_relayout() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(10, 20, 30))?);
        navigator.push_dialog(Theme::dark(), Dialog::new("Ready?").button("OK", 1_u8))?;
        navigator.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &NoText,
        )?;
        let backdrop_alpha = |navigator: &Navigator<u8>| {
            navigator
                .frame()
                .commands
                .into_iter()
                .find_map(|command| match command {
                    DrawCommand::FillRect { color, .. }
                        if color.r == 0 && color.g == 0 && color.b == 0 =>
                    {
                        Some(color.a)
                    }
                    _ => None,
                })
        };
        assert_eq!(backdrop_alpha(&navigator), Some(0));
        assert!(navigator.advance(Duration::from_millis(100)));
        assert!(backdrop_alpha(&navigator).is_some_and(|alpha| alpha > 0 && alpha < 178));
        assert!(navigator.advance(Duration::from_millis(100)));
        assert!(navigator.pages.last().unwrap().entrance.is_none());
        assert_eq!(backdrop_alpha(&navigator), Some(178));
        Ok(())
    }

    #[test]
    fn dropdown_entrance_uses_short_duration() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(10, 20, 30))?);
        navigator.push_dropdown(Theme::dark(), Dropdown::new().option("First", 1_u8))?;
        assert!(navigator.advance(Duration::from_millis(60)));
        assert!(navigator.advance(Duration::from_millis(60)));
        assert!(navigator.pages.last().unwrap().entrance.is_none());
        Ok(())
    }

    #[test]
    fn dialog_exit_fades_and_blocks_repeated_input() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(10, 20, 30))?);
        navigator.push_dialog(Theme::dark(), Dialog::new("Ready?").button("OK", 1_u8))?;
        navigator.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &NoText,
        )?;
        navigator.advance(Duration::from_millis(200));
        assert_eq!(
            navigator.handle(InputEvent::KeyDown(Key::Back)),
            Some(NavigationEvent::PagePopped)
        );
        assert_eq!(navigator.depth(), 1);
        assert_eq!(navigator.handle(InputEvent::KeyDown(Key::Back)), None);
        let backdrop_alpha = |navigator: &Navigator<u8>| {
            navigator
                .frame()
                .commands
                .into_iter()
                .find_map(|command| match command {
                    DrawCommand::FillRect { color, .. }
                        if color.r == 0 && color.g == 0 && color.b == 0 =>
                    {
                        Some(color.a)
                    }
                    _ => None,
                })
        };
        assert_eq!(backdrop_alpha(&navigator), Some(178));
        navigator.advance(Duration::from_millis(100));
        assert!(backdrop_alpha(&navigator).is_some_and(|alpha| alpha > 0 && alpha < 178));
        navigator.advance(Duration::from_millis(100));
        assert!(navigator.exiting.is_none());
        assert_eq!(backdrop_alpha(&navigator), None);
        Ok(())
    }

    #[test]
    fn dropdown_exit_uses_short_duration() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Ui::<u8>::new(Color::rgb(10, 20, 30))?);
        navigator.push_dropdown(Theme::dark(), Dropdown::new().option("First", 1_u8))?;
        navigator.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &NoText,
        )?;
        navigator.advance(Duration::from_millis(120));
        assert_eq!(
            navigator.handle(InputEvent::KeyDown(Key::Back)),
            Some(NavigationEvent::PagePopped)
        );
        navigator.advance(Duration::from_millis(119));
        assert!(navigator.exiting.is_some());
        navigator.advance(Duration::from_millis(1));
        assert!(navigator.exiting.is_none());
        Ok(())
    }

    #[test]
    fn pointer_hides_controller_focus_and_empty_tap_clears_it() -> Result<(), UiError> {
        let theme = Theme::light();
        let mut ui = theme.page::<u8>()?;
        let button = ui.insert(
            ui.root(),
            theme.button("Action", 7).update_layout(|style| {
                style.size.width = Dimension::length(200.0);
                style.size.height = Dimension::length(52.0);
            }),
        )?;
        ui.layout(
            Size {
                width: 320.0,
                height: 180.0,
            },
            &NoText,
        )?;
        assert!(ui.focus_visible());
        let point = ui.rect(button).unwrap().center();
        ui.handle(InputEvent::PointerDown(point));
        assert!(!ui.focus_visible());
        let rect = ui.rect(button).unwrap();
        assert!(ui.frame().commands.iter().any(|command| matches!(
            command,
            DrawCommand::FillRoundedRect { rect: fill, color, .. }
                if *fill == rect && color.a == 28 && color.r == theme.colors.focus.r
        )));
        assert!(
            !ui.frame()
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::FocusRing { .. }))
        );
        assert_eq!(ui.handle(InputEvent::PointerUp(point)), Some(7));
        ui.handle(InputEvent::PointerDown(Point { x: 300.0, y: 150.0 }));
        ui.handle(InputEvent::PointerUp(Point { x: 300.0, y: 150.0 }));
        assert_eq!(ui.focused(), None);
        assert_eq!(ui.handle(InputEvent::KeyDown(Key::Down)), None);
        assert_eq!(ui.focused(), Some(button));
        assert!(ui.focus_visible());
        Ok(())
    }

    #[test]
    fn screen_transitions_never_overlay_outgoing_content() -> Result<(), UiError> {
        let make = |name: &str, color| -> Result<Ui<u8>, UiError> {
            let mut ui = Ui::new(color)?;
            ui.insert(
                ui.root(),
                crate::WidgetSpec::image(name).layout(Style {
                    size: taffy::prelude::Size {
                        width: Dimension::length(80.0),
                        height: Dimension::length(60.0),
                    },
                    ..Style::default()
                }),
            )?;
            Ok(ui)
        };
        let size = Size {
            width: 320.0,
            height: 180.0,
        };
        let mut navigator = Navigator::new(make("old", Color::rgb(10, 20, 30))?);
        navigator.layout(size, &NoText)?;
        navigator.replace_animated(make("new", Color::rgb(40, 50, 60))?);
        navigator.layout(size, &NoText)?;
        for millis in [0, 30, 60, 90] {
            navigator.advance(Duration::from_millis(millis));
            let frame = navigator.frame();
            assert!(
                !frame
                    .commands
                    .iter()
                    .any(|c| matches!(c, DrawCommand::Image { asset, .. } if asset == "old"))
            );
            assert!(
                matches!(frame.commands.first(), Some(DrawCommand::FillRect { color, .. }) if color.a == 255)
            );
        }
        navigator.push_screen_animated(make("detail", Color::rgb(70, 80, 90))?);
        navigator.layout(size, &NoText)?;
        let frame = navigator.frame();
        assert!(
            !frame
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::Image { asset, .. } if asset == "new"))
        );
        assert!(frame.commands.iter().any(|c| matches!(c, DrawCommand::Image { asset, options, .. } if asset == "detail" && options.opacity == 255)));
        navigator.advance(Duration::from_millis(90));
        assert!(
            navigator
                .frame()
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::Image { options, .. } if options.opacity == 255))
        );
        assert!(navigator.dismiss());
        assert!(
            !navigator
                .frame()
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::Image { asset, .. } if asset == "detail"))
        );
        navigator.advance(Duration::from_secs(1));
        assert!(navigator.frame().commands.iter().any(|c| matches!(c, DrawCommand::Image { asset, options, .. } if asset == "new" && options.opacity == 255)));
        Ok(())
    }

    #[test]
    fn slider_has_focus_rectangle_and_checkbox_changes_value() -> Result<(), UiError> {
        let theme = Theme::light();
        let mut ui = theme.page::<u8>()?;
        let root = ui.root();
        ui.set_style(
            root,
            Style {
                flex_direction: taffy::prelude::FlexDirection::Column,
                ..Style::default()
            },
        )?;
        let slider = ui.insert(
            root,
            theme.slider("Volume", 0.5, 0.1, 1).update_layout(|style| {
                style.size.width = Dimension::length(200.0);
                style.size.height = Dimension::length(52.0);
            }),
        )?;
        let checkbox = ui.insert(
            root,
            theme.checkbox("Agree", false, 2).update_layout(|style| {
                style.size.width = Dimension::length(200.0);
                style.size.height = Dimension::length(54.0);
            }),
        )?;
        let progress = ui.insert(root, theme.progress::<u8>(0.25))?;
        ui.layout(
            Size {
                width: 320.0,
                height: 180.0,
            },
            &NoText,
        )?;
        ui.focus(slider)?;
        let slider_rect = ui.rect(slider).unwrap();
        assert!(ui.frame().commands.iter().any(|command| matches!(
            command,
            DrawCommand::FocusRing { rect, .. } if *rect == slider_rect
        )));
        assert!(ui.frame().commands.iter().any(|command| matches!(
            command,
            DrawCommand::FillRoundedRect { rect, .. }
                if rect.width == 26.0 && rect.height == 26.0
        )));
        ui.focus(checkbox)?;
        assert_eq!(ui.handle(InputEvent::KeyDown(Key::Accept)), Some(2));
        assert_eq!(ui.checked(checkbox), Some(true));
        ui.set_progress_value(progress, 2.0)?;
        assert_eq!(ui.progress_value(progress), Some(1.0));
        Ok(())
    }

    #[test]
    fn dropdown_tap_outside_dismisses_without_activating_a_choice() -> Result<(), UiError> {
        let mut navigator = Navigator::new(Theme::light().page::<u8>()?);
        navigator.push_dropdown(Theme::light(), Dropdown::new().option("First", 1_u8))?;
        navigator.layout(
            Size {
                width: 1280.0,
                height: 720.0,
            },
            &NoText,
        )?;
        let outside = Point { x: 4.0, y: 4.0 };
        assert_eq!(navigator.handle(InputEvent::PointerDown(outside)), None);
        assert_eq!(
            navigator.handle(InputEvent::PointerUp(outside)),
            Some(NavigationEvent::PagePopped)
        );
        assert_eq!(navigator.depth(), 1);
        Ok(())
    }
}
