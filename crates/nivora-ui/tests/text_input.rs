#![cfg(feature = "text-input")]
#[cfg(feature = "ime")]
use nivora_platform::{Size, TextMeasurer, TextStyle};
use nivora_platform::{TextInputEvent as E, TextMotion as M};
use nivora_ui::TextInputState;
#[cfg(feature = "ime")]
use nivora_ui::Theme;
#[test]
fn edits_graphemes_and_selection_without_splitting_utf8() {
    let mut state = TextInputState::new("A👨‍👩‍👧‍👦中e\u{301}");
    state.handle(E::Backspace);
    assert_eq!(state.value(), "A👨‍👩‍👧‍👦中");
    state.handle(E::Move {
        motion: M::Left,
        select: true,
    });
    state.handle(E::Insert("文".into()));
    assert_eq!(state.value(), "A👨‍👩‍👧‍👦文");
    assert!(!state.set_selection(2, 2));
    state.handle(E::SelectAll);
    state.handle(E::Insert("hello\n\u{2028}\u{2029}world".into()));
    assert_eq!(state.value(), "helloworld");
    state.set_value("👨👩");
    assert!(state.set_selection(4, 4));
    state.handle(E::Insert("\u{200d}".into()));
    assert_eq!(state.cursor(), state.value().len());
    state.handle(E::Backspace);
    assert_eq!(state.value(), "");
}

#[test]
fn disabled_input_inherits_disabled_text_color_from_parent_state() {
    use nivora_platform::{Color, DrawCommand};
    use nivora_ui::{Theme, WidgetSpec};
    let theme = Theme::light();
    let mut ui = theme.page::<()>().unwrap();
    let group = ui.insert(ui.root(), WidgetSpec::column()).unwrap();
    ui.insert(
        group,
        theme.text_input("disabled", ()).update_appearance(|a| {
            a.foreground = Color::WHITE;
            a.disabled_foreground = Some(Color::rgb(12, 34, 56));
        }),
    )
    .unwrap();
    ui.set_enabled(group, false).unwrap();
    assert!(ui.frame().commands.iter().any(|command| matches!(command,
        DrawCommand::Text { text, color, .. }
        if text == "disabled" && *color == Color::rgb(12, 34, 56)
    )));
}
#[cfg(feature = "ime")]
#[test]
fn composition_is_not_committed_until_commit_and_focus_loss_cancels() {
    struct Measure;
    impl TextMeasurer for Measure {
        fn measure_text(&self, text: &str, _: TextStyle, _: Option<f32>) -> Size {
            Size {
                width: text.chars().count() as f32 * 10.0,
                height: 24.0,
            }
        }
    }
    let theme = Theme::light();
    let mut ui = theme.page::<u8>().unwrap();
    let input = ui.insert(ui.root(), theme.text_input("hello", 1)).unwrap();
    let second = ui.insert(ui.root(), theme.text_input("second", 3)).unwrap();
    let button = ui.insert(ui.root(), theme.button("Go", 2)).unwrap();
    ui.focus(input).unwrap();
    assert_eq!(
        ui.handle_text(E::Preedit {
            text: "拼音".into(),
            cursor: Some((0, 6))
        }),
        None
    );
    assert_eq!(ui.text_input_value(input), Some("hello"));
    ui.layout(
        Size {
            width: 400.0,
            height: 200.0,
        },
        &Measure,
    )
    .unwrap();
    assert!(ui.ime_request().is_some());
    let first_target = ui.ime_request().unwrap().target;
    assert_eq!(ui.handle_text(E::Commit("中文".into())), Some(1));
    assert_eq!(ui.text_input_value(input), Some("hello中文"));
    ui.handle_text(E::Preedit {
        text: "取消".into(),
        cursor: None,
    });
    ui.focus(button).unwrap();
    assert!(ui.ime_request().is_none());
    ui.focus(input).unwrap();
    ui.handle_text(E::Insert("!".into()));
    assert_eq!(ui.text_input_value(input), Some("hello中文!"));
    ui.focus(second).unwrap();
    assert_ne!(ui.ime_request().unwrap().target, first_target);
}
