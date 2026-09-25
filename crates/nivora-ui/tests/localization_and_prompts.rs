use nivora_platform::Key;
#[cfg(feature = "i18n")]
use nivora_ui::Localizer;
use nivora_ui::{ControllerButton, ControllerLayout};

#[cfg(feature = "i18n")]
#[test]
fn translated_hints_fall_back_to_english() {
    assert_eq!(Localizer::new("zh-Hans").text("hint.back"), "返回");
    assert_eq!(Localizer::new("en-US").text("hint.back"), "Back");
    assert_eq!(Localizer::new("fr-FR").text("hint.back"), "Back");
}

#[cfg(feature = "i18n")]
#[test]
fn application_catalogs_and_parameters_are_local_to_each_instance() {
    let mut zh = Localizer::new("zh-Hans");
    zh.insert("zh-Hans", "count", "{name}：{count} 个");
    zh.insert("en-US", "missing", "Fallback");
    assert_eq!(
        zh.format("count", &[("name", "{count}"), ("count", "3")]),
        "{count}：3 个"
    );
    assert_eq!(zh.text("missing"), "Fallback");
    let en = Localizer::new("en-US");
    assert_eq!(en.text("hint.back"), "Back");
    zh.set_locale("en-US");
    assert_eq!(zh.text("hint.back"), "Back");
    assert_eq!(en.text("count"), "count");
    zh.set_locale("unknown-region");
    zh.set_fallback("zh-Hans");
    assert_eq!(zh.text("hint.back"), "返回");
    zh.insert("fr", "name", "Nom");
    zh.set_locale("fr-CA");
    assert_eq!(zh.text("name"), "Nom");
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

#[cfg(feature = "i18n")]
#[test]
fn static_catalogs_support_overrides_language_fallback_and_parameters() {
    use nivora_ui::StaticLocale;
    static TABLES: &[StaticLocale] = &[
        StaticLocale {
            locale: "en",
            messages: &[("count", "{n} games"), ("title", "Library")],
        },
        StaticLocale {
            locale: "zh",
            messages: &[("title", "游戏库")],
        },
    ];
    let mut l = Localizer::with_static_messages("zh-Hans", TABLES);
    l.set_fallback("en");
    assert_eq!(l.text("title"), "游戏库");
    assert_eq!(l.format("count", &[("n", "17")]), "17 games");
    assert_eq!(l.text("hint.back"), "返回");
    l.insert("zh", "title", "覆盖");
    assert_eq!(l.text("title"), "覆盖");
    let mut clone = l.clone();
    clone.set_locale("en-GB");
    assert_eq!(clone.text("title"), "Library");
    assert_eq!(l.text("title"), "覆盖");
    assert_eq!(clone.text("missing"), "missing");
}
