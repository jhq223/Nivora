//! A native single-line text/IME integration example.
use nivora_platform::{InputEvent, Key, Point, Size, winit_ime::WinitIme};
use nivora_render_wgpu::WgpuRenderer;
use nivora_ui::{
    LayoutDimension as D, LayoutLengthPercentage as L, Theme, Ui, WidgetId, WidgetSpec,
};
use std::{error::Error, sync::Arc};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key as WKey, NamedKey},
    window::{Window, WindowId},
};

struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: WgpuRenderer,
}
impl State {
    async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter.request_device(&Default::default()).await?;
        let size = window.inner_size();
        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No surface format")?;
        surface.configure(&device, &config);
        let renderer = if let Ok(data) = std::fs::read("C:/Windows/Fonts/msyh.ttc") {
            WgpuRenderer::with_body_font(&device, &queue, config.format, data, "Microsoft YaHei")
        } else {
            WgpuRenderer::new(&device, &queue, config.format)
        };
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            renderer,
        })
    }
    fn draw(&mut self, ui: &mut Ui<()>, ime: &mut WinitIme) -> Result<(), Box<dyn Error>> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        if self.config.width != size.width || self.config.height != size.height {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
        ui.layout(
            Size {
                width: size.width as f32,
                height: size.height as f32,
            },
            &self.renderer,
        )?;
        ime.sync(&self.window, ui.ime_request(), 1.0);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
        };
        let view = frame.texture.create_view(&Default::default());
        self.renderer
            .render(&self.device, &self.queue, &view, &ui.frame())?;
        self.queue.present(frame);
        Ok(())
    }
}
struct App {
    state: Option<State>,
    ui: Ui<()>,
    input: WidgetId,
    status: WidgetId,
    ime: WinitIme,
    cursor: Point,
}
impl App {
    fn new() -> Result<Self, Box<dyn Error>> {
        let theme = Theme::light().with_animated_focus(false);
        let mut ui = theme.page()?;
        let column = ui.insert(
            ui.root(),
            WidgetSpec::column().update_layout(|s| {
                s.size.width = D::percent(1.0);
                s.padding = nivora_ui::LayoutRect {
                    left: L::length(32.0),
                    right: L::length(32.0),
                    top: L::length(32.0),
                    bottom: L::length(32.0),
                };
                s.gap.height = L::length(20.0);
            }),
        )?;
        ui.insert(column, theme.label("Text input / 输入法", 28.0))?;
        let input = ui.insert(column, theme.text_input("你好，Nivora", ()))?;
        ui.insert(column, theme.button("Move focus here / 移开焦点", ()))?;
        let status = ui.insert(
            column,
            theme.label(
                "Type, select with Shift + arrows, or compose using your input method.",
                17.0,
            ),
        )?;
        ui.focus(input)?;
        Ok(Self {
            state: None,
            ui,
            input,
            status,
            ime: WinitIme::default(),
            cursor: Point::default(),
        })
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            match event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Nivora text input / IME")
                        .with_inner_size(winit::dpi::LogicalSize::new(800.0, 400.0)),
                )
                .map_err(|e| e.into())
                .and_then(|window| pollster::block_on(State::new(Arc::new(window))))
            {
                Ok(state) => {
                    state.window.request_redraw();
                    self.state = Some(state);
                }
                Err(error) => {
                    eprintln!("{error}");
                    event_loop.exit();
                }
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        let response = self.ime.event(&event);
        if let Some(text) = response.event {
            self.ui.handle_text(text);
            let value = self
                .ui
                .text_input_value(self.input)
                .unwrap_or("")
                .to_owned();
            let _ = self
                .ui
                .set_text(self.status, format!("Committed / 已提交: {value}"));
        }
        if !response.consumed {
            match event {
                WindowEvent::CloseRequested => {
                    event_loop.exit();
                    return;
                }
                WindowEvent::RedrawRequested => {
                    if let Err(error) = state.draw(&mut self.ui, &mut self.ime) {
                        eprintln!("{error}");
                        event_loop.exit();
                    }
                    return;
                }
                WindowEvent::Focused(false) => {
                    self.ui.cancel_pointer();
                    self.ui.handle_text(nivora_platform::TextInputEvent::Cancel);
                }
                WindowEvent::CursorMoved { position, .. } => {
                    self.cursor = Point {
                        x: position.x as f32,
                        y: position.y as f32,
                    };
                    self.ui.handle(InputEvent::PointerMove(self.cursor));
                }
                WindowEvent::MouseInput {
                    state: pressed,
                    button: MouseButton::Left,
                    ..
                } => {
                    self.ui.handle(if pressed == ElementState::Pressed {
                        InputEvent::PointerDown(self.cursor)
                    } else {
                        InputEvent::PointerUp(self.cursor)
                    });
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    let key = match event.logical_key {
                        WKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
                        WKey::Named(NamedKey::ArrowDown | NamedKey::Tab) => Some(Key::Down),
                        _ => None,
                    };
                    if let Some(key) = key {
                        self.ui.handle(InputEvent::KeyDown(key));
                    }
                }
                _ => {}
            }
        }
        self.ime.sync(&state.window, self.ui.ime_request(), 1.0);
        state.window.request_redraw();
    }
}
fn main() -> Result<(), Box<dyn Error>> {
    EventLoop::new()?.run_app(&mut App::new()?)?;
    Ok(())
}
