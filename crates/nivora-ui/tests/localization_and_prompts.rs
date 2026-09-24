use nivora_platform::Key;
use nivora_ui::{ControllerButton, ControllerLayout, Localizer};

#[test]
fn translated_hints_fall_back_to_english() {
    assert_eq!(Localizer::new("zh-Hans").text("hint.back"), "返回");
    assert_eq!(Localizer::new("en-US").text("hint.back"), "Back");
    assert_eq!(Localizer::new("fr-FR").text("hint.back"), "Back");
}

#[test]
fn face_positions_and_back_prompts_follow_controller_layout() {
    use ControllerButton as Button;
    use ControllerLayout as Layout;

    assert_eq!(Layout::Xbox.prompt_glyph(Button::FaceSouth), '\u{21d3}');
    assert_eq!(Layout::Switch.prompt_glyph(Button::FaceSouth), '\u{21d2}');
    assert_eq!(
        Layout::PlayStation.prompt_glyph(Button::FaceSouth),
        '\u{21e3}'
    );
    assert_eq!(Layout::PlayStation.prompt_glyph(Button::Back), '\u{21e2}');
    assert_ne!(
        Layout::Xbox.prompt_glyph(Button::LeftTrigger),
        Layout::Switch.prompt_glyph(Button::LeftTrigger)
    );
    assert_ne!(
        Layout::Switch.prompt_glyph(Button::LeftTrigger),
        Layout::PlayStation.prompt_glyph(Button::LeftTrigger)
    );
    assert_eq!(
        Layout::Switch.navigation_key(Button::FaceEast),
        Some(Key::Accept)
    );
    assert_eq!(
        Layout::Xbox.navigation_key(Button::FaceSouth),
        Some(Key::Accept)
    );
    assert_eq!(
        Layout::PlayStation.navigation_key(Button::FaceEast),
        Some(Key::Back)
    );
}
