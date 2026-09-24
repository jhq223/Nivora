# Nivora

[简体中文](README.zh-CN.md) · [API guide](docs/api.md) · [Architecture](docs/architecture.md)

Nivora is a Rust UI toolkit for applications controlled by a gamepad, touch, or a mouse. It keeps a widget tree for layout and state, then produces a display list that a graphics backend can render. The UI layer does not own a window or graphics context.

![Content library in the desktop example](docs/images/showcase-controls.png)

The desktop example also demonstrates an anchored choice menu and a dialog with application content:

![Anchored choice menu](docs/images/showcase-dropdown.png)
![Custom content dialog](docs/images/showcase-dialog.png)

The large-list example scrolls through 50,000 records while mounting only the rows near the viewport:

![Virtualized list](docs/images/showcase-virtual-list.png)

## What is included

- Typed actions with `Ui<Action>` and stable `WidgetId` values for updating controls.
- Fixed-height virtual lists that recycle ordinary item widgets as they scroll.
- Rows, columns, scroll containers, labels, buttons, choices, switches, checkboxes, sliders, progress bars, spinners, and images.
- Controller focus, keyboard navigation, pointer activation, touch scrolling, and visible focus feedback.
- A page stack with transitions, anchored dropdowns, dialogs with up to three actions, and notifications on either side.
- Light and dark palettes that applications can customize; controller prompts for Switch, Xbox, and PlayStation layouts.
- Compiled localization resources and CPU text layout shared across graphics backends.
- wgpu and OpenGL ES 2 renderers for shapes, text, clipping, and uploaded RGBA images.

The GLES2 renderer takes a host-owned current GL context and draws into its bound framebuffer. The wgpu desktop and snapshot examples remain the quickest way to explore the controls.

![OpenGL ES 2 offscreen example](docs/images/showcase-gles2.png)

## Run the examples

Use a Rust toolchain that supports edition 2024. From the repository root:

~~~sh
cargo run -p nivora-render-wgpu --example desktop
~~~

Arrow keys move controller focus, Enter or Space activates a control, and Escape or Backspace goes back. The mouse can click and drag controls; its wheel scrolls long content. Moving focus onto a sidebar tab immediately switches its page. The Library's Browse all button opens the large list; View content buttons open details. These content buttons require activation. Notification previews have one entry on the Components page.

The offscreen example writes a BMP without opening a window:

~~~sh
cargo run -p nivora-render-wgpu --example snapshot -- dropdown target/dropdown.bmp 1280 720
~~~

The snapshot example accepts `home`, `settings`, `dropdown`, `dialog-custom`, `virtual-list`, `start`, and other scenes defined in [snapshot.rs](crates/nivora-render-wgpu/examples/snapshot.rs). Its output path and width/height arguments are optional.

The EGL example exercises the GLES2 renderer offscreen:

~~~sh
cargo run -p nivora-render-gles2 --example egl_snapshot -- target/gles2-snapshot.bmp
~~~

Set `NIVORA_EGL_LIBRARY` to an EGL library path if it is outside the system search path. On Windows, its companion `libGLESv2.dll` must also be discoverable. The example accepts optional width and height arguments after the output path.
With that variable set, `cargo test -p nivora-render-gles2 --example egl_snapshot` runs pixel readback checks.

| Environment variable | Use |
| --- | --- |
| `NIVORA_LANG=zh-Hans` | Start the example in Chinese. |
| `NIVORA_CONTROLLER_LAYOUT=xbox` or `ps` | Change controller prompt glyphs. |
| `NIVORA_THEME=dark` | Render a dark offscreen snapshot. |
| `NIVORA_FONT=<path>` and `NIVORA_FONT_FAMILY=<family>` | Use a host-provided body font for both measurement and drawing. |

The desktop example separates the content library, task flow, component gallery, and settings. Settings can switch theme, language, and gradient focus animation. Animation is enabled by default; the switch applies immediately and is retained across page and theme changes during the session. Scrollbars support thumb dragging and track clicks. The application remains responsible for detecting controllers and translating device buttons into `InputEvent` values.

## Start building a page

A page is a regular layout tree. The action type belongs to the application:

~~~rust
use nivora_ui::{Theme, Ui, UiError, WidgetId, WidgetSpec};

#[derive(Clone)]
enum Action {
    Continue,
    NotificationsChanged,
}

fn build_page() -> Result<(Ui<Action>, WidgetId), UiError> {
    let theme = Theme::light();
    let mut ui = theme.page::<Action>()?;
    let column = ui.insert(ui.root(), WidgetSpec::column())?;

    ui.insert(column, theme.label("Preferences", 28.0))?;
    let notifications = ui.insert(
        column,
        theme.toggle("Notifications", true, Action::NotificationsChanged),
    )?;
    ui.insert(column, theme.primary_button("Continue", Action::Continue))?;

    Ok((ui, notifications))
}
~~~

Keep the returned `WidgetId` if the application needs to read or change the switch later with `Ui::checked` and `Ui::set_checked`. Pass the page to `Navigator` for navigation and overlays. The host calls `layout`, handles input, advances animations, and renders the resulting `Frame`. See the [API guide](docs/api.md) for that loop and for control, navigation, theme, localization, image, and backend details.

## Workspace

| Package | Responsibility |
| --- | --- |
| `nivora-platform` | Geometry, input events, display commands, viewport scaling, text and renderer traits. |
| `nivora-ui` | Widgets, Taffy layout, focus, state, navigation, themes, dialogs, and localization. |
| `nivora-text` | CPU text shaping and measurement, including the bundled prompt glyph subset. |
| `nivora-render-wgpu` | wgpu display-list renderer and maintained desktop/snapshot examples. |
| `nivora-render-gles2` | OpenGL ES 2 display-list renderer with glyph atlases and image textures. |

## Current boundaries

The current controls support menu, settings, content browsing, and task-flow applications. Applications provide their own window, device input, image decoding, and body font when needed. Images require an explicit layout size. Virtual lists require equal-height leaf rows. Editable text with IME/selection/clipboard, variable-height lists, tables/trees, and a platform accessibility bridge are not implemented.

The GLES2 path uses ES2 API calls and GLSL ES 1.00 shaders. Pixel readback tests passed in a strict OpenGL ES 2.0 context using the Android SDK emulator's ANGLE DLLs, including clipping, alpha blending, text, glyph-atlas recycling, and image replacement. Set `NIVORA_REQUIRE_ES2=1` to reject a newer context when reproducing the EGL checks. Vita hardware remains unvalidated. Performance has not been compared against other UI toolkits on target hardware.

## License and assets

Nivora source code and documentation are licensed under [MPL-2.0](LICENSE). The bundled PromptFont subset is licensed separately under the [SIL Open Font License 1.1](assets/fonts/OFL-PromptFont.txt); PromptFont is by Shinmera (Yukari Hafner). The screenshots above are generated from Nivora's own example.
