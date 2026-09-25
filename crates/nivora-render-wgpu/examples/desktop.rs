use std::{
    error::Error,
    sync::Arc,
    time::{Duration, Instant},
};

#[allow(dead_code, unused_imports)]
mod common;

rust_i18n::i18n!("examples/locales", fallback = "en-US");

use common::{
    DemoAction, component_detail, content_detail, demo_renderer, gallery, home, home_with_state,
    initialize_locale, settings, settings_with_focus, tab_transition_region, tr, virtual_list_page,
    virtual_row, workflow, workflow_with_focus,
};
use nivora_platform::{DesignViewport, InputEvent, Key, Point, RenderBackend, Size};
use nivora_render_wgpu::{WgpuRenderer, WgpuTarget};
use nivora_ui::{Dialog, Dropdown, NavigationEvent, Navigator, Theme, ThemeVariant, VirtualList};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

struct WindowState {
    renderer: WgpuRenderer,
    surface: wgpu::Surface<'static>,
    queue: wgpu::Queue,
    device: wgpu::Device,
    instance: wgpu::Instance,
    config: wgpu::SurfaceConfiguration,
    last_frame: Instant,
    animating: bool,
    // The surface must be dropped before its window.
    window: Arc<Window>,
}

impl WindowState {
    async fn new(
        window: Arc<Window>,
        event_loop: &ActiveEventLoop,
    ) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(event_loop.owned_display_handle()),
        ));
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No compatible surface format")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let renderer = demo_renderer(&device, &queue, config.format)?;
        Ok(Self {
            instance,
            surface,
            device,
            queue,
            config,
            renderer,
            last_frame: Instant::now(),
            animating: false,
            window,
        })
    }

    fn resize(&mut self) {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.window.request_redraw();
    }

    fn draw(
        &mut self,
        navigator: &mut Navigator<DemoAction>,
        virtual_list: &mut Option<VirtualList>,
        theme: Theme,
    ) -> Result<(), Box<dyn Error>> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let now = Instant::now();
        // Idle time predates animations started by the event that woke this frame.
        let delta = if self.animating {
            now.duration_since(self.last_frame)
        } else {
            Duration::ZERO
        };
        let animating = navigator.advance(delta);
        self.last_frame = now;
        let viewport = DesignViewport::switch_size(Size {
            width: size.width as f32,
            height: size.height as f32,
        });
        navigator.layout(viewport.logical_size(), &self.renderer)?;
        if navigator.depth() == 1 {
            navigator.set_screen_transition_region(tab_transition_region(viewport.logical_size()));
        }
        if navigator.depth() == 2
            && let Some(list) = virtual_list
        {
            list.update(
                navigator.active_mut(),
                viewport.logical_size(),
                &self.renderer,
                |index| virtual_row(theme, index),
            )?;
        }
        // Layout may start a marquee or reveal a spinner during this frame.
        let animating = animating | navigator.advance(Duration::ZERO);
        self.animating = animating;
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.resize();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.resize();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("Surface validation error".into());
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let ui_frame = viewport.frame(navigator.frame());
        RenderBackend::render(
            &mut self.renderer,
            WgpuTarget {
                device: &self.device,
                queue: &self.queue,
                view: &view,
            },
            &ui_frame,
        )?;
        self.queue.present(frame);
        if animating {
            self.window.request_redraw();
        }
        Ok(())
    }
}

struct DemoApp {
    theme: Theme,
    current_tab: DemoAction,
    navigator: Navigator<DemoAction>,
    state: Option<WindowState>,
    cursor: Point,
    notifications: bool,
    volume: f32,
    accepted: bool,
    progress: f32,
    virtual_list: Option<VirtualList>,
}

impl DemoApp {
    fn new() -> Result<Self, Box<dyn Error>> {
        initialize_locale();
        let theme = Theme::light();
        Ok(Self {
            theme,
            current_tab: DemoAction::Components,
            navigator: Navigator::new(home(theme)?),
            state: None,
            cursor: Point::default(),
            notifications: true,
            volume: 0.5,
            accepted: false,
            progress: 0.0,
            virtual_list: None,
        })
    }

    fn components_page(&self) -> Result<nivora_ui::Ui<DemoAction>, nivora_ui::UiError> {
        home_with_state(self.theme, self.notifications)
    }

    fn workflow_page(&self) -> Result<nivora_ui::Ui<DemoAction>, nivora_ui::UiError> {
        workflow(self.theme, self.accepted, self.progress)
    }

    fn workflow_page_after(
        &self,
        action: DemoAction,
    ) -> Result<nivora_ui::Ui<DemoAction>, nivora_ui::UiError> {
        workflow_with_focus(self.theme, self.accepted, self.progress, Some(action))
    }

    fn handle(&mut self, input: InputEvent) -> Result<(), Box<dyn Error>> {
        let input = if let Some(state) = &self.state {
            let size = state.window.inner_size();
            DesignViewport::switch_size(Size {
                width: size.width as f32,
                height: size.height as f32,
            })
            .input(input)
        } else {
            input
        };
        if self.navigator.depth() == 2
            && let InputEvent::KeyDown(key @ (Key::Up | Key::Down)) = input
            && let (Some(list), Some(state)) = (&mut self.virtual_list, &self.state)
        {
            let size = state.window.inner_size();
            let viewport = DesignViewport::switch_size(Size {
                width: size.width as f32,
                height: size.height as f32,
            });
            if list.move_focus(
                self.navigator.active_mut(),
                key,
                viewport.logical_size(),
                &state.renderer,
                |index| virtual_row(self.theme, index),
            )? {
                state.window.request_redraw();
                return Ok(());
            }
        }
        let previous_focus = self.navigator.active().focused();
        let previous_hover = self.navigator.active().hovered();
        let idle_pointer_move = matches!(input, InputEvent::PointerMove(_))
            && !self.navigator.active().pointer_active();
        let navigation = self.navigator.handle(input);
        if idle_pointer_move && self.navigator.active().hovered() == previous_hover {
            return Ok(());
        }
        let focused_tab = if self.navigator.depth() == 1
            && matches!(
                input,
                InputEvent::KeyDown(Key::Up | Key::Down | Key::Left | Key::Right)
            )
            && self.navigator.active().focused() != previous_focus
        {
            self.navigator.active().focused_action().filter(|action| {
                matches!(
                    action,
                    DemoAction::Components
                        | DemoAction::Start
                        | DemoAction::Gallery
                        | DemoAction::Settings
                )
            })
        } else {
            None
        };
        let navigation = navigation.or_else(|| focused_tab.map(NavigationEvent::Action));
        if let Some(NavigationEvent::Action(action)) = navigation {
            let page_switch = matches!(
                action,
                DemoAction::Components
                    | DemoAction::Start
                    | DemoAction::Settings
                    | DemoAction::Close
                    | DemoAction::Gallery
            );
            let destination = if action == DemoAction::Close {
                DemoAction::Components
            } else {
                action
            };
            if page_switch && self.navigator.depth() == 1 && self.current_tab == destination {
                // Keep the current tree and scroll position. Only control feedback may redraw.
                if let Some(state) = &self.state {
                    state.window.request_redraw();
                }
                return Ok(());
            }
            let previous_size = self.navigator.active().viewport_size();
            let page = match action {
                DemoAction::Components => Some(self.components_page()?),
                DemoAction::Gallery => Some(gallery(self.theme, self.notifications)?),
                DemoAction::Start => Some(self.workflow_page()?),
                DemoAction::Settings => {
                    Some(settings(self.theme, self.notifications, self.volume)?)
                }
                DemoAction::OpenDetails => {
                    self.navigator
                        .push_screen_animated(component_detail(self.theme)?);
                    None
                }
                DemoAction::OpenContent(index) => {
                    self.navigator
                        .push_screen_animated(content_detail(self.theme, index)?);
                    None
                }
                DemoAction::OpenVirtualList => {
                    let (page, mut list) = virtual_list_page(self.theme)?;
                    self.navigator.push_screen_animated(page);
                    if let Some(state) = &self.state {
                        let size = state.window.inner_size();
                        let viewport = DesignViewport::switch_size(Size {
                            width: size.width as f32,
                            height: size.height as f32,
                        });
                        list.update(
                            self.navigator.active_mut(),
                            viewport.logical_size(),
                            &state.renderer,
                            |index| virtual_row(self.theme, index),
                        )?;
                        if let Some(first) = list.widget_for(0) {
                            self.navigator.active_mut().focus(first)?;
                        }
                    }
                    self.virtual_list = Some(list);
                    None
                }
                DemoAction::SelectListItem(index) => {
                    self.navigator.push_dialog(
                        self.theme,
                        Dialog::new(format!("{} {:05}", tr("list.item"), index + 1))
                            .title(tr("list.record_details"))
                            .button(tr("dialog.close"), DemoAction::DialogCancel),
                    )?;
                    None
                }
                DemoAction::BackPage => {
                    self.navigator.dismiss();
                    None
                }
                DemoAction::PickTheme => {
                    let anchor = self
                        .navigator
                        .active()
                        .focused()
                        .expect("theme row retains focus");
                    self.navigator.push_dropdown_at(
                        self.theme,
                        anchor,
                        Dropdown::new()
                            .option(
                                tr("settings.theme_light"),
                                DemoAction::SelectTheme(ThemeVariant::Light),
                            )
                            .option(
                                tr("settings.theme_dark"),
                                DemoAction::SelectTheme(ThemeVariant::Dark),
                            )
                            .selected(usize::from(self.theme.variant == ThemeVariant::Dark)),
                    )?;
                    None
                }
                DemoAction::SelectTheme(variant) => {
                    self.theme = match variant {
                        ThemeVariant::Light => Theme::light(),
                        ThemeVariant::Dark => Theme::dark(),
                    }
                    .with_animated_focus(self.theme.animated_focus);
                    Some(settings_with_focus(
                        self.theme,
                        self.notifications,
                        self.volume,
                        Some(DemoAction::PickTheme),
                    )?)
                }
                DemoAction::ToggleAnimatedFocus => {
                    self.theme.animated_focus = self
                        .navigator
                        .active()
                        .focused()
                        .and_then(|id| self.navigator.active().checked(id))
                        .unwrap_or(self.theme.animated_focus);
                    Some(settings_with_focus(
                        self.theme,
                        self.notifications,
                        self.volume,
                        Some(DemoAction::ToggleAnimatedFocus),
                    )?)
                }
                DemoAction::PickLanguage => {
                    let anchor = self
                        .navigator
                        .active()
                        .focused()
                        .expect("language row retains focus");
                    self.navigator.push_dropdown_at(
                        self.theme,
                        anchor,
                        Dropdown::new()
                            .option(tr("settings.language_en"), DemoAction::SelectLanguage(0))
                            .option(tr("settings.language_zh"), DemoAction::SelectLanguage(1))
                            .selected(usize::from(rust_i18n::locale().to_string() == "zh-Hans")),
                    )?;
                    None
                }
                DemoAction::SelectLanguage(index) => {
                    rust_i18n::set_locale(if index == 1 { "zh-Hans" } else { "en-US" });
                    Some(settings_with_focus(
                        self.theme,
                        self.notifications,
                        self.volume,
                        Some(DemoAction::PickLanguage),
                    )?)
                }
                DemoAction::ShowToast => {
                    if self.notifications {
                        self.navigator
                            .notify(self.theme, tr("notification.preview"));
                    }
                    None
                }
                DemoAction::ShowDialog => {
                    self.navigator.push_dialog(
                        self.theme,
                        Dialog::new(tr("dialog.message"))
                            .button(tr("dialog.cancel"), DemoAction::DialogCancel)
                            .button(tr("dialog.confirm"), DemoAction::DialogOk)
                            .default_button(1),
                    )?;
                    None
                }
                DemoAction::ShowThreeDialog => {
                    self.navigator.push_dialog(
                        self.theme,
                        Dialog::new(tr("dialog.three_message"))
                            .button(tr("dialog.cancel"), DemoAction::DialogCancel)
                            .button(tr("dialog.confirm"), DemoAction::DialogOk)
                            .button(tr("dialog.later"), DemoAction::DialogCancel)
                            .default_button(1),
                    )?;
                    None
                }
                DemoAction::ShowCustomDialog => {
                    let theme = self.theme;
                    self.navigator.push_dialog(
                        theme,
                        Dialog::new(tr("dialog.custom_message"))
                            .title(tr("dialog.custom_title"))
                            .content(move |ui, parent| {
                                ui.insert(parent, theme.progress(0.68))?;
                                ui.insert(parent, theme.label("68%", 18.0))?;
                                Ok(())
                            })
                            .button(tr("dialog.cancel"), DemoAction::DialogCancel)
                            .button(tr("dialog.confirm"), DemoAction::DialogOk)
                            .default_button(1),
                    )?;
                    None
                }
                DemoAction::DialogOk | DemoAction::DialogCancel => None,
                DemoAction::ShowTerms => {
                    self.navigator.push_dialog(
                        self.theme,
                        Dialog::new(tr("workflow.terms_body"))
                            .title(tr("workflow.terms_title"))
                            .button(tr("dialog.close"), DemoAction::DialogCancel),
                    )?;
                    None
                }
                DemoAction::AgreementToggle => {
                    self.accepted = self
                        .navigator
                        .active()
                        .focused()
                        .and_then(|id| self.navigator.active().checked(id))
                        .unwrap_or(self.accepted);
                    Some(self.workflow_page_after(DemoAction::AgreementToggle)?)
                }
                DemoAction::AdvanceProgress => {
                    if self.accepted {
                        self.progress = (self.progress + 0.25).min(1.0);
                    }
                    Some(self.workflow_page_after(DemoAction::AdvanceProgress)?)
                }
                DemoAction::ResetProgress => {
                    self.progress = 0.0;
                    Some(self.workflow_page_after(DemoAction::ResetProgress)?)
                }
                DemoAction::Close => Some(self.components_page()?),
                DemoAction::Toggle => {
                    self.notifications = self
                        .navigator
                        .active()
                        .focused()
                        .and_then(|id| self.navigator.active().checked(id))
                        .unwrap_or(self.notifications);
                    None
                }
                DemoAction::Volume => {
                    self.volume = self
                        .navigator
                        .active()
                        .focused()
                        .and_then(|id| self.navigator.active().slider_value(id))
                        .unwrap_or(self.volume);
                    None
                }
            };
            if let Some(page) = page {
                if page_switch {
                    while self.navigator.depth() > 1 {
                        self.navigator.pop();
                    }
                    self.navigator.replace_animated(page);
                    self.navigator
                        .set_screen_transition_region(tab_transition_region(previous_size));
                    self.current_tab = destination;
                } else {
                    self.navigator.replace(page);
                }
            }
        } else if matches!(navigation, Some(NavigationEvent::BackAtRoot))
            && self.current_tab != DemoAction::Components
        {
            let size = self.navigator.active().viewport_size();
            self.navigator.replace_animated(self.components_page()?);
            self.navigator
                .set_screen_transition_region(tab_transition_region(size));
            self.current_tab = DemoAction::Components;
        }
        if self.navigator.depth() == 1 {
            self.virtual_list = None;
        }
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
        Ok(())
    }
}

impl ApplicationHandler for DemoApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let result = (|| -> Result<(), Box<dyn Error>> {
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("Nivora UI")
                        .with_inner_size(LogicalSize::new(960.0, 544.0)),
                )?,
            );
            self.state = Some(pollster::block_on(WindowState::new(window, event_loop))?);
            self.state.as_ref().unwrap().window.request_redraw();
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Cannot open preview: {error}");
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self
            .state
            .as_ref()
            .is_none_or(|state| state.window.id() != id)
        {
            return;
        }
        let result = match event {
            WindowEvent::CloseRequested => {
                // Drop the surface and its window while the event loop's display is alive.
                self.state.take();
                event_loop.exit();
                Ok(())
            }
            WindowEvent::Resized(_) => {
                self.state.as_mut().unwrap().resize();
                Ok(())
            }
            WindowEvent::Focused(false) => {
                self.navigator.active_mut().cancel_pointer();
                self.state.as_ref().unwrap().window.request_redraw();
                Ok(())
            }
            WindowEvent::CursorLeft { .. } if !self.navigator.active().pointer_active() => {
                self.navigator.active_mut().cancel_pointer();
                self.state.as_ref().unwrap().window.request_redraw();
                Ok(())
            }
            WindowEvent::RedrawRequested => self.state.as_mut().unwrap().draw(
                &mut self.navigator,
                &mut self.virtual_list,
                self.theme,
            ),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Point {
                    x: position.x as f32,
                    y: position.y as f32,
                };
                self.handle(InputEvent::PointerMove(self.cursor))
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.handle(if state == ElementState::Pressed {
                InputEvent::PointerDown(self.cursor)
            } else {
                InputEvent::PointerUp(self.cursor)
            }),
            WindowEvent::MouseWheel { delta, .. } => {
                let delta_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 40.0,
                    MouseScrollDelta::PixelDelta(position) => -position.y as f32,
                };
                self.handle(InputEvent::Scroll {
                    position: self.cursor,
                    delta_y,
                })
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let key = match event.physical_key {
                    PhysicalKey::Code(KeyCode::ArrowUp) => Some(Key::Up),
                    PhysicalKey::Code(KeyCode::ArrowDown) => Some(Key::Down),
                    PhysicalKey::Code(KeyCode::ArrowLeft) => Some(Key::Left),
                    PhysicalKey::Code(KeyCode::ArrowRight) => Some(Key::Right),
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::Space) => Some(Key::Accept),
                    PhysicalKey::Code(KeyCode::Escape | KeyCode::Backspace) => Some(Key::Back),
                    _ => None,
                };
                match key {
                    Some(key) => self.handle(if event.state == ElementState::Pressed {
                        InputEvent::KeyDown(key)
                    } else {
                        InputEvent::KeyUp(key)
                    }),
                    None => Ok(()),
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            eprintln!("Preview error: {error}");
            self.state.take();
            event_loop.exit();
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    EventLoop::new()?.run_app(&mut DemoApp::new()?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nivora_platform::{DrawCommand, TextMeasurer};

    struct FixedText;

    impl TextMeasurer for FixedText {
        fn measure_text(
            &self,
            text: &str,
            style: nivora_platform::TextStyle,
            _max_width: Option<f32>,
        ) -> Size {
            let _size = style.font_size;
            Size {
                width: text.chars().count() as f32 * 9.0,
                height: 24.0,
            }
        }
    }

    #[test]
    fn activating_the_current_tab_keeps_the_existing_page() -> Result<(), Box<dyn Error>> {
        let mut app = DemoApp::new()?;
        let size = Size {
            width: 1280.0,
            height: 720.0,
        };
        for (tab, marker) in [
            (DemoAction::Components, "Kept library"),
            (DemoAction::Start, "Kept tasks"),
        ] {
            if tab == DemoAction::Start {
                app.handle(InputEvent::KeyDown(Key::Down))?;
            }
            app.navigator.layout(size, &FixedText)?;
            app.navigator.advance(Duration::from_secs(1));
            assert_eq!(app.current_tab, tab);
            let id = app.navigator.active().focused().unwrap();
            assert_eq!(app.navigator.active().focused_action(), Some(tab));
            app.navigator.active_mut().set_text(id, marker)?;
            app.navigator.layout(size, &FixedText)?;
            let point = app.navigator.active().rect(id).unwrap().center();
            app.handle(InputEvent::PointerDown(point))?;
            app.handle(InputEvent::PointerUp(point))?;
            app.handle(InputEvent::KeyDown(Key::Accept))?;
            assert_eq!(app.navigator.depth(), 1);
            assert!(app.navigator.frame().commands.iter().any(|c| matches!(c,
                DrawCommand::Text { text, color, .. } if text == marker && color.a == 255)));
        }
        Ok(())
    }

    #[test]
    fn catalog_requires_button_activation_and_returns_to_the_library() -> Result<(), Box<dyn Error>>
    {
        let mut app = DemoApp::new()?;
        let size = Size {
            width: 1280.0,
            height: 720.0,
        };
        app.navigator.layout(size, &FixedText)?;
        let point = app
            .navigator
            .frame()
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::Text { text, bounds, .. } if text == &tr("library.archive") => {
                    Some(bounds.center())
                }
                _ => None,
            })
            .expect("explicit browse button");
        assert!(point.x > 224.0, "catalog entry is outside the sidebar");
        let button = app.navigator.active().focusable_at(point).unwrap();
        app.navigator.active_mut().focus(button)?;
        app.handle(InputEvent::PointerMove(point))?;
        assert_eq!(app.navigator.depth(), 1);
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        assert_eq!(app.navigator.depth(), 2);
        let list = app.virtual_list.as_mut().expect("catalog list");
        list.update(app.navigator.active_mut(), size, &FixedText, |i| {
            virtual_row(app.theme, i)
        })?;
        list.scroll_to_index(app.navigator.active_mut(), 400, size, &FixedText, |i| {
            virtual_row(app.theme, i)
        })?;
        let row = list.widget_for(400).unwrap();
        app.navigator.active_mut().focus(row)?;
        let offset = app.navigator.active().scroll_offset(list.scroll_widget());
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        assert_eq!(app.navigator.depth(), 3);
        app.navigator.layout(size, &FixedText)?;
        app.navigator.advance(Duration::from_secs(1));
        app.handle(InputEvent::KeyDown(Key::Back))?;
        app.navigator.advance(Duration::from_secs(1));
        assert_eq!(app.navigator.depth(), 2);
        assert_eq!(
            app.navigator
                .active()
                .scroll_offset(app.virtual_list.as_ref().unwrap().scroll_widget()),
            offset
        );
        app.handle(InputEvent::KeyDown(Key::Back))?;
        assert_eq!(app.navigator.depth(), 1);
        assert!(app.virtual_list.is_none());
        app.navigator.advance(Duration::from_secs(1));
        assert!(app.navigator.frame().commands.iter().any(|c| matches!(c,
            DrawCommand::Text { text, .. } if text == &tr("library.title"))));
        Ok(())
    }

    #[test]
    fn gradient_toggle_applies_immediately_and_survives_theme_and_page_changes()
    -> Result<(), Box<dyn Error>> {
        let mut app = DemoApp::new()?;
        let viewport = Size {
            width: 1280.0,
            height: 720.0,
        };
        assert!(app.theme.animated_focus);
        app.navigator.replace(settings_with_focus(
            app.theme,
            app.notifications,
            app.volume,
            Some(DemoAction::ToggleAnimatedFocus),
        )?);
        app.navigator.layout(viewport, &FixedText)?;
        assert!(app.navigator.advance(Duration::from_secs(1)));
        assert!(
            app.navigator
                .frame()
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::FocusRing { .. }))
        );

        app.handle(InputEvent::KeyDown(Key::Accept))?;
        app.navigator.layout(viewport, &FixedText)?;
        assert!(!app.theme.animated_focus);
        assert!(!app.navigator.advance(Duration::from_secs(1)));
        assert_eq!(
            app.navigator.active().focused_action(),
            Some(DemoAction::ToggleAnimatedFocus)
        );
        assert!(
            !app.navigator
                .frame()
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::FocusRing { .. }))
        );

        app.navigator.replace(settings_with_focus(
            app.theme,
            app.notifications,
            app.volume,
            Some(DemoAction::PickTheme),
        )?);
        app.navigator.layout(viewport, &FixedText)?;
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        app.navigator.layout(viewport, &FixedText)?;
        app.navigator.advance(Duration::from_secs(1));
        app.handle(InputEvent::KeyDown(Key::Down))?;
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        app.navigator.layout(viewport, &FixedText)?;
        assert_eq!(app.theme.variant, ThemeVariant::Dark);
        assert!(!app.theme.animated_focus);

        app.navigator.replace(app.components_page()?);
        app.navigator.layout(viewport, &FixedText)?;
        for _ in 0..3 {
            app.handle(InputEvent::KeyDown(Key::Down))?;
            app.navigator.layout(viewport, &FixedText)?;
        }
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        app.navigator.layout(viewport, &FixedText)?;
        let label = tr("settings.animated_focus");
        let bounds = app
            .navigator
            .frame()
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::Text { bounds, text, .. } if text == &label => Some(*bounds),
                _ => None,
            })
            .expect("gradient setting remains visible");
        let point = bounds.center();
        let toggle = app.navigator.active().focusable_at(point).unwrap();
        assert_eq!(app.navigator.active().checked(toggle), Some(false));
        app.handle(InputEvent::PointerDown(point))?;
        app.handle(InputEvent::PointerUp(point))?;
        app.navigator.layout(viewport, &FixedText)?;
        assert!(app.theme.animated_focus);
        // Mouse input hides controller focus; a direction key reveals it again.
        app.handle(InputEvent::KeyDown(Key::Down))?;
        assert!(app.navigator.advance(Duration::from_secs(1)));
        assert!(
            app.navigator
                .frame()
                .commands
                .iter()
                .any(|c| matches!(c, DrawCommand::FocusRing { .. }))
        );
        Ok(())
    }

    #[test]
    fn sidebar_focus_switches_tabs_and_language_row_opens_a_dropdown() -> Result<(), Box<dyn Error>>
    {
        let mut app = DemoApp::new()?;
        let viewport = Size {
            width: 1280.0,
            height: 720.0,
        };
        app.navigator.layout(viewport, &FixedText)?;
        for _ in 0..3 {
            app.handle(InputEvent::KeyDown(Key::Down))?;
            app.navigator.layout(viewport, &FixedText)?;
        }
        assert_eq!(
            app.navigator.active().focused_action(),
            Some(DemoAction::Settings)
        );
        assert!(app.navigator.frame().commands.iter().any(|c| matches!(c,
            DrawCommand::Text { text, .. } if text == &tr("nav.settings"))));
        assert_eq!(app.navigator.depth(), 1);
        app.handle(InputEvent::KeyDown(Key::Accept))?;
        app.navigator.layout(viewport, &FixedText)?;
        let label = tr("settings.language");
        let bounds = app
            .navigator
            .frame()
            .commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text { bounds, text, .. } if text == &label => Some(*bounds),
                _ => None,
            })
            .expect("language row is visible");
        let point = bounds.center();
        app.handle(InputEvent::PointerDown(point))?;
        app.handle(InputEvent::PointerUp(point))?;
        assert_eq!(app.navigator.depth(), 2);
        Ok(())
    }
}
