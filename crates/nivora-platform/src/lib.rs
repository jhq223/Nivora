//! The boundary between Nivora's UI and a window or device backend.
//! Device management belongs to an application, not this crate.

#[cfg(feature = "winit-ime")]
pub mod winit_ime;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }

    pub fn center(self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const WHITE: Self = Self::rgb(255, 255, 255);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    KeyDown(Key),
    KeyUp(Key),
    PointerDown(Point),
    PointerUp(Point),
    PointerMove(Point),
    /// Positive delta moves content down the document (up on screen).
    Scroll {
        position: Point,
        delta_y: f32,
    },
    /// Two-axis wheel/touchpad input; each scroll container consumes its own axis.
    Scroll2D {
        position: Point,
        delta_x: f32,
        delta_y: f32,
    },
}

#[cfg(feature = "text-input")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMotion {
    Left,
    Right,
    Home,
    End,
}

/// Text input is separate from navigation; hosts must not send a committed
/// character both here and through another text event.
#[cfg(feature = "text-input")]
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextInputEvent {
    Insert(String),
    Backspace,
    Delete,
    SelectAll,
    Move {
        motion: TextMotion,
        select: bool,
    },
    Submit,
    Cancel,
    #[cfg(feature = "ime")]
    Preedit {
        text: String,
        cursor: Option<(usize, usize)>,
    },
    #[cfg(feature = "ime")]
    Commit(String),
}

/// Logical candidate-window anchor. The host transforms this to window pixels.
#[cfg(feature = "ime")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImeRequest {
    /// Opaque (UI context, input field) identity. A changed target ends composition.
    pub target: (usize, usize),
    pub cursor: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageScaling {
    #[default]
    Fit,
    Fill,
    Stretch,
    Center,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageAlignment {
    Top,
    Right,
    Bottom,
    Left,
    #[default]
    Center,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageInterpolation {
    #[default]
    Linear,
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageOptions {
    pub scaling: ImageScaling,
    pub alignment: ImageAlignment,
    pub interpolation: ImageInterpolation,
    /// Overall image opacity, from transparent (0) to opaque (255).
    pub opacity: u8,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            scaling: ImageScaling::default(),
            alignment: ImageAlignment::default(),
            interpolation: ImageInterpolation::default(),
            opacity: 255,
        }
    }
}

/// Borrowed, tightly packed RGBA8 pixels. Decoding and file access belong to the host.
#[derive(Clone, Copy, Debug)]
pub struct RgbaImage<'a> {
    width: u32,
    height: u32,
    pixels: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDataError {
    Empty,
    TooLarge,
    LengthMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for ImageDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "image dimensions must be nonzero"),
            Self::TooLarge => write!(f, "image byte size overflows usize"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "expected {expected} RGBA8 bytes, got {actual}")
            }
        }
    }
}

impl std::error::Error for ImageDataError {}

impl<'a> RgbaImage<'a> {
    pub fn new(width: u32, height: u32, pixels: &'a [u8]) -> Result<Self, ImageDataError> {
        if width == 0 || height == 0 {
            return Err(ImageDataError::Empty);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(ImageDataError::TooLarge)?;
        if pixels.len() != expected {
            return Err(ImageDataError::LengthMismatch {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(self) -> u32 {
        self.width
    }
    pub fn height(self) -> u32 {
        self.height
    }
    pub fn pixels(self) -> &'a [u8] {
        self.pixels
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;

    #[test]
    fn rgba_image_rejects_invalid_dimensions_and_length() {
        assert!(matches!(
            RgbaImage::new(0, 1, &[]),
            Err(ImageDataError::Empty)
        ));
        assert!(matches!(
            RgbaImage::new(2, 2, &[0; 15]),
            Err(ImageDataError::LengthMismatch {
                expected: 16,
                actual: 15
            })
        ));
        let pixels = [255; 16];
        let image = RgbaImage::new(2, 2, &pixels).unwrap();
        assert_eq!(image.pixels(), &pixels);
    }
}

/// Horizontal alignment within a text command's bounds.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Selects a font without tying draw commands to a graphics API.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum FontRole {
    #[default]
    Body,
    PromptIcon,
}

/// An ordered drawing operation, independent of a graphics API.
///
/// Backends preserve command order and match each `PushClip` with a `PopClip`.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    PushClip {
        rect: Rect,
    },
    PopClip,
    FillRect {
        rect: Rect,
        color: Color,
    },
    FillRoundedRect {
        rect: Rect,
        color: Color,
        radius: f32,
    },
    StrokeRect {
        rect: Rect,
        color: Color,
        width: f32,
    },
    StrokeRoundedRect {
        rect: Rect,
        color: Color,
        width: f32,
        radius: f32,
    },
    /// Rounded focus border with two moving radial highlights.
    FocusRing {
        rect: Rect,
        base: Color,
        glow: Color,
        width: f32,
        radius: f32,
        /// Position of the first glow in normalized rectangle coordinates.
        gradient: Point,
    },
    /// Soft exterior shadow around a rounded rectangle.
    BoxShadow {
        rect: Rect,
        color: Color,
        radius: f32,
        blur: f32,
        offset_y: f32,
    },
    StrokeLine {
        from: Point,
        to: Point,
        color: Color,
        width: f32,
    },
    Text {
        bounds: Rect,
        text: String,
        font_size: f32,
        color: Color,
        align: TextAlign,
        font: FontRole,
    },
    Image {
        rect: Rect,
        asset: String,
        options: ImageOptions,
    },
}

/// One logical viewport and its ordered drawing commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub size: Size,
    pub commands: Vec<DrawCommand>,
}

/// Maps a fixed logical width into a physical render target.
/// The logical height follows the physical aspect ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesignViewport {
    physical: Size,
    scale: f32,
    reference_width: f32,
}

impl DesignViewport {
    pub fn new(physical: Size, reference_width: f32) -> Self {
        let scale = if physical.width.is_finite()
            && physical.width > 0.0
            && reference_width.is_finite()
            && reference_width > 0.0
        {
            physical.width / reference_width
        } else {
            1.0
        };
        Self {
            physical,
            scale,
            reference_width: reference_width.max(0.0),
        }
    }

    pub fn switch_size(physical: Size) -> Self {
        Self::new(physical, 1280.0)
    }

    pub fn scale(self) -> f32 {
        self.scale
    }

    pub fn logical_size(self) -> Size {
        Size {
            width: self.reference_width,
            height: (self.physical.height / self.scale).ceil(),
        }
    }

    pub fn input(self, event: InputEvent) -> InputEvent {
        let point = |position: Point| Point {
            x: position.x / self.scale,
            y: position.y / self.scale,
        };
        match event {
            InputEvent::PointerDown(position) => InputEvent::PointerDown(point(position)),
            InputEvent::PointerUp(position) => InputEvent::PointerUp(point(position)),
            InputEvent::PointerMove(position) => InputEvent::PointerMove(point(position)),
            InputEvent::Scroll { position, delta_y } => InputEvent::Scroll {
                position: point(position),
                delta_y: delta_y / self.scale,
            },
            InputEvent::Scroll2D {
                position,
                delta_x,
                delta_y,
            } => InputEvent::Scroll2D {
                position: point(position),
                delta_x: delta_x / self.scale,
                delta_y: delta_y / self.scale,
            },
            other => other,
        }
    }

    pub fn frame(self, mut frame: Frame) -> Frame {
        let scale_rect = |rect: &mut Rect| {
            rect.x *= self.scale;
            rect.y *= self.scale;
            rect.width *= self.scale;
            rect.height *= self.scale;
        };
        for command in &mut frame.commands {
            match command {
                DrawCommand::PushClip { rect } | DrawCommand::Image { rect, .. } => {
                    scale_rect(rect)
                }
                DrawCommand::FillRect { rect, .. } => {
                    scale_rect(rect);
                    // A one-unit separator can become thinner than a device pixel.
                    // Snap only hairlines; ordinary fills keep their subpixel geometry.
                    if rect.width > 0.0 && rect.width < 1.0 {
                        rect.x = rect.x.floor();
                        rect.width = 1.0;
                    }
                    if rect.height > 0.0 && rect.height < 1.0 {
                        rect.y = rect.y.floor();
                        rect.height = 1.0;
                    }
                }
                DrawCommand::FillRoundedRect { rect, radius, .. } => {
                    scale_rect(rect);
                    *radius *= self.scale;
                }
                DrawCommand::StrokeRect { rect, width, .. } => {
                    scale_rect(rect);
                    *width *= self.scale;
                    if *width > 0.0 {
                        *width = (*width).max(1.0);
                    }
                }
                DrawCommand::StrokeRoundedRect {
                    rect,
                    width,
                    radius,
                    ..
                }
                | DrawCommand::FocusRing {
                    rect,
                    width,
                    radius,
                    ..
                } => {
                    scale_rect(rect);
                    *width *= self.scale;
                    if *width > 0.0 {
                        *width = (*width).max(1.0);
                    }
                    *radius *= self.scale;
                }
                DrawCommand::BoxShadow {
                    rect,
                    radius,
                    blur,
                    offset_y,
                    ..
                } => {
                    scale_rect(rect);
                    *radius *= self.scale;
                    *blur *= self.scale;
                    *offset_y *= self.scale;
                }
                DrawCommand::Text {
                    bounds, font_size, ..
                } => {
                    scale_rect(bounds);
                    *font_size *= self.scale;
                }
                DrawCommand::StrokeLine {
                    from, to, width, ..
                } => {
                    from.x *= self.scale;
                    from.y *= self.scale;
                    to.x *= self.scale;
                    to.y *= self.scale;
                    *width *= self.scale;
                    if *width > 0.0 {
                        *width = (*width).max(1.0);
                    }
                }
                DrawCommand::PopClip => {}
            }
        }
        frame.size = self.physical;
        frame
    }
}

/// Font selection and alignment shared by text measurement and shaping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub font_size: f32,
    pub font: FontRole,
    pub align: TextAlign,
}

impl TextStyle {
    pub const fn new(font_size: f32) -> Self {
        Self {
            font_size,
            font: FontRole::Body,
            align: TextAlign::Start,
        }
    }
}

/// Text is measured with the same style and shaping rules used to render it.
pub trait TextMeasurer {
    fn measure_text(&self, text: &str, style: TextStyle, max_width: Option<f32>) -> Size;
}

/// Renders a display list into a target supplied by the host. Each graphics API
/// chooses its own target type; the UI never owns a surface or GPU context.
pub trait RenderBackend<Target>: TextMeasurer {
    type Error;

    fn render(&mut self, target: Target, frame: &Frame) -> Result<(), Self::Error>;
}

/// Registers decoded images with a renderer. The context is chosen by the GPU
/// backend, so an OpenGL implementation can require a current context while a
/// wgpu implementation receives a device and queue.
pub trait ImageBackend<Context> {
    type Error;

    fn upload_image(
        &mut self,
        context: Context,
        asset: &str,
        image: RgbaImage<'_>,
    ) -> Result<(), Self::Error>;

    fn remove_image(&mut self, context: Context, asset: &str) -> bool;
}

#[cfg(test)]
mod viewport_tests {
    use super::*;

    #[test]
    fn switch_design_space_scales_geometry_text_and_pointer_together() {
        let viewport = DesignViewport::switch_size(Size {
            width: 640.0,
            height: 360.0,
        });
        assert_eq!(
            viewport.logical_size(),
            Size {
                width: 1280.0,
                height: 720.0
            }
        );
        assert_eq!(
            viewport.input(InputEvent::PointerDown(Point { x: 320.0, y: 180.0 })),
            InputEvent::PointerDown(Point { x: 640.0, y: 360.0 })
        );
        let frame = viewport.frame(Frame {
            size: viewport.logical_size(),
            commands: vec![
                DrawCommand::FillRoundedRect {
                    rect: Rect {
                        x: 100.0,
                        y: 50.0,
                        width: 200.0,
                        height: 60.0,
                    },
                    color: Color::WHITE,
                    radius: 10.0,
                },
                DrawCommand::Text {
                    bounds: Rect {
                        x: 120.0,
                        y: 60.0,
                        width: 160.0,
                        height: 40.0,
                    },
                    text: "A".into(),
                    font_size: 20.0,
                    color: Color::WHITE,
                    align: TextAlign::Start,
                    font: FontRole::Body,
                },
                DrawCommand::BoxShadow {
                    rect: Rect {
                        x: 100.0,
                        y: 50.0,
                        width: 200.0,
                        height: 60.0,
                    },
                    color: Color::rgb(0, 0, 0),
                    radius: 6.0,
                    blur: 10.0,
                    offset_y: 2.0,
                },
            ],
        });
        assert_eq!(frame.size.width, 640.0);
        assert!(
            matches!(frame.commands[0], DrawCommand::FillRoundedRect { rect, radius: 5.0, .. } if rect.x == 50.0 && rect.width == 100.0)
        );
        assert!(
            matches!(frame.commands[1], DrawCommand::Text { font_size: 10.0, bounds, .. } if bounds.x == 60.0 && bounds.width == 80.0)
        );
        assert!(matches!(
            frame.commands[2],
            DrawCommand::BoxShadow { rect, radius: 3.0, blur: 5.0, offset_y: 1.0, .. }
                if rect.x == 50.0 && rect.width == 100.0
        ));
    }

    #[test]
    fn width_controls_scale_while_height_changes_logical_content_height() {
        let viewport = DesignViewport::switch_size(Size {
            width: 960.0,
            height: 544.0,
        });
        assert_eq!(viewport.scale(), 0.75);
        assert_eq!(
            viewport.logical_size(),
            Size {
                width: 1280.0,
                height: 726.0
            }
        );
    }

    #[test]
    fn scaled_hairlines_cover_a_physical_pixel_at_fractional_positions() {
        let viewport = DesignViewport::switch_size(Size {
            width: 640.0,
            height: 360.0,
        });
        let frame = viewport.frame(Frame {
            size: viewport.logical_size(),
            commands: vec![
                DrawCommand::FillRect {
                    rect: Rect {
                        x: 0.0,
                        y: 87.0,
                        width: 1280.0,
                        height: 1.0,
                    },
                    color: Color::WHITE,
                },
                DrawCommand::FillRect {
                    rect: Rect {
                        x: 1279.0,
                        y: 0.0,
                        width: 1.0,
                        height: 720.0,
                    },
                    color: Color::WHITE,
                },
            ],
        });
        assert!(
            matches!(frame.commands[0], DrawCommand::FillRect { rect, .. } if rect.y == 43.0 && rect.height == 1.0)
        );
        assert!(
            matches!(frame.commands[1], DrawCommand::FillRect { rect, .. } if rect.x == 639.0 && rect.width == 1.0)
        );
    }
}
