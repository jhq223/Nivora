use std::ops::Range;

use nivora_platform::{Key, Size, TextMeasurer};
use taffy::prelude::{Dimension, FlexDirection, Style};
use taffy::style::LengthPercentageAuto;

use crate::{Appearance, Ui, UiError, WidgetId, WidgetKind, WidgetSpec};

/// A group header followed by rows with application-supplied measured heights.
#[derive(Clone, Debug)]
pub struct ListSection {
    pub header_height: f32,
    pub row_heights: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListIndex {
    Header { section: usize },
    Item { section: usize, row: usize },
}

/// A list that keeps only viewport rows and a small overscan pool
/// in the widget tree.
///
/// Create it inside an ordinary page, then call [`update`](Self::update)
/// after the page is laid out or scrolled. The item closure returns a normal
/// leaf `WidgetSpec`, so theme and action types remain application-owned.
/// Item indices, rather than recycled widget IDs, identify list data.
pub struct VirtualList {
    scroll: WidgetId,
    before: WidgetId,
    rows: WidgetId,
    after: WidgetId,
    slots: Vec<WidgetId>,
    first: usize,
    count: usize,
    row_height: f32,
    offsets: Option<Vec<f32>>,
    indices: Option<Vec<ListIndex>>,
    overscan: usize,
    dirty: bool,
}

impl VirtualList {
    /// A recycled list with different row heights. Heights include row spacing.
    /// Supply new measurements with `set_row_heights` when width or content changes.
    pub fn new_variable<Action>(
        ui: &mut Ui<Action>,
        parent: WidgetId,
        heights: Vec<f32>,
    ) -> Result<Self, UiError> {
        let offsets = row_offsets(&heights)?;
        let mut list = Self::new(ui, parent, heights.len(), 1.0)?;
        list.offsets = Some(offsets);
        list.dirty = true;
        let total = list.top_at(list.count);
        list.set_spacer_height(ui, list.after, total)?;
        Ok(list)
    }

    /// Group headers participate in recycling. They are not sticky.
    /// The item closure passed to `update` receives a flat index; resolve it with
    /// `index_path`, or retain the same section data in the application.
    pub fn new_grouped<Action>(
        ui: &mut Ui<Action>,
        parent: WidgetId,
        sections: &[ListSection],
    ) -> Result<Self, UiError> {
        let (heights, indices) = section_rows(sections);
        let mut list = Self::new_variable(ui, parent, heights)?;
        list.indices = Some(indices);
        Ok(list)
    }

    pub fn index_path(&self, index: usize) -> Option<ListIndex> {
        if index >= self.count {
            return None;
        }
        Some(self.indices.as_ref().map_or(
            ListIndex::Item {
                section: 0,
                row: index,
            },
            |indices| indices[index],
        ))
    }

    /// Replace variable-height data. Call `update` before dispatching list input.
    /// This clears grouping; use `set_sections` to keep section identities.
    pub fn set_row_heights(&mut self, heights: Vec<f32>) -> Result<(), UiError> {
        let offsets = row_offsets(&heights)?;
        self.count = heights.len();
        self.offsets = Some(offsets);
        self.indices = None;
        self.dirty = true;
        Ok(())
    }

    pub fn set_sections(&mut self, sections: &[ListSection]) -> Result<(), UiError> {
        let (heights, indices) = section_rows(sections);
        self.set_row_heights(heights)?;
        self.indices = Some(indices);
        Ok(())
    }

    fn top_at(&self, index: usize) -> f32 {
        self.offsets
            .as_ref()
            .map_or(index as f32 * self.row_height, |offsets| offsets[index])
    }

    fn height_at(&self, index: usize) -> f32 {
        self.top_at(index + 1) - self.top_at(index)
    }

    fn row_at(&self, offset: f32) -> usize {
        self.offsets
            .as_ref()
            .map_or(
                (offset / self.row_height).floor().max(0.0) as usize,
                |offsets| {
                    offsets
                        .partition_point(|top| *top <= offset)
                        .saturating_sub(1)
                },
            )
            .min(self.count.saturating_sub(1))
    }

    /// Adds a list under `parent`. The parent controls its available height.
    pub fn new<Action>(
        ui: &mut Ui<Action>,
        parent: WidgetId,
        count: usize,
        row_height: f32,
    ) -> Result<Self, UiError> {
        if !valid_dimensions(count, row_height) {
            return Err(UiError::InvalidVirtualList);
        }
        let foreground = ui.appearance(ui.root()).unwrap_or_default().foreground;
        let scroll = ui.insert(
            parent,
            WidgetSpec::scroll()
                .appearance(Appearance {
                    foreground,
                    ..Appearance::default()
                })
                .update_layout(|style| {
                    style.size.width = Dimension::percent(1.0);
                    style.size.height = Dimension::percent(1.0);
                    style.min_size.height = LengthPercentageAuto::length(0.0);
                    style.flex_grow = 1.0;
                }),
        )?;
        let content = ui.insert(
            scroll,
            WidgetSpec::column().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::auto();
                style.padding.right = taffy::style::LengthPercentage::length(20.0);
            }),
        )?;
        let before = ui.insert(content, spacer(0.0))?;
        let rows = ui.insert(
            content,
            WidgetSpec::column().update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::auto();
                style.flex_shrink = 0.0;
            }),
        )?;
        let after = ui.insert(content, spacer(count as f32 * row_height))?;
        Ok(Self {
            scroll,
            before,
            rows,
            after,
            slots: Vec::new(),
            first: 0,
            count,
            row_height,
            offsets: None,
            indices: None,
            overscan: 2,
            dirty: false,
        })
    }

    /// Changes how many extra rows are retained on each side of the viewport.
    pub fn with_overscan(mut self, rows: usize) -> Self {
        self.overscan = rows;
        self
    }

    pub fn scroll_widget(&self) -> WidgetId {
        self.scroll
    }

    pub fn item_count(&self) -> usize {
        self.count
    }

    /// Changes the data length while retaining already allocated row slots.
    /// Call [`update`](Self::update) before handling another list input event.
    pub fn set_item_count(&mut self, count: usize) -> Result<(), UiError> {
        if self.offsets.is_some() || !valid_dimensions(count, self.row_height) {
            return Err(UiError::InvalidVirtualList);
        }
        if self.count != count {
            self.count = count;
            self.dirty = true;
        }
        Ok(())
    }

    /// Number of real item widgets currently allocated.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// The range currently bound to real widgets, including overscan.
    pub fn mounted_range(&self) -> Range<usize> {
        self.first..(self.first + self.slots.len()).min(self.count)
    }

    /// Returns a recycled widget ID only while that item is mounted.
    pub fn widget_for(&self, index: usize) -> Option<WidgetId> {
        self.mounted_range()
            .contains(&index)
            .then(|| self.slots[index - self.first])
    }

    /// Rebuilds mounted items on the next update after application data changes.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// Rebinds visible rows after layout, scroll, or viewport changes.
    ///
    /// Returns `true` when the mounted window changes. Repeated calls with an
    /// unchanged viewport and offset do not construct items or relayout.
    pub fn update<Action>(
        &mut self,
        ui: &mut Ui<Action>,
        viewport: Size,
        measurer: &impl TextMeasurer,
        mut item: impl FnMut(usize) -> WidgetSpec<Action>,
    ) -> Result<bool, UiError> {
        for id in [self.scroll, self.before, self.rows, self.after] {
            ui.validate_id(id)?;
        }
        for &id in &self.slots {
            ui.validate_leaf(id)?;
        }
        ui.layout(viewport, measurer)?;
        let view_height = ui
            .rect(self.scroll)
            .ok_or(UiError::UnknownWidget(self.scroll))?
            .height;
        let offset = ui.scroll_offset(self.scroll).unwrap_or(0.0);
        let visible_start = self.row_at(offset);
        let visible_end = (self.row_at(offset + view_height) + 1).min(self.count);
        let visible = if self.offsets.is_some() {
            visible_end.saturating_sub(visible_start)
        } else {
            (view_height / self.row_height).ceil().max(0.0) as usize
        };
        let desired = visible
            .saturating_add(self.overscan.saturating_mul(2))
            .saturating_add(1)
            .min(self.count);
        let first = visible_start
            .saturating_sub(self.overscan)
            .min(self.count.saturating_sub(desired.max(self.slots.len())));
        if desired <= self.slots.len() && first == self.first && !self.dirty {
            return Ok(false);
        }

        // Construct and validate every changed row before rotating or rebinding
        // live slots. A rejected item must leave the existing index/action map intact.
        let old_len = self.slots.len();
        let old_first = self.first;
        let mut pending = Vec::new();
        for slot in 0..desired.max(old_len) {
            let index = first + slot;
            if index < self.count
                && (slot >= old_len
                    || self.dirty
                    || index < old_first
                    || index >= old_first + old_len)
            {
                pending.push((
                    slot,
                    fixed_row(checked_item(item(index))?, self.height_at(index)),
                ));
            }
        }
        let mut pending = pending.into_iter().peekable();

        let focused_index = ui.focused().and_then(|focused| {
            self.slots
                .iter()
                .position(|slot| *slot == focused)
                .map(|slot| self.first + slot)
        });
        let focus_was_visible = ui.focus_visible();
        if focused_index.is_some() {
            ui.clear_focus();
        }
        if old_len > 0 && first != old_first {
            if first > old_first {
                self.slots.rotate_left((first - old_first) % old_len);
            } else {
                self.slots.rotate_right((old_first - first) % old_len);
            }
        }
        for (slot, id) in self.slots.iter().copied().enumerate() {
            let index = first + slot;
            if index >= self.count {
                ui.set_visible(id, false)?;
            } else {
                ui.set_visible(id, true)?;
                if pending.peek().is_some_and(|(index, _)| *index == slot) {
                    let (_, spec) = pending.next().expect("checked above");
                    ui.replace_leaf(id, spec)?;
                }
            }
        }
        for (_, spec) in pending {
            self.slots.push(ui.insert(self.rows, spec)?);
        }
        if first != old_first {
            ui.reorder_children(self.rows, &self.slots)?;
        }
        self.first = first;
        self.dirty = false;
        self.set_spacer_height(ui, self.before, self.top_at(first))?;
        let after =
            self.top_at(self.count) - self.top_at((first + self.slots.len()).min(self.count));
        self.set_spacer_height(ui, self.after, after)?;
        ui.layout(viewport, measurer)?;
        if let Some(index) = focused_index
            && let Some(id) = self.widget_for(index)
        {
            let offset = ui.scroll_offset(self.scroll).unwrap_or(0.0);
            let top = self.top_at(index);
            if top >= offset
                && top + self.height_at(index) <= offset + view_height
                && ui.is_focus_candidate(id)
            {
                ui.focus(id)?;
                ui.set_focus_visible(focus_was_visible);
            }
        }
        Ok(true)
    }

    /// Reveals an item by index and refreshes the mounted rows.
    ///
    /// Returns `false` when `index` is outside the list.
    pub fn scroll_to_index<Action>(
        &mut self,
        ui: &mut Ui<Action>,
        index: usize,
        viewport: Size,
        measurer: &impl TextMeasurer,
        item: impl FnMut(usize) -> WidgetSpec<Action>,
    ) -> Result<bool, UiError> {
        if index >= self.count {
            return Ok(false);
        }
        ui.layout(viewport, measurer)?;
        let offset = ui.scroll_offset(self.scroll).unwrap_or(0.0);
        let height = ui
            .rect(self.scroll)
            .ok_or(UiError::UnknownWidget(self.scroll))?
            .height;
        let item_top = self.top_at(index);
        let item_bottom = item_top + self.height_at(index);
        let delta = if item_top < offset {
            item_top - offset
        } else if item_bottom > offset + height {
            item_bottom - offset - height
        } else {
            0.0
        };
        if delta != 0.0 {
            ui.scroll_by(self.scroll, delta)?;
        }
        self.update(ui, viewport, measurer, item)?;
        Ok(true)
    }

    /// Moves a focused list row by one item, mounting the next window as needed.
    ///
    /// Returns `false` when focus is outside the list or the direction is not
    /// vertical, so the page can handle that input normally.
    pub fn move_focus<Action>(
        &mut self,
        ui: &mut Ui<Action>,
        direction: Key,
        viewport: Size,
        measurer: &impl TextMeasurer,
        mut item: impl FnMut(usize) -> WidgetSpec<Action>,
    ) -> Result<bool, UiError> {
        let Some(current) = ui.focused().and_then(|focused| {
            self.slots
                .iter()
                .position(|slot| *slot == focused)
                .map(|slot| self.first + slot)
        }) else {
            return Ok(false);
        };
        let step = match direction {
            Key::Up => -1,
            Key::Down => 1,
            _ => return Ok(false),
        };
        let mut next = current;
        loop {
            let Some(candidate) = next.checked_add_signed(step) else {
                return Ok(true);
            };
            if candidate >= self.count {
                return Ok(true);
            }
            next = candidate;
            if checked_item(item(next))?.kind.action().is_some() {
                break;
            }
        }
        self.scroll_to_index(ui, next, viewport, measurer, &mut item)?;
        if let Some(id) = self.widget_for(next) {
            ui.focus(id)?;
            self.update(ui, viewport, measurer, item)?;
        }
        Ok(true)
    }

    fn set_spacer_height<Action>(
        &self,
        ui: &mut Ui<Action>,
        id: WidgetId,
        height: f32,
    ) -> Result<(), UiError> {
        ui.set_style(id, spacer_style(height))
    }
}

fn spacer<Action>(height: f32) -> WidgetSpec<Action> {
    WidgetSpec::row().layout(spacer_style(height))
}

fn spacer_style(height: f32) -> Style {
    Style {
        flex_direction: FlexDirection::Row,
        size: taffy::geometry::Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(height),
        },
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn fixed_row<Action>(item: WidgetSpec<Action>, height: f32) -> WidgetSpec<Action> {
    item.update_layout(|style| {
        style.size.width = Dimension::percent(1.0);
        style.size.height = Dimension::length(height);
        style.min_size.height = LengthPercentageAuto::length(height);
        style.max_size.height = LengthPercentageAuto::length(height);
        style.flex_shrink = 0.0;
    })
}

fn checked_item<Action>(item: WidgetSpec<Action>) -> Result<WidgetSpec<Action>, UiError> {
    item.kind.validate()?;
    if matches!(
        item.kind,
        WidgetKind::Container | WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. }
    ) {
        Err(UiError::InvalidVirtualListItem)
    } else {
        Ok(item)
    }
}

fn valid_dimensions(count: usize, row_height: f32) -> bool {
    row_height.is_finite()
        && row_height > 0.0
        && (count as f64) * f64::from(row_height) <= f64::from(f32::MAX / 4.0)
}

fn row_offsets(heights: &[f32]) -> Result<Vec<f32>, UiError> {
    let mut offsets = Vec::with_capacity(heights.len() + 1);
    offsets.push(0.0);
    let mut total = 0.0_f32;
    for &height in heights {
        let next = total + height;
        if !height.is_finite()
            || height <= 0.0
            || !next.is_finite()
            || next <= total
            || next > f32::MAX / 4.0
        {
            return Err(UiError::InvalidVirtualList);
        }
        total = next;
        offsets.push(total);
    }
    Ok(offsets)
}

fn section_rows(sections: &[ListSection]) -> (Vec<f32>, Vec<ListIndex>) {
    let mut heights = Vec::new();
    let mut indices = Vec::new();
    for (section, group) in sections.iter().enumerate() {
        heights.push(group.header_height);
        indices.push(ListIndex::Header { section });
        for (row, &height) in group.row_heights.iter().enumerate() {
            heights.push(height);
            indices.push(ListIndex::Item { section, row });
        }
    }
    (heights, indices)
}
