use nivora_platform::{ImageOptions, ImageScaling};
use nivora_ui::{
    AlignItems, Appearance, ButtonStyle, ControllerButton, ControllerLayout, FlexDirection, Hint,
    HintSide, LayoutDimension as Dimension, LayoutLengthPercentage as Length,
    LayoutLengthPercentageAuto as LengthAuto, LayoutRect as Rect, LayoutSize as Size,
    LayoutStyle as Style, Localizer, ScreenFrame, SpinnerSize, Theme, ThemeVariant, Ui, UiError,
    VirtualList, WidgetId, WidgetSpec,
};

use super::{DemoAction, tr};

fn width(height: f32) -> Style {
    Style {
        size: Size {
            width: Dimension::percent(1.0),
            height: Dimension::length(height),
        },
        flex_shrink: 0.0,
        ..Style::default()
    }
}

fn localizer() -> Localizer {
    Localizer::new(rust_i18n::locale().to_string())
}

fn tab_page(
    theme: Theme,
    selected: DemoAction,
) -> Result<(ScreenFrame<DemoAction>, WidgetId), UiError> {
    let mut screen = ScreenFrame::new(theme, "Nivora")?;
    let body = screen.content();
    screen.ui_mut().set_style(
        body,
        Style {
            flex_direction: FlexDirection::Row,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            min_size: Size {
                width: LengthAuto::length(0.0),
                height: LengthAuto::length(0.0),
            },
            flex_grow: 1.0,
            ..Style::default()
        },
    )?;

    let sidebar = screen.ui_mut().insert(
        body,
        WidgetSpec::scroll()
            .layout(Style {
                size: Size {
                    width: Dimension::length(410.0),
                    height: Dimension::percent(1.0),
                },
                min_size: Size {
                    width: LengthAuto::length(0.0),
                    height: LengthAuto::length(0.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            })
            .appearance(Appearance {
                background: Some(theme.colors.sidebar),
                foreground: theme.colors.muted_text,
                scroll_indicator: false,
                ..Appearance::default()
            }),
    )?;
    let sidebar_content = screen.ui_mut().insert(
        sidebar,
        WidgetSpec::column().layout(Style {
            flex_direction: FlexDirection::Column,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: Rect {
                left: Length::length(80.0),
                right: Length::length(40.0),
                top: Length::length(32.0),
                bottom: Length::length(47.0),
            },
            ..Style::default()
        }),
    )?;
    for (label, action) in [
        (tr("nav.components"), DemoAction::Components),
        (tr("nav.images"), DemoAction::Start),
        (tr("nav.about"), DemoAction::About),
        (tr("nav.settings"), DemoAction::Settings),
        (tr("list.title"), DemoAction::OpenVirtualList),
    ] {
        let id = screen.ui_mut().insert(
            sidebar_content,
            theme.sidebar_item(label, selected == action, action),
        )?;
        if selected == action {
            screen.ui_mut().focus(id)?;
        }
    }

    let viewport = screen.ui_mut().insert(
        body,
        WidgetSpec::scroll()
            .layout(Style {
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: Dimension::auto(),
                    height: Dimension::percent(1.0),
                },
                min_size: Size {
                    width: LengthAuto::length(0.0),
                    height: LengthAuto::length(0.0),
                },
                flex_grow: 1.0,
                ..Style::default()
            })
            .appearance(Appearance {
                foreground: theme.colors.muted_text,
                ..Appearance::default()
            }),
    )?;
    let content = screen.ui_mut().insert(
        viewport,
        WidgetSpec::column().layout(Style {
            flex_direction: FlexDirection::Column,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: Rect {
                left: Length::length(60.0),
                right: Length::length(60.0),
                top: Length::length(42.0),
                bottom: Length::length(42.0),
            },
            ..Style::default()
        }),
    )?;
    let localizer = localizer();
    let controller_layout = ControllerLayout::from_name(
        &std::env::var("NIVORA_CONTROLLER_LAYOUT").unwrap_or_else(|_| "switch".into()),
    );
    screen.add_hint(
        Hint::localized(
            controller_layout,
            ControllerButton::Back,
            "hint.back",
            &localizer,
        )
        .on_activate(DemoAction::Close)
        .side(HintSide::Left),
    )?;
    screen.add_hint(Hint::localized(
        controller_layout,
        ControllerButton::Accept,
        "hint.ok",
        &localizer,
    ))?;
    Ok((screen, content))
}

fn section(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
    title: &str,
) -> Result<(), UiError> {
    let row = screen.ui_mut().insert(
        parent,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(48.0),
            },
            align_items: Some(AlignItems::SAFE_CENTER),
            ..Style::default()
        }),
    )?;
    screen.ui_mut().insert(
        row,
        WidgetSpec::row()
            .layout(Style {
                size: Size {
                    width: Dimension::length(5.0),
                    height: Dimension::length(32.0),
                },
                margin: Rect {
                    left: LengthAuto::length(0.0),
                    right: LengthAuto::length(12.0),
                    top: LengthAuto::length(0.0),
                    bottom: LengthAuto::length(0.0),
                },
                ..Style::default()
            })
            .appearance(Appearance {
                background: Some(theme.colors.accent),
                corner_radius: 2.5,
                ..Appearance::default()
            }),
    )?;
    screen.ui_mut().insert(row, theme.label(title, 20.0))?;
    Ok(())
}

fn heading(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
    title: &str,
    description: &str,
) -> Result<(), UiError> {
    screen
        .ui_mut()
        .insert(parent, theme.label(title, 34.0).layout(width(56.0)))?;
    screen
        .ui_mut()
        .insert(parent, theme.label(description, 19.0).layout(width(44.0)))?;
    Ok(())
}

fn divider(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
) -> Result<(), UiError> {
    screen.ui_mut().insert(
        parent,
        WidgetSpec::row().layout(width(1.0)).appearance(Appearance {
            background: Some(theme.colors.separator),
            ..Appearance::default()
        }),
    )?;
    Ok(())
}

pub fn home(theme: Theme) -> Result<Ui<DemoAction>, UiError> {
    home_with_state(theme, true)
}

pub fn home_with_state(theme: Theme, notifications: bool) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::Components)?;
    heading(
        &mut screen,
        content,
        theme,
        &tr("nav.components"),
        &tr("home.description"),
    )?;
    section(&mut screen, content, theme, &tr("home.buttons"))?;
    let buttons = screen.ui_mut().insert(
        content,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(78.0),
            },
            gap: Size {
                width: Length::length(20.0),
                height: Length::length(0.0),
            },
            ..Style::default()
        }),
    )?;
    for (label, action, style) in [
        (
            tr("home.open_details"),
            DemoAction::OpenDetails,
            ButtonStyle::Primary,
        ),
        (
            tr("home.show_dialog"),
            DemoAction::ShowDialog,
            ButtonStyle::Secondary,
        ),
        (tr("home.open_images"), DemoAction::Start, ButtonStyle::Text),
    ] {
        screen.ui_mut().insert(
            buttons,
            theme.styled_button(label, action, style).layout(Style {
                size: Size {
                    width: Dimension::auto(),
                    height: Dimension::length(54.0),
                },
                flex_grow: 1.0,
                flex_basis: Dimension::length(0.0),
                ..Style::default()
            }),
        )?;
    }
    section(&mut screen, content, theme, &tr("home.controls"))?;
    screen.ui_mut().insert(
        content,
        theme
            .toggle(tr("home.notifications"), notifications, DemoAction::Toggle)
            .layout(width(70.0)),
    )?;
    divider(&mut screen, content, theme)?;
    section(&mut screen, content, theme, &tr("home.feedback"))?;
    screen.ui_mut().insert(
        content,
        theme
            .button(tr("home.show_toast"), DemoAction::ShowToast)
            .layout(width(54.0)),
    )?;
    Ok(screen.into_ui())
}

pub const VIRTUAL_LIST_LEN: usize = 50_000;

pub fn virtual_row(theme: Theme, index: usize) -> WidgetSpec<DemoAction> {
    theme.selector_cell(
        format!("{} {:05}", tr("list.item"), index + 1),
        tr("list.open_item"),
        DemoAction::SelectListItem(index),
    )
}

pub fn virtual_list_page(theme: Theme) -> Result<(Ui<DemoAction>, VirtualList), UiError> {
    let mut screen = ScreenFrame::new(theme, tr("list.title"))?;
    screen.set_subtitle(tr("list.subtitle"))?;
    let content = screen.content();
    screen.ui_mut().insert(
        content,
        theme
            .label(tr("list.description"), 20.0)
            .update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::length(64.0);
                style.flex_shrink = 0.0;
            })
            .update_appearance(|appearance| {
                appearance.text_inset.x = 80.0;
                appearance.text_inset.y = 10.0;
                appearance.foreground = theme.colors.muted_text;
            }),
    )?;
    let list_parent = screen.ui_mut().insert(
        content,
        WidgetSpec::column().update_layout(|style| {
            style.size.width = Dimension::percent(1.0);
            style.flex_grow = 1.0;
            style.min_size.height = LengthAuto::length(0.0);
            style.padding.left = Length::length(80.0);
            style.padding.right = Length::length(80.0);
            style.padding.bottom = Length::length(16.0);
        }),
    )?;
    let list = VirtualList::new(screen.ui_mut(), list_parent, VIRTUAL_LIST_LEN, 72.0)?;
    let controller_layout = ControllerLayout::from_name(
        &std::env::var("NIVORA_CONTROLLER_LAYOUT").unwrap_or_else(|_| "switch".into()),
    );
    screen.add_hint(
        Hint::localized(
            controller_layout,
            ControllerButton::Back,
            "hint.back",
            &localizer(),
        )
        .on_activate(DemoAction::BackPage)
        .side(HintSide::Left),
    )?;
    screen.add_hint(Hint::localized(
        controller_layout,
        ControllerButton::Accept,
        "hint.ok",
        &localizer(),
    ))?;
    Ok((screen.into_ui(), list))
}

/// A detail screen assembled directly from layout nodes and controls.
pub fn component_detail(theme: Theme) -> Result<Ui<DemoAction>, UiError> {
    let mut ui = theme.page()?;
    let root = ui.root();
    ui.set_style(
        root,
        Style {
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
    )?;
    let toolbar = ui.insert(
        root,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(88.0),
            },
            align_items: Some(AlignItems::SAFE_CENTER),
            padding: Rect {
                left: Length::length(64.0),
                right: Length::length(64.0),
                top: Length::length(0.0),
                bottom: Length::length(0.0),
            },
            ..Style::default()
        }),
    )?;
    ui.insert(toolbar, theme.label(tr("detail.title"), 28.0))?;
    ui.insert(
        root,
        WidgetSpec::row().layout(width(1.0)).appearance(Appearance {
            background: Some(theme.colors.separator),
            ..Appearance::default()
        }),
    )?;
    let scroll = ui.insert(
        root,
        WidgetSpec::scroll().update_layout(|style| {
            style.flex_grow = 1.0;
            style.min_size.height = LengthAuto::length(0.0);
        }),
    )?;
    let content = ui.insert(
        scroll,
        WidgetSpec::column().layout(Style {
            flex_direction: FlexDirection::Column,
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::auto(),
            },
            padding: Rect {
                left: Length::percent(0.08),
                right: Length::percent(0.08),
                top: Length::length(48.0),
                bottom: Length::length(48.0),
            },
            gap: Size {
                width: Length::length(0.0),
                height: Length::length(24.0),
            },
            ..Style::default()
        }),
    )?;
    ui.insert(content, theme.label(tr("detail.heading"), 34.0))?;
    ui.insert(
        content,
        theme.label(tr("detail.body"), 22.0).update_layout(|style| {
            style.size.width = Dimension::percent(1.0);
        }),
    )?;
    ui.insert(
        content,
        theme
            .primary_button(tr("home.show_dialog"), DemoAction::ShowDialog)
            .update_layout(|style| {
                style.size.width = Dimension::length(260.0);
                style.size.height = Dimension::length(58.0);
            }),
    )?;
    ui.insert(
        root,
        WidgetSpec::row().layout(width(1.0)).appearance(Appearance {
            background: Some(theme.colors.separator),
            ..Appearance::default()
        }),
    )?;
    let footer = ui.insert(
        root,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(72.0),
            },
            align_items: Some(AlignItems::SAFE_CENTER),
            padding: Rect {
                left: Length::length(64.0),
                right: Length::length(64.0),
                top: Length::length(0.0),
                bottom: Length::length(0.0),
            },
            ..Style::default()
        }),
    )?;
    let controller_layout = ControllerLayout::from_name(
        &std::env::var("NIVORA_CONTROLLER_LAYOUT").unwrap_or_else(|_| "switch".into()),
    );
    ui.insert(
        footer,
        theme.controller_hint(
            controller_layout.prompt_glyph(ControllerButton::Back),
            tr("detail.back"),
            Some(DemoAction::BackPage),
        ),
    )?;
    Ok(ui)
}

pub fn detail(theme: Theme, title: &str, message: &str) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::About)?;
    heading(
        &mut screen,
        content,
        theme,
        title,
        &tr("feedback.description"),
    )?;
    screen
        .ui_mut()
        .insert(content, theme.label(message, 20.0).layout(width(64.0)))?;
    section(&mut screen, content, theme, &tr("feedback.dialogs"))?;
    for (label, action) in [
        (tr("feedback.two_actions"), DemoAction::ShowDialog),
        (tr("feedback.three_actions"), DemoAction::ShowThreeDialog),
        (tr("feedback.custom_content"), DemoAction::ShowCustomDialog),
    ] {
        screen.ui_mut().insert(
            content,
            theme.button(label, action).update_layout(|style| {
                style.size.width = Dimension::percent(1.0);
                style.size.height = Dimension::length(56.0);
                style.margin.bottom = LengthAuto::length(12.0);
            }),
        )?;
    }
    section(&mut screen, content, theme, &tr("feedback.notifications"))?;
    let notices = screen.ui_mut().insert(
        content,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(64.0),
            },
            gap: Size {
                width: Length::length(16.0),
                height: Length::length(0.0),
            },
            ..Style::default()
        }),
    )?;
    for (label, action) in [
        (tr("feedback.notice_left"), DemoAction::ShowToastLeft),
        (tr("feedback.notice_right"), DemoAction::ShowToast),
    ] {
        screen.ui_mut().insert(
            notices,
            theme
                .styled_button(label, action, ButtonStyle::Secondary)
                .update_layout(|style| {
                    style.flex_grow = 1.0;
                    style.flex_basis = Dimension::length(0.0);
                }),
        )?;
    }
    section(&mut screen, content, theme, &tr("feedback.loading"))?;
    screen
        .ui_mut()
        .insert(content, theme.spinner(SpinnerSize::Normal))?;
    Ok(screen.into_ui())
}

pub fn start(theme: Theme) -> Result<Ui<DemoAction>, UiError> {
    workflow(theme, false, 0.0)
}

/// A small setup flow that exercises consent, disabled actions and progress.
pub fn workflow(theme: Theme, accepted: bool, progress: f32) -> Result<Ui<DemoAction>, UiError> {
    workflow_with_focus(theme, accepted, progress, None)
}

pub fn workflow_with_focus(
    theme: Theme,
    accepted: bool,
    progress: f32,
    preferred_focus: Option<DemoAction>,
) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::Start)?;
    heading(
        &mut screen,
        content,
        theme,
        &tr("nav.images"),
        &tr("images.description"),
    )?;
    section(&mut screen, content, theme, &tr("workflow.agreement_title"))?;
    screen.ui_mut().insert(
        content,
        theme
            .label(tr("workflow.agreement_body"), 20.0)
            .layout(width(62.0)),
    )?;
    let agreement_actions = screen.ui_mut().insert(
        content,
        WidgetSpec::row().layout(Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length(60.0),
            },
            align_items: Some(AlignItems::SAFE_CENTER),
            gap: Size {
                width: Length::length(16.0),
                height: Length::length(0.0),
            },
            ..Style::default()
        }),
    )?;
    screen.ui_mut().insert(
        agreement_actions,
        theme
            .styled_button(
                tr("workflow.view_terms"),
                DemoAction::ShowTerms,
                ButtonStyle::Secondary,
            )
            .update_layout(|style| {
                style.size.width = Dimension::length(215.0);
                style.size.height = Dimension::length(50.0);
            }),
    )?;
    let agreement = screen.ui_mut().insert(
        agreement_actions,
        theme
            .checkbox(tr("workflow.accept"), accepted, DemoAction::AgreementToggle)
            .update_layout(|style| {
                style.flex_grow = 1.0;
                style.min_size.width = LengthAuto::length(0.0);
                style.size.height = Dimension::length(54.0);
            }),
    )?;
    let step = (progress.clamp(0.0, 1.0) * 4.0).round() as usize;
    let next_label = [
        "workflow.start",
        "workflow.download",
        "workflow.verify",
        "workflow.finish",
        "workflow.complete",
    ][step];
    let next = screen.ui_mut().insert(
        content,
        theme
            .primary_button(tr(next_label), DemoAction::AdvanceProgress)
            .update_layout(|style| {
                style.size.width = Dimension::percent(0.6);
                style.size.height = Dimension::length(58.0);
                style.margin.top = LengthAuto::length(8.0);
                style.margin.bottom = LengthAuto::length(12.0);
            }),
    )?;
    screen
        .ui_mut()
        .set_enabled(next, accepted && progress < 1.0)?;
    divider(&mut screen, content, theme)?;
    section(&mut screen, content, theme, &tr("workflow.progress_title"))?;
    screen.ui_mut().insert(
        content,
        theme
            .label(tr("workflow.progress_body"), 19.0)
            .layout(width(34.0)),
    )?;
    screen
        .ui_mut()
        .insert(content, theme.progress(progress).layout(width(24.0)))?;
    screen.ui_mut().insert(
        content,
        theme
            .label(format!("{:.0}%", progress * 100.0), 18.0)
            .layout(width(36.0)),
    )?;
    let reset = if progress > 0.0 {
        Some(
            screen.ui_mut().insert(
                content,
                theme
                    .styled_button(
                        tr("workflow.reset"),
                        DemoAction::ResetProgress,
                        ButtonStyle::Text,
                    )
                    .update_layout(|style| style.size.width = Dimension::length(180.0)),
            )?,
        )
    } else {
        None
    };
    section(&mut screen, content, theme, &tr("images.preview"))?;
    screen.ui_mut().insert(
        content,
        WidgetSpec::image_with_options(
            "demo-checker",
            ImageOptions {
                scaling: ImageScaling::Fit,
                ..ImageOptions::default()
            },
        )
        .layout(width(180.0)),
    )?;
    screen.ui_mut().insert(
        content,
        theme.label(tr("images.caption"), 18.0).layout(width(40.0)),
    )?;
    let target = match preferred_focus {
        Some(DemoAction::AgreementToggle) if accepted => Some(next),
        Some(DemoAction::AgreementToggle) => Some(agreement),
        Some(DemoAction::AdvanceProgress) if progress >= 1.0 => reset,
        Some(DemoAction::AdvanceProgress | DemoAction::ResetProgress) if accepted => Some(next),
        Some(DemoAction::ResetProgress) => Some(agreement),
        _ => None,
    };
    if let Some(target) = target {
        screen.ui_mut().focus(target)?;
    }
    Ok(screen.into_ui())
}

pub fn settings(theme: Theme, checked: bool, volume: f32) -> Result<Ui<DemoAction>, UiError> {
    settings_with_focus(theme, checked, volume, None)
}

pub fn settings_with_focus(
    theme: Theme,
    checked: bool,
    volume: f32,
    preferred_focus: Option<DemoAction>,
) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::Settings)?;
    heading(
        &mut screen,
        content,
        theme,
        &tr("nav.settings"),
        &tr("settings.description"),
    )?;
    section(&mut screen, content, theme, &tr("settings.appearance"))?;
    let theme_selector = screen.ui_mut().insert(
        content,
        theme
            .selector_cell(
                tr("settings.theme"),
                tr(match theme.variant {
                    ThemeVariant::Light => "settings.theme_light",
                    ThemeVariant::Dark => "settings.theme_dark",
                }),
                DemoAction::PickTheme,
            )
            .layout(width(70.0)),
    )?;
    divider(&mut screen, content, theme)?;
    let language_selector = screen.ui_mut().insert(
        content,
        theme
            .selector_cell(
                tr("settings.language"),
                tr(if rust_i18n::locale().to_string() == "zh-Hans" {
                    "settings.language_zh"
                } else {
                    "settings.language_en"
                }),
                DemoAction::PickLanguage,
            )
            .layout(width(70.0)),
    )?;
    divider(&mut screen, content, theme)?;
    section(&mut screen, content, theme, &tr("settings.preferences"))?;
    screen.ui_mut().insert(
        content,
        theme
            .toggle(tr("home.notifications"), checked, DemoAction::Toggle)
            .layout(width(70.0)),
    )?;
    divider(&mut screen, content, theme)?;
    screen.ui_mut().insert(
        content,
        theme.slider(tr("home.volume"), volume, 0.1, DemoAction::Volume),
    )?;
    match preferred_focus {
        Some(DemoAction::PickTheme) => screen.ui_mut().focus(theme_selector)?,
        Some(DemoAction::PickLanguage) => screen.ui_mut().focus(language_selector)?,
        _ => {}
    }
    Ok(screen.into_ui())
}
