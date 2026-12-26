//! The firmware's messages (`Piano not found`, `Sample not found`, `Please wait...`, `Pasted`,
//! ...) in the Modern UI. The Program area raises them in `program_ui.message` for its OLED; here
//! they become the footer toast.

use crate::modern_ui::state::ModernUiState;
use crate::panel::Stage4PanelState;

/// Moves a waiting message to the toast.
///
/// The message is taken: the Modern UI never runs `ProgramUi::begin_frame`, so nothing else would
/// take it down, and the toast has its own lifetime. A library load error shown this frame is kept
/// behind the message.
pub(crate) fn show_program_message(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    now: f64,
) {
    let Some((mut text, _)) = state.program_ui.message.take() else {
        return;
    };
    if let Some(error) = modern.active_toast(now).filter(|t| t.starts_with("Error:")) {
        text = format!("{text} | {error}");
    }
    modern.show_toast(text, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_moves_to_the_toast_once() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(false);
        show_program_message(&mut state, &mut modern, 1.0);
        assert_eq!(modern.active_toast(1.0), None, "nothing to show");
        state.program_ui.set_message("Piano not found");
        show_program_message(&mut state, &mut modern, 1.0);
        assert_eq!(modern.active_toast(1.0), Some("Piano not found"));
        assert!(state.program_ui.message.is_none());
        // The toast expires by itself and is not raised again.
        show_program_message(&mut state, &mut modern, 10.0);
        assert_eq!(modern.active_toast(10.0), None);
    }

    #[test]
    fn a_load_error_stays_behind_the_message() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(false);
        modern.toast_load_errors(&mut vec!["no file".into()], 1.0);
        state.program_ui.set_message("Sample not found");
        show_program_message(&mut state, &mut modern, 1.0);
        assert_eq!(
            modern.active_toast(1.0),
            Some("Sample not found | Error: no file")
        );
    }
}
