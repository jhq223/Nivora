# Nivora API 文档

[English](api.md) · [中文 README](../README.zh-CN.md)

生成 Rust API 文档：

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

`nivora-ui` 默认不启用可选功能；`i18n`、`text-input`、`ime` 由应用按需开启。声明式页面属于常规 Rust API，不需要 feature。

## 1. 构建页面

`Ui<Action>` 保存控件树。应用定义 `Action`；输入分发和 `focused_action` 需要 `Clone`，构建页面、布局和读写控件状态不需要。`WidgetSpec` 在插入前设置布局与外观。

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

`Ui::insert(parent, spec)` 返回不透明的 `WidgetId`，只能用于创建它的 `Ui`。跨页面使用时，读取接口返回 `None`，修改接口返回 `UiError::UnknownWidget`。页面重建后应保存新 ID。`Ui::add` 分别接收 `WidgetKind`、Taffy `Style` 和 `Appearance`。滚动容器只能有一个直接子节点。

`WidgetSpec::layout(style)` 会替换整份布局样式；`update_layout(|style| ...)` 只修改指定字段，保留构造器的默认值。`appearance` 和 `update_appearance` 对外观使用相同规则。

| 类型 | `WidgetSpec` 构造器 | 常用主题接口 |
| --- | --- | --- |
| 容器 | `row`、`column`、`grid`、`grid_auto`、`scroll`、`horizontal_scroll` | `panel` |
| 文本输入（可选） | `text_input` | `text_input` |
| 文本与操作 | `label`、`button`、`prompt_hint` | `label`、`styled_button`、`controller_hint` |
| 选择 | `choice`、`selector_cell` | `choice`、`selector_cell` |
| 数值 | `toggle`、`checkbox`、`slider` | 同名接口 |
| 进度 | `progress`、`spinner` | 同名接口 |
| 图片 | `image`、`image_with_options` | 直接使用 `WidgetSpec` |

`ButtonStyle` 提供 `Primary`、`Secondary`、`Text` 三种按钮角色；`Theme::button` 默认使用次要按钮样式。`Theme::choice` 是圆形单选项；`Dropdown` 将选项组合成菜单。

按钮可以包含布局容器、图片和标签，组合成可点击卡片。将这些非交互子控件插入按钮 ID 下，点击子内容会激活外层按钮。

### 声明式页面

`declarative::Node` 直接组合已有 `WidgetSpec<Action>`，不引入另一套布局、样式或动作类型。`Page::build` 消费声明并返回 `Ui` 和节点名称到 `WidgetId` 的映射，构建不要求动作实现 `Clone`。

~~~rust
use nivora_ui::declarative::{Node, Page};

let theme = Theme::light();
let built = Page::new(
    theme,
    Node::new("content", WidgetSpec::column()).children([
        Node::new("title", theme.label("设置", 28.0)),
        Node::new("save", theme.primary_button("保存", Action::Save)),
    ]),
).build()?;
let save = built.widgets["save"];
~~~

名称在页内必须非空且唯一；`validate` 检查名称及父子关系，构建使用 `Ui::insert` 的控件校验。按实际视口调用 `built.ui.layout`。重新构建会产生新的控件 ID，焦点、输入值和滚动位置由应用恢复。本地化文字在创建控件时通过 `localizer.text` / `format` 传入。

### 网格与横向滚动

`WidgetSpec::grid(columns)` 创建固定列数网格，`grid_auto(min_cell_width)` 根据可用宽度排列列数。用 `grid_span(columns, rows)` 设置子项跨度；间距、轨道及对齐可通过导出的 Taffy 布局类型设置。给网格确定可用宽度，普通网格不会自动虚拟化条目。

`horizontal_scroll()` 与 `scroll()` 一样只接受一个内容子项，通常放一个不收缩的内容行。`scroll_by`、`scroll_offset` 和 `set_scroll_offset` 操作容器自身的轴。宿主用 `InputEvent::Scroll2D { position, delta_x, delta_y }` 发送二维滚动；单轴 `Scroll` 沿命中容器的轴滚动。支持拖动、滚动条、裁剪和焦点显现，尚无嵌套容器到边缘后的滚动传递。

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

滑块和进度条使用 `0.0..=1.0`。数值 setter 会截断有限的越界值，拒绝 NaN 和无穷值。向不支持该操作的控件写入状态会返回 `UiError::WrongWidgetKind`。通过公开 `WidgetKind` 手工构造的数值也会在插入或替换时校验，非法值返回 `InvalidWidgetValue`。

`focus`、`set_visible`、`set_enabled`、`set_text`、`set_style` 分别处理焦点、可见性、启用状态、文字和布局。修改文字或布局会自动使缓存布局失效。宿主更换字体或测量规则后，应调用 `invalidate_layout`。

通过 `Ui::appearance` 和 `set_appearance` 读取或修改样式。颜色变化保留文字测量结果；字体和尺寸变化使其失效。

可见滚动条支持拖动滑块和点击轨道。`scroll_offset` 读取位置，`set_scroll_offset` 设置绝对位置并按已布局的内容范围截断。宿主失去指针捕获或窗口焦点时调用 `cancel_pointer`。

### 大型列表

`VirtualList` 只挂载滚动视口附近的条目。条目由普通的叶子 `WidgetSpec` 构成，可以使用主题方法和类型化动作。下面的等高构造器为所有行指定同一逻辑高度；变高与分组列表使用 `new_variable` / `new_grouped`，由应用提供每行高度：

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

`VirtualList` 只重新绑定新进入视口的条目，并为滚动条预留空间。条目必须是叶子控件；组合按钮卡片使用普通布局。条目校验失败时保留原有槽位与动作映射，修正数据后可再次调用 `update`。

`new_variable` 接收 `Vec<f32>` 行高；`new_grouped` 接收 `ListSection { header_height, row_heights }`。更新回调接收展平索引，`index_path` 将它映射成 `ListIndex::Header` 或 `Item`；应用可在更新前建立索引映射。宽度、字体或内容改变后，用 `set_row_heights` / `set_sections` 提交新高度并调用 `update`。分组标题参与回收，不固定在顶部；非交互标题会在 `move_focus` 中跳过。目前不支持自动测量行高或复合子树回收。

### 文本输入与 IME

启用 `text-input` 后用 `Theme::text_input(value, action)` 创建单行输入框，向 `Ui::handle_text` 传入 `TextInputEvent`。值变化或提交时返回动作；用 `text_input_value` / `set_text_input_value` 读写值。编辑按 UTF-8 字素边界进行，支持光标、键盘选择和删除。

`ime` 依赖 `text-input`，增加 `Preedit` / `Commit` 及候选窗口定位；预编辑不修改已提交值。`Ui::ime_request` 返回输入目标和逻辑光标区域，宿主负责系统输入法。可选的 `nivora-platform/winit-ime` 提供 `WinitIme`：布局或焦点变化后调用 `sync`，将光标区域缩放到窗口物理像素；把 `event` 返回的文本交给 UI，`consumed` 为真时不再作为导航分发。不要重复发送键盘文本与同一段 IME 提交。

~~~sh
cargo run -p nivora-render-wgpu --features ime-example --example text_input
~~~

当前支持单行从左到右文本；多行、密码遮罩、完整双向文字光标、剪贴板快捷键和拖动选择尚未实现。桌面适配与协议测试不代表所有系统输入法或 Vita 已验证，设备输入法需要对应平台接入。

## 3. 导航、弹窗和通知

`Navigator<Action>` 管理页面栈。使用 `Ui` 创建，再用 `push_screen`、`push_screen_animated`、`replace`、`replace_animated`、`dismiss` 和 `pop` 切换页面。`PageOptions` 设置透明度和返回键行为。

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

navigator.pop();
let menu = Dropdown::new()
    .option("浅色", Action::SelectLight)
    .option("深色", Action::SelectDark)
    .selected(0);
navigator.push_dropdown(Theme::light(), menu)?;
~~~

弹窗最多三个底部操作按钮；没有按钮的弹窗必须允许取消。`Dialog::content` 可在消息与底部按钮之间插入普通控件。内容控件的动作正常返回，并保持弹窗打开；底部操作按钮会关闭弹窗。调用 `push_dropdown_at(theme, anchor_id, menu)` 前，需要先布局当前页，才能取得锚点位置。可取消的下拉菜单支持返回键和点按外部关闭。

不透明页面以 140 ms 位移入场。布局后调用 `set_screen_transition_region(rect)` 可限定移动区域。弹窗使用淡入淡出动画。

输入只发送给栈顶页面。`Navigator::handle` 返回 `NavigationEvent::Action(action)`、`PagePopped` 或 `BackAtRoot`。`dismiss` 启动退出动画，`pop` 立即移除页面。`notify` 和 `notify_on` 排队添加定时、不可交互的通知；通知在下一次 `layout` 后显示，等待布局期间不计时。`NotificationSide` 决定左右位置。

`ScreenFrame::title_trailing()` 在标题后添加内容，`header_status()` 提供顶部栏右侧内容区；`set_separator_inset(pixels)` 设置上下水平分隔线的外边距。`Theme::list_item(label, icon, action)` 提供带可选图标和内缩分隔线的可聚焦列表项，可直接用于 `VirtualList`。

`Ui::set_animations_enabled(false)` 关闭焦点和控件动效；`Navigator::set_animations_enabled(false)` 还会跳过页面及模态层转场，并应用于后续新页面。加载转圈继续播放。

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

`Ui::layout` 和 `Navigator::layout` 会复用未变化的布局。动画进行时每帧调用 `advance(Duration)`；返回 `true` 时继续请求重绘。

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

两种主题默认开启渐变焦点动效。`with_animated_focus(false)` 使用静态描边。改变此设置后需重建已有控件。

`ControllerLayout` 支持 `Switch`、`Xbox`、`PlayStation`；`navigation_key` 将实体面键转换为逻辑 `Key::Accept` / `Key::Back`。`Hint::controller`、`Hint::localized` 生成底部提示，`HintSide` 控制左右位置，`on_activate` 使提示可通过触摸激活。

`Localizer::with_static_messages(locale, tables)` 借用 `&'static [StaticLocale]` 应用词条表，各语言的 `messages` 必须按键升序排列，查找使用二分搜索。翻译源文件可在构建阶段生成该表，设备端无需解析或逐词条分配内存。动态 `insert` 词条优先于静态词条，之后使用库内文案及语言回退。

启用 `i18n` 后可使用 `Localizer` 和 `Hint::localized`。`Localizer::new(locale)` 读取编译期打包的语言资源，支持应用词条、实例语言、回退语言和参数替换，不修改全局语言。桌面示例显式开启该功能，使用 `rust-i18n` 保存示例词条，启动时读取 `NIVORA_LANG`。

`insert(locale, key, value)` 添加应用词条；`format(key, &[("name", "值")])` 替换 `{name}`，不会重新解释参数内容。`set_locale` / `set_fallback` 修改当前实例；查找顺序为当前语言及父语言、回退语言及父语言、英文，每种语言先查应用词条再查内置词条，缺失时返回键名。切换语言后由应用更新标签。目前不包含复数和地区格式化规则。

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

`ImageOptions` 控制缩放、对齐、采样和透明度（`0..=255`，默认 `255`）。只设置部分字段时使用 `..Default::default()`。图片控件需要显式布局尺寸；未注册的资源显示占位图形。

`nivora-platform::Frame` 是有序的 `DrawCommand` 列表，包含裁剪、填充、描边、焦点边框、阴影、文字和图片。自定义后端实现 `TextMeasurer` 与 `RenderBackend<Target>`；如需图片，还要实现 `ImageBackend<Context>`。`TextMeasurer::measure_text(text, style, max_width)` 接收 `TextStyle`，其中包含字号、`FontRole` 和对齐方式。测量与绘制须使用相同字体和排版规则。`nivora-text::TextLayout::buffer` 使用同一 `TextStyle` 创建排版结果，默认后端复用这套排版和显示列表；可选的 ab_glyph 后端提供相互匹配的文字测量与光栅化。

使用 GLES2 时，宿主先创建 `glow::Context`，设为当前上下文，绑定目标帧缓冲，并负责交换缓冲。创建一个当前上下文作用域，渲染器借用这个作用域：

~~~rust,ignore
use nivora_platform::RgbaImage;
use nivora_render_gles2::{Gles2Renderer, Gles2Target};

// 安全约定：直到 target 及其渲染器离开作用域，上下文始终在本线程保持当前状态。
let target = unsafe { Gles2Target::new(&gl) };
let mut renderer = Gles2Renderer::with_body_font(&target, font_bytes, "My UI Font")?;
let image = RgbaImage::new(width, height, &rgba_pixels)?;
renderer.upload_image("cover", image)?;

navigator.layout(viewport.logical_size(), &renderer)?;
let frame = viewport.frame(navigator.frame());
renderer.render(&frame)?;

// 离开作用域会自动释放 GL 资源，? 提前返回和 panic 展开也适用。
// 如需提前释放，可调用 drop(renderer)。
~~~

后端将当前帧缓冲清为黑色，并修改视口、混合、裁剪、纹理、缓冲和顶点属性状态，不会恢复旧状态。帧缓冲尺寸至少应为 `frame.size`。图片上传使用 RGBA8；文字光栅化到可复用的字形图集。通过 `Gles2Options` 可按设备显存设置图集页尺寸和缓存页数，默认页尺寸为 1024×1024 RGBA8，缓存目标为四页；单帧需要更多字形时可临时超过这一数量，后续帧不再使用的多余页面会被释放。`glyph_atlas_pages()` 返回当前分配页数。着色器使用 GLSL ES 1.00，无需 ES3 功能。

渲染器不能比借用的 `Gles2Target` 活得更久，也不能跨线程移动。宿主应在这两个对象离开作用域后解除绑定或销毁上下文。使用通用后端 trait 时，GLES2 的目标参数为 `()`，即 `RenderBackend::render(&mut renderer, (), &frame)` 和 `ImageBackend::upload_image(&mut renderer, (), "cover", image)`。

### 使用 ab_glyph 和显式字体

没有系统字体服务或 mmap 的设备可选择此后端：

~~~toml
nivora-render-gles2 = { version = "0.1", default-features = false, features = ["ab-glyph"] }
~~~

~~~rust,ignore
let target = unsafe { Gles2Target::new(&gl) };
let mut renderer = Gles2Renderer::with_ab_glyph_font(&target, font_bytes)?;
~~~

`with_ab_glyph_font_and_options` 还可传入 `Gles2Options`。无效字体返回 `Gles2Error::Font`。后端使用调用者提供的正文字体及库内置的手柄提示字体；测量与绘制共用字距、Unicode 换行机会、按字素边界处理的超长内容换行、基线和对齐规则。支持拉丁字母、中日韩等从左到右的轮廓文字。复杂文字整形、双向排版、彩色 emoji 和自动系统字体回退仍需默认的 `cosmic` 后端。

显式 ab_glyph 构造函数在两种 feature 同时开启时也选择 ab_glyph。只开启 `ab-glyph` 时，`with_body_font` 同样使用它，并忽略字体家族名称；不提供字体的 `new` / `new_with_options` 返回字体错误。应在渲染器依赖链上关闭默认 feature，避免引入 cosmic-text、fontdb 和 memmap2。`nivora-text` 的 `ab-glyph` feature 也可单独使用，导出 `AbGlyphText`。现有 wgpu 渲染仍使用 `TextLayout` 和 cosmic-text。

宿主在 `handle` 之外派发快捷操作前，可检查 `Navigator::is_modal_active()` 和 `accepts_input()`，避免快捷键或虚拟列表导航穿过模态窗口及其退出动画。

## 错误与示例

控件构建和布局返回 `UiError`；布局错误通过 `Error::source` 保留底层原因。`RgbaImage::new` 返回 `ImageDataError`；wgpu 图片上传返回 `ImageUploadError`，渲染返回 `WgpuError`，可区分文字准备与绘制失败并读取错误链；GLES2 资源、着色器和上传失败返回 `Gles2Error`。

完整宿主示例见 [desktop.rs](../crates/nivora-render-wgpu/examples/desktop.rs)，离屏渲染见 [snapshot.rs](../crates/nivora-render-wgpu/examples/snapshot.rs)。
