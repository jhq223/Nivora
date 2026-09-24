# Nivora

[简体中文](README.zh-CN.md) · [API guide](docs/api.md) · [Architecture](docs/architecture.md)

Nivora is a Rust UI toolkit for applications controlled by a gamepad, touch, or a mouse. It keeps a widget tree for layout and state, then produces a display list that a graphics backend can render. The UI layer does not own a window or graphics context.

![Controls in the desktop example](docs/images/showcase-controls.png)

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
- A wgpu renderer for shapes, text, clipping, and uploaded RGBA images.

The current renderer uses wgpu. An OpenGL ES 2 renderer can implement the backend contracts in `nivora-platform`, but it is not included yet.

## Run the examples

Use a Rust toolchain that supports edition 2024. From the repository root:

~~~sh
cargo run -p nivora-render-wgpu --example desktop
~~~

Arrow keys move controller focus, Enter or Space activates a control, and Escape or Backspace goes back. The mouse can click and drag controls; its wheel scrolls long content. The sidebar changes pages when navigated with the arrow keys.

The offscreen example writes a BMP without opening a window:

~~~sh
cargo run -p nivora-render-wgpu --example snapshot -- dropdown target/dropdown.bmp 1280 720
~~~

The snapshot example accepts `home`, `settings`, `dropdown`, `dialog-custom`, `virtual-list`, `start`, and other scenes defined in [snapshot.rs](crates/nivora-render-wgpu/examples/snapshot.rs). Its output path and width/height arguments are optional.

| Environment variable | Use |
| --- | --- |
| `NIVORA_LANG=zh-Hans` | Start the example in Chinese. |
| `NIVORA_CONTROLLER_LAYOUT=xbox` or `ps` | Change controller prompt glyphs. |
| `NIVORA_THEME=dark` | Render a dark offscreen snapshot. |
| `NIVORA_FONT=<path>` and `NIVORA_FONT_FAMILY=<family>` | Use a host-provided body font for both measurement and drawing. |

The desktop example can switch theme and language from its Settings page. The application remains responsible for detecting controllers and translating device buttons into `InputEvent` values.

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

## Current boundaries

Nivora has one production renderer: wgpu. Applications provide their own window, device input, image decoding, and body font when needed. Images must currently be given a layout size. Virtual lists currently require equal row heights; a text-editing keyboard and an OpenGL ES 2 backend are not part of this release. Performance has not been compared against other UI toolkits on target hardware.

## License and assets

Nivora source code and documentation are licensed under [MPL-2.0](LICENSE). The bundled PromptFont subset is licensed separately under the [SIL Open Font License 1.1](assets/fonts/OFL-PromptFont.txt); PromptFont is by Shinmera (Yukari Hafner). The screenshots above are generated from Nivora's own example.
