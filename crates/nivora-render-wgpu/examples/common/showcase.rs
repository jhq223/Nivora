use nivora_platform::{ImageOptions, ImageScaling};
use nivora_ui::{
    AlignItems, Appearance, ButtonStyle, ControllerButton, ControllerLayout, FlexDirection, Hint,
    HintSide, LayoutDimension as Dimension, LayoutLengthPercentage as Length,
    LayoutLengthPercentageAuto as LengthAuto, LayoutRect as Rect, LayoutSize as Size,
    LayoutStyle as Style, Localizer, ScreenFrame, SpinnerSize, Theme, ThemeVariant, Ui, UiError,
    VirtualList, WidgetId, WidgetSpec,
};

use super::{DemoAction, tr};

const SIDEBAR_WIDTH: f32 = 224.0;

pub fn tab_transition_region(size: nivora_platform::Size) -> nivora_platform::Rect {
    nivora_platform::Rect {
        x: SIDEBAR_WIDTH,
        y: 0.0,
        width: (size.width - SIDEBAR_WIDTH).max(0.0),
        height: (size.height - 73.0).max(0.0),
    }
}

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
    screen.set_header_visible(false)?;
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
                    width: Dimension::length(SIDEBAR_WIDTH),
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
                left: Length::length(20.0),
                right: Length::length(20.0),
                top: Length::length(28.0),
                bottom: Length::length(47.0),
            },
            ..Style::default()
        }),
    )?;
    screen.ui_mut().insert(
        sidebar_content,
        theme.label("Nivora", 28.0).layout(width(44.0)),
    )?;
    screen.ui_mut().insert(
        sidebar_content,
        theme
            .label(tr("shell.caption"), 15.0)
            .layout(width(58.0))
            .update_appearance(|a| a.foreground = theme.colors.muted_text),
    )?;
    for (label, action) in [
        (tr("nav.components"), DemoAction::Components),
        (tr("nav.images"), DemoAction::Start),
        (tr("nav.gallery"), DemoAction::Gallery),
        (tr("nav.settings"), DemoAction::Settings),
    ] {
        let id = screen.ui_mut().insert(
            sidebar_content,
            theme
                .sidebar_item(label, selected == action, action)
                .update_layout(|style| style.size.height = Dimension::length(56.0))
                .update_appearance(|appearance| {
                    appearance.font_size = 19.0;
                    appearance.focus_ring_width = 2.0;
                    appearance.corner_radius = 10.0;
                }),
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
                left: Length::length(40.0),
                right: Length::length(40.0),
                top: Length::length(32.0),
                bottom: Length::length(32.0),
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
    screen.ui_mut().insert(
        parent,
        theme
            .label(title, 21.0)
            .layout(width(48.0))
            .update_appearance(|a| a.text_inset.y = 8.0),
    )?;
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
        .insert(parent, theme.label(title, 32.0).layout(width(46.0)))?;
    screen.ui_mut().insert(
        parent,
        theme
            .label(description, 18.0)
            .layout(width(36.0))
            .update_appearance(|a| a.foreground = theme.colors.muted_text),
    )?;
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

fn panel(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
    height: f32,
) -> Result<WidgetId, UiError> {
    screen.ui_mut().insert(
        parent,
        theme
            .panel()
            .update_layout(|s| {
                *s = width(height);
                s.flex_direction = FlexDirection::Column;
                s.padding = Rect::length(24.0);
                s.gap.height = Length::length(8.0);
            })
            .update_appearance(|a| {
                a.corner_radius = 14.0;
                a.border_color = Some(theme.colors.separator);
                a.border_width = 1.0;
            }),
    )
}

fn text(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
    value: impl Into<String>,
    size: f32,
    muted: bool,
) -> Result<WidgetId, UiError> {
    screen.ui_mut().insert(
        parent,
        theme
            .label(value, size)
            .layout(width((size * 1.25).ceil() + 4.0))
            .update_appearance(|a| {
                if muted {
                    a.foreground = theme.colors.muted_text;
                }
            }),
    )
}

fn action(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    theme: Theme,
    label: &str,
    event: DemoAction,
    primary: bool,
) -> Result<WidgetId, UiError> {
    screen.ui_mut().insert(
        parent,
        theme
            .styled_button(
                tr(label),
                event,
                if primary {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                },
            )
            .update_layout(|s| {
                s.size.height = Dimension::length(44.0);
                s.min_size.height = LengthAuto::length(44.0);
                s.size.width = Dimension::length(172.0);
                s.flex_shrink = 0.0;
            })
            .update_appearance(|a| {
                a.font_size = 18.0;
                a.text_inset.x = 12.0;
                a.corner_radius = 8.0;
                a.focus_ring_width = 2.0;
            }),
    )
}

fn columns(
    screen: &mut ScreenFrame<DemoAction>,
    parent: WidgetId,
    height: f32,
) -> Result<(WidgetId, WidgetId), UiError> {
    let row = screen.ui_mut().insert(
        parent,
        WidgetSpec::row()
            .layout(width(height))
            .update_layout(|s| s.gap.width = Length::length(20.0)),
    )?;
    let mut column = || {
        screen.ui_mut().insert(
            row,
            WidgetSpec::column().update_layout(|s| {
                s.flex_grow = 1.0;
                s.flex_basis = Dimension::length(0.0);
                s.min_size.width = LengthAuto::length(0.0);
            }),
        )
    };
    let left = column()?;
    let right = column()?;
    Ok((left, right))
}

pub fn home(theme: Theme) -> Result<Ui<DemoAction>, UiError> {
    home_with_state(theme, true)
}

pub fn home_with_state(theme: Theme, _notifications: bool) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::Components)?;
    let header = screen.ui_mut().insert(
        content,
        WidgetSpec::row()
            .layout(width(82.0))
            .update_layout(|s| s.align_items = Some(AlignItems::CENTER)),
    )?;
    let title = screen.ui_mut().insert(
        header,
        WidgetSpec::column().update_layout(|s| {
            s.flex_grow = 1.0;
            s.min_size.width = LengthAuto::length(0.0);
        }),
    )?;
    text(&mut screen, title, theme, tr("library.title"), 34.0, false)?;
    text(
        &mut screen,
        title,
        theme,
        tr("library.subtitle"),
        17.0,
        true,
    )?;
    action(
        &mut screen,
        header,
        theme,
        "library.archive",
        DemoAction::OpenVirtualList,
        false,
    )?;
    let hero = panel(&mut screen, content, theme, 218.0)?;
    screen.ui_mut().set_style(
        hero,
        Style {
            flex_direction: FlexDirection::Row,
            padding: Rect::length(20.0),
            gap: Size {
                width: Length::length(28.0),
                height: Length::length(0.0),
            },
            align_items: Some(AlignItems::CENTER),
            ..width(218.0)
        },
    )?;
    screen.ui_mut().insert(
        hero,
        WidgetSpec::image_with_options(
            "meadow",
            ImageOptions {
                scaling: ImageScaling::Fill,
                ..Default::default()
            },
        )
        .layout(Style {
            size: Size {
                width: Dimension::length(340.0),
                height: Dimension::length(178.0),
            },
            flex_shrink: 0.0,
            ..Style::default()
        }),
    )?;
    let copy = screen.ui_mut().insert(
        hero,
        WidgetSpec::column().update_layout(|s| {
            s.flex_grow = 1.0;
            s.min_size.width = LengthAuto::length(0.0);
            s.gap.height = Length::length(5.0);
        }),
    )?;
    text(&mut screen, copy, theme, tr("library.featured"), 14.0, true)?;
    text(&mut screen, copy, theme, tr("library.meadow"), 30.0, false)?;
    text(
        &mut screen,
        copy,
        theme,
        tr("library.meadow_description"),
        17.0,
        true,
    )?;
    action(
        &mut screen,
        copy,
        theme,
        "library.open",
        DemoAction::OpenContent(0),
        true,
    )?;
    section(&mut screen, content, theme, &tr("library.collection"))?;
    for (index, asset, title, subtitle) in [
        (1, "nightfall", "library.nightfall", "library.ready"),
        (2, "dunes", "library.dunes", "library.pack"),
    ] {
        let row = screen.ui_mut().insert(
            content,
            theme
                .panel()
                .update_layout(|s| {
                    *s = width(88.0);
                    s.flex_direction = FlexDirection::Row;
                    s.align_items = Some(AlignItems::CENTER);
                    s.padding = Rect::length(12.0);
                    s.gap.width = Length::length(20.0);
                    s.margin.bottom = LengthAuto::length(12.0);
                })
                .update_appearance(|a| a.corner_radius = 10.0),
        )?;
        screen.ui_mut().insert(
            row,
            WidgetSpec::image_with_options(
                asset,
                ImageOptions {
                    scaling: ImageScaling::Fill,
                    ..Default::default()
                },
            )
            .layout(Style {
                size: Size {
                    width: Dimension::length(104.0),
                    height: Dimension::length(64.0),
                },
                flex_shrink: 0.0,
                ..Style::default()
            }),
        )?;
        let copy = screen.ui_mut().insert(
            row,
            WidgetSpec::column().update_layout(|s| {
                s.flex_grow = 1.0;
                s.min_size.width = LengthAuto::length(0.0);
            }),
        )?;
        text(&mut screen, copy, theme, tr(title), 21.0, false)?;
        text(&mut screen, copy, theme, tr(subtitle), 16.0, true)?;
        action(
            &mut screen,
            row,
            theme,
            "library.open",
            DemoAction::OpenContent(index),
            false,
        )?;
    }
    Ok(screen.into_ui())
}

pub fn gallery(theme: Theme, notifications: bool) -> Result<Ui<DemoAction>, UiError> {
    let (mut screen, content) = tab_page(theme, DemoAction::Gallery)?;
    heading(
        &mut screen,
        content,
        theme,
        &tr("nav.gallery"),
        &tr("home.description"),
    )?;
    let (left, right) = columns(&mut screen, content, 236.0)?;
    let navigation = panel(&mut screen, left, theme, 216.0)?;
    text(
        &mut screen,
        navigation,
        theme,
        tr("gallery.navigation"),
        23.0,
        false,
    )?;
    text(
        &mut screen,
        navigation,
        theme,
        tr("gallery.navigation_body"),
        16.0,
        true,
    )?;
    action(
        &mut screen,
        navigation,
        theme,
        "home.open_details",
        DemoAction::OpenDetails,
        true,
    )?;

    let dialogs = panel(&mut screen, right, theme, 216.0)?;
    text(
        &mut screen,
        dialogs,
        theme,
        tr("feedback.dialogs"),
        23.0,
        false,
    )?;
    text(
        &mut screen,
        dialogs,
        theme,
        tr("gallery.dialog_body"),
        16.0,
        true,
    )?;
    let buttons = screen.ui_mut().insert(
        dialogs,
        WidgetSpec::row().update_layout(|s| {
            s.gap.width = Length::length(10.0);
            s.size.width = Dimension::percent(1.0);
        }),
    )?;
    for (label, event) in [
        ("feedback.two_actions", DemoAction::ShowDialog),
        ("feedback.three_actions", DemoAction::ShowThreeDialog),
        ("feedback.custom_content", DemoAction::ShowCustomDialog),
    ] {
        let id = action(&mut screen, buttons, theme, label, event, false)?;
        screen.ui_mut().set_style(
            id,
            Style {
                flex_grow: 1.0,
                flex_basis: Dimension::length(0.0),
                min_size: Size {
                    width: LengthAuto::length(0.0),
                    height: LengthAuto::length(44.0),
                },
                ..width(44.0)
            },
        )?;
    }

    let (left, right) = columns(&mut screen, content, 220.0)?;
    let status = panel(&mut screen, left, theme, 212.0)?;
    text(
        &mut screen,
        status,
        theme,
        tr("gallery.status"),
        23.0,
        false,
    )?;
    text(
        &mut screen,
        status,
        theme,
        tr("gallery.progress"),
        16.0,
        true,
    )?;
    screen.ui_mut().insert(status, theme.progress(0.68))?;
    let busy = screen.ui_mut().insert(
        status,
        WidgetSpec::row().update_layout(|s| {
            s.align_items = Some(AlignItems::CENTER);
            s.gap.width = Length::length(14.0);
        }),
    )?;
    screen
        .ui_mut()
        .insert(busy, theme.spinner(SpinnerSize::Normal))?;
    screen
        .ui_mut()
        .insert(busy, theme.label(tr("gallery.loading"), 17.0))?;

    let notification = panel(&mut screen, right, theme, 212.0)?;
    text(
        &mut screen,
        notification,
        theme,
        tr("feedback.notifications"),
        23.0,
        false,
    )?;
    text(
        &mut screen,
        notification,
        theme,
        tr(if notifications {
            "gallery.notice_body"
        } else {
            "gallery.notice_disabled"
        }),
        16.0,
        true,
    )?;
    let preview = action(
        &mut screen,
        notification,
        theme,
        "home.show_toast",
        DemoAction::ShowToast,
        false,
    )?;
    screen.ui_mut().set_enabled(preview, notifications)?;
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
    let summary = screen.ui_mut().insert(
        content,
        theme.panel().update_layout(|s| {
            *s = width(116.0);
            s.flex_direction = FlexDirection::Row;
            s.padding = Rect::length(16.0);
            s.gap.width = Length::length(20.0);
            s.align_items = Some(AlignItems::CENTER);
        }),
    )?;
    screen.ui_mut().insert(
        summary,
        WidgetSpec::image_with_options(
            "dunes",
            ImageOptions {
                scaling: ImageScaling::Fill,
                ..Default::default()
            },
        )
        .layout(Style {
            size: Size {
                width: Dimension::length(200.0),
                height: Dimension::length(84.0),
            },
            ..Style::default()
        }),
    )?;
    let summary_copy = screen.ui_mut().insert(
        summary,
        WidgetSpec::column().update_layout(|s| s.flex_grow = 1.0),
    )?;
    screen.ui_mut().insert(
        summary_copy,
        theme.label(tr("library.dunes"), 26.0).layout(width(40.0)),
    )?;
    screen.ui_mut().insert(
        summary_copy,
        theme
            .label(tr("workflow.pack_meta"), 17.0)
            .layout(width(28.0))
            .update_appearance(|a| a.foreground = theme.colors.muted_text),
    )?;
    let columns = screen.ui_mut().insert(
        content,
        WidgetSpec::row().update_layout(|s| {
            s.size.width = Dimension::percent(1.0);
            s.margin.top = LengthAuto::length(20.0);
            s.gap.width = Length::length(20.0);
            s.align_items = Some(AlignItems::STRETCH);
        }),
    )?;
    let left = screen.ui_mut().insert(
        columns,
        theme.panel().update_layout(|s| {
            s.flex_grow = 1.25;
            s.flex_basis = Dimension::length(0.0);
            s.min_size.width = LengthAuto::length(0.0);
            s.padding = Rect::length(20.0);
        }),
    )?;
    screen.ui_mut().insert(
        left,
        theme
            .label(tr("workflow.agreement_title"), 22.0)
            .layout(width(36.0)),
    )?;
    screen.ui_mut().insert(
        left,
        theme
            .label(tr("workflow.agreement_body"), 17.0)
            .layout(width(62.0))
            .update_appearance(|a| {
                a.foreground = theme.colors.muted_text;
                a.text_flow = nivora_ui::TextFlow::Wrap;
            }),
    )?;
    let agreement = screen.ui_mut().insert(
        left,
        theme
            .checkbox(tr("workflow.accept"), accepted, DemoAction::AgreementToggle)
            .layout(width(52.0)),
    )?;
    screen.ui_mut().insert(
        left,
        theme
            .styled_button(
                tr("workflow.view_terms"),
                DemoAction::ShowTerms,
                ButtonStyle::Text,
            )
            .layout(width(42.0)),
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
        left,
        theme
            .primary_button(tr(next_label), DemoAction::AdvanceProgress)
            .layout(width(48.0)),
    )?;
    screen
        .ui_mut()
        .set_enabled(next, accepted && progress < 1.0)?;
    let right = screen.ui_mut().insert(
        columns,
        theme.panel().update_layout(|s| {
            s.flex_grow = 1.0;
            s.flex_basis = Dimension::length(0.0);
            s.min_size.width = LengthAuto::length(0.0);
            s.padding = Rect::length(20.0);
        }),
    )?;
    screen.ui_mut().insert(
        right,
        theme
            .label(tr("workflow.progress_title"), 22.0)
            .layout(width(36.0)),
    )?;
    screen.ui_mut().insert(
        right,
        theme
            .label(format!("{:.0}%", progress * 100.0), 34.0)
            .layout(width(52.0)),
    )?;
    screen
        .ui_mut()
        .insert(right, theme.progress(progress).layout(width(22.0)))?;
    for (i, key) in ["workflow.download", "workflow.verify", "workflow.finish"]
        .iter()
        .enumerate()
    {
        screen.ui_mut().insert(
            right,
            theme
                .label(format!("{:02}  {}", i + 1, tr(key)), 17.0)
                .layout(width(30.0))
                .update_appearance(|a| {
                    a.foreground = if step > i {
                        theme.colors.accent
                    } else {
                        theme.colors.muted_text
                    }
                }),
        )?;
    }
    let reset = if progress > 0.0 {
        Some(
            screen.ui_mut().insert(
                right,
                theme
                    .styled_button(
                        tr("workflow.reset"),
                        DemoAction::ResetProgress,
                        ButtonStyle::Text,
                    )
                    .layout(width(40.0)),
            )?,
        )
    } else {
        None
    };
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

pub fn content_detail(theme: Theme, index: usize) -> Result<Ui<DemoAction>, UiError> {
    let (asset, title) = match index {
        1 => ("nightfall", "library.nightfall"),
        2 => ("dunes", "library.dunes"),
        _ => ("meadow", "library.meadow"),
    };
    let mut screen = ScreenFrame::new(theme, tr(title))?;
    screen.set_subtitle(tr("library.detail_subtitle"))?;
    let body = screen.content();
    let content = screen.ui_mut().insert(
        body,
        WidgetSpec::column().update_layout(|s| {
            s.size.width = Dimension::percent(1.0);
            s.padding = Rect::length(40.0);
            s.gap.height = Length::length(16.0);
        }),
    )?;
    let back = action(
        &mut screen,
        content,
        theme,
        "detail.back",
        DemoAction::BackPage,
        false,
    )?;
    let card = panel(&mut screen, content, theme, 348.0)?;
    screen.ui_mut().set_style(
        card,
        Style {
            flex_direction: FlexDirection::Row,
            padding: Rect::length(28.0),
            gap: Size {
                width: Length::length(36.0),
                height: Length::length(0.0),
            },
            align_items: Some(AlignItems::CENTER),
            ..width(348.0)
        },
    )?;
    screen.ui_mut().insert(
        card,
        WidgetSpec::image_with_options(
            asset,
            ImageOptions {
                scaling: ImageScaling::Fill,
                ..Default::default()
            },
        )
        .layout(Style {
            size: Size {
                width: Dimension::percent(0.45),
                height: Dimension::length(292.0),
            },
            flex_shrink: 0.0,
            ..Style::default()
        }),
    )?;
    let copy = screen.ui_mut().insert(
        card,
        WidgetSpec::column().update_layout(|s| {
            s.flex_grow = 1.0;
            s.min_size.width = LengthAuto::length(0.0);
            s.gap.height = Length::length(12.0);
        }),
    )?;
    text(&mut screen, copy, theme, tr(title), 32.0, false)?;
    text(
        &mut screen,
        copy,
        theme,
        tr(if index == 2 {
            "library.pack"
        } else {
            "library.ready"
        }),
        17.0,
        true,
    )?;
    screen.ui_mut().insert(
        copy,
        theme
            .label(tr("library.about_body"), 19.0)
            .layout(width(88.0))
            .update_appearance(|a| {
                a.foreground = theme.colors.muted_text;
                a.text_flow = nivora_ui::TextFlow::Wrap;
            }),
    )?;
    action(
        &mut screen,
        copy,
        theme,
        "library.prepare",
        DemoAction::Start,
        true,
    )?;
    screen.ui_mut().focus(back)?;
    screen.add_hint(
        Hint::localized(
            ControllerLayout::Switch,
            ControllerButton::Back,
            "hint.back",
            &localizer(),
        )
        .on_activate(DemoAction::BackPage)
        .side(HintSide::Left),
    )?;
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
    let (left, right) = columns(&mut screen, content, 342.0)?;
    let appearance = panel(&mut screen, left, theme, 320.0)?;
    text(
        &mut screen,
        appearance,
        theme,
        tr("settings.appearance"),
        23.0,
        false,
    )?;
    let theme_selector = screen.ui_mut().insert(
        appearance,
        theme
            .selector_cell(
                tr("settings.theme"),
                tr(match theme.variant {
                    ThemeVariant::Light => "settings.theme_light",
                    ThemeVariant::Dark => "settings.theme_dark",
                }),
                DemoAction::PickTheme,
            )
            .layout(width(66.0))
            .update_appearance(|a| a.font_size = 19.0),
    )?;
    divider(&mut screen, appearance, theme)?;
    let animated_focus = screen.ui_mut().insert(
        appearance,
        theme
            .toggle(
                tr("settings.animated_focus"),
                theme.animated_focus,
                DemoAction::ToggleAnimatedFocus,
            )
            .layout(width(58.0))
            .update_appearance(|a| a.font_size = 19.0),
    )?;
    divider(&mut screen, appearance, theme)?;
    let language_selector = screen.ui_mut().insert(
        appearance,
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
            .layout(width(66.0))
            .update_appearance(|a| a.font_size = 19.0),
    )?;
    let preferences = panel(&mut screen, right, theme, 320.0)?;
    text(
        &mut screen,
        preferences,
        theme,
        tr("settings.preferences"),
        23.0,
        false,
    )?;
    screen.ui_mut().insert(
        preferences,
        theme
            .toggle(tr("home.notifications"), checked, DemoAction::Toggle)
            .layout(width(66.0))
            .update_appearance(|a| a.font_size = 19.0),
    )?;
    divider(&mut screen, preferences, theme)?;
    screen.ui_mut().insert(
        preferences,
        theme
            .slider(tr("home.volume"), volume, 0.1, DemoAction::Volume)
            .layout(width(72.0))
            .update_appearance(|a| a.font_size = 19.0),
    )?;
    screen.ui_mut().insert(
        preferences,
        theme
            .label(tr("settings.session"), 16.0)
            .layout(width(52.0))
            .update_appearance(|a| {
                a.foreground = theme.colors.muted_text;
                a.text_flow = nivora_ui::TextFlow::Wrap;
            }),
    )?;
    match preferred_focus {
        Some(DemoAction::PickTheme) => screen.ui_mut().focus(theme_selector)?,
        Some(DemoAction::ToggleAnimatedFocus) => screen.ui_mut().focus(animated_focus)?,
        Some(DemoAction::PickLanguage) => screen.ui_mut().focus(language_selector)?,
        _ => {}
    }
    Ok(screen.into_ui())
}
