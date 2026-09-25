use nivora_platform::{InputEvent, Key, Size, TextMeasurer, TextStyle};
use nivora_ui::declarative::{Node, Page, PageError};
use nivora_ui::{Theme, UiError, WidgetKind, WidgetSpec};

struct Measure;
impl TextMeasurer for Measure {
    fn measure_text(&self, text: &str, _: TextStyle, _: Option<f32>) -> Size {
        Size {
            width: text.chars().count() as f32 * 10.0,
            height: 24.0,
        }
    }
}

#[test]
fn declaration_preserves_theme_sibling_order_and_typed_actions() {
    let theme = Theme::dark();
    let page = Page::new(
        theme,
        Node::new("root", WidgetSpec::grid(2)).children([
            Node::new("first", theme.primary_button("First", 42)),
            Node::new("second", theme.button("Second", 43)),
        ]),
    );
    let mut built = page.build().unwrap();
    built
        .ui
        .layout(
            Size {
                width: 600.0,
                height: 200.0,
            },
            &Measure,
        )
        .unwrap();
    let first = built.widgets["first"];
    let second = built.widgets["second"];
    assert!(built.ui.rect(first).unwrap().x < built.ui.rect(second).unwrap().x);
    assert_eq!(
        built.ui.appearance(first).unwrap().background,
        Some(theme.colors.accent)
    );
    assert_eq!(
        built.ui.appearance(built.ui.root()).unwrap().background,
        Some(theme.colors.background)
    );
    built.ui.focus(first).unwrap();
    assert_eq!(built.ui.handle(InputEvent::KeyDown(Key::Accept)), Some(42));
    built.ui.focus(second).unwrap();
    assert_eq!(built.ui.handle(InputEvent::KeyDown(Key::Accept)), Some(43));
}

#[test]
fn construction_accepts_non_clone_actions_and_returns_ui_errors() {
    struct NotClone;
    let theme = Theme::light();
    let page = Page::new(theme, Node::new("button", theme.button("Run", NotClone)));
    assert!(page.build().unwrap().widgets.contains_key("button"));
    let mut widget = theme.progress::<()>(0.0);
    widget.kind = WidgetKind::Progress { value: f32::NAN };
    let invalid = Page::new(theme, Node::new("progress", widget));
    assert!(matches!(
        invalid.build(),
        Err(PageError::Ui(UiError::InvalidWidgetValue { .. }))
    ));
}

#[test]
fn validation_rejects_duplicate_ids_leaf_children_and_multiple_scroll_children() {
    let theme = Theme::light();
    let mut page = Page::<()>::new(
        theme,
        Node::new("root", WidgetSpec::column())
            .children([Node::new("root", theme.label("Duplicate", 20.0))]),
    );
    assert!(page.validate().is_err());
    page.root.children[0].id = "label".into();
    page.root.children[0]
        .children
        .push(Node::new("nested", theme.label("Invalid", 20.0)));
    assert!(page.validate().is_err());
    page.root.children[0].children.clear();
    assert!(page.validate().is_ok());
    page.root.widget = WidgetSpec::horizontal_scroll();
    page.root
        .children
        .push(Node::new("extra", WidgetSpec::column()));
    assert!(page.validate().is_err());
}
