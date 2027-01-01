//! UI walkthrough: every control of every screen is found through AccessKit, then pressed or
//! dragged with a real pointer, and has to answer (an audio command or a change on screen).
//!
//! No OS file, sound bank, audio device or GPU is needed. Controls are only as findable as their
//! accessibility names (`modern_ui::widgets::name_button` / `name_slider`). Linux only, to keep
//! the Windows and macOS CI jobs as they are.
#![cfg(target_os = "linux")]

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use nord_gui::audio::{AudioCommand, AudioHandle};
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::screens::Screen;
use nord_gui::modern_ui::state::{BrowserScope, SettingsTab, SynthSubTab};
use nord_gui::modern_ui::{render_modern_ui, ModernUiState};
use nord_gui::os_update_panel::OsUpdatePanel;
use nord_gui::panel::Stage4PanelState;

/// Tall and wide enough that no control of the main screen is scrolled out of view.
const SIZE: Vec2 = Vec2::new(1900.0, 1400.0);
/// Rows of the Settings dialog that are in view; others are scrolled to first.
const DIALOG_VIEW: std::ops::Range<f32> = 500.0..940.0;
/// Controls of the main screen without an accessibility name: the ones painted in
/// `modern_ui/mod.rs` and `modern_ui/footer.rs`. This number may only go down.
const MAX_UNNAMED: usize = 14;

struct App {
    state: Stage4PanelState,
    modern: ModernUiState,
    audio: AudioHandle,
    rx: crossbeam_channel::Receiver<AudioCommand>,
    library: BackupLibraryState,
    os: OsUpdatePanel,
}

/// The screens walked, from the one list of screens (`modern_ui::screens`). Layouts, section
/// tabs, the banner, the toast, the drop hint and the browser's scopes add no control to the
/// ones walked here.
fn screens() -> Vec<Screen> {
    let mut all = Screen::all();
    all.retain(|s| {
        !matches!(
            s,
            Screen::Banner
                | Screen::Inline
                | Screen::Section(_)
                | Screen::Synth(SynthSubTab::OscFilter)
                | Screen::Toast
                | Screen::Drop
        ) && !matches!(s, Screen::Browser(b) if *b != BrowserScope::All)
    });
    all
}

fn harness(screen: Screen) -> Harness<'static, App> {
    let (audio, rx) = AudioHandle::new();
    let mut modern = ModernUiState::new(true);
    // The dark theme, whose geometry the recorded quiet controls belong to.
    modern.set_theme_choice(Some(false));
    screen.apply(&mut modern);
    let app = App {
        state: Stage4PanelState::default(),
        modern,
        audio,
        rx,
        library: BackupLibraryState::new(),
        os: OsUpdatePanel::with_args(None, None, &[]),
    };
    let mut h = Harness::builder().with_size(SIZE).build_state(
        |ctx, app: &mut App| {
            // A tooltip after a hover is not an answer to a click.
            ctx.style_mut(|s| s.interaction.tooltip_delay = f32::MAX);
            render_modern_ui(
                ctx,
                &mut app.state,
                &mut app.modern,
                &app.audio,
                &mut app.library,
                &mut app.os,
            );
        },
        app,
    );
    screen.request(&h.ctx);
    h.run_steps(3);
    h
}

#[derive(Debug, Clone, PartialEq)]
struct Control {
    role: Role,
    label: String,
    center: Pos2,
}

impl Control {
    fn draggable(&self) -> bool {
        // Unnamed ones include the wheels and scrollbars, which only answer to a drag.
        matches!(self.role, Role::Slider | Role::SpinButton | Role::Unknown)
    }
}

/// Every enabled button, list box, slider and unnamed clickable thing on screen, in tree order.
fn controls(h: &Harness<'_, App>) -> Vec<Control> {
    h.node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|n| {
            matches!(
                n.role(),
                Role::Button | Role::ComboBox | Role::Slider | Role::SpinButton | Role::Unknown
            ) && !n.is_disabled()
        })
        .filter_map(|n| {
            let r = n.raw_bounds()?;
            // Dialog backdrops and dialog bodies take clicks too, but are not controls.
            if r.width() > f64::from(SIZE.x) / 4.0 && r.height() > f64::from(SIZE.y) / 4.0 {
                return None;
            }
            let center = Pos2::new(((r.x0 + r.x1) / 2.0) as f32, ((r.y0 + r.y1) / 2.0) as f32);
            Some(Control {
                role: n.role(),
                label: n.label().unwrap_or_default(),
                center,
            })
        })
        .collect()
}

fn pointer(h: &mut Harness<'_, App>, pos: Pos2, pressed: Option<bool>) {
    let event = match pressed {
        None => Event::PointerMoved(pos),
        Some(pressed) => Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    };
    h.input_mut().events.push(event);
    h.step();
}

/// Scrolls the Settings content with the wheel until `c` is in view, and returns where it is now.
fn scrolled_into_view(h: &mut Harness<'_, App>, screen: Screen, c: &Control) -> Control {
    if !matches!(screen, Screen::Settings(_)) || DIALOG_VIEW.contains(&c.center.y) {
        return c.clone();
    }
    let same = |k: &Control| k.role == c.role && k.label == c.label && k.center.x == c.center.x;
    // Nearest rather than equal: two fresh instances can lay a row out a few points apart.
    let nth = controls(h)
        .iter()
        .filter(|k| same(k))
        .map(|k| (k.center.y - c.center.y).abs())
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, apart)| *apart < 8.0)
        .expect("the control is there before scrolling")
        .0;
    pointer(h, SIZE.to_pos2() * 0.5, None);
    h.input_mut().events.push(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, SIZE.y / 2.0 - c.center.y),
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
    controls(h)
        .into_iter()
        .filter(|k| same(k))
        .nth(nth)
        .expect("the control is there after scrolling")
}

/// What the user can see; commands are read separately.
fn picture(h: &Harness<'_, App>) -> String {
    format!("{:?}", h.output().shapes)
}

/// Presses (`drag` = 0) or drags a control and says whether anything answered.
fn answers(screen: Screen, c: &Control, drag: f32) -> bool {
    let mut h = harness(screen);
    let c = &scrolled_into_view(&mut h, screen, c);
    pointer(&mut h, c.center, None);
    h.run_steps(3);
    let before = picture(&h);
    let _ = h.state().rx.try_iter().count();
    pointer(&mut h, c.center, Some(true));
    let end = c.center - Vec2::new(0.0, drag);
    if drag != 0.0 {
        pointer(&mut h, end, None);
    }
    pointer(&mut h, end, Some(false));
    pointer(&mut h, c.center, None);
    h.run_steps(3);
    h.state().rx.try_iter().count() > 0 || picture(&h) != before
}

/// Buttons that open a native file dialog: never pressed, so a test run opens no window.
const NATIVE_DIALOG: &[&str] = &[
    "Select File...",
    "Select Sounds...",
    "+ Add Sounds...",
    "Select Folder...",
    "Import",
];

/// Presses that are right to change nothing, as `screen: label`.
const QUIET: &[&str] = &[
    // The theme already chosen.
    "settings System: Dark",
    // Already the selected option.
    "main: Wheels",
    "main: Osc & Filter",
    "main: FX",
    "browser: All Programs",
    "browser: All Banks",
    "browser: All",
    // Already at the value the button goes to (no device, 100 % scale, first preset).
    "settings Audio: Reset",
    "settings System: Reset",
    "settings Appearance: Current",
    "synth arp: -",
    // The finishes and label font the draft already has.
    "style editor: Arc",
    "style editor: Dot",
    "style editor: Accent bar",
    "style editor: Plain",
];

/// One unnamed control is quiet too: the selected segment of the Effects source switch
/// (`bays/effects.rs`).
const QUIET_UNNAMED_MAIN: usize = 1;

#[test]
fn main_screen_controls_have_names() {
    let unnamed: Vec<Control> = controls(&harness(Screen::Main))
        .into_iter()
        .filter(|c| c.label.is_empty() || c.role == Role::Unknown)
        .collect();
    assert!(
        unnamed.len() <= MAX_UNNAMED,
        "new controls without an accessibility name: {unnamed:#?}"
    );
}

#[test]
fn every_control_of_every_screen_answers() {
    let main = controls(&harness(Screen::Main));
    let (mut dead, mut pressed, mut used) = (Vec::new(), 0, Vec::new());
    let mut quiet_unnamed = 0;
    for screen in screens() {
        let name = screen.name();
        let mut list = controls(&harness(screen));
        // Another screen still shows the main one behind its dialog; do not press that again.
        if name != "main" {
            list.retain(|c| !main.contains(c));
        }
        for c in list {
            if NATIVE_DIALOG.contains(&c.label.as_str()) {
                continue;
            }
            // Settings tab buttons: the selected one stays as it is.
            let tab = match screen {
                Screen::Settings(t) => Some(t),
                Screen::StyleEditor => Some(SettingsTab::Appearance),
                _ => None,
            };
            if tab.is_some_and(|t| t.label() == c.label) {
                continue;
            }
            // A knob at the top of its range only moves down.
            // An unnamed control may be a button or something that only answers to a drag.
            let click = matches!(c.role, Role::Button | Role::ComboBox | Role::Unknown);
            let ok = click && answers(screen, &c, 0.0)
                || c.draggable() && (answers(screen, &c, 40.0) || answers(screen, &c, -40.0));
            pressed += 1;
            let id = format!("{name}: {}", c.label);
            if ok {
                continue;
            }
            if QUIET.contains(&id.as_str()) {
                used.push(id);
                continue;
            }
            if name == "main" && c.label.is_empty() {
                quiet_unnamed += 1;
                if quiet_unnamed <= QUIET_UNNAMED_MAIN {
                    continue;
                }
            }
            dead.push(format!("{id} ({:?} at {:?})", c.role, c.center));
        }
    }
    println!("{pressed} controls pressed");
    assert!(
        pressed > 300,
        "the walkthrough lost most controls: {pressed}"
    );
    assert!(dead.is_empty(), "controls that do nothing:\n{dead:#?}");
    let stale: Vec<_> = QUIET
        .iter()
        .filter(|q| !used.iter().any(|u| u == *q))
        .collect();
    assert!(
        stale.is_empty(),
        "QUIET entries no longer needed: {stale:?}"
    );
}
