# Nivora

[简体中文](README.zh-CN.md) · [API guide](docs/api.md)

Nivora is a Rust UI library for gamepad, touch, and mouse input. It builds a widget tree and renders its display list through wgpu or OpenGL ES 2.

![Content library in the desktop example](docs/images/showcase-controls.png)

![Anchored choice menu](docs/images/showcase-dropdown.png)
![Custom content dialog](docs/images/showcase-dialog.png)

![Virtualized list](docs/images/showcase-virtual-list.png)

## What is included

- Typed actions with `Ui<Action>` and stable `WidgetId` values for updating controls.
- Fixed-height, variable-height, and sectioned virtual lists that recycle ordinary item widgets as they scroll.
- Rows, columns, grids, horizontal and vertical scroll containers, labels, buttons, choices, switches, checkboxes, sliders, progress bars, spinners, and images.
- Rust page declarations using `WidgetSpec<Action>`; optional single-line text editing and an IME protocol.
- Controller focus, keyboard navigation, pointer activation, touch scrolling, and visible focus feedback.
- A page stack with transitions, anchored dropdowns, dialogs with up to three actions, and notifications on either side.
- Light and dark palettes that applications can customize; controller prompts for Switch, Xbox, and PlayStation layouts.
- Optional built-in and application localization catalogs, and CPU text layout shared across graphics backends.
- wgpu and OpenGL ES 2 renderers for shapes, text, clipping, and uploaded RGBA images.

The GLES2 renderer uses the host's current GL context and bound framebuffer.

![OpenGL ES 2 offscreen example](docs/images/showcase-gles2.png)

## Run the examples

With a Rust toolchain that supports edition 2024:

~~~sh
cargo run -p nivora-render-wgpu --example desktop
~~~

Arrow keys move focus; Enter or Space activates a control; Escape or Backspace goes back. Focusing a sidebar tab switches pages. The Library's Browse all and View content buttons open the list and details. Mouse dragging and wheel scrolling are supported.

The offscreen example writes a BMP without opening a window:

~~~sh
cargo run -p nivora-render-wgpu --example snapshot -- dropdown target/dropdown.bmp 1280 720
~~~

Scenes include `home`, `settings`, `dropdown`, `dialog-custom`, `virtual-list`, and `start`; see [snapshot.rs](crates/nivora-render-wgpu/examples/snapshot.rs). Output path and dimensions are optional.

The EGL example exercises the GLES2 renderer offscreen:

~~~sh
cargo run -p nivora-render-gles2 --example egl_snapshot -- target/gles2-snapshot.bmp
~~~

Set `NIVORA_EGL_LIBRARY` if EGL is outside the system search path. On Windows, its companion `libGLESv2.dll` must also be discoverable. Width and height after the output path are optional. EGL-dependent tests are ignored by default; with EGL available, run `cargo test -p nivora-render-gles2 --example egl_snapshot -- --ignored` for pixel readback, cache, and resource cleanup checks. Set `NIVORA_REQUIRE_ES2=1` to require an ES 2 context.

| Environment variable | Use |
| --- | --- |
| `NIVORA_LANG=zh-Hans` | Start the example in Chinese. |
| `NIVORA_CONTROLLER_LAYOUT=xbox` or `ps` | Change controller prompt glyphs. |
| `NIVORA_THEME=dark` | Render a dark offscreen snapshot. |
| `NIVORA_FONT=<path>` and `NIVORA_FONT_FAMILY=<family>` | Use a host-provided body font for both measurement and drawing. |

The desktop example has Library, Tasks, Components, and Settings pages. Settings changes theme, language, and gradient focus animation. Scrollbars support dragging and track clicks. The host maps device buttons to `InputEvent` values.

## Start building a page

Define an application action type and build the page:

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

The returned `WidgetId` identifies the switch for `Ui::checked` and `Ui::set_checked`. See the [API guide](docs/api.md) for navigation, rendering, and backend setup.

## Optional capabilities

Declarative pages are part of the regular Rust API. The `i18n`, `text-input`, and `ime` features are disabled by default. The desktop IME adapter has a separate `nivora-platform/winit-ime` feature. See the [API guide](docs/api.md) for usage.

## Workspace

| Package | Responsibility |
| --- | --- |
| `nivora-platform` | Geometry, input events, display commands, viewport scaling, text and renderer traits. |
| `nivora-ui` | Widgets, Taffy layout, focus, state, navigation, themes, dialogs, and localization. |
| `nivora-text` | CPU text shaping and measurement, including the bundled prompt glyph subset. |
| `nivora-render-wgpu` | wgpu display-list renderer and maintained desktop/snapshot examples. |
| `nivora-render-gles2` | OpenGL ES 2 display-list renderer with glyph atlases and image textures. |

## Limits

The host supplies the window, device input, image decoding, and body font. Images require an explicit layout size; virtual lists use application-supplied heights and leaf rows. Automatic row measurement, subtree recycling, virtual grids, multiline editing, tables, trees, and a platform accessibility bridge are not implemented. IME includes a portable protocol and optional winit adapter; Vita input methods still require platform integration and hardware validation.

GLES2 readback tests pass in a strict OpenGL ES 2.0 context with Android SDK ANGLE. `NIVORA_REQUIRE_ES2=1` rejects newer contexts. Vita hardware has not been tested.

## License and assets

Source code and documentation: [MPL-2.0](LICENSE). PromptFont subset: [SIL Open Font License 1.1](assets/fonts/OFL-PromptFont.txt); author: Shinmera (Yukari Hafner).
