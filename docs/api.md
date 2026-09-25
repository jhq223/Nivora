# Nivora API guide

[简体中文](api.zh-CN.md) · [README](../README.md)

Generate Rust API documentation with:

~~~sh
cargo doc --workspace --no-deps
~~~

## Crates

| Crate | Use it for |
| --- | --- |
| `nivora-ui` | Building widgets, updating state, page navigation, themes, prompts, and localization. |
| `nivora-platform` | Input and geometry types, display lists, viewport conversion, and backend traits. |
| `nivora-text` | CPU text measurement and shaping for a renderer. |
| `nivora-render-wgpu` | A ready-made wgpu renderer and image upload implementation. |
| `nivora-render-gles2` | A renderer for a host-owned OpenGL ES 2 context and framebuffer. |

The host owns the window, graphics device, event loop, input devices, and external assets.

## 1. Build a typed page

`Ui<Action>` stores the widget tree. Define `Action` in the application; input dispatch and `focused_action` require `Clone`, while building pages, laying them out, and accessing widget state do not. `WidgetSpec` sets layout and appearance before insertion.

~~~rust
use nivora_ui::{Theme, Ui, UiError, WidgetId, WidgetSpec};

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Save,
    Cancel,
    SelectLight,
    SelectDark,
    NotificationsChanged,
    VolumeChanged,
    OpenRecord(usize),
}

fn settings_page(theme: Theme) -> Result<(Ui<Action>, WidgetId, WidgetId), UiError> {
    let mut ui = theme.page::<Action>()?;
    let column = ui.insert(ui.root(), WidgetSpec::column())?;
    ui.insert(column, theme.label("Settings", 28.0))?;
    let notifications = ui.insert(
        column,
        theme.toggle("Notifications", true, Action::NotificationsChanged),
    )?;
    let volume = ui.insert(
        column,
        theme.slider("Volume", 0.5, 0.05, Action::VolumeChanged),
    )?;
    ui.insert(column, theme.primary_button("Save", Action::Save))?;
    Ok((ui, notifications, volume))
}
~~~

`Ui::insert(parent, spec)` returns an opaque `WidgetId` belonging to that `Ui`. Save IDs for controls whose state changes, and replace them when rebuilding the page. Passing an ID from another page to a mutator returns `UiError::UnknownWidget`; read accessors return `None` or `false`. `Ui::add` takes `WidgetKind`, Taffy `Style`, and `Appearance` separately. A scroll container accepts one direct child.

`WidgetSpec::layout(style)` replaces the whole layout style. `update_layout(|style| ...)` changes selected fields while preserving the constructor's defaults. `appearance` and `update_appearance` work the same way for colors, text, borders, and focus styling.

### Widget constructors

| Widget | Constructor | Typical theme helper |
| --- | --- | --- |
| Layout | `row`, `column`, `scroll` | `panel` |
| Text and actions | `label`, `button`, `prompt_hint` | `label`, `styled_button`, `controller_hint` |
| Selection | `choice`, `selector_cell` | `choice`, `selector_cell` |
| Values | `toggle`, `checkbox`, `slider` | Same names on `Theme` |
| Progress | `progress`, `spinner` | Same names on `Theme` |
| Image | `image`, `image_with_options` | Use `WidgetSpec` directly |

Buttons have `Primary`, `Secondary`, and `Text` roles through `ButtonStyle`. `Theme::button` uses the secondary role. `Theme::choice` represents a circular, single-selection option; `Dropdown` assembles such options into a menu.

Buttons can contain layout containers, images, and labels to form a clickable card. Insert these passive children under the button's ID; clicks on their content activate the enclosing button.

## 2. Read and update state

`Ui` stores the current value of each stateful widget. Read it after handling an action, or set it when application state changes:

~~~rust
let enabled = ui.checked(notifications);
ui.set_checked(notifications, false)?;

let value = ui.slider_value(volume);
ui.set_slider_value(volume, 0.75)?;
~~~

| Value | Read | Set |
| --- | --- | --- |
| Toggle / checkbox | `checked` | `set_checked` |
| Single choice | `selected` | `set_selected` |
| Selector detail text | `selector_detail` | `set_selector_detail` |
| Slider | `slider_value` | `set_slider_value` |
| Progress bar | `progress_value` | `set_progress_value` |

Slider and progress values use the inclusive range `0.0..=1.0`; their setters clamp finite values and reject NaN or infinity with `UiError::InvalidWidgetValue`. A setter used on the wrong kind of widget returns `UiError::WrongWidgetKind`. Insertion and leaf replacement also validate values supplied directly through `WidgetKind`, including slider steps and scroll offsets. Focus, visibility, enabled state, text, and layout can be updated with `focus`, `set_visible`, `set_enabled`, `set_text`, and `set_style`. Text and layout changes invalidate cached layout automatically. Call `invalidate_layout` when the host replaces its font or text measurement rules.

Use `Ui::appearance` and `set_appearance` to read or change styling. Color changes preserve text measurements; font and size changes invalidate them.

Visible scrollbars support thumb dragging and track clicks. `scroll_offset` reads a container's position; `set_scroll_offset` clamps an absolute position to its laid-out content. Call `cancel_pointer` when the host loses pointer capture or window focus.

### Large lists

`VirtualList` mounts only the rows near a scroll viewport. It accepts ordinary leaf `WidgetSpec` values, so each row can use a theme helper and a typed action. All rows must have the same logical height:

~~~rust,ignore
let mut list = VirtualList::new(&mut ui, column, 50_000, 72.0)?;
list.update(&mut ui, viewport, &renderer, |index| {
    theme.selector_cell(
        format!("Record {}", index + 1),
        "Open",
        Action::OpenRecord(index),
    )
})?;
~~~

Call `update` after scrolling or resizing; it skips item construction while the mounted window is unchanged. `scroll_to_index` reveals an item programmatically. Route Up/Down through `move_focus` before the page's normal `Ui::handle` call so controller focus can cross a window boundary. Call `invalidate` after changing item data, or `set_item_count` when its length changes, then call `update`. `mounted_range` and `widget_for` expose the current item-to-widget mapping. Keep application state keyed by item index or a stable data ID, since a slot's `WidgetId` is reused for different items.

`VirtualList` rebinds only entering rows and reserves a scrollbar gutter. Rows must be leaf widgets; use ordinary layouts for composite button cards. New row descriptions are validated before changing the mounted mapping. If a description is rejected, the existing item-to-widget mapping and actions remain intact, so it is safe to correct the description and retry.

## 3. Navigate and show overlays

`Navigator<Action>` owns a page stack. Create it from a `Ui`. Use `push_screen`, `push_screen_animated`, `replace`, `replace_animated`, `dismiss`, or `pop` to change pages. `PageOptions` sets translucency and Back behavior.

~~~rust
use nivora_ui::{Dialog, Dropdown, Navigator};

let (root, _, _) = settings_page(Theme::light())?;
let mut navigator = Navigator::new(root);

navigator.push_dialog(
    Theme::light(),
    Dialog::new("Save these settings?")
        .button("Cancel", Action::Cancel)
        .button("Save", Action::Save)
        .default_button(1),
)?;

navigator.pop();
let menu = Dropdown::new()
    .option("Light", Action::SelectLight)
    .option("Dark", Action::SelectDark)
    .selected(0);
navigator.push_dropdown(Theme::light(), menu)?;
~~~

A dialog supports zero to three footer buttons. A zero-button dialog must remain cancelable. `Dialog::content` accepts a closure that inserts normal widgets between the message and action row. Content controls emit actions while keeping the dialog open; footer buttons start dismissal. `push_dropdown_at(theme, anchor_id, menu)` positions a menu beside an already laid-out widget; call `Navigator::layout` before using that anchor. A cancelable dropdown closes on Back or an outside tap.

Animated opaque screens move into place over 140 ms. Call `set_screen_transition_region(rect)` after layout to limit movement to a content area. Modals fade in and out.

Only the top page receives input. `Navigator::handle` returns `NavigationEvent::Action(action)`, `PagePopped`, or `BackAtRoot`. `dismiss` starts an exit animation; `pop` removes a page immediately. `notify` and `notify_on` queue timed, noninteractive messages; `NotificationSide` selects the left or right stack. A new message is measured and becomes visible at the next `layout`. Its timer starts then, so queuing a message between layout and rendering is safe.

`ScreenFrame` is an optional composition with a header, content slot, status slot, and footer hints. Add widgets under `screen.content()` using `screen.ui_mut()`, call `screen.add_hint(...)` as needed, and finish with `into_ui()`. Plain `Ui` pages can omit all of this.

## 4. Drive layout, input, animation, and rendering

A host maps physical input into logical coordinates, runs layout, handles events, advances animations, and renders a `Frame`. The following shows the order inside a host that already owns a window and wgpu target:

~~~rust,ignore
use nivora_platform::{DesignViewport, RenderBackend};
use nivora_render_wgpu::WgpuTarget;

let viewport = DesignViewport::switch_size(physical_size);
navigator.layout(viewport.logical_size(), &renderer)?;

if let Some(event) = navigator.handle(viewport.input(platform_event)) {
    // Apply the typed action to application state.
}

let animation_active = navigator.advance(elapsed);
let frame = viewport.frame(navigator.frame());
RenderBackend::render(
    &mut renderer,
    WgpuTarget { device: &device, queue: &queue, view: &target_view },
    &frame,
)?;
// Request another redraw while animation_active is true.
~~~

`DesignViewport::new(physical, logical_width)` lets a host choose its design width. `switch_size` is a convenience preset with a 1280-unit width. The viewport scales pointer coordinates and drawing commands; directional keys are unchanged. Logical height follows the physical aspect ratio.

`Ui::layout` and `Navigator::layout` reuse unchanged layouts. While animations are active, call `advance(Duration)` each frame; a `true` result requests another redraw.

`FocusNavigation::Explicit` disables automatic directional focus movement for pages that handle arrows themselves. Pointer input hides the controller focus decoration; directional input restores it. `Ui::focus` and `clear_focus` provide explicit control.

## 5. Theme, prompts, and localization

`Theme::light()` and `Theme::dark()` provide the built-in palettes. Copy and change a `Palette`, then apply it with `with_palette`:

~~~rust
use nivora_platform::Color;
use nivora_ui::Theme;

let base = Theme::dark();
let mut colors = base.colors;
colors.accent = Color::rgb(120, 180, 245);
let theme = base.with_palette(colors);
~~~

The host stores the selected theme and application state. Rebuild a page with the new `Theme` when switching themes; restore values through the `Ui` setters or the page builder's inputs.

Both themes enable the animated gradient focus ring by default. `with_animated_focus(false)` selects a static ring. Rebuild existing controls after changing this setting.

`ControllerLayout` supports `Switch`, `Xbox`, and `PlayStation`. Its `navigation_key` maps physical face buttons to logical `Key::Accept` / `Key::Back`. `Hint::controller` and `Hint::localized` create footer prompts. `HintSide` controls left/right placement; `on_activate` makes a hint touchable.

`Localizer::new(locale)` reads compiled locale tables with an English fallback. The desktop example uses `rust-i18n` and reads `NIVORA_LANG` at startup.

## 6. Images, text, and renderer contracts

`RgbaImage::new(width, height, bytes)` validates tightly packed RGBA8 data. Decode files in the host, upload them under a string asset name, then use that name in `WidgetSpec::image` or `image_with_options`:

~~~rust,ignore
use nivora_platform::{ImageBackend, RgbaImage};
use nivora_render_wgpu::WgpuUpload;

let pixels = decode_to_rgba8(file_bytes);
let image = RgbaImage::new(width, height, &pixels)?;
ImageBackend::upload_image(
    &mut renderer,
    WgpuUpload { device: &device, queue: &queue },
    "cover",
    image,
)?;
~~~

`ImageOptions` controls scaling, alignment, sampling, and opacity (`0..=255`, default `255`). Use `..Default::default()` when setting individual fields. Image widgets require an explicit layout size. An unregistered asset renders as a placeholder.

`nivora-platform` defines an ordered `Frame` of `DrawCommand` values: clipping, fills, strokes, focus rings, shadows, text, and images. A custom backend implements `TextMeasurer` and `RenderBackend<Target>`; image support uses `ImageBackend<Context>`. `TextMeasurer::measure_text(text, style, max_width)` receives a `TextStyle` with the font size, `FontRole`, and alignment. Measurement and drawing must use matching fonts and shaping rules. `nivora-text::TextLayout::buffer` uses the same `TextStyle` for CPU shaping without a wgpu dependency. Both included renderers use this layout and consume the same display list.

For GLES2, create a `glow::Context` from the host's current context. The host also binds the destination framebuffer and swaps buffers. Create a current-context scope that the renderer borrows:

~~~rust,ignore
use nivora_platform::RgbaImage;
use nivora_render_gles2::{Gles2Renderer, Gles2Target};

// SAFETY: keep this context current on this thread until the scope ends.
let target = unsafe { Gles2Target::new(&gl) };
let mut renderer = Gles2Renderer::with_body_font(&target, font_bytes, "My UI Font")?;
let image = RgbaImage::new(width, height, &rgba_pixels)?;
renderer.upload_image("cover", image)?;

navigator.layout(viewport.logical_size(), &renderer)?;
let frame = viewport.frame(navigator.frame());
renderer.render(&frame)?;

// Leaving the scope releases GL resources, including on `?` or panic unwind.
// Use drop(renderer) if resources should be released earlier.
~~~

The renderer clears the currently bound framebuffer to black and changes viewport, blend, scissor, texture, buffer, and vertex attribute state without restoring it. Use a framebuffer at least as large as `frame.size`. Image uploads use RGBA8 pixels; glyphs are rasterized into reusable atlas pages. `Gles2Options` can set page size and retained page count for a device's VRAM budget; the defaults are 1024×1024 RGBA8 pages with a four-page cache target. A frame needing more pages may temporarily exceed that target; subsequent frames release surplus pages they no longer use. `glyph_atlas_pages()` reports the current allocation. The GLES2 shaders use GLSL ES 1.00 and do not require ES3 features.

The renderer cannot outlive its borrowed `Gles2Target` or move across threads. Unbind or destroy the host context only after both objects leave scope. When using the generic backend traits, the GLES2 target argument is `()`: `RenderBackend::render(&mut renderer, (), &frame)` and `ImageBackend::upload_image(&mut renderer, (), "cover", image)`.

## Errors and examples

Construction and layout return `UiError`; layout errors preserve their cause through `Error::source`. `RgbaImage::new` returns `ImageDataError`; wgpu uploads return `ImageUploadError`. wgpu rendering returns `WgpuError`, distinguishing text preparation and drawing failures while preserving their error chain. GLES2 resource, shader, and upload failures return `Gles2Error`.

For working host code, read [desktop.rs](../crates/nivora-render-wgpu/examples/desktop.rs) and [snapshot.rs](../crates/nivora-render-wgpu/examples/snapshot.rs).
