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

Declarative pages are part of the regular Rust API. All optional features (`i18n`, `text-input`, and `ime`) are disabled by default.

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
| Layout | `row`, `column`, `grid`, `grid_auto`, `scroll`, `horizontal_scroll` | `panel` |
| Text input (optional) | `text_input` | `text_input` |
| Text and actions | `label`, `button`, `prompt_hint` | `label`, `styled_button`, `controller_hint` |
| Selection | `choice`, `selector_cell` | `choice`, `selector_cell` |
| Values | `toggle`, `checkbox`, `slider` | Same names on `Theme` |
| Progress | `progress`, `spinner` | Same names on `Theme` |
| Image | `image`, `image_with_options` | Use `WidgetSpec` directly |

Buttons have `Primary`, `Secondary`, and `Text` roles through `ButtonStyle`. `Theme::button` uses the secondary role. `Theme::choice` represents a circular, single-selection option; `Dropdown` assembles such options into a menu.

Buttons can contain layout containers, images, and labels to form a clickable card. Insert these passive children under the button's ID; clicks on their content activate the enclosing button.

### Declarative pages

`declarative::Node` composes existing `WidgetSpec<Action>` values, sharing their layout, appearance, and action types. `Page::build` consumes the declaration and returns a `Ui` and a name-to-`WidgetId` map. Construction does not require `Action: Clone`.

~~~rust
use nivora_ui::declarative::{Node, Page};

let theme = Theme::light();
let built = Page::new(
    theme,
    Node::new("content", WidgetSpec::column()).children([
        Node::new("title", theme.label("Settings", 28.0)),
        Node::new("save", theme.primary_button("Save", Action::Save)),
    ]),
).build()?;
let save = built.widgets["save"];
~~~

Names must be nonempty and unique within a page. `validate` checks names and child relationships; building uses `Ui::insert` validation. Lay out `built.ui` using the current viewport. Rebuilding creates new widget IDs; the application restores focus, input values, and scroll position. Translate labels with `localizer.text` or `format` when constructing widgets.

### Grids and horizontal scrolling

`WidgetSpec::grid(columns)` uses a fixed column count; `grid_auto(min_cell_width)` fits columns to the available width. Use `grid_span(columns, rows)` on children, and the exported Taffy layout types for spacing, tracks, and alignment. Give the grid a definite available width. Ordinary grids do not virtualize items.

`horizontal_scroll()` accepts one content child, typically a row that does not shrink. `scroll_by`, `scroll_offset`, and `set_scroll_offset` operate on the container's own axis. Send `InputEvent::Scroll2D { position, delta_x, delta_y }` for two-axis input; the single-axis `Scroll` event operates along the hit container's axis. Dragging, scrollbars, clipping, and focus reveal are supported; boundary propagation between nested scrollers is not.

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

`VirtualList` mounts only the rows near a scroll viewport. It accepts ordinary leaf `WidgetSpec` values, so each row can use a theme helper and a typed action. The constructor below uses one logical height for all rows; use `new_variable` or `new_grouped` for application-supplied per-row heights:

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

`new_variable` accepts `Vec<f32>` row heights; `new_grouped` accepts `ListSection { header_height, row_heights }`. Update callbacks receive flattened indices; `index_path` maps them to `ListIndex::Header` or `Item`, allowing applications to prepare a mapping before updating. After width, font, or content changes, submit new heights with `set_row_heights` or `set_sections`, then call `update`. Headers recycle normally and are not sticky; `move_focus` skips noninteractive headers. Automatic row measurement and subtree recycling are not supported.

### Text input and IME

Enable `text-input` for `Theme::text_input(value, action)`. Send `TextInputEvent` to `Ui::handle_text`; value changes or submission return the action. Read or set values with `text_input_value` / `set_text_input_value`. Editing supports grapheme boundaries, cursor movement, keyboard selection, and deletion.

The `ime` feature includes `text-input` and adds `Preedit`, `Commit`, and candidate-window requests. Preedit does not modify the committed value. `Ui::ime_request` supplies a target identity and logical cursor area. The host owns the native input method. The optional `nivora-platform/winit-ime` feature supplies `WinitIme`: call `sync` after layout/focus changes with the scale to physical window pixels; dispatch text returned by `event` to the UI. If `consumed` is true, do not also send navigation. Do not duplicate keyboard text and IME commits.

~~~sh
cargo run -p nivora-render-wgpu --features ime-example --example text_input
~~~

Editing currently supports one line of left-to-right text. Multiline editing, password masking, complete bidirectional cursor behavior, clipboard shortcuts, and drag selection are not implemented. Protocol tests and adapter compilation do not establish compatibility with every native IME or Vita; device integration needs its own validation.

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

`ScreenFrame::title_trailing()` adds small content beside the title; `header_status()` supplies the right-hand header slot. Use `set_separator_inset(pixels)` to inset both horizontal rules. `Theme::list_item(label, icon, action)` provides a focusable row with an optional image asset and an inset separator; it can be used directly as a `VirtualList` item.

`Ui::set_animations_enabled(false)` settles focus and control effects. `Navigator::set_animations_enabled(false)` also skips page and modal transitions and applies to new pages. Loading spinners continue to animate.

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

`Localizer::with_static_messages(locale, tables)` borrows application catalogs as `&'static [StaticLocale]`. Each catalog's `messages` slice must be sorted by key; lookup uses binary search. Compile translation sources into these tables at build time to avoid device-side parsing and per-entry allocation. Dynamic `insert` entries override static entries, followed by library messages and locale fallback.

Enable `i18n` to use `Localizer` and `Hint::localized`. `Localizer::new(locale)` reads compiled locale tables, supports application entries, per-instance language and fallback settings, and named parameters without changing the global locale. The desktop example explicitly enables this feature, uses `rust-i18n` for its own catalogs, and reads `NIVORA_LANG` at startup.

`insert(locale, key, value)` adds application entries; `format(key, &[("name", "value")])` substitutes `{name}` without reinterpreting inserted values. `set_locale` / `set_fallback` affect only that instance. Lookup tries the current language and its parents, the fallback and its parents, then English; for each language, application entries take precedence over built-in entries. Missing entries return the key. Refresh labels after changing language. Plural rules and regional formatting are not included.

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

`nivora-platform` defines an ordered `Frame` of `DrawCommand` values: clipping, fills, strokes, focus rings, shadows, text, and images. A custom backend implements `TextMeasurer` and `RenderBackend<Target>`; image support uses `ImageBackend<Context>`. `TextMeasurer::measure_text(text, style, max_width)` receives a `TextStyle` with the font size, `FontRole`, and alignment. Measurement and drawing must use matching fonts and shaping rules. `nivora-text::TextLayout::buffer` uses the same `TextStyle` for CPU shaping without a wgpu dependency. The default renderers use this layout and consume the same display list. The optional ab_glyph backend supplies its own matching measurement and rasterization.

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

### Explicit-font ab_glyph backend

For devices without a system font service or mmap, enable the optional backend:

~~~toml
nivora-render-gles2 = { version = "0.1", default-features = false, features = ["ab-glyph"] }
~~~

~~~rust,ignore
let target = unsafe { Gles2Target::new(&gl) };
let mut renderer = Gles2Renderer::with_ab_glyph_font(&target, font_bytes)?;
~~~

`with_ab_glyph_font_and_options` additionally accepts `Gles2Options`. Invalid body fonts return `Gles2Error::Font`. The backend uses supplied body-font bytes and bundled controller prompt glyphs; measurement and drawing share kerning, Unicode line breaks, grapheme-safe emergency wrapping, baseline metrics and alignment. It supports left-to-right outline text, including Latin and CJK. Complex-script shaping, bidirectional reordering, color emoji and automatic system-font fallback require the default `cosmic` backend.

The explicit ab_glyph constructor selects that backend even if both features are enabled. With only `ab-glyph`, `with_body_font` also uses ab_glyph and ignores the family argument; `new` and `new_with_options` return a font error because an explicit body font is required. Disable default features throughout the renderer dependency path to avoid bringing in cosmic-text, fontdb and memmap2. `nivora-text` independently exports `AbGlyphText` under its `ab-glyph` feature. Existing wgpu rendering continues to use `TextLayout` and cosmic-text.

Host shortcuts can check `Navigator::is_modal_active()` and `accepts_input()` before dispatching actions outside `handle`. This also prevents virtual-list navigation from bypassing a modal's exit animation.

## Errors and examples

Construction and layout return `UiError`; layout errors preserve their cause through `Error::source`. `RgbaImage::new` returns `ImageDataError`; wgpu uploads return `ImageUploadError`. wgpu rendering returns `WgpuError`, distinguishing text preparation and drawing failures while preserving their error chain. GLES2 resource, shader, and upload failures return `Gles2Error`.

For working host code, read [desktop.rs](../crates/nivora-render-wgpu/examples/desktop.rs) and [snapshot.rs](../crates/nivora-render-wgpu/examples/snapshot.rs).
