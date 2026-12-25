//! Press gestures of the baked buttons: which presses are a plain click, a hold, or a soft button.

use super::baked_buttons::send_program_action;
use super::prelude::*;
use crate::baked::BakedButton;
use egui::{Id, Response, Ui};
use nord_panel::behaviour::{Trigger, HOLD_MS};

/// The press in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    button: usize,
    since: f64,
    /// It did its work already: no click follows.
    used: bool,
}

/// What a frame of a press asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    None,
    /// The button went down.
    Down,
    /// It has been down for [`HOLD_MS`]; reported until the press is used.
    Held,
    Up,
}

/// Advances `press` for a button that is `down` at `now` (seconds).
fn step(press: &mut Option<Press>, button: usize, down: bool, now: f64) -> Step {
    match press {
        Some(p) if p.button == button => {
            if !down {
                Step::Up
            } else if !p.used && now - p.since >= f64::from(HOLD_MS) / 1000.0 {
                Step::Held
            } else {
                Step::None
            }
        }
        _ if down => {
            *press = Some(Press {
                button,
                since: now,
                used: false,
            });
            Step::Down
        }
        _ => Step::None,
    }
}

/// The hold function of a button (manual p.38 SPLIT, p.40 MST CLK, TRANSPOSE: open the page).
fn hold_action(b: &BakedButton) -> Option<&'static str> {
    match b.index {
        31 => Some("mst_clk.tap_set"),
        _ if b.split_btn => Some("split.on_set"),
        _ if b.toggle_led.as_deref() == Some("transp-top-led") => Some("transp.on_set"),
        _ => None,
    }
}

/// Runs the hold and soft-button functions of `b`; `true` when a plain click is left to dispatch.
pub(super) fn clicked(
    ui: &Ui,
    b: &BakedButton,
    resp: &Response,
    shift_key: bool,
    state: &mut Stage4PanelState,
    audio: &AudioHandle,
) -> bool {
    let id = Id::new("ndm1_baked_press");
    let mut press: Option<Press> = ui.data(|d| d.get_temp(id)).flatten();
    let before = press;
    let down = resp.is_pointer_button_down_on();
    let shift = shift_key || state.piano_ui.shift_latch;
    // Program buttons 1 to 4 under a labelled display act on press and release (manual p.44).
    let soft = b.prog_btn.filter(|n| (1..=4).contains(n)).map(|n| n as u8);
    match step(&mut press, b.index, down, ui.input(|i| i.time)) {
        Step::Down => {
            if let Some(n) = soft.filter(|_| !shift && state.program_ui.screen.has_soft_buttons()) {
                for cmd in state.edit_program(|p| p.soft_down(n)) {
                    audio.send_command(cmd);
                }
                press = press.map(|p| Press { used: true, ..p });
            }
        }
        Step::Held => {
            if let Some(action) = hold_action(b).filter(|_| !shift) {
                send_program_action(state, audio, action, Trigger::Hold);
                press = press.map(|p| Press { used: true, ..p });
            }
        }
        Step::Up => {
            press = None;
            if let Some(n) = soft {
                state.program_ui.soft_up(n);
            }
        }
        Step::None => {}
    }
    if down {
        // A hold is over without any input.
        ui.ctx().request_repaint();
    }
    if press != before {
        ui.data_mut(|d| d.insert_temp(id, press));
    }
    let used = before.is_some_and(|p| p.button == b.index && p.used);
    resp.clicked() && !used
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioHandle;
    use crate::baked::BakedPanelAssets;
    use crate::panel::bay_program::model::Screen;
    use egui::{Event, Modifiers, PointerButton};

    /// Presses button `index` for `seconds` and returns how many clicks came out.
    fn press(index: usize, seconds: f64, state: &mut Stage4PanelState) -> usize {
        let ctx = egui::Context::default();
        let button = BakedPanelAssets::get_or_load(&ctx).layout.buttons[index].clone();
        let (audio, _rx) = AudioHandle::new();
        let at = pos2(20.0, 20.0);
        let point = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let frames = [
            (0.0, vec![Event::PointerMoved(at)]),
            (0.1, vec![point(true)]),
            (0.1 + seconds * 0.5, vec![]),
            (0.1 + seconds * 0.99, vec![]),
            (0.1 + seconds, vec![point(false)]),
            (0.2 + seconds, vec![]),
        ];
        let mut clicks = 0;
        for (time, events) in frames {
            let raw = egui::RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 20.0));
                    let resp = ui.interact(rect, Id::new("b"), Sense::click());
                    clicks += usize::from(clicked(ui, &button, &resp, false, state, &audio));
                });
            });
        }
        clicks
    }

    #[test]
    fn holding_split_clock_and_transpose_opens_their_page_and_a_click_does_not() {
        for (index, screen) in [
            (30, Screen::Split),
            (31, Screen::Clock),
            (32, Screen::Transpose),
        ] {
            let mut s = Stage4PanelState::default();
            assert_eq!(press(index, 0.7, &mut s), 0, "button {index}");
            assert_eq!(s.program_ui.screen, screen);
            assert!(!s.program_ui.split.on, "a hold does not switch");

            let mut s = Stage4PanelState::default();
            assert_eq!(press(index, 0.1, &mut s), 1, "button {index}");
            assert_eq!(s.program_ui.screen, Screen::Home);
        }
    }

    #[test]
    fn a_labelled_program_button_is_a_soft_button() {
        let mut s = Stage4PanelState::default();
        s.program_ui.screen = Screen::LayerInit;
        assert_eq!(press(41, 0.1, &mut s), 0);
        assert_eq!(s.program_ui.screen, Screen::Home, "ALL was chosen");
        assert_eq!(s.program_ui.loc.slot, 0);
        assert_eq!(press(41, 0.1, &mut s), 1, "no labels: a program button");
    }
}
