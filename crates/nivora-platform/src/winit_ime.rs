//! Optional winit 0.30 text/IME adapter. The application still owns the window.
use crate::{ImeRequest, TextInputEvent as Text, TextMotion};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, WindowEvent},
    keyboard::{Key, ModifiersState, NamedKey},
    window::Window,
};

#[derive(Default)]
pub struct WinitIme {
    target: Option<(usize, usize)>,
    composing: bool,
    modifiers: ModifiersState,
}
#[derive(Default)]
pub struct TextResponse {
    pub consumed: bool,
    pub event: Option<Text>,
}
impl WinitIme {
    /// Call after layout/focus changes. Scale maps UI logical units to window pixels.
    pub fn sync(&mut self, window: &Window, request: Option<ImeRequest>, scale: f32) {
        let target = request.map(|request| request.target);
        if target != self.target {
            if self.target.is_some() {
                window.set_ime_allowed(false);
            }
            if target.is_some() {
                window.set_ime_allowed(true);
            }
            self.target = target;
            self.composing = false;
        }
        if let Some(request) = request {
            let r = request.cursor;
            let scale = if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            };
            window.set_ime_cursor_area(
                PhysicalPosition::new(f64::from(r.x * scale), f64::from(r.y * scale)),
                PhysicalSize::new(
                    f64::from((r.width * scale).max(1.0)),
                    f64::from((r.height * scale).max(1.0)),
                ),
            );
        }
    }
    /// When `consumed` is true, do not also dispatch this event as navigation.
    pub fn event(&mut self, event: &WindowEvent) -> TextResponse {
        if let WindowEvent::ModifiersChanged(modifiers) = event {
            self.modifiers = modifiers.state();
            return TextResponse::default();
        }
        if self.target.is_none() {
            return TextResponse::default();
        }
        let output = match event {
            WindowEvent::Focused(false) => {
                self.composing = false;
                self.modifiers = ModifiersState::default();
                Some(Text::Cancel)
            }
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => {
                self.composing = !text.is_empty();
                Some(Text::Preedit {
                    text: text.clone(),
                    cursor: *cursor,
                })
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.composing = false;
                Some(Text::Commit(text.clone()))
            }
            WindowEvent::Ime(Ime::Disabled) => {
                self.composing = false;
                Some(Text::Cancel)
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.logical_key == Key::Named(NamedKey::Process) || self.composing {
                    return TextResponse {
                        consumed: true,
                        event: None,
                    };
                }
                if event.state != ElementState::Pressed {
                    return TextResponse::default();
                }
                let command = if cfg!(target_os = "macos") {
                    self.modifiers.super_key()
                } else {
                    self.modifiers.control_key()
                };
                let select = self.modifiers.shift_key();
                match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => Some(Text::Backspace),
                    Key::Named(NamedKey::Delete) => Some(Text::Delete),
                    Key::Named(NamedKey::ArrowLeft) => Some(Text::Move {
                        motion: TextMotion::Left,
                        select,
                    }),
                    Key::Named(NamedKey::ArrowRight) => Some(Text::Move {
                        motion: TextMotion::Right,
                        select,
                    }),
                    Key::Named(NamedKey::Home) => Some(Text::Move {
                        motion: TextMotion::Home,
                        select,
                    }),
                    Key::Named(NamedKey::End) => Some(Text::Move {
                        motion: TextMotion::End,
                        select,
                    }),
                    Key::Named(NamedKey::Enter) => Some(Text::Submit),
                    Key::Named(NamedKey::Escape) => Some(Text::Cancel),
                    Key::Character(text) if command && text.eq_ignore_ascii_case("a") => {
                        Some(Text::SelectAll)
                    }
                    _ if !command && !self.modifiers.super_key() => event
                        .text
                        .as_ref()
                        .filter(|s| s.chars().any(|c| !c.is_control()))
                        .map(|text| Text::Insert(text.to_string())),
                    _ => None,
                }
            }
            _ => None,
        };
        TextResponse {
            consumed: output.is_some()
                && matches!(
                    event,
                    WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_)
                ),
            event: output,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_loss_cancels_composition_without_swallowing_host_cleanup() {
        let mut ime = WinitIme {
            target: Some((1, 1)),
            composing: true,
            modifiers: ModifiersState::CONTROL,
        };
        let response = ime.event(&WindowEvent::Focused(false));
        assert_eq!(response.event, Some(Text::Cancel));
        assert!(!response.consumed);
        assert!(!ime.composing);
        assert!(ime.modifiers.is_empty());
    }

    #[test]
    fn preedit_and_commit_are_forwarded_only_with_an_active_input() {
        let mut ime = WinitIme::default();
        let preedit = WindowEvent::Ime(Ime::Preedit("拼音".into(), Some((0, 6))));
        assert!(ime.event(&preedit).event.is_none());
        ime.target = Some((1, 1));
        let response = ime.event(&preedit);
        assert!(response.consumed);
        assert!(ime.composing);
        assert_eq!(
            response.event,
            Some(Text::Preedit {
                text: "拼音".into(),
                cursor: Some((0, 6))
            })
        );
        let response = ime.event(&WindowEvent::Ime(Ime::Commit("中文".into())));
        assert_eq!(response.event, Some(Text::Commit("中文".into())));
        assert!(response.consumed);
        assert!(!ime.composing);
    }
}
