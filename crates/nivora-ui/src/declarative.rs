//! Declare a widget tree with the same typed actions, layouts and theme helpers
//! used by the imperative API. Building consumes the declaration; no action
//! cloning, file format or serialization layer is required.

use crate::{Theme, Ui, UiError, WidgetId, WidgetKind, WidgetSpec};
use std::collections::{BTreeMap, BTreeSet};

/// A named widget and its children. Names must be unique within the page.
pub struct Node<Action> {
    pub id: String,
    pub widget: WidgetSpec<Action>,
    pub children: Vec<Self>,
}

impl<Action> Node<Action> {
    pub fn new(id: impl Into<String>, widget: WidgetSpec<Action>) -> Self {
        Self {
            id: id.into(),
            widget,
            children: Vec::new(),
        }
    }

    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// A themed page declaration. Lay out its built UI using the current viewport.
/// Rebuilding creates new widget IDs; the application restores runtime state.
pub struct Page<Action> {
    pub theme: Theme,
    pub root: Node<Action>,
}

pub struct BuiltPage<Action> {
    pub ui: Ui<Action>,
    /// Declaration names mapped to handles belonging to this particular UI.
    pub widgets: BTreeMap<String, WidgetId>,
}

#[derive(Debug)]
pub enum PageError {
    InvalidNode { id: String, reason: &'static str },
    Ui(UiError),
}

impl std::fmt::Display for PageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidNode { id, reason } => write!(f, "{id}: {reason}"),
            Self::Ui(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Ui(error) => Some(error),
            Self::InvalidNode { .. } => None,
        }
    }
}

impl From<UiError> for PageError {
    fn from(error: UiError) -> Self {
        Self::Ui(error)
    }
}

impl<Action> Page<Action> {
    pub fn new(theme: Theme, root: Node<Action>) -> Self {
        Self { theme, root }
    }

    /// Check names and child relationships without consuming the declaration.
    /// Widget construction uses the same validation as `Ui::insert` during build.
    pub fn validate(&self) -> Result<(), PageError> {
        let mut ids = BTreeSet::new();
        let mut pending = vec![&self.root];
        while let Some(node) = pending.pop() {
            let invalid = |reason| PageError::InvalidNode {
                id: node.id.clone(),
                reason,
            };
            if node.id.is_empty() || !ids.insert(&node.id) {
                return Err(invalid("Node names must be nonempty and unique"));
            }
            match &node.widget.kind {
                WidgetKind::Container | WidgetKind::Button { .. } => {}
                WidgetKind::Scroll { .. } | WidgetKind::HorizontalScroll { .. } => {
                    if node.children.len() > 1 {
                        return Err(invalid("A scroll container accepts one content child"));
                    }
                }
                _ if !node.children.is_empty() => {
                    return Err(invalid("This widget cannot contain children"));
                }
                _ => {}
            }
            pending.extend(&node.children);
        }
        Ok(())
    }

    pub fn build(self) -> Result<BuiltPage<Action>, PageError> {
        self.validate()?;
        let mut ui = self.theme.page()?;
        let mut widgets = BTreeMap::new();
        let mut pending = vec![(ui.root(), self.root)];
        while let Some((parent, node)) = pending.pop() {
            let id = ui.insert(parent, node.widget)?;
            widgets.insert(node.id, id);
            // Reverse the stack insertion to preserve declared sibling order.
            pending.extend(node.children.into_iter().rev().map(|child| (id, child)));
        }
        Ok(BuiltPage { ui, widgets })
    }
}
