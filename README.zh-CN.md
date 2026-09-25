# Nivora

[English](README.md) · [API 文档](docs/api.zh-CN.md)

Nivora 是支持手柄、触摸和鼠标输入的 Rust UI 库。控件树生成显示列表，由 wgpu 或 OpenGL ES 2 后端绘制。

![桌面示例的内容库](docs/images/showcase-controls.png)

![贴行选择菜单](docs/images/showcase-dropdown.png)
![自定义内容弹窗](docs/images/showcase-dialog.png)

![虚拟列表](docs/images/showcase-virtual-list.png)

## 已实现的能力

- 使用 `Ui<Action>` 表达类型化动作，使用稳定的 `WidgetId` 更新控件。
- 等高、变高与分组虚拟列表，滚动时复用普通条目控件。
- 行、列、网格、横向与纵向滚动容器、文本、按钮、单选项、开关、复选框、滑块、进度条、加载指示和图片。
- 直接复用 `WidgetSpec<Action>` 的 Rust 声明式页面；可选单行文本输入和 IME 协议。
- 手柄焦点、键盘方向导航、鼠标与触摸点击、触摸滚动及焦点反馈。
- 页面栈和过渡动画、贴行下拉菜单、最多三个操作的弹窗，以及左右两侧通知。
- 可扩展配色的浅色与深色主题；Switch、Xbox 和 PlayStation 按键提示布局。
- 可选的内置与应用多语言词条，以及供不同渲染后端复用的 CPU 文本排版。
- 支持图形、文字、裁剪和 RGBA 图片的 wgpu 与 OpenGL ES 2 渲染后端。

GLES2 后端使用宿主的当前 GL 上下文和已绑定的帧缓冲。

![OpenGL ES 2 离屏示例](docs/images/showcase-gles2.png)

## 运行示例

使用支持 Rust 2024 edition 的工具链：

~~~sh
cargo run -p nivora-render-wgpu --example desktop
~~~

方向键移动焦点，侧栏获得焦点时切换页面；Enter 或空格激活控件，Escape 或 Backspace 返回。“浏览全部”和“查看内容”按钮分别打开列表和详情。鼠标支持拖动与滚轮滚动。

离屏示例无需打开窗口，输出 BMP 截图：

~~~sh
cargo run -p nivora-render-wgpu --example snapshot -- dropdown target/dropdown.bmp 1280 720
~~~

场景包括 `home`、`settings`、`dropdown`、`dialog-custom`、`virtual-list` 和 `start`；完整列表见 [snapshot.rs](crates/nivora-render-wgpu/examples/snapshot.rs)。输出路径和尺寸可省略。

GLES2 的 EGL 离屏示例：

~~~sh
cargo run -p nivora-render-gles2 --example egl_snapshot -- target/gles2-snapshot.bmp
~~~

EGL 库不在系统搜索路径时，设置 `NIVORA_EGL_LIBRARY`。Windows 下还需提供配套的 `libGLESv2.dll`。输出路径后的宽高参数可省略。依赖 EGL 的测试默认忽略；准备好 EGL 后，运行 `cargo test -p nivora-render-gles2 --example egl_snapshot -- --ignored`，检查像素回读、缓存回收和资源释放。设置 `NIVORA_REQUIRE_ES2=1` 可要求使用 ES 2 上下文。

| 环境变量 | 用途 |
| --- | --- |
| `NIVORA_LANG=zh-Hans` | 以中文启动示例。 |
| `NIVORA_CONTROLLER_LAYOUT=xbox` 或 `ps` | 切换手柄按键图标。 |
| `NIVORA_THEME=dark` | 生成深色的离屏截图。 |
| `NIVORA_FONT=<路径>` 与 `NIVORA_FONT_FAMILY=<字体族>` | 使用宿主提供的正文字体，测量和绘制保持一致。 |

桌面示例包含内容库、任务、组件和设置页。设置页可切换主题、语言和渐变焦点动效。滚动条支持拖动和点击轨道。宿主负责将实体按键映射为 `InputEvent`。

## 创建页面

定义应用动作类型并构建页面：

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

    ui.insert(column, theme.label("设置", 28.0))?;
    let notifications = ui.insert(
        column,
        theme.toggle("通知", true, Action::NotificationsChanged),
    )?;
    ui.insert(column, theme.primary_button("继续", Action::Continue))?;

    Ok((ui, notifications))
}
~~~

返回的 `WidgetId` 可用于 `Ui::checked` 和 `Ui::set_checked`。导航、渲染和后端配置见 [API 文档](docs/api.zh-CN.md)。

## 可选能力

声明式页面属于常规 Rust API。`i18n`、`text-input`、`ime` 均默认关闭；桌面输入法适配另由 `nivora-platform/winit-ime` 开启。用法见 [API 文档](docs/api.zh-CN.md)。

## 工作区

| 包 | 职责 |
| --- | --- |
| `nivora-platform` | 几何、输入事件、绘制命令、视口缩放、文字和渲染 trait。 |
| `nivora-ui` | 控件、Taffy 布局、焦点、状态、导航、主题、弹窗和本地化。 |
| `nivora-text` | CPU 文字排版与测量，包括裁剪后的按键图标字体。 |
| `nivora-render-wgpu` | wgpu 显示列表渲染器，以及桌面和离屏示例。 |
| `nivora-render-gles2` | OpenGL ES 2 显示列表渲染器，包含字形图集和图片纹理缓存。 |

## 限制

窗口、设备输入、图片解码和正文字体由宿主提供。图片需要显式布局尺寸；虚拟列表使用应用提供的行高和叶子条目。自动测量列表、复合子树回收、虚拟网格、多行编辑、表格、树和平台无障碍接口尚未实现。IME 有通用协议与可选 winit 适配，Vita 输入法仍需平台接入与实机验证。

GLES2 像素回读测试已在 Android SDK ANGLE 的严格 OpenGL ES 2.0 上下文中通过。`NIVORA_REQUIRE_ES2=1` 可拒绝更高版本上下文。Vita 实机尚未测试。

## 许可证与资源

源码和文档：[MPL-2.0](LICENSE)。PromptFont 子集：[SIL Open Font License 1.1](assets/fonts/OFL-PromptFont.txt)，作者 Shinmera（Yukari Hafner）。
