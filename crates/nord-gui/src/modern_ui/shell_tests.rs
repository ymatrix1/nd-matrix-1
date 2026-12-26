//! The top bar, ribbon and footer driven through `render_modern_ui` (`#[cfg(test)]` only).

use super::{render_modern_ui, EffectiveLayout, LayoutMode, ModernUiState};
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::library::BackupLibraryState;
use crate::os_update_panel::OsUpdatePanel;
use crate::panel::Stage4PanelState;
use egui::{Event, Modifiers, Pos2, Rect, Vec2};

struct App {
    ctx: egui::Context,
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    library: BackupLibraryState,
    os: OsUpdatePanel,
    size: Vec2,
    time: f64,
    shapes: Vec<egui::Shape>,
}

fn flatten(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
        s => out.push(s.clone()),
    }
}

impl App {
    fn new(w: f32, h: f32) -> Self {
        let (audio, rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        modern.setup_wizard_open = false;
        modern.setup_banner_dismissed = true;
        let mut app = Self {
            ctx: egui::Context::default(),
            state: Stage4PanelState::default(),
            modern,
            audio,
            rx,
            library: BackupLibraryState::new(),
            os: OsUpdatePanel::with_args(None, None, &[]),
            size: Vec2::new(w, h),
            time: 0.0,
            shapes: Vec::new(),
        };
        for _ in 0..3 {
            app.frame(vec![]);
        }
        app
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let ctx = self.ctx.clone();
        let out = ctx.run(raw, |ctx| {
            render_modern_ui(
                ctx,
                &mut self.state,
                &mut self.modern,
                &self.audio,
                &mut self.library,
                &mut self.os,
            )
        });
        self.shapes.clear();
        for s in &out.shapes {
            flatten(&s.shape, &mut self.shapes);
        }
    }

    fn text(&self, label: &str) -> Rect {
        self.shapes
            .iter()
            .find_map(|s| match s {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label:?} on screen"))
    }

    fn click_at(&mut self, p: Pos2) {
        let button = |pressed| Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
    }

    fn click(&mut self, label: &str) {
        let p = self.text(label).center();
        self.click_at(p);
    }
}

#[test]
fn the_panic_button_panics_the_engine() {
    let mut app = App::new(1600.0, 950.0);
    app.rx.try_iter().for_each(drop);
    app.click("!");
    assert!(app
        .rx
        .try_iter()
        .any(|c| matches!(c, AudioCommand::Program(ProgramEdit::Panic))));
}

#[test]
fn the_top_bar_stays_on_screen_in_narrow_windows() {
    for (w, h) in [
        (720.0, 520.0),
        (900.0, 700.0),
        (914.0, 514.0),
        (1280.0, 720.0),
    ] {
        let app = App::new(w, h);
        for label in ["!", "Setup", "A+", "Auto", "TAP"] {
            let r = app.text(label);
            assert!(
                r.left() >= 0.0 && r.right() <= w,
                "{label} at {w}x{h}: {r:?}"
            );
        }
    }
}

#[test]
fn auto_layout_goes_inline_only_when_the_four_bays_fit() {
    assert_eq!(LayoutMode::Auto.effective(1920.0), EffectiveLayout::Stacked);
    assert_eq!(LayoutMode::Auto.effective(2560.0), EffectiveLayout::Inline);
}

#[test]
fn a_click_on_the_xy_pad_does_not_leave_the_pitch_bent() {
    let mut app = App::new(1600.0, 950.0);
    app.click("XY Pad");
    let corner = app.text("MOD 0%").left_top();
    app.click_at(corner + Vec2::new(150.0, 30.0));
    assert_eq!(app.state.pitch_stick, 0.0);
    assert!(
        app.state.mod_wheel > 0.0,
        "the mod wheel stays where clicked"
    );
}

#[test]
fn no_morph_pill_shows_a_level_at_rest() {
    let app = App::new(1600.0, 950.0);
    let bars = app.shapes.iter().filter(|s| {
        matches!(s, egui::Shape::Rect(r)
            if r.fill == super::theme::ACCENT_MORPH && r.rect.height() == 3.0)
    });
    assert_eq!(bars.count(), 0);
}

#[test]
fn the_transpose_chip_includes_the_programs_transpose() {
    let mut app = App::new(1600.0, 950.0);
    let mut prog = nord_core::cbin::ProgramDecoded::default();
    prog.global.transpose_enabled = true;
    prog.global.transpose = 3;
    app.state.apply_program(&prog);
    app.frame(vec![]);
    app.text("+3 st");
}

#[test]
fn a_firmware_message_is_painted_as_the_footer_toast() {
    let mut app = App::new(1600.0, 950.0);
    app.state.program_ui.set_message("Piano not found");
    app.frame(vec![]);
    app.frame(vec![]);
    let toast = app.text("Piano not found");
    assert!(toast.right() <= 1600.0 && toast.bottom() <= 950.0);
    assert!(app.state.program_ui.message.is_none());
}
