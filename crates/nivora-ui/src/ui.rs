mod input;
mod layout;
mod paint;
#[cfg(feature = "text-input")]
mod text;

use std::time::Duration;

use nivora_platform::{Color, Point, Rect, Size, TextAlign, TextMeasurer};
use taffy::prelude::{Display, Style, TaffyTree};
use unicode_segmentation::UnicodeSegmentation;

use crate::widget::{Appearance, TextFlow, UiError, Widget, WidgetId, WidgetKind, WidgetSpec};

/// How controller arrow keys move focus within a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusNavigation {
    #[default]
    Directional,
    /// Focus changes only through `Ui::focus` or pointer input.
    Explicit,
}

/// Persistent widget tree with a layout node per widget.
///
/// Insert children under [`root`](Self::root), keep the returned [`WidgetId`],
/// and update state through the corresponding getters and setters. Layout is
/// cached until the tree, viewport, or text measurements change.
pub struct Ui<Action> {
    tree: TaffyTree<WidgetId>,
    widgets: Vec<Widget<Action>>,
    root: WidgetId,
    focused: Option<WidgetId>,
    hovered: Option<WidgetId>,
    focus_visible: bool,
    pressed: Option<WidgetId>,
    pointer: Option<PointerGesture>,
    scrollbar_drag: Option<ScrollbarDrag>,
    viewport: Size,
    layout_dirty: bool,
    animations_enabled: bool,
    focus_fade: f32,
    focus_phase: f32,
    spinner_phase: f32,
    has_spinner: bool,
    marquee_checked: Option<WidgetId>,
    marquee: Option<Marquee>,
    focus_shake: Option<FocusShake>,
    focus_navigation: FocusNavigation,
    toggle_motion: Option<ToggleMotion>,
    click_motion: Option<ClickMotion>,
}

struct ClickMotion {
    id: WidgetId,
    progress: f32,
}

struct FocusShake {
    id: WidgetId,
    direction: nivora_platform::Key,
    elapsed: f32,
}

struct Marquee {
    id: WidgetId,
    full_width: f32,
    elapsed: f32,
}

impl Marquee {
    fn period(&self) -> f32 {
        1.5 + (self.full_width + 50.0) / 50.0
    }

    fn offset(&self) -> f32 {
        (self.elapsed - 1.5).max(0.0) * 50.0
    }
}

impl FocusShake {
    fn offset(&self) -> Point {
        let t = self.elapsed * 100.0;
        let distance = (17.0 * (-0.35 * t).exp() * (0.8 * t).sin()).round();
        match self.direction {
            nivora_platform::Key::Right => Point {
                x: distance,
                y: 0.0,
            },
            nivora_platform::Key::Left => Point {
                x: -distance,
                y: 0.0,
            },
            nivora_platform::Key::Down => Point {
                x: 0.0,
                y: distance,
            },
            nivora_platform::Key::Up => Point {
                x: 0.0,
                y: -distance,
            },
            _ => Point { x: 0.0, y: 0.0 },
        }
    }
}

impl ClickMotion {
    fn opacity(&self) -> f32 {
        if self.progress < 0.5 {
            (self.progress * 2.0).powi(2)
        } else {
            (1.0 - (self.progress - 0.5) * 2.0).powi(2)
        }
    }
}

struct ToggleMotion {
    id: WidgetId,
    from: f32,
    to: f32,
    progress: f32,
    duration: f32,
}

impl ToggleMotion {
    fn value(&self) -> f32 {
        let eased = 1.0 - (1.0 - self.progress).powi(2);
        self.from + (self.to - self.from) * eased
    }
}

struct PointerGesture {
    start: Point,
    last: Point,
    scroll: Option<WidgetId>,
    dragging: bool,
}

#[derive(Clone, Copy)]
struct ScrollbarDrag {
    id: WidgetId,
    grab_y: f32,
}

struct Scrollbar {
    horizontal: bool,
    track: Rect,
    thumb: Rect,
    max_offset: f32,
}

fn themed_slider_track(rect: Rect) -> Rect {
    let label_width = rect.width * 0.28;
    Rect {
        x: rect.x + label_width,
        y: rect.y,
        width: (rect.width - label_width - 16.0).max(26.0),
        height: rect.height,
    }
}

impl<Action> Ui<Action> {
    fn widget(&self, id: WidgetId) -> Option<&Widget<Action>> {
        (id.1 == self.root.1)
            .then(|| self.widgets.get(id.0))
            .flatten()
    }

    pub(crate) fn validate_id(&self, id: WidgetId) -> Result<(), UiError> {
        self.widget(id)
            .map(|_| ())
            .ok_or(UiError::UnknownWidget(id))
    }

    pub(crate) fn validate_leaf(&self, id: WidgetId) -> Result<(), UiError> {
        let widget = self.widget(id).ok_or(UiError::UnknownWidget(id))?;
        if !widget.children.is_empty()
            || matches!(
                widget.kind,
                WidgetKind::Container
                    | WidgetKind::Scroll { .. }
                    | WidgetKind::HorizontalScroll { .. }
            )
        {
            return Err(UiError::NotLeaf(id));
        }
        Ok(())
    }

    /// Creates a page with the given background color.
    ///
    /// [`Theme::page`](crate::Theme::page) supplies a theme background.
    pub fn new(background: Color) -> Result<Self, UiError> {
        let mut tree = TaffyTree::new();
        let root_style = Style::default();
        let root_node = tree.new_leaf(root_style.clone())?;
        Ok(Self {
            tree,
            widgets: vec![Widget {
                layout_node: root_node,
                kind: WidgetKind::Container,
                style: root_style,
                appearance: Appearance {
                    background: Some(background),
                    ..Appearance::default()
                },
                parent: None,
                children: Vec::new(),
                rect: Rect::default(),
                visible: true,
                enabled: true,
                focusable: false,
                display_text: None,
                text_wraps: false,
                full_text_width: 0.0,
                text_display_size: None,
                measurements: Default::default(),
            }],
            root: WidgetId::root(),
            focused: None,
            hovered: None,
            focus_visible: true,
            pressed: None,
            pointer: None,
            scrollbar_drag: None,
            viewport: Size::default(),
            layout_dirty: true,
            animations_enabled: true,
            focus_fade: 1.0,
            focus_phase: 0.0,
            spinner_phase: 0.0,
            has_spinner: false,
            marquee_checked: None,
            marquee: None,
            focus_shake: None,
            focus_navigation: FocusNavigation::Directional,
            toggle_motion: None,
            click_motion: None,
        })
    }

    pub fn root(&self) -> WidgetId {
        self.root
    }

    pub fn viewport_size(&self) -> Size {
        self.viewport
    }

    pub fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    pub fn hovered(&self) -> Option<WidgetId> {
        self.hovered
    }

    /// Whether a button, scroll view, slider or scrollbar owns a pointer gesture.
    pub fn pointer_active(&self) -> bool {
        self.pointer.is_some() || self.scrollbar_drag.is_some()
    }

    /// Release pointer capture on host focus loss or pointer cancellation.
    pub fn cancel_pointer(&mut self) {
        self.pressed = None;
        self.pointer = None;
        self.scrollbar_drag = None;
        self.hovered = None;
    }

    /// Returns the action of the focused control without activating it.
    pub fn focused_action(&self) -> Option<Action>
    where
        Action: Clone,
    {
        self.focused.and_then(|id| self.action_for(id))
    }

    /// Whether keyboard/controller focus decoration is currently shown.
    pub fn focus_visible(&self) -> bool {
        self.focused.is_some() && self.focus_visible
    }

    /// Controls whether the focused widget draws a controller focus indicator.
    pub fn set_focus_visible(&mut self, visible: bool) {
        self.focus_visible = visible;
    }

    /// Clears focus after a pointer tap on empty space.
    pub fn clear_focus(&mut self) {
        #[cfg(feature = "text-input")]
        self.cancel_text_composition();
        self.focused = None;
        self.focus_visible = false;
        self.focus_shake = None;
        self.marquee_checked = None;
        self.marquee = None;
    }

    /// Returns the interactive widget under a point in logical coordinates.
    pub fn focusable_at(&self, point: Point) -> Option<WidgetId> {
        self.hit_test(self.root, point)
    }

    /// Includes scrollbar tracks as well as focusable controls.
    pub fn pointer_target_at(&self, point: Point) -> Option<WidgetId> {
        self.scrollbar_at(self.root, point)
            .or_else(|| self.focusable_at(point))
    }

    pub fn set_focus_navigation(&mut self, navigation: FocusNavigation) {
        self.focus_navigation = navigation;
    }

    pub fn focus_navigation(&self) -> FocusNavigation {
        self.focus_navigation
    }

    /// Moves controller focus to an enabled, visible, focusable widget.
    pub fn focus(&mut self, id: WidgetId) -> Result<(), UiError> {
        self.validate_id(id)?;
        if !self.is_focus_candidate(id) {
            return Err(UiError::NotFocusable(id));
        }
        if self.focused != Some(id) {
            #[cfg(feature = "text-input")]
            self.cancel_text_composition();
            self.focus_shake = None;
            self.marquee_checked = None;
            self.marquee = None;
        }
        if self.animations_enabled
            && self.focused.is_some_and(|previous| previous != id)
            && self.viewport.width > 0.0
            && self.viewport.height > 0.0
        {
            self.focus_fade = 0.0;
        }
        self.focused = Some(id);
        self.focus_visible = true;
        if self.viewport.width > 0.0 && self.viewport.height > 0.0 {
            self.ensure_focus_visible(id);
        }
        Ok(())
    }

    /// Disables decorative motion. Loading spinners continue to indicate work.
    pub fn set_animations_enabled(&mut self, enabled: bool) {
        self.animations_enabled = enabled;
        if !enabled {
            self.focus_fade = 1.0;
            self.focus_shake = None;
            self.toggle_motion = None;
            self.click_motion = None;
            self.marquee = None;
        }
        self.marquee_checked = None;
    }

    /// Advances visual effects without changing layout or widget state.
    /// Returns `true` while another frame is needed.
    pub fn advance(&mut self, delta: Duration) -> bool {
        let seconds = delta.as_secs_f32();
        if let Some(shake) = &mut self.focus_shake {
            shake.elapsed += seconds;
            if shake.elapsed >= 0.15 {
                self.focus_shake = None;
            }
        }
        if let Some(marquee) = &mut self.marquee {
            marquee.elapsed = (marquee.elapsed + seconds).rem_euclid(marquee.period());
        }
        if self.focus_fade < 1.0 {
            self.focus_fade = (self.focus_fade + seconds / 0.2).min(1.0);
        }
        if let Some(motion) = &mut self.toggle_motion {
            motion.progress = (motion.progress + seconds / motion.duration).min(1.0);
            if motion.progress >= 1.0 {
                self.toggle_motion = None;
            }
        }
        if let Some(motion) = &mut self.click_motion {
            motion.progress = (motion.progress + seconds / 0.4).min(1.0);
            if motion.progress >= 1.0 {
                self.click_motion = None;
            }
        }
        let animated_focus = self.animations_enabled
            && self.focused.is_some_and(|id| {
                self.focus_visible && self.widgets[id.0].appearance.focus_glow.is_some()
            });
        if animated_focus {
            self.focus_phase =
                (self.focus_phase + seconds).rem_euclid(std::f32::consts::TAU * 0.375);
        }
        let animated_spinner = self.has_spinner
            && self.widgets.iter().enumerate().any(|(index, widget)| {
                matches!(&widget.kind, WidgetKind::Spinner { .. })
                    && self.is_visible_in_tree(WidgetId(index, self.root.1))
                    && self.is_on_screen(WidgetId(index, self.root.1))
            });
        if animated_spinner {
            self.spinner_phase = (self.spinner_phase + seconds).fract();
        }
        animated_focus
            || animated_spinner
            || self.focus_fade < 1.0
            || self.toggle_motion.is_some()
            || self.click_motion.is_some()
            || self.focus_shake.is_some()
            || self.marquee.is_some()
    }

    fn text_bounds(&self, id: WidgetId) -> Rect {
        let widget = &self.widgets[id.0];
        let rect = widget.rect;
        if let WidgetKind::ListItem { icon, .. } = &widget.kind {
            let left = if icon.is_some() {
                28.0 + widget.list_item_icon_size()
            } else {
                16.0
            };
            let line = widget.appearance.font_size * 1.25;
            return Rect {
                x: rect.x + left,
                y: rect.y + ((rect.height - line) / 2.0).max(0.0),
                width: (rect.width - left - 16.0).max(0.0),
                height: line.min(rect.height),
            };
        }
        let (text_width, text_height) = match widget.kind {
            WidgetKind::Toggle { .. } => (rect.width - 78.0, rect.height),
            WidgetKind::SelectorCell { .. } => (rect.width * 0.55, rect.height),
            WidgetKind::Choice { .. } => (rect.width - 46.0, rect.height),
            WidgetKind::Checkbox { .. } => (rect.width, rect.height),
            WidgetKind::Slider { .. } if widget.appearance.slider_colors.is_some() => {
                (rect.width * 0.28, rect.height)
            }
            WidgetKind::Slider { .. } => (rect.width, rect.height * 0.75),
            _ => (rect.width, rect.height),
        };
        let center_text = matches!(
            widget.kind,
            WidgetKind::Button { .. }
                | WidgetKind::Choice { .. }
                | WidgetKind::Toggle { .. }
                | WidgetKind::Checkbox { .. }
                | WidgetKind::SelectorCell { .. }
                | WidgetKind::Slider { .. }
        );
        // Preserve a full line box even when an inset exceeds the spare height.
        let vertical_space = ((text_height - widget.appearance.font_size * 1.25) * 0.5).max(0.0);
        let inset_y = if center_text {
            vertical_space
        } else {
            widget.appearance.text_inset.y.max(0.0).min(vertical_space)
        };
        Rect {
            x: rect.x + widget.appearance.text_inset.x,
            y: rect.y + inset_y,
            width: (text_width - widget.appearance.text_inset.x * 2.0).max(0.0),
            height: (text_height - inset_y * 2.0).max(0.0),
        }
    }

    fn refresh_marquee(&mut self) {
        if !self.animations_enabled {
            self.marquee = None;
            return;
        }
        if self.marquee_checked == self.focused {
            return;
        }
        self.marquee_checked = self.focused;
        self.marquee = self.focused.and_then(|id| {
            let widget = &self.widgets[id.0];
            let text = widget.kind.text()?;
            if widget.appearance.text_align != TextAlign::Start
                || matches!(widget.kind, WidgetKind::PromptHint { .. })
                || widget.kind.is_text_input()
                || widget.text_wraps
                || text.contains('\n')
            {
                return None;
            }
            let bounds = self.text_bounds(id);
            let full_width = widget.full_text_width;
            (full_width > bounds.width).then_some(Marquee {
                id,
                full_width,
                elapsed: 0.0,
            })
        });
    }

    fn refresh_text_display(&mut self, measurer: &impl TextMeasurer) {
        for index in 0..self.widgets.len() {
            let id = WidgetId(index, self.root.1);
            let widget = &self.widgets[index];
            let Some(text) = widget.kind.text() else {
                continue;
            };
            let bounds = self.text_bounds(id);
            let display_size = Size {
                width: bounds.width,
                height: bounds.height,
            };
            if widget.text_display_size == Some(display_size) {
                continue;
            }
            let style = widget.appearance.text_style();
            let flow = widget.appearance.text_flow;
            let full_width = widget.measure_text(measurer, None).width;
            let wraps = match flow {
                TextFlow::Wrap => true,
                TextFlow::SingleLine => false,
                TextFlow::Auto => {
                    full_width > bounds.width
                        && widget.measure_text(measurer, Some(bounds.width)).height <= bounds.height
                }
            };
            let display_text = if !wraps && full_width > bounds.width && bounds.width > 0.0 {
                let ends: Vec<usize> = text
                    .grapheme_indices(true)
                    .map(|(i, g)| i + g.len())
                    .collect();
                let mut low = 0;
                let mut high = ends.len();
                while low < high {
                    let middle = (low + high).div_ceil(2);
                    let mut candidate = String::from(&text[..ends[middle - 1]]);
                    candidate.push('…');
                    if measurer.measure_text(&candidate, style, None).width <= bounds.width {
                        low = middle;
                    } else {
                        high = middle - 1;
                    }
                }
                let prefix_end = if low == 0 { 0 } else { ends[low - 1] };
                Some(format!("{}…", &text[..prefix_end]))
            } else {
                None
            };
            let widget = &mut self.widgets[index];
            widget.text_wraps = wraps;
            widget.display_text = display_text;
            widget.full_text_width = full_width;
            widget.text_display_size = Some(display_size);
        }
    }

    fn shake_focus(&mut self, id: WidgetId, direction: nivora_platform::Key) {
        if !self.animations_enabled {
            return;
        }
        self.focus_shake = Some(FocusShake {
            id,
            direction,
            elapsed: 0.0,
        });
    }

    pub fn set_style(&mut self, id: WidgetId, style: Style) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        if widget.style == style {
            return Ok(());
        }
        widget.style = style.clone();
        if widget.visible {
            self.tree.set_style(widget.layout_node, style)?;
        }
        self.layout_dirty = true;
        Ok(())
    }

    pub fn appearance(&self, id: WidgetId) -> Option<Appearance> {
        self.widget(id).map(|widget| widget.appearance)
    }

    /// Updates paint styling; text metrics are invalidated only when text geometry changes.
    pub fn set_appearance(&mut self, id: WidgetId, appearance: Appearance) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        let previous = widget.appearance;
        let text_changed = previous.font_size != appearance.font_size
            || previous.font != appearance.font
            || previous.text_flow != appearance.text_flow
            || previous.text_inset != appearance.text_inset
            || previous.text_align != appearance.text_align
            || previous.slider_colors.is_some() != appearance.slider_colors.is_some();
        widget.appearance = appearance;
        if text_changed {
            widget.invalidate_text();
            self.tree.mark_dirty(widget.layout_node)?;
            self.layout_dirty = true;
        }
        Ok(())
    }

    pub fn set_visible(&mut self, id: WidgetId, visible: bool) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        if widget.visible == visible {
            return Ok(());
        }
        widget.visible = visible;
        let mut style = widget.style.clone();
        if !visible {
            style.display = Display::None;
        }
        self.tree.set_style(widget.layout_node, style)?;
        self.layout_dirty = true;
        self.repair_focus();
        Ok(())
    }

    pub fn set_enabled(&mut self, id: WidgetId, enabled: bool) -> Result<(), UiError> {
        self.validate_id(id)?;
        self.widgets[id.0].enabled = enabled;
        if !enabled && self.pressed == Some(id) {
            self.pressed = None;
        }
        self.repair_focus();
        Ok(())
    }

    pub fn set_focusable(&mut self, id: WidgetId, focusable: bool) -> Result<(), UiError> {
        self.validate_id(id)?;
        self.widgets[id.0].focusable = focusable;
        self.repair_focus();
        Ok(())
    }

    /// Inserts a widget under a container and returns its stable ID.
    ///
    /// A scroll container accepts exactly one direct content child.
    pub fn insert(
        &mut self,
        parent: WidgetId,
        widget: WidgetSpec<Action>,
    ) -> Result<WidgetId, UiError> {
        self.add(parent, widget.kind, widget.layout, widget.appearance)
    }

    // Virtual lists rotate existing row IDs while retaining their state and measurements.
    pub(crate) fn reorder_children(
        &mut self,
        parent: WidgetId,
        children: &[WidgetId],
    ) -> Result<(), UiError> {
        let nodes: Vec<_> = children
            .iter()
            .map(|id| self.widgets[id.0].layout_node)
            .collect();
        self.tree
            .set_children(self.widgets[parent.0].layout_node, &nodes)?;
        self.widgets[parent.0].children.clear();
        self.widgets[parent.0].children.extend_from_slice(children);
        self.layout_dirty = true;
        Ok(())
    }

    /// Rebinds a leaf widget without changing its `WidgetId` or parent.
    ///
    /// This is useful for recycling the visible rows of a virtual list.
    /// Containers, scroll views, and widgets with children cannot be replaced.
    pub fn replace_leaf(&mut self, id: WidgetId, spec: WidgetSpec<Action>) -> Result<(), UiError> {
        self.validate_leaf(id)?;
        spec.kind.validate()?;
        let widget = &self.widgets[id.0];
        if matches!(
            spec.kind,
            WidgetKind::Container | WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) {
            return Err(UiError::NotLeaf(id));
        }
        let node = widget.layout_node;
        let visible = widget.visible;
        self.tree
            .set_node_context(node, spec.kind.text().map(|_| id))?;
        let mut tree_style = spec.layout.clone();
        if !visible {
            tree_style.display = Display::None;
        }
        self.tree.set_style(node, tree_style)?;
        let widget = &mut self.widgets[id.0];
        widget.kind = spec.kind;
        widget.style = spec.layout;
        widget.appearance = spec.appearance;
        widget.focusable = widget.kind.action().is_some();
        widget.display_text = None;
        widget.text_wraps = false;
        widget.full_text_width = 0.0;
        widget.invalidate_text();
        self.has_spinner |= matches!(widget.kind, WidgetKind::Spinner { .. });
        if self.pressed == Some(id) {
            self.pressed = None;
        }
        if self
            .click_motion
            .as_ref()
            .is_some_and(|motion| motion.id == id)
        {
            self.click_motion = None;
        }
        if self
            .toggle_motion
            .as_ref()
            .is_some_and(|motion| motion.id == id)
        {
            self.toggle_motion = None;
        }
        self.layout_dirty = true;
        self.repair_focus();
        Ok(())
    }

    pub fn add(
        &mut self,
        parent: WidgetId,
        kind: WidgetKind<Action>,
        mut style: Style,
        appearance: Appearance,
    ) -> Result<WidgetId, UiError> {
        self.validate_id(parent)?;
        kind.validate()?;
        let parent_widget = &self.widgets[parent.0];
        if !matches!(
            parent_widget.kind,
            WidgetKind::Container
                | WidgetKind::Scroll { .. }
                | WidgetKind::HorizontalScroll { .. }
                | WidgetKind::Button { .. }
        ) {
            return Err(UiError::NotContainer(parent));
        }
        if matches!(
            parent_widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) && !parent_widget.children.is_empty()
        {
            return Err(UiError::ScrollAlreadyHasContent(parent));
        }
        if matches!(
            parent_widget.kind,
            WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
        ) {
            style.flex_shrink = 0.0;
        }
        let spinner = matches!(&kind, WidgetKind::Spinner { .. });
        let parent_node = parent_widget.layout_node;
        let id = WidgetId(self.widgets.len(), self.root.1);
        let layout_node = if kind.text().is_some() {
            self.tree.new_leaf_with_context(style.clone(), id)?
        } else {
            self.tree.new_leaf(style.clone())?
        };
        self.tree.add_child(parent_node, layout_node)?;
        self.widgets[parent.0].children.push(id);
        self.widgets.push(Widget {
            layout_node,
            kind,
            style,
            appearance,
            parent: Some(parent),
            children: Vec::new(),
            rect: Rect::default(),
            visible: true,
            enabled: true,
            focusable: false,
            display_text: None,
            text_wraps: false,
            full_text_width: 0.0,
            text_display_size: None,
            measurements: Default::default(),
        });
        self.has_spinner |= spinner;
        self.widgets[id.0].focusable = self.widgets[id.0].kind.action().is_some();
        self.layout_dirty = true;
        if self.focused.is_none() && self.focus_visible && self.is_focus_candidate(id) {
            self.focused = Some(id);
        }
        Ok(id)
    }

    pub fn set_text(&mut self, id: WidgetId, text: impl Into<String>) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        let text = text.into();
        if widget.kind.text() == Some(text.as_str()) {
            return Ok(());
        }
        match &mut widget.kind {
            WidgetKind::Label(label) => *label = text,
            WidgetKind::Button { label, .. }
            | WidgetKind::ListItem { label, .. }
            | WidgetKind::Choice { label, .. } => *label = text,
            WidgetKind::Toggle { label, .. }
            | WidgetKind::Checkbox { label, .. }
            | WidgetKind::SelectorCell { label, .. }
            | WidgetKind::PromptHint { label, .. }
            | WidgetKind::Slider { label, .. } => *label = text,
            _ => {
                return Err(UiError::WrongWidgetKind {
                    id,
                    expected: "a text-bearing widget",
                });
            }
        }
        self.tree.mark_dirty(widget.layout_node)?;
        widget.invalidate_text();
        self.layout_dirty = true;
        Ok(())
    }

    /// Recompute layout after the host changes fonts or text measurement rules.
    pub fn invalidate_layout(&mut self) -> Result<(), UiError> {
        for widget in &mut self.widgets {
            if widget.kind.text().is_some() {
                self.tree.mark_dirty(widget.layout_node)?;
                widget.invalidate_text();
            }
        }
        self.layout_dirty = true;
        Ok(())
    }

    /// Reads a toggle or checkbox; returns `None` for other widget kinds.
    pub fn checked(&self, id: WidgetId) -> Option<bool> {
        match &self.widget(id)?.kind {
            WidgetKind::Toggle { checked, .. } | WidgetKind::Checkbox { checked, .. } => {
                Some(*checked)
            }
            _ => None,
        }
    }

    pub fn selected(&self, id: WidgetId) -> Option<bool> {
        match &self.widget(id)?.kind {
            WidgetKind::Choice { selected, .. } => Some(*selected),
            _ => None,
        }
    }

    pub fn set_selected(&mut self, id: WidgetId, selected: bool) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        if let WidgetKind::Choice {
            selected: current, ..
        } = &mut widget.kind
        {
            *current = selected;
        } else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a choice",
            });
        }
        Ok(())
    }

    pub fn selector_detail(&self, id: WidgetId) -> Option<&str> {
        match &self.widget(id)?.kind {
            WidgetKind::SelectorCell { detail, .. } => Some(detail),
            _ => None,
        }
    }

    pub fn set_selector_detail(
        &mut self,
        id: WidgetId,
        detail: impl Into<String>,
    ) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        if let WidgetKind::SelectorCell {
            detail: current, ..
        } = &mut widget.kind
        {
            *current = detail.into();
        } else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a selector cell",
            });
        }
        Ok(())
    }

    pub fn set_checked(&mut self, id: WidgetId, checked: bool) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        if let WidgetKind::Toggle {
            checked: current, ..
        }
        | WidgetKind::Checkbox {
            checked: current, ..
        } = &mut widget.kind
        {
            *current = checked;
            if self
                .toggle_motion
                .as_ref()
                .is_some_and(|motion| motion.id == id)
            {
                self.toggle_motion = None;
            }
        } else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a toggle or checkbox",
            });
        }
        Ok(())
    }

    /// Reads a slider value in the inclusive range `0.0..=1.0`.
    pub fn slider_value(&self, id: WidgetId) -> Option<f32> {
        match &self.widget(id)?.kind {
            WidgetKind::Slider { value, .. } => Some(*value),
            _ => None,
        }
    }

    pub fn progress_value(&self, id: WidgetId) -> Option<f32> {
        match &self.widget(id)?.kind {
            WidgetKind::Progress { value } => Some(*value),
            _ => None,
        }
    }

    pub fn set_progress_value(&mut self, id: WidgetId, value: f32) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        let WidgetKind::Progress { value: current } = &mut widget.kind else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a progress bar",
            });
        };
        if !value.is_finite() {
            return Err(UiError::InvalidWidgetValue { property: "value" });
        }
        *current = value.clamp(0.0, 1.0);
        Ok(())
    }

    /// Sets a slider value, clamping finite input to `0.0..=1.0`.
    pub fn set_slider_value(&mut self, id: WidgetId, value: f32) -> Result<(), UiError> {
        self.validate_id(id)?;
        let widget = &mut self.widgets[id.0];
        let WidgetKind::Slider { value: current, .. } = &mut widget.kind else {
            return Err(UiError::WrongWidgetKind {
                id,
                expected: "a slider",
            });
        };
        if !value.is_finite() {
            return Err(UiError::InvalidWidgetValue { property: "value" });
        }
        *current = value.clamp(0.0, 1.0);
        Ok(())
    }

    fn is_visible_in_tree(&self, id: WidgetId) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            let widget = &self.widgets[id.0];
            if !widget.visible {
                return false;
            }
            current = widget.parent;
        }
        true
    }

    fn is_on_screen(&self, id: WidgetId) -> bool {
        let rect = self.widgets[id.0].rect;
        let mut left = rect.x.max(0.0);
        let mut top = rect.y.max(0.0);
        let mut right = (rect.x + rect.width).min(self.viewport.width);
        let mut bottom = (rect.y + rect.height).min(self.viewport.height);
        let mut parent = self.widgets[id.0].parent;
        while let Some(id) = parent {
            let widget = &self.widgets[id.0];
            if matches!(
                widget.kind,
                WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
            ) {
                left = left.max(widget.rect.x);
                top = top.max(widget.rect.y);
                right = right.min(widget.rect.x + widget.rect.width);
                bottom = bottom.min(widget.rect.y + widget.rect.height);
            }
            parent = widget.parent;
        }
        right > left && bottom > top
    }

    fn is_enabled_in_tree(&self, id: WidgetId) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            let widget = &self.widgets[id.0];
            if !widget.enabled {
                return false;
            }
            current = widget.parent;
        }
        true
    }

    pub(crate) fn is_focus_candidate(&self, id: WidgetId) -> bool {
        self.widgets[id.0].focusable && self.is_visible_in_tree(id) && self.is_enabled_in_tree(id)
    }

    fn first_focusable(&self) -> Option<WidgetId> {
        (0..self.widgets.len())
            .map(|index| WidgetId(index, self.root.1))
            .find(|id| self.is_focus_candidate(*id))
    }

    fn repair_focus(&mut self) {
        if self.focused.is_some_and(|id| !self.is_focus_candidate(id)) {
            #[cfg(feature = "text-input")]
            self.cancel_text_composition();
            self.focused = self.first_focusable();
            self.focus_visible = true;
            self.focus_fade = 1.0;
        } else if self.focused.is_none() && self.focus_visible {
            self.focused = self.first_focusable();
        }
    }

    fn action_for(&self, id: WidgetId) -> Option<Action>
    where
        Action: Clone,
    {
        (self.is_visible_in_tree(id) && self.is_enabled_in_tree(id))
            .then(|| self.widgets[id.0].kind.action().cloned())
            .flatten()
    }

    fn activate(&mut self, id: WidgetId) -> Option<Action>
    where
        Action: Clone,
    {
        if !self.is_focus_candidate(id) {
            return None;
        }
        match &mut self.widgets[id.0].kind {
            WidgetKind::Toggle { checked, .. } | WidgetKind::Checkbox { checked, .. } => {
                let from = self
                    .toggle_motion
                    .as_ref()
                    .filter(|motion| motion.id == id)
                    .map_or(f32::from(*checked as u8), ToggleMotion::value);
                *checked = !*checked;
                self.toggle_motion = self.animations_enabled.then_some(ToggleMotion {
                    id,
                    from,
                    to: f32::from(*checked as u8),
                    progress: 0.0,
                    duration: 0.18,
                });
            }
            WidgetKind::Slider { .. } => return None,
            _ => {}
        }
        self.click_motion = self
            .animations_enabled
            .then_some(ClickMotion { id, progress: 0.0 });
        self.action_for(id)
    }

    fn adjust_slider(&mut self, id: WidgetId, delta: f32) -> Option<Action>
    where
        Action: Clone,
    {
        if !self.is_focus_candidate(id) {
            return None;
        }
        if let WidgetKind::Slider {
            value,
            step,
            action,
            ..
        } = &mut self.widgets[id.0].kind
        {
            let next = (*value + delta * *step).clamp(0.0, 1.0);
            if next != *value {
                *value = next;
                return Some(action.clone());
            }
            self.shake_focus(
                id,
                if delta > 0.0 {
                    nivora_platform::Key::Right
                } else {
                    nivora_platform::Key::Left
                },
            );
        }
        None
    }

    fn set_slider_from_point(&mut self, id: WidgetId, x: f32) -> Option<Action>
    where
        Action: Clone,
    {
        if !self.is_focus_candidate(id) {
            return None;
        }
        let rect = self.widgets[id.0].rect;
        let (rect, inset, pointer_width) = if self.widgets[id.0].appearance.slider_colors.is_some()
        {
            (themed_slider_track(rect), 13.0, 26.0)
        } else {
            (rect, 12.0, 24.0)
        };
        if x < rect.x - 6.0 {
            return None;
        }
        let next = ((x - rect.x - inset) / (rect.width - pointer_width).max(1.0)).clamp(0.0, 1.0);
        if let WidgetKind::Slider { value, action, .. } = &mut self.widgets[id.0].kind
            && next != *value
        {
            *value = next;
            return Some(action.clone());
        }
        None
    }
}
