//! The plugin window follows a text size below 100 % (issue #1779, D1793).
//!
//! The window only ever shrinks from, and grows back to, a size it already had (the anchor), so
//! `A+` cannot push it off the screen, also when the host refused the smaller size.

use super::draw::{DEFAULT_SIZE, MIN_HEIGHT, MIN_WIDTH};
use nih_plug_egui::EguiState;

type Size = (u32, u32);

/// What the follower remembers between frames.
#[derive(Debug, Default)]
pub struct WindowFollow {
    /// Text size (at most 1.0) of the last frame; `None` before the first.
    scale: Option<f32>,
    /// The window to shrink from and grow back to, with the text size it had then.
    anchor: Option<(Size, f32)>,
    /// A size asked for and not yet on screen.
    pending: Option<Size>,
}

/// The `anchor` window at text size `to`: smaller below the anchor's text size, never larger than
/// the anchor, and not below the smallest window the resize handle accepts.
pub fn scaled_window((size, at): (Size, f32), to: f32) -> Size {
    let factor = to.min(at) / at;
    let side = |v: u32, min: f32| ((v as f32 * factor).round() as u32).max((min as u32).min(v));
    (side(size.0, MIN_WIDTH), side(size.1, MIN_HEIGHT))
}

impl WindowFollow {
    /// Call once per frame with the text size in use. Returns whether a size this asked for is now
    /// on screen, which is when to store it.
    pub fn frame(&mut self, ui_scale: f32, egui_state: &EguiState) -> bool {
        let shown = egui_state.shown_size();
        let landed = self.pending == Some(shown);
        if landed {
            self.pending = None;
        }
        let scale = ui_scale.min(1.0);
        match self.scale.replace(scale) {
            // A stored text size below 100 % with the window never shrunk for it: a window still
            // at the default size shrinks now, one that already did can grow back.
            None if scale < 1.0 => {
                let full = (DEFAULT_SIZE, 1.0);
                let small = scaled_window(full, scale);
                if shown == DEFAULT_SIZE {
                    self.anchor = Some(full);
                    self.ask(small, shown, egui_state);
                } else if shown == small {
                    self.anchor = Some(full);
                }
            }
            Some(from) if (from - scale).abs() > 1e-3 => {
                if self.anchor.is_none() && scale < from {
                    self.anchor = Some((shown, from));
                }
                if let Some(anchor) = self.anchor {
                    let to = scaled_window(anchor, scale);
                    self.ask(to, shown, egui_state);
                }
            }
            _ => {}
        }
        landed
    }

    fn ask(&mut self, to: Size, shown: Size, egui_state: &EguiState) {
        if to != self.pending.unwrap_or(shown) {
            egui_state.set_requested_size(to);
            self.pending = Some(to);
        }
    }

    /// The user sized the window by hand: that is the size to work from now.
    pub fn dragged(&mut self) {
        self.anchor = None;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nih_plug::params::persist::PersistentField;
    use std::sync::Arc;

    fn window((w, h): Size) -> Arc<EguiState> {
        EguiState::from_size(w, h)
    }

    /// What the host does when it grants a request.
    fn resize(state: &Arc<EguiState>, (w, h): Size) {
        let size = Arc::into_inner(EguiState::from_size(w, h)).expect("sole owner");
        PersistentField::set(state, size);
    }

    #[test]
    fn a_smaller_text_size_shrinks_the_window_and_a_larger_one_gives_it_back() {
        let (state, mut follow) = (window((1280, 820)), WindowFollow::default());
        assert!(!follow.frame(1.0, &state));
        assert_eq!(state.requested_size(), None, "opening changes no size");
        follow.frame(1.16, &state);
        assert_eq!(
            state.requested_size(),
            None,
            "larger text stays in the window"
        );
        follow.frame(0.85, &state);
        assert_eq!(state.requested_size(), Some((1088, 697)));
        resize(&state, (1088, 697));
        assert!(follow.frame(0.85, &state), "store it now");
        assert!(!follow.frame(0.85, &state), "once");
        follow.frame(1.0, &state);
        assert_eq!(state.requested_size(), Some((1280, 820)));
    }

    #[test]
    fn a_host_that_refused_is_never_asked_for_a_larger_window() {
        let (state, mut follow) = (window((1280, 820)), WindowFollow::default());
        follow.frame(1.0, &state);
        follow.frame(0.85, &state);
        for scale in [1.0, 1.16] {
            follow.frame(scale, &state);
            assert_eq!(state.requested_size(), Some((1280, 820)));
        }
    }

    #[test]
    fn a_stored_small_text_size_shrinks_the_default_window_on_open() {
        let (state, mut follow) = (window(DEFAULT_SIZE), WindowFollow::default());
        follow.frame(0.85, &state);
        assert_eq!(state.requested_size(), Some((1088, 697)));

        // Reopened at the shrunk size: nothing to do until the text grows.
        let (state, mut follow) = (window((1088, 697)), WindowFollow::default());
        follow.frame(0.85, &state);
        assert_eq!(state.requested_size(), None);
        follow.frame(1.0, &state);
        assert_eq!(state.requested_size(), Some(DEFAULT_SIZE));

        // A size of the user's own stays, and A+ does not grow it.
        let (state, mut follow) = (window((1000, 700)), WindowFollow::default());
        follow.frame(0.85, &state);
        follow.frame(1.0, &state);
        assert_eq!(state.requested_size(), None);
    }

    #[test]
    fn a_window_sized_by_hand_is_the_new_anchor() {
        let (state, mut follow) = (window((1280, 820)), WindowFollow::default());
        follow.frame(1.0, &state);
        follow.frame(0.85, &state);
        resize(&state, (900, 600));
        follow.dragged();
        follow.frame(1.0, &state);
        assert_eq!(
            state.requested_size(),
            Some((1088, 697)),
            "the old request only"
        );
    }

    #[test]
    fn the_scaled_window_stops_at_the_minimum() {
        assert_eq!(scaled_window(((760, 540), 1.0), 0.85), (720, 520));
        assert_eq!(scaled_window(((760, 540), 1.0), 1.0), (760, 540));
        assert_eq!(
            scaled_window(((700, 500), 1.0), 0.85),
            (700, 500),
            "never grows"
        );
    }
}
