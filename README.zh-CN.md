# Nivora

[English](README.md) · [API 文档](docs/api.zh-CN.md) · [架构说明](docs/architecture.md)

Nivora 是一个面向手柄、触摸和鼠标输入的 Rust UI 库。它维护控件树，用于布局和状态更新，再生成由渲染后端消费的显示列表。窗口、图形上下文和设备输入由宿主应用管理。

![桌面示例的内容库](docs/images/showcase-controls.png)

桌面示例还展示了贴近原控件展开的选择菜单，以及包含应用自定义内容的弹窗：

![贴行选择菜单](docs/images/showcase-dropdown.png)
![自定义内容弹窗](docs/images/showcase-dialog.png)

大型列表示例浏览 50,000 条记录，控件树只保留视口附近的条目：

![虚拟列表](docs/images/showcase-virtual-list.png)

## 已实现的能力

- 使用 `Ui<Action>` 表达类型化动作，使用稳定的 `WidgetId` 更新控件。
- 固定行高虚拟列表，滚动时复用普通条目控件。
- 行、列、滚动容器、文本、按钮、单选项、开关、复选框、滑块、进度条、加载指示和图片。
- 手柄焦点、键盘方向导航、鼠标与触摸点击、触摸滚动及焦点反馈。
- 页面栈和过渡动画、贴行下拉菜单、最多三个操作的弹窗，以及左右两侧通知。
- 可扩展配色的浅色与深色主题；Switch、Xbox 和 PlayStation 按键提示布局。
- 编译进程序的多语言资源，以及供不同渲染后端复用的 CPU 文本排版。
- 支持图形、文字、裁剪和 RGBA 图片的 wgpu 与 OpenGL ES 2 渲染后端。

GLES2 后端使用宿主创建并设为当前的 GL 上下文，在已绑定的帧缓冲中绘制。桌面控件展示和截图示例仍使用 wgpu。

![OpenGL ES 2 离屏示例](docs/images/showcase-gles2.png)

## 运行示例

使用支持 Rust 2024 edition 的工具链，在仓库根目录运行：

~~~sh
cargo run -p nivora-render-wgpu --example desktop
~~~

方向键移动焦点，侧栏获得焦点时立即切换同级页面；Enter 或空格激活控件，Escape 或 Backspace 返回。鼠标可以点击和拖动控件，滚轮可以滚动长内容。内容库中的“浏览全部”和“查看内容”按钮需要点击或确认，才进入列表与详情。通知预览只保留在组件页的一处入口。

离屏示例无需打开窗口，输出 BMP 截图：

~~~sh
cargo run -p nivora-render-wgpu --example snapshot -- dropdown target/dropdown.bmp 1280 720
~~~

可用场景包括 `home`、`settings`、`dropdown`、`dialog-custom`、`virtual-list` 和 `start`；完整列表见 [snapshot.rs](crates/nivora-render-wgpu/examples/snapshot.rs)。输出路径和宽高参数可以省略。

GLES2 的 EGL 离屏示例：

~~~sh
cargo run -p nivora-render-gles2 --example egl_snapshot -- target/gles2-snapshot.bmp
~~~

如果 EGL 库不在系统搜索路径中，设置 `NIVORA_EGL_LIBRARY` 为其路径。Windows 下还需确保配套的 `libGLESv2.dll` 可被找到。输出路径后可选传入宽度和高度。
设置此变量后，`cargo test -p nivora-render-gles2 --example egl_snapshot` 会执行像素回读验证。

| 环境变量 | 用途 |
| --- | --- |
| `NIVORA_LANG=zh-Hans` | 以中文启动示例。 |
| `NIVORA_CONTROLLER_LAYOUT=xbox` 或 `ps` | 切换手柄按键图标。 |
| `NIVORA_THEME=dark` | 生成深色的离屏截图。 |
| `NIVORA_FONT=<路径>` 与 `NIVORA_FONT_FAMILY=<字体族>` | 使用宿主提供的正文字体，测量和绘制保持一致。 |

桌面示例将内容库、任务流程、组件展示和设置分成独立页面。设置页可以切换主题、语言和渐变焦点动效。动效默认开启，开关立即生效，并在本次运行期间跨页面、跨主题保留选择。滚动条支持拖动滑块和点击轨道。手柄检测，以及把实体按键映射为 `InputEvent`，由宿主应用负责。

## 创建页面

页面就是普通的布局树，动作类型由应用定义：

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

保留返回的 `WidgetId`，即可通过 `Ui::checked` 和 `Ui::set_checked` 读取或修改开关。将页面交给 `Navigator` 后，由宿主完成布局、输入分发、动画推进和 `Frame` 渲染。完整生命周期、控件状态、导航、主题、国际化、图片和渲染接口见 [API 文档](docs/api.zh-CN.md)。

## Workspace 结构

| 包 | 职责 |
| --- | --- |
| `nivora-platform` | 几何、输入事件、绘制命令、视口缩放、文字和渲染 trait。 |
| `nivora-ui` | 控件、Taffy 布局、焦点、状态、导航、主题、弹窗和本地化。 |
| `nivora-text` | CPU 文字排版与测量，包括裁剪后的按键图标字体。 |
| `nivora-render-wgpu` | wgpu 显示列表渲染器，以及桌面和离屏示例。 |
| `nivora-render-gles2` | OpenGL ES 2 显示列表渲染器，包含字形图集和图片纹理缓存。 |

## 当前边界

现有控件可用于菜单、设置、内容浏览和任务流程类应用。窗口、设备输入、图片解码及所需的正文字体由应用提供。图片控件需要显式布局尺寸，虚拟列表要求等高叶子条目。文本编辑及 IME/选择/剪贴板、变高列表、表格/树和平台无障碍接口尚未实现。

GLES2 路径使用 ES2 API 和 GLSL ES 1.00 着色器。已使用 Android SDK 模拟器附带的 ANGLE DLL，在严格 OpenGL ES 2.0 上下文中通过像素回读，覆盖裁剪、透明混合、文字、字形图集回收和图片替换。复现 EGL 验证时可设置 `NIVORA_REQUIRE_ES2=1`，拒绝更高版本上下文。Vita 实机仍待验证，也没有在目标设备上完成与其他 UI 库的性能对比。

## 许可证与资源

Nivora 的源码和文档采用 [MPL-2.0](LICENSE)。内置的 PromptFont 子集另按 [SIL Open Font License 1.1](assets/fonts/OFL-PromptFont.txt) 分发；PromptFont 作者为 Shinmera（Yukari Hafner）。上面的截图均由 Nivora 自己的示例生成。
