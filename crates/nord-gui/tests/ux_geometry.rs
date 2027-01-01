//! Geometry of the Modern UI, read from AccessKit and the painted shapes at several window sizes:
//! no control covers another, rows and columns line up, heights are consistent, text stays inside
//! its clip rectangle, small hit targets are listed, and the control rectangles match a snapshot.
//!
//! Linux only, like `ux_walkthrough.rs` (egui_kittest is a Linux dev dependency).
#![cfg(target_os = "linux")]

use egui::accesskit::Role;
use egui::{Rect, Shape, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use nord_gui::audio::AudioHandle;
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::state::{LayoutMode, SectionTab, SettingsTab, SynthSubTab};
use nord_gui::modern_ui::theme::skin::user::UserStyle;
use nord_gui::modern_ui::theme::tokens;
use nord_gui::modern_ui::theme::{bg_surface, skin};
use nord_gui::modern_ui::{apply_modern_visuals, render_modern_ui, ModernUiState};
use nord_gui::os_update_panel::OsUpdatePanel;
use nord_gui::panel::Stage4PanelState;
use std::fmt::Write;

/// Window widths checked; the height is tall enough that no bay is scrolled under the footer.
const WIDTHS: [f32; 4] = [1280.0, 1512.0, 1728.0, 1920.0];
const TALL: f32 = 1600.0;
/// WCAG 2.2 success criterion 2.5.8, in points.
const MIN_TARGET: f32 = 24.0;
/// How far two centre lines or edges of one row may differ.
const TOLERANCE: f32 = 0.5;

#[derive(Debug, Clone)]
struct Control {
    label: String,
    rect: Rect,
}

struct Screen {
    controls: Vec<Control>,
    /// Every painted text with its clip rectangle.
    texts: Vec<(String, Rect, Rect)>,
    /// Section cards: painted rectangles with the card corner radius.
    cards: Vec<Rect>,
    /// Inset panels and scopes inside the cards.
    panels: Vec<Rect>,
    /// Outlined control faces (chip and select pills).
    faces: Vec<Rect>,
    width: f32,
}

fn flatten<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
        s => out.push(s),
    }
}

fn screen(width: f32, set: impl Fn(&mut ModernUiState)) -> Screen {
    window(width, TALL, set)
}

fn window(width: f32, height: f32, set: impl Fn(&mut ModernUiState)) -> Screen {
    loaded(width, height, set, |_| {})
}

/// [`window`] with the panel state set as a loaded program leaves it.
fn loaded(
    width: f32,
    height: f32,
    set: impl Fn(&mut ModernUiState),
    program: impl Fn(&mut Stage4PanelState),
) -> Screen {
    let style = skin::active();
    let (audio, _rx) = AudioHandle::new();
    let mut modern = ModernUiState::new(true);
    // The frames are found by the dark theme's colours.
    modern.set_theme_choice(Some(false));
    modern.setup_wizard_open = false;
    modern.ui_style = style.id.to_string();
    set(&mut modern);
    let mut state = Stage4PanelState::default();
    program(&mut state);
    let mut library = BackupLibraryState::new();
    let mut os = OsUpdatePanel::with_args(None, None, &[]);
    let mut h = Harness::builder()
        .with_size(Vec2::new(width, height))
        .build(move |ctx| {
            // the theme the app applies at start: its spacing and type are part of the layout
            apply_modern_visuals(ctx);
            render_modern_ui(ctx, &mut state, &mut modern, &audio, &mut library, &mut os);
        });
    h.run_steps(4);
    let controls = h
        .node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|n| {
            matches!(
                n.role(),
                Role::Button | Role::ComboBox | Role::Slider | Role::SpinButton | Role::ColorWell
            )
        })
        .filter_map(|n| {
            let r = n.raw_bounds()?;
            Some(Control {
                label: n.label().unwrap_or_default(),
                rect: Rect::from_min_max(
                    egui::pos2(r.x0 as f32, r.y0 as f32),
                    egui::pos2(r.x1 as f32, r.y1 as f32),
                ),
            })
        })
        .collect();
    let mut texts = Vec::new();
    let mut cards = Vec::new();
    let mut panels = Vec::new();
    let mut faces = Vec::new();
    for clipped in &h.output().shapes {
        let mut flat = Vec::new();
        flatten(&clipped.shape, &mut flat);
        for s in flat {
            if let Shape::Rect(r) = s {
                if r.corner_radius.nw == style.radius(5)
                    && r.stroke.width > 0.0
                    && r.rect.height() < 30.0
                {
                    faces.push(r.rect)
                }
            }
            match s {
                Shape::Text(t) => texts.push((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                    clipped.clip_rect,
                )),
                Shape::Rect(r)
                    if r.fill == bg_surface()
                        && r.corner_radius.nw == style.radius(9)
                        && r.rect.width() > 300.0 =>
                {
                    cards.push(r.rect)
                }
                Shape::Rect(r)
                    if r.fill != bg_surface()
                        && [style.radius(5), style.radius(6)].contains(&r.corner_radius.nw)
                        && r.rect.width() > 250.0
                        && r.rect.height() > 30.0 =>
                {
                    panels.push(r.rect)
                }
                _ => {}
            }
        }
    }
    Screen {
        controls,
        texts,
        cards,
        panels,
        faces,
        width,
    }
}

impl Screen {
    fn all(&self, label: &str) -> Vec<Rect> {
        self.controls
            .iter()
            .filter(|c| c.label == label)
            .map(|c| c.rect)
            .collect()
    }

    fn one(&self, label: &str) -> Rect {
        *self
            .all(label)
            .first()
            .unwrap_or_else(|| panic!("no control {label:?} at {}", self.width))
    }

    fn text(&self, text: &str) -> Rect {
        self.texts
            .iter()
            .find(|t| t.0 == text)
            .unwrap_or_else(|| panic!("no text {text:?} at {}", self.width))
            .1
    }

    /// The named controls share one centre line and, when `height` is given, that height.
    fn row(&self, labels: &[&str], height: Option<f32>) {
        let first = self.one(labels[0]);
        for label in labels {
            let r = self.one(label);
            assert!(
                (r.center().y - first.center().y).abs() <= TOLERANCE,
                "{} wide: {label} centre {} and {} centre {}",
                self.width,
                r.center().y,
                labels[0],
                first.center().y
            );
            if let Some(h) = height {
                assert!(
                    (r.height() - h).abs() <= TOLERANCE,
                    "{} wide: {label} is {} high, not {h}",
                    self.width,
                    r.height()
                );
            }
        }
    }
}

/// The screens the generic checks run on.
fn screens() -> Vec<(&'static str, Screen)> {
    let mut all = Vec::new();
    for width in WIDTHS {
        all.push(("auto", screen(width, |_| {})));
    }
    all.push((
        "tabs synth env",
        screen(1280.0, |m| {
            m.layout = LayoutMode::Compact;
            m.active_section_tab = SectionTab::Synth;
            m.synth_sub_tab = SynthSubTab::EnvLfo;
        }),
    ));
    all.push((
        "tabs synth arp",
        screen(1280.0, |m| {
            m.layout = LayoutMode::Compact;
            m.active_section_tab = SectionTab::Synth;
            m.synth_sub_tab = SynthSubTab::ArpGate;
        }),
    ));
    all.push(("inline", screen(2400.0, |m| m.layout = LayoutMode::Inline)));
    all
}

#[test]
fn no_control_covers_another_or_leaves_the_window() {
    for (name, s) in screens() {
        for (i, a) in s.controls.iter().enumerate() {
            assert!(
                a.rect.left() >= -TOLERANCE && a.rect.right() <= s.width + TOLERANCE,
                "{name} {}: {a:?} leaves the window",
                s.width
            );
            for b in &s.controls[i + 1..] {
                let both = a.rect.intersect(b.rect);
                assert!(
                    both.width() <= TOLERANCE || both.height() <= TOLERANCE,
                    "{name} {}: {a:?} covers {b:?}",
                    s.width
                );
            }
        }
    }
}

#[test]
fn no_text_is_cut_by_its_container() {
    for (name, s) in screens() {
        for (text, rect, clip) in &s.texts {
            assert!(
                rect.left() >= clip.left() - TOLERANCE && rect.right() <= clip.right() + TOLERANCE,
                "{name} {}: {text:?} {rect:?} cut by {clip:?}",
                s.width
            );
        }
    }
}

#[test]
fn the_bars_and_headers_share_one_centre_line_and_height() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let top = [
            "Previous", "Favorite", "Next", "+ New", "Save", "Undo", "Setup", "Theme", "Settings",
            "!",
        ];
        s.row(&top, Some(24.0));
        s.row(
            &["Previous", "TAP", "PED", "Auto", "Tabs", "A-", "A+", "Knob"],
            None,
        );
        let ribbon = [
            "Mod Wheel",
            "Aftertouch",
            "Ctrl Pedal",
            "CLEAR",
            "I",
            "II",
            "C4",
        ];
        s.row(&ribbon, None);
        for caption in ["MORPH", "SCENE", "SPLIT", "TRANSP"] {
            let y = s.text(caption).center().y;
            let pill = s.one("CLEAR").center().y;
            assert!(
                (y - pill).abs() <= 1.0,
                "{width}: {caption} {y}, CLEAR {pill}"
            );
        }
        s.row(&["B3 Classic", "Init", "S", "FX"], Some(22.0));
    }
}

#[test]
fn organ_captions_and_chips_form_columns() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let column = s.one("B3").left();
        for first in ["Slow", "A", "On"] {
            // `A` is also the layer letter: take the chip in the caption's row.
            let x = s
                .all(first)
                .iter()
                .map(|r| r.left())
                .find(|x| (x - column).abs() <= TOLERANCE);
            assert!(x.is_some(), "{width}: {first} does not start at {column}");
        }
        for (caption, chip) in [
            ("MODEL", "B3"),
            ("ROTARY", "Slow"),
            ("VIB/CHOR", "V1"),
            ("PERCUSSION", "On"),
        ] {
            let (text, chip_rect) = (s.text(caption), s.one(chip));
            assert!(
                (text.center().y - chip_rect.center().y).abs() <= 1.0,
                "{width}: {caption} {text:?} off the line of {chip} {chip_rect:?}"
            );
            assert!(text.right() < chip_rect.left(), "{width}: {caption}");
        }
        // The Rotary chips are two lines in the chip column; a third line would push the Synth
        // bay out of the plugin window.
        s.row(&["Slow", "Fast", "Stop Mode"], None);
        s.row(&["Organ", "Mic Wide"], None);
        assert!(
            (s.one("Organ").left() - column).abs() <= TOLERANCE,
            "{width}"
        );
        // Drive sits beside the two rows it belongs to, centred on the pair.
        let (drive, model, rotary) = (s.one("Drive"), s.one("B3"), s.one("Slow"));
        assert!(drive.center().y >= model.top() && drive.center().y <= rotary.bottom());
        assert!(drive.left() > s.one("Pipe 2").right(), "{width}");
    }
}

#[test]
fn effect_knobs_of_one_card_row_line_up() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        s.row(&["Fdbk", "Mix", "Low", "Mid", "High", "Drv"], Some(24.0));
        s.row(&["Rate", "Amt"], Some(24.0));
    }
}

#[test]
fn bays_of_one_row_end_at_the_same_height() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        assert_eq!(s.cards.len(), 4, "{width}: {:?}", s.cards);
        for pair in s.cards.chunks(2) {
            assert!(
                (pair[0].top() - pair[1].top()).abs() <= TOLERANCE
                    && (pair[0].bottom() - pair[1].bottom()).abs() <= TOLERANCE,
                "{width}: {pair:?}"
            );
        }
    }
}

/// The whole-window pixel grid: cards, bars and strips share their edges and gaps.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.05
}

#[test]
fn cards_share_one_margin_and_one_gutter() {
    /// Space between two cards, and between a card and the window side.
    const GUTTER: f32 = 10.0;
    const MARGIN: f32 = 11.0;
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let [organ, piano, synth, effects] = s.cards[..] else {
            panic!("{width}: {:?}", s.cards)
        };
        for (left, right) in [(organ, piano), (synth, effects)] {
            assert!(same(left.left(), MARGIN), "{width}: {left:?}");
            assert!(same(right.right(), width - MARGIN), "{width}: {right:?}");
            assert!(
                same(right.left() - left.right(), GUTTER),
                "{width}: {left:?} {right:?}"
            );
        }
        assert!(
            same(synth.top() - organ.bottom(), GUTTER),
            "{width}: {organ:?} {synth:?}"
        );
        for card in &s.cards {
            for edge in [card.left(), card.top(), card.right(), card.bottom()] {
                assert!(same(edge, edge.round()), "{width}: {card:?} between points");
            }
        }
    }
}

#[test]
fn the_right_ends_of_the_bars_line_up() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let edge = s.one("!").right();
        for label in ["Close", "Open Quick Setup", "CLEAR"] {
            assert!(s.one(label).right() <= edge + 0.05, "{width}: {label}");
        }
        // the banner's dismiss button (the organ rotary also has a `Close` chip)
        let dismiss = s
            .all("Close")
            .into_iter()
            .map(|r| r.right())
            .fold(0.0, f32::max);
        assert!(
            same(dismiss, edge),
            "{width}: dismiss {dismiss}, bar {edge}"
        );
    }
}

#[test]
fn layer_columns_are_centred_and_the_bays_share_a_content_edge() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let powers = s.all("Layer power");
        let faders = s.all("Level");
        assert_eq!((powers.len(), faders.len()), (5, 5), "{width}");
        for (power, fader) in powers.iter().zip(&faders) {
            assert!(
                same(power.center().x, fader.center().x),
                "{width}: {power:?} {fader:?}"
            );
        }
        // The content column beside the layer strip starts at one x in the Organ and Synth bays.
        let [organ, _, synth, _] = s.cards[..] else {
            panic!("{width}: {:?}", s.cards)
        };
        let column = |card: Rect| {
            s.panels
                .iter()
                .filter(|p| card.contains_rect(**p))
                .map(|p| p.left() - card.left())
                .fold(f32::MAX, f32::min)
        };
        assert!(
            same(column(organ), column(synth)),
            "{width}: organ {} synth {}",
            column(organ),
            column(synth)
        );
        for r in s.all("-").iter().zip(s.all("+")) {
            if r.0.top() > 100.0 {
                assert!(
                    same(r.0.center().y, r.1.center().y),
                    "{width}: octave {r:?}"
                );
            }
        }
    }
}

/// A select's pill is painted as high as the chips of its row and on their centre line (its hit
/// area stays 24 pt).
#[test]
fn selects_and_chips_of_a_row_look_one_height() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        for (select, chip) in [
            ("Free", "Slow"),
            ("Off", "Var 1"),
            ("Clk", "Var 1"),
            ("BYP", "Var 2"),
            ("EQ only", "Var 3"),
        ] {
            let chip_rect = s.one(chip);
            // other rows have controls of the same name, so take the one nearest the chip's line
            let hit = s
                .all(select)
                .into_iter()
                .min_by(|a, b| {
                    let off = |r: &Rect| (r.center().y - chip_rect.center().y).abs();
                    off(a).total_cmp(&off(b))
                })
                .unwrap_or_else(|| panic!("{width}: no control {select}"));
            let face = s
                .faces
                .iter()
                .find(|f| same(f.left(), hit.left()) && hit.contains_rect(**f))
                .unwrap_or_else(|| panic!("{width}: no face of {select} {hit:?}"));
            assert!(
                same(face.height(), chip_rect.height())
                    && same(face.center().y, chip_rect.center().y),
                "{width}: {select} {face:?} beside {chip} {chip_rect:?}"
            );
        }
    }
}

#[test]
fn the_footer_status_bar_is_on_one_line() {
    for width in WIDTHS {
        let s = screen(width, |_| {});
        let status = s.text("Ready · Click keys or play MIDI").center().y;
        for other in ["Ctrl+K Presets · Ctrl+S Save", "HIDE KEYS"] {
            let y = s.text(other).center().y;
            assert!(
                (y - status).abs() <= 0.5,
                "{width}: {other} {y}, status {status}"
            );
        }
    }
}

/// Every optional style keeps the layout sound: nothing covered or cut, the card grid and the
/// centre lines of the bars and rows hold.
#[test]
fn every_style_keeps_the_geometry() {
    for style in &skin::ALL[1..] {
        println!("style {}", style.id);
        skin::set_active(**style);
        no_control_covers_another_or_leaves_the_window();
        no_text_is_cut_by_its_container();
        the_bars_and_headers_share_one_centre_line_and_height();
        organ_captions_and_chips_form_columns();
        effect_knobs_of_one_card_row_line_up();
        bays_of_one_row_end_at_the_same_height();
        cards_share_one_margin_and_one_gutter();
        the_right_ends_of_the_bars_line_up();
        layer_columns_are_centred_and_the_bays_share_a_content_edge();
        selects_and_chips_of_a_row_look_one_height();
        the_footer_status_bar_is_on_one_line();
        the_preset_browser_toolbar_is_one_height();
    }
    skin::set_active(skin::Skin::CURRENT);
}

fn snapshot_file(name: &str, text: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    // Git may check the snapshot out with CRLF line ends.
    let want = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(want, text, "{name} (UPDATE_SNAPSHOTS=1 to accept)");
}

/// Controls under the WCAG target size, by name. The list only shrinks: a small control that is
/// not on it fails, and so does an entry that is no longer small, so `UPDATE_SNAPSHOTS` does not
/// apply here; edit `tests/snapshots/small_targets.txt` by hand.
#[test]
fn small_hit_targets_are_only_the_listed_ones() {
    let mut small = std::collections::BTreeSet::new();
    for (_, s) in screens() {
        for c in &s.controls {
            if c.rect.width() < MIN_TARGET - TOLERANCE || c.rect.height() < MIN_TARGET - TOLERANCE {
                small.insert(c.label.clone());
            }
        }
    }
    let listed: std::collections::BTreeSet<String> = include_str!("snapshots/small_targets.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    let new: Vec<_> = small.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&small).collect();
    assert!(
        new.is_empty(),
        "new controls under {MIN_TARGET} pt: {new:?}"
    );
    assert!(
        gone.is_empty(),
        "no longer small, delete from the list: {gone:?}"
    );
}

/// The position of every control of the main screen at 1512 wide, to half a point. A change here
/// is a move on screen: check it is meant, then update.
#[test]
fn control_rectangles_match_the_snapshot() {
    let half = |v: f32| (v * 2.0).round() / 2.0;
    let s = screen(1512.0, |_| {});
    let mut text = String::new();
    for c in &s.controls {
        let r = c.rect;
        let _ = writeln!(
            text,
            "{:?} {},{} {}x{}",
            c.label,
            half(r.left()),
            half(r.top()),
            half(r.width()),
            half(r.height())
        );
    }
    snapshot_file("modern_1512.txt", &text);
}

#[test]
fn the_preset_browser_toolbar_is_one_height() {
    for width in WIDTHS {
        let s = screen(width, |m| m.browser_open = true);
        // `+ New` also names the top bar's button, so take the one on the toolbar's line.
        let line = s.one("Favorites").center().y;
        for label in ["Favorites", "Import", "+ New"] {
            let r = s
                .all(label)
                .into_iter()
                .find(|r| (r.center().y - line).abs() <= TOLERANCE)
                .unwrap_or_else(|| panic!("{width}: {label} is off the toolbar line"));
            assert!(
                (r.height() - tokens::TOOLBAR_HEIGHT).abs() <= TOLERANCE,
                "{width}: {label} {r:?}"
            );
        }
    }
}

/// The widths `ux_consistency.rs` does not reach: the window goes down to 720.
#[test]
fn no_control_covers_another_in_a_narrow_window() {
    let mut found = std::collections::BTreeSet::new();
    for width in [720.0, 900.0, 1080.0] {
        for layout in [LayoutMode::Auto, LayoutMode::Stacked] {
            let s = screen(width, |m| m.layout = layout);
            for (i, a) in s.controls.iter().enumerate() {
                for b in &s.controls[i + 1..] {
                    let both = a.rect.shrink(TOLERANCE).intersect(b.rect.shrink(TOLERANCE));
                    if both.is_positive() {
                        found.insert(format!(
                            "{width} {layout:?}: {:?} {:?} covers {:?} {:?}",
                            a.label, a.rect, b.label, b.rect
                        ));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// Settings > Appearance with the style editor open: the controls of its cards, and its texts.
fn style_editor() -> (Vec<Control>, Vec<(String, Rect)>) {
    let s = screen(1280.0, |m| {
        m.settings_open = true;
        m.settings_tab = SettingsTab::Appearance;
        m.styles.draft = Some(UserStyle::from_base(&skin::Skin::CURRENT));
    });
    // the main screen is behind the drawer: its controls are not the page's
    let behind = screen(1280.0, |_| {});
    let left = s.text("STYLE").left() - 4.0;
    let top = s.text("STYLE").top();
    let inside = s
        .controls
        .iter()
        .filter(|c| c.rect.left() >= left && c.rect.top() >= top)
        .filter(|c| {
            !behind
                .controls
                .iter()
                .any(|b| b.label == c.label && b.rect == c.rect)
        })
        .cloned()
        .collect();
    let texts = s.texts.iter().map(|t| (t.0.clone(), t.1)).collect();
    (inside, texts)
}

/// The owner's screenshot: the chips and buttons of the style page touched each other.
#[test]
fn the_style_editor_keeps_its_controls_apart() {
    let (controls, _) = style_editor();
    for label in ["Graphite", "Plain", "Monospace", "Save", "Cancel"] {
        assert!(controls.iter().any(|c| c.label == label), "{label}");
    }
    let mut pairs = 0;
    for (i, a) in controls.iter().enumerate() {
        for b in &controls[i + 1..] {
            if a.rect.y_range().intersects(b.rect.y_range()) {
                pairs += 1;
                let gap = (b.rect.left() - a.rect.right()).max(a.rect.left() - b.rect.right());
                assert!(gap >= 4.0, "{gap}: {a:?} and {b:?}");
            }
        }
    }
    assert!(pairs > 10, "the rows were read: {pairs}");
}

/// A colour's name belongs to the swatch before it: it sits closer to that one than to the next.
#[test]
fn each_colour_name_sits_with_its_own_swatch() {
    let (controls, texts) = style_editor();
    let word = |w: &str| texts.iter().rfind(|t| t.0 == w).expect(w).1;
    let mut checked = 0;
    for (_, label) in nord_gui::modern_ui::theme::skin::user::COLOR_KEYS {
        // Only the two colour rows: some of these words are also on the screen behind the
        // drawer, or caption a row below.
        let top = word("Colours").top() - 4.0;
        let bottom = word("Knobs").top();
        let text = texts
            .iter()
            .find(|t| t.0 == label && t.1.top() >= top && t.1.bottom() <= bottom)
            .expect(label)
            .1;
        let row = controls
            .iter()
            .filter(|c| c.rect.y_range().contains(text.center().y));
        let before = row
            .clone()
            .filter(|c| c.rect.right() <= text.left())
            .map(|c| text.left() - c.rect.right())
            .fold(f32::MAX, f32::min);
        let after = row
            .filter(|c| c.rect.left() >= text.right())
            .map(|c| c.rect.left() - text.right())
            .fold(f32::MAX, f32::min);
        assert!(before <= 8.0, "{label}: {before} after its swatch");
        if after < f32::MAX {
            checked += 1;
            assert!(
                after >= 2.0 * before.max(4.0),
                "{label}: {after} to the next, {before}"
            );
        }
    }
    assert!(checked >= 6, "{checked}");
}

/// Owner report at 900 wide: the Organ card ran under the Piano card and the Effects card past
/// the window. Where two cards do not fit side by side, the sections are tabs.
#[test]
fn cards_keep_their_gutter_in_a_narrow_window() {
    let tabs = [
        SectionTab::Organ,
        SectionTab::Piano,
        SectionTab::Synth,
        SectionTab::Effects,
    ];
    for width in [720.0, 900.0, 1020.0, 1043.0, 1044.0, 1045.0, 1060.0, 1080.0] {
        let cards = if width < 1044.0 { 1 } else { 4 };
        for layout in [LayoutMode::Auto, LayoutMode::Stacked] {
            for tab in tabs {
                let s = screen(width, |m| {
                    m.layout = layout;
                    m.active_section_tab = tab;
                });
                let at = format!("{width} {layout:?} {tab:?}");
                assert_eq!(s.cards.len(), cards, "{at}: {:?}", s.cards);
                for (i, a) in s.cards.iter().enumerate() {
                    assert!(a.left() >= 11.0 - 0.1, "{at}: {a:?}");
                    assert!(a.right() <= width - 11.0 + 0.1, "{at}: {a:?}");
                    for b in &s.cards[i + 1..] {
                        assert!(
                            !a.shrink(0.1).intersects(b.shrink(0.1)),
                            "{at}: {a:?} {b:?}"
                        );
                        if same(a.top(), b.top()) {
                            assert!(same(b.left() - a.right(), 10.0), "{at}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }
}

/// Owner report on the Save dialog: the title sat high in its row, leaving a wide band under it.
#[test]
fn a_dialog_title_sits_on_the_centre_line_of_its_close_button() {
    type Open = fn(&mut ModernUiState);
    let dialogs: [(&str, Open); 3] = [
        ("Save / Create Preset", |m| m.save_modal_open = true),
        ("ND Matrix 1 Settings & Engine Menus", |m| {
            m.settings_open = true;
        }),
        ("Welcome to ND Matrix 1", |m| m.setup_wizard_open = true),
    ];
    for (title, open) in dialogs {
        let s = screen(1280.0, open);
        let heading = s.text(title);
        // the X of this dialog: the one nearest to its title (the banner has one too)
        let close = s
            .controls
            .iter()
            .filter(|c| c.label == "Close")
            .min_by_key(|c| (c.rect.center().y - heading.center().y).abs() as i32)
            .expect("an X");
        let off = heading.center().y - close.rect.center().y;
        // the setup title is a block of two lines beside the brand mark
        let block = if title.starts_with("Welcome") {
            12.0
        } else {
            1.5
        };
        assert!(off.abs() <= block, "{title}: {off}");
    }
}

/// Owner report: the Rounding knob was far bigger than its rail. Both sliders are the one
/// component, whose knob stays close to its 5 pt rail.
#[test]
fn the_rounding_slider_is_the_shared_slider() {
    let s = screen(1280.0, |m| {
        m.settings_open = true;
        m.settings_tab = SettingsTab::Appearance;
        m.styles.draft = Some(UserStyle::from_base(&skin::Skin::CURRENT));
    });
    let rect = s.one("Rounding");
    let system = screen(1280.0, |m| {
        m.settings_open = true;
        m.settings_tab = SettingsTab::System;
    });
    let scale = system.one("UI scale");
    for r in [rect, scale] {
        assert!(same(r.width(), 144.0) && same(r.height(), 22.0), "{r:?}");
    }
}

/// Owner report on 2x2 with a piano loaded: the Piano card covered Organ content and the Effects
/// card was cut off. Nothing a card draws may leave it, at any width from the tabs up.
#[test]
fn nothing_leaves_its_card_in_2x2_with_a_piano_loaded() {
    let sections = [
        (false, false, false),
        (true, true, true),
        (false, true, false),
        (true, false, false),
    ];
    let widths = [900.0, 1000.0, 1040.0].into_iter();
    for width in widths.chain((1044..=1200).step_by(4).map(|w| w as f32)) {
        for (organ, synth, piano_b) in sections {
            let s = loaded(
                width,
                TALL,
                |m| m.layout = LayoutMode::Stacked,
                |p| {
                    p.organ_a_active = organ;
                    p.synth_a_active = synth;
                    p.piano_a_active = true;
                    p.piano_b_active = piano_b;
                    p.loaded_piano_name = Some("Pearl Upright".into());
                    p.loaded_piano_b_name = piano_b.then(|| "Pearl Upright".into());
                },
            );
            let at = format!("{width} organ {organ} synth {synth} piano B {piano_b}");
            assert_eq!(s.cards.len(), if width < 1044.0 { 1 } else { 4 }, "{at}");
            let top = s.cards.iter().map(|c| c.top()).fold(f32::MAX, f32::min);
            let bottom = s.cards.iter().map(|c| c.bottom()).fold(f32::MIN, f32::max);
            let drawn = s
                .controls
                .iter()
                .map(|c| (c.label.as_str(), c.rect))
                .chain(s.texts.iter().map(|t| (t.0.as_str(), t.1)))
                .chain(s.panels.iter().map(|r| ("panel", *r)))
                .chain(s.faces.iter().map(|r| ("face", *r)));
            for (label, r) in drawn {
                let in_the_grid = r.center().y > top && r.center().y < bottom;
                let held = s.cards.iter().any(|c| c.expand(0.6).contains_rect(r));
                assert!(!in_the_grid || held, "{at}: {label:?} {r:?}");
            }
            for c in &s.cards {
                assert!(c.right() <= width - 11.0 + 0.1, "{at}: {c:?}");
            }
        }
    }
}
