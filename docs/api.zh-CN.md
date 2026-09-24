# Nivora API 文档

[English](api.md) · [中文 README](../README.zh-CN.md)

本文说明各 crate 的公开接口与宿主应用的调用流程。逐项的 Rust 文档可通过以下命令生成：

~~~sh
cargo doc --workspace --no-deps
~~~

## 包的分工

| crate | 用途 |
| --- | --- |
| `nivora-ui` | 构建控件、更新状态、管理页面、主题、按键提示和本地化。 |
| `nivora-platform` | 几何与输入类型、显示列表、视口映射和后端 trait。 |
| `nivora-text` | 与图形 API 无关的 CPU 文本排版与测量。 |
| `nivora-render-wgpu` | 可直接使用的 wgpu 渲染器和图片上传实现。 |
| `nivora-render-gles2` | 使用宿主持有的 OpenGL ES 2 上下文和帧缓冲进行渲染。 |

窗口、GPU 设备、事件循环、实体手柄和外部资源由宿主应用管理。

## 1. 构建页面

`Ui<Action>` 是持久控件树。`Action` 通常是应用定义的枚举；使用主题、输入和导航接口时需要实现 `Clone`。用 `WidgetSpec` 创建控件，插入后保存需要更新的 `WidgetId`。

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
    ui.insert(column, theme.label("设置", 28.0))?;
    let notifications = ui.insert(
        column,
        theme.toggle("通知", true, Action::NotificationsChanged),
    )?;
    let volume = ui.insert(
        column,
        theme.slider("音量", 0.5, 0.05, Action::VolumeChanged),
    )?;
    ui.insert(column, theme.primary_button("保存", Action::Save))?;
    Ok((ui, notifications, volume))
}
~~~

`Ui::insert(parent, spec)` 返回控件 ID。更底层的 `Ui::add` 分别接收 `WidgetKind`、Taffy `Style` 和 `Appearance`。滚动容器只能有一个直接子节点，可以在该节点下放任意数量的控件。

`WidgetSpec::layout(style)` 会替换整份布局样式；`update_layout(|style| ...)` 只修改指定字段，保留构造器的默认值。`appearance` 和 `update_appearance` 对外观使用相同规则。

| 类型 | `WidgetSpec` 构造器 | 常用主题接口 |
| --- | --- | --- |
| 容器 | `row`、`column`、`scroll` | `panel` |
| 文本与操作 | `label`、`button`、`prompt_hint` | `label`、`styled_button`、`controller_hint` |
| 选择 | `choice`、`selector_cell` | `choice`、`selector_cell` |
| 数值 | `toggle`、`checkbox`、`slider` | 同名接口 |
| 进度 | `progress`、`spinner` | 同名接口 |
| 图片 | `image`、`image_with_options` | 直接使用 `WidgetSpec` |

`ButtonStyle` 提供 `Primary`、`Secondary`、`Text` 三种按钮角色；`Theme::button` 默认使用次要按钮样式。`Theme::choice` 是圆形单选项；`Dropdown` 将选项组合成菜单。

按钮可以包含布局容器、图片和标签，组合成可点击卡片。将这些非交互子控件插入按钮 ID 下，点击子内容会激活外层按钮。

## 2. 更新状态

控件的当前值保存在 `Ui` 中。处理动作后可以读取，也可以在应用状态变化时写入：

~~~rust
let enabled = ui.checked(notifications);
ui.set_checked(notifications, false)?;

let value = ui.slider_value(volume);
ui.set_slider_value(volume, 0.75)?;
~~~

| 控件值 | 读取 | 写入 |
| --- | --- | --- |
| 开关 / 复选框 | `checked` | `set_checked` |
| 单选项 | `selected` | `set_selected` |
| 选择行右侧文字 | `selector_detail` | `set_selector_detail` |
| 滑块 | `slider_value` | `set_slider_value` |
| 进度条 | `progress_value` | `set_progress_value` |

滑块和进度条使用 `0.0..=1.0`。`focus`、`set_visible`、`set_enabled`、`set_text`、`set_style` 分别处理焦点、可见性、启用状态、文字和布局。修改文字或布局会自动使缓存布局失效。宿主更换字体或测量规则后，应调用 `invalidate_layout`。

通过 `Ui::appearance` 读取样式、`set_appearance` 修改样式。仅改变颜色时保留文字测量，改变文字几何属性时才使其失效。每个控件缓存有限数量的宽度测量结果，更新单条文本不会重新测量其他未变化的文本。

可见滚动条支持拖动滑块和点击轨道。`scroll_offset` 读取位置，`set_scroll_offset` 设置绝对位置并按已布局的内容范围截断。宿主失去指针捕获或窗口焦点时调用 `cancel_pointer`。

### 大型列表

`VirtualList` 只挂载滚动视口附近的条目。条目由普通的叶子 `WidgetSpec` 构成，可以使用主题方法和类型化动作。当前要求所有行的逻辑高度相同：

~~~rust,ignore
let mut list = VirtualList::new(&mut ui, column, 50_000, 72.0)?;
list.update(&mut ui, viewport, &renderer, |index| {
    theme.selector_cell(
        format!("记录 {}", index + 1),
        "打开",
        Action::OpenRecord(index),
    )
})?;
~~~

滚动或缩放后调用 `update`；可见窗口没有变化时，它不会重新构建条目。`scroll_to_index` 可在代码中滚动到指定条目。把 Up/Down 先交给 `move_focus`，再按需交给普通的 `Ui::handle`，以便手柄焦点跨过当前挂载窗口。条目数据改变后调用 `invalidate`；条目数量改变时调用 `set_item_count`，随后再调用 `update`。`mounted_range` 和 `widget_for` 可查询当前索引与控件的对应关系。应用状态应使用条目索引或稳定数据 ID，因为槽位的 `WidgetId` 会被复用。

滚动时保留仍在挂载范围内的控件及其测量结果，只重新绑定新进入的条目。列表为滚动条预留右侧空间。虚拟条目仍要求叶子控件，组合按钮卡片应放在普通布局容器中。

## 3. 导航、弹窗和通知

`Navigator<Action>` 管理页面栈。`push_screen`、`push_screen_animated`、`replace`、`replace_animated`、`dismiss` 和 `pop` 负责页面切换。`PageOptions` 控制透明叠层和返回键行为，不限制页面布局。简单页面也可以直接使用 `Ui`，无需 `Navigator`。

~~~rust
use nivora_ui::{Dialog, Dropdown, Navigator, Theme};

let (root, _, _) = settings_page(Theme::light())?;
let mut navigator = Navigator::new(root);

navigator.push_dialog(
    Theme::light(),
    Dialog::new("保存设置？")
        .button("取消", Action::Cancel)
        .button("保存", Action::Save)
        .default_button(1),
)?;

// 对话框处理结束后，应用可以按需打开选择菜单。
navigator.pop();
let menu = Dropdown::new()
    .option("浅色", Action::SelectLight)
    .option("深色", Action::SelectDark)
    .selected(0);
navigator.push_dropdown(Theme::light(), menu)?;
~~~

弹窗最多三个按钮；没有按钮的弹窗必须允许取消。`Dialog::content` 可在消息与底部按钮之间插入普通控件。调用 `push_dropdown_at(theme, anchor_id, menu)` 前，需要先布局当前页，才能取得锚点位置。可取消的下拉菜单支持返回键和点按外部关闭。

不透明页面以 140 ms 的短距离位移入场，全程保持完全不透明，旧页面内容立即退出绘制列表。布局后调用 `set_screen_transition_region(rect)` 可将位移限制在内容区域，让导航与视口裁剪保持固定。返回时显示保留的页面，避免新旧文字与图片重叠；Demo 重复激活当前标签时保留现有页面。弹窗仍在底层页面上淡入淡出。两个后端均支持 `ImageOptions::opacity`，上传图片和缺失图片占位都参与透明度变化（0–255，默认 255）；构造图片选项时建议保留 `..Default::default()`。

输入只发送给栈顶页面。`Navigator::handle` 返回 `NavigationEvent::Action(action)`、`PagePopped` 或 `BackAtRoot`。`dismiss` 启动退出动画，`pop` 立即移除页面。`notify` 和 `notify_on` 显示定时、不可交互的通知；`NotificationSide` 决定左右位置。

`ScreenFrame` 是可选的顶部栏、内容区、状态区和底部按键提示组合。先保存 `let content = screen.content();`，再调用 `screen.ui_mut().insert(content, ...)` 添加内容；用 `add_hint` 添加提示，最后通过 `into_ui` 取出页面。普通 `Ui` 页面无需这些部件。

## 4. 宿主每帧的调用流程

宿主将实体输入映射到逻辑坐标，执行布局、输入分发、动画推进和绘制。以下片段假设宿主已经创建窗口与 wgpu 目标：

~~~rust,ignore
use nivora_platform::{DesignViewport, RenderBackend};
use nivora_render_wgpu::WgpuTarget;

let viewport = DesignViewport::switch_size(physical_size);
navigator.layout(viewport.logical_size(), &renderer)?;

if let Some(event) = navigator.handle(viewport.input(platform_event)) {
    // 把类型化动作写回应用状态。
}

let animation_active = navigator.advance(elapsed);
let frame = viewport.frame(navigator.frame());
RenderBackend::render(
    &mut renderer,
    WgpuTarget { device: &device, queue: &queue, view: &target_view },
    &frame,
)?;
// animation_active 为 true 时继续请求下一帧。
~~~

`DesignViewport::new(physical, logical_width)` 可以指定逻辑宽度；`switch_size` 使用 1280 逻辑单位的预设。指针坐标和绘制命令随视口缩放，方向键事件保持原样，逻辑高度按物理窗口比例确定。

未修改控件树、视口和测量规则时，`Ui::layout` 和 `Navigator::layout` 会复用已计算的布局。动画进行时，每帧调用 `advance(Duration)`；返回值可用于决定是否继续请求重绘。

`FocusNavigation::Explicit` 关闭方向键自动移焦，适合自行处理方向键的页面。触摸会隐藏手柄焦点装饰，方向键输入会重新显示。`Ui::focus` 和 `clear_focus` 可显式控制焦点。

## 5. 主题、按键图标和国际化

`Theme::light()` 与 `Theme::dark()` 提供内置主题。复制 `Palette` 并覆盖需要的颜色，再通过 `with_palette` 应用：

~~~rust
use nivora_platform::Color;
use nivora_ui::Theme;

let base = Theme::dark();
let mut colors = base.colors;
colors.accent = Color::rgb(120, 180, 245);
let theme = base.with_palette(colors);
~~~

宿主保存主题选择和业务状态；切换主题时用新 `Theme` 重建页面，再通过构建参数或 `Ui` setter 恢复控件值。

两种主题默认开启渐变焦点动效。使用 `Theme::light().with_animated_focus(false)` 可选择静态焦点描边；改变选项后需重建已有主题控件。桌面设置页提供此开关，切换深浅主题时保留选择。该开关只控制焦点渐变，不影响页面过渡、加载指示和其他控件反馈。

`ControllerLayout` 支持 `Switch`、`Xbox`、`PlayStation`；`navigation_key` 将实体面键转换为逻辑 `Key::Accept` / `Key::Back`。`Hint::controller`、`Hint::localized` 生成底部提示，`HintSide` 控制左右位置，`on_activate` 使提示可通过触摸激活。

`Localizer::new(locale)` 读取编译期打包的语言资源，并回退到英文。桌面示例使用自己的 `rust-i18n` 资源；`NIVORA_LANG` 只是示例的配置方式。应用决定语言，不需要在每帧解析 XML 或翻译文件。

## 6. 图片、文字与自定义后端

宿主负责解码文件。`RgbaImage::new(width, height, bytes)` 验证连续的 RGBA8 字节，图片上传时绑定字符串资源名，再由 `WidgetSpec::image` 或 `image_with_options` 引用：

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

`ImageOptions` 控制适配、填充、拉伸、居中，对齐位置，以及线性或最近邻采样。图片控件目前需要显式设置布局尺寸；未注册的资源会显示占位图形。

`nivora-platform::Frame` 是有序的 `DrawCommand` 列表，包含裁剪、填充、描边、焦点边框、阴影、文字和图片。自定义后端实现 `TextMeasurer` 与 `RenderBackend<Target>`；如需图片，还要实现 `ImageBackend<Context>`。文字测量应与实际绘制使用相同字体和排版规则。`nivora-text::TextLayout` 提供与图形 API 无关的 CPU 排版，两个现有后端都复用这套排版和显示列表。

使用 GLES2 时，宿主先创建 `glow::Context`，设为当前上下文，绑定目标帧缓冲，并负责交换缓冲。创建渲染器和每次调用所需的目标：

~~~rust,ignore
use nivora_platform::{ImageBackend, RenderBackend, RgbaImage};
use nivora_render_gles2::{Gles2Renderer, Gles2Target};

let mut renderer = unsafe { Gles2Renderer::with_body_font(&gl, font_bytes, "My UI Font")? };
let image = RgbaImage::new(width, height, &rgba_pixels)?;
ImageBackend::upload_image(&mut renderer, unsafe { Gles2Target::new(&gl) }, "cover", image)?;

navigator.layout(viewport.logical_size(), &renderer)?;
let frame = viewport.frame(navigator.frame());
RenderBackend::render(&mut renderer, unsafe { Gles2Target::new(&gl) }, &frame)?;

// 宿主销毁 GL 上下文之前：
unsafe { renderer.destroy(&gl) };
~~~

后端将当前帧缓冲清为黑色，并修改视口、混合、裁剪、纹理、缓冲和顶点属性状态，不会恢复旧状态。帧缓冲尺寸至少应为 `frame.size`。图片上传使用 RGBA8；文字光栅化到可复用的字形图集。通过 `Gles2Options` 可按设备显存设置图集页尺寸和缓存页数，默认页尺寸为 1024×1024 RGBA8，缓存目标为四页；单帧需要更多字形时可临时超过这一数量。着色器使用 GLSL ES 1.00，无需 ES3 功能。销毁渲染器时，创建它的上下文仍须保持当前状态。

## 错误与示例

控件构建和布局使用 `UiError` 报告无效 ID、错误的父容器、滚动内容限制、弹窗配置错误和 Taffy 布局错误。`RgbaImage::new` 返回 `ImageDataError`；wgpu 图片上传返回 `ImageUploadError`，GLES2 后端以 `Gles2Error` 报告 GL 资源、着色器、尺寸或上传错误。宿主应在页面构建和资源加载边界处理这些错误。

完整宿主示例见 [desktop.rs](../crates/nivora-render-wgpu/examples/desktop.rs)，离屏渲染见 [snapshot.rs](../crates/nivora-render-wgpu/examples/snapshot.rs)，模块分层与性能边界见[架构说明](architecture.md)。
