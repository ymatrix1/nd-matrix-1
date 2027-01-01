//! Renders every screen of `modern_ui::screens` and reads its controls, texts and painted
//! boxes, for the geometry rules of `tests/ux_consistency.rs`.

use egui::accesskit::Role;
use egui::{Color32, Pos2, Rect, Shape, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use nord_gui::audio::audio_devices::{audio_devices, AudioDeviceChoice};
use nord_gui::audio::midi_ports::{midi_ports, MidiChoice};
use nord_gui::audio::AudioHandle;
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::components::{classes, Class};
use nord_gui::modern_ui::screens::Screen;
use nord_gui::modern_ui::theme::apply_modern_visuals_mode;
use nord_gui::modern_ui::{render_modern_ui, ModernUiState};
use nord_gui::os_update_panel::OsUpdatePanel;
use nord_gui::panel::Stage4PanelState;

/// The window sizes: two usual widths, and the larger one at the large text size (the UI scale
/// slider's maximum, `zoom`), where the same window holds fewer points.
pub const VIEWS: [View; 3] = [
    View {
        name: "1280",
        pixels: 1280.0,
        zoom: 1.0,
    },
    View {
        name: "1920",
        pixels: 1920.0,
        zoom: 1.0,
    },
    View {
        name: "1512 zoom 140%",
        pixels: 1512.0,
        zoom: 1.4,
    },
];
/// Tall enough that no bay of the main screen is scrolled under the footer.
const TALL: f32 = 1600.0;

#[derive(Debug, Clone, Copy)]
pub struct View {
    pub name: &'static str,
    pub pixels: f32,
    pub zoom: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub role: Role,
    pub label: String,
    /// The whole hit area.
    pub rect: Rect,
    /// The painted box, when the control paints one; else `rect`.
    pub face: Rect,
    /// Whether words are painted on the face.
    pub worded: bool,
    pub class: Option<Class>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub text: String,
    pub rect: Rect,
    pub clip: Rect,
}

pub struct Shot {
    pub screen: Screen,
    pub light: bool,
    pub view: View,
    /// Scroll page of a dialog, from 0.
    pub page: usize,
    pub width: f32,
    pub controls: Vec<Control>,
    pub texts: Vec<Text>,
}

impl Shot {
    pub fn at(&self) -> String {
        format!(
            "{} {} {} page {}",
            self.screen.name(),
            if self.light { "light" } else { "dark" },
            self.view.name,
            self.page
        )
    }
}

/// The standalone app with audio devices and MIDI ports, so that every card is there.
fn handle() -> AudioHandle {
    let (mut audio, _rx) = AudioHandle::new();
    let (devices, worker) = audio_devices();
    worker.publish(
        vec!["Built-in Output".into(), "USB Interface".into()],
        AudioDeviceChoice::SystemDefault,
        Some("Built-in Output".into()),
        String::new(),
    );
    audio.set_audio_devices(devices);
    for out in [false, true] {
        let (ports, worker) = midi_ports();
        worker.publish(
            vec!["USB MIDI Keyboard".into()],
            MidiChoice::First,
            Some("USB MIDI Keyboard".into()),
            String::new(),
        );
        if out {
            audio.set_midi_out_ports(ports);
        } else {
            audio.set_midi_ports(ports);
        }
    }
    audio
}

fn flatten<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
        s => out.push(s),
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.75
}

fn read(h: &Harness<'_>, screen: Screen, light: bool, view: View, page: usize) -> Shot {
    let width = h.ctx.screen_rect().width();
    let whole = Rect::from_min_size(Pos2::ZERO, h.ctx.screen_rect().size());
    // Shapes of the screen itself: for a dialog, what is painted above its dimmed backdrop.
    let mut boxes = Vec::new();
    let mut texts = Vec::new();
    // every painted box and text with its clip rectangle
    let mut shapes: Vec<(Rect, Rect)> = Vec::new();
    let covering = screen.is_dialog() || screen == Screen::Drop;
    for clipped in &h.output().shapes {
        let mut flat = Vec::new();
        flatten(&clipped.shape, &mut flat);
        for s in flat {
            match s {
                Shape::Rect(r) => {
                    let dim = r.rect.width() >= whole.width() - 1.0
                        && r.rect.height() >= whole.height() - 1.0
                        && r.fill != Color32::TRANSPARENT
                        && r.fill.a() < 255;
                    if covering && dim {
                        boxes.clear();
                        texts.clear();
                        shapes.clear();
                    } else if r.fill != Color32::TRANSPARENT || r.stroke.width > 0.0 {
                        boxes.push(r.rect);
                        shapes.push((r.rect, clipped.clip_rect));
                    }
                }
                Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                    // the glyphs: in a wrapped row the galley's own box starts at the row
                    let rect = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                    shapes.push((rect, clipped.clip_rect));
                    // a line scrolled half out of its pane is read on another page
                    let clip = clipped.clip_rect;
                    // the same half point the cut-text rule allows, so the two agree
                    let whole_line =
                        rect.top() >= clip.top() - 0.5 && rect.bottom() <= clip.bottom() + 0.5;
                    if whole_line || !covering && clip.intersects(rect) {
                        texts.push(Text {
                            text: t.galley.text().to_owned(),
                            rect,
                            clip,
                        });
                    }
                }
                // knobs and faders paint circles and paths
                s => shapes.push((s.visual_bounding_rect(), clipped.clip_rect)),
            }
        }
    }
    let classed: Vec<(Rect, Class)> = classes(&h.ctx)
        .into_iter()
        .filter_map(|(id, class)| Some((h.ctx.read_response(id)?.rect, class)))
        .collect();
    // a dialog's controls are those inside its window; the drop hint has none
    let window = match screen {
        Screen::Setup => Some("modern_setup_wizard"),
        Screen::Browser(_) => Some("modern_preset_browser"),
        Screen::Save => Some("modern_save_modal"),
        Screen::Settings(_) | Screen::StyleEditor => Some("modern_settings_drawer"),
        Screen::MemoryProtect => Some("modern_memory_protect_dialog"),
        Screen::Drop => Some("none"),
        _ => None,
    }
    .map(|id| {
        h.ctx
            .memory(|m| m.area_rect(egui::Id::new(id)))
            .unwrap_or(Rect::NOTHING)
    });
    let controls = h
        .node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|n| {
            matches!(
                n.role(),
                Role::Button
                    | Role::ComboBox
                    | Role::Slider
                    | Role::SpinButton
                    | Role::CheckBox
                    | Role::ColorWell
                    | Role::RadioButton
                    | Role::TextInput
                    | Role::MultilineTextInput
            )
        })
        .filter_map(|n| {
            let b = n.raw_bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            );
            let role = n.role();
            // Shown: its own box (else anything it paints) is there, and no part of the
            // control is scrolled out of the pane it is in.
            let own = |(s, _): &&(Rect, Rect)| {
                close(s.left(), rect.left()) && close(s.right(), rect.right())
            };
            let inside = |(s, _): &&(Rect, Rect)| {
                rect.expand(0.75).contains(s.center()) && s.width() <= rect.width() + 12.0
            };
            let boxed = !matches!(role, Role::Slider | Role::CheckBox | Role::TextInput);
            // a frameless control paints no box of its own, only its words or its icon
            let framed = shapes.iter().filter(inside).any(|s| own(&s));
            let pane = shapes
                .iter()
                .filter(inside)
                .filter(|s| {
                    !boxed || !covering || !framed || own(s) || role == Role::MultilineTextInput
                })
                .map(|(_, clip)| *clip)
                .min_by(|a, b| a.area().total_cmp(&b.area()))?;
            let cut = rect.top() < pane.top() - 0.75 || rect.bottom() > pane.bottom() + 0.75;
            if cut || window.is_some_and(|w| !w.expand(0.75).contains(rect.center())) {
                return None;
            }
            let field = matches!(role, Role::TextInput | Role::MultilineTextInput);
            let face = if field {
                // the text area is inside the field's frame
                boxes
                    .iter()
                    .filter(|b| b.expand(0.75).contains_rect(rect))
                    .min_by(|a, b| a.area().total_cmp(&b.area()))
                    .copied()
            } else {
                boxes
                    .iter()
                    .filter(|b| {
                        close(b.left(), rect.left())
                            && close(b.right(), rect.right())
                            && rect.expand(0.75).contains_rect(**b)
                    })
                    .max_by(|a, b| a.height().total_cmp(&b.height()))
                    .copied()
            }
            .unwrap_or(rect);
            let worded = field
                || texts
                    .iter()
                    .any(|t| face.expand(0.75).contains(t.rect.center()));
            let class = classed
                .iter()
                .find(|(r, _)| close(r.left(), rect.left()) && close(r.top(), rect.top()))
                .map(|(_, c)| *c);
            Some(Control {
                role,
                label: n.label().unwrap_or_default(),
                rect,
                face,
                worded,
                class,
            })
        })
        .collect();
    Shot {
        screen,
        light,
        view,
        page,
        width,
        controls,
        texts,
    }
}

/// Every scroll page of `screen` (one page for a screen that does not scroll).
fn shoot(screen: Screen, light: bool, view: View) -> Vec<Shot> {
    let audio = handle();
    let mut modern = ModernUiState::new(true);
    modern.set_theme_choice(Some(light));
    modern.persist_paths = false;
    screen.apply(&mut modern);
    let mut state = Stage4PanelState::default();
    let mut library = BackupLibraryState::new();
    let mut os = OsUpdatePanel::with_args(None, None, &[]);
    // the Inline layout scrolls sideways by design: check it where its four bays fit
    let width = match screen {
        Screen::Inline => 2400.0,
        _ => view.pixels / view.zoom,
    };
    let mut h = Harness::builder()
        .with_size(Vec2::new(width, TALL))
        .with_pixels_per_point(view.zoom)
        .build(move |ctx| {
            apply_modern_visuals_mode(ctx, light);
            ctx.style_mut(|s| s.interaction.tooltip_delay = f32::MAX);
            render_modern_ui(ctx, &mut state, &mut modern, &audio, &mut library, &mut os);
        });
    if screen == Screen::Drop {
        h.input_mut().hovered_files = vec![egui::HoveredFile::default()];
    }
    screen.request(&h.ctx);
    h.run_steps(4);
    let mut pages = vec![read(&h, screen, light, view, 0)];
    while screen.is_dialog() && pages.len() < 12 {
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(Pos2::new(
                width * 0.55,
                TALL * 0.5,
            )));
        h.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -250.0),
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(30);
        h.input_mut().events.push(egui::Event::PointerGone);
        h.run_steps(2);
        let next = read(&h, screen, light, view, pages.len());
        let last = &pages[pages.len() - 1];
        if next.texts == last.texts && next.controls == last.controls {
            break;
        }
        pages.push(next);
    }
    pages
}

/// Every screen in both themes at every view. A dialog's controls leave out those of the main
/// screen behind it. One thread: the theme is a global of the process.
pub fn all() -> &'static [Shot] {
    static ALL: std::sync::OnceLock<Vec<Shot>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Vec::new();
        for light in [false, true] {
            for view in VIEWS {
                let behind = shoot(Screen::Main, light, view).remove(0).controls;
                for screen in Screen::all() {
                    let mut pages = shoot(screen, light, view);
                    if screen.is_dialog() {
                        for p in &mut pages {
                            p.controls.retain(|c| {
                                !behind.iter().any(|b| {
                                    b.label == c.label
                                        && b.role == c.role
                                        && close(b.rect.left(), c.rect.left())
                                        && close(b.rect.top(), c.rect.top())
                                })
                            });
                        }
                    }
                    all.extend(pages);
                }
            }
        }
        all
    })
}
