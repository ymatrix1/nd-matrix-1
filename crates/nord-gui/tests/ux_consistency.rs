//! Geometry rules that hold on every screen, settings tab and overlay (`modern_ui::screens`),
//! in the dark and light themes and at the large text size:
//!
//! - `overlap`: no control covers another;
//! - `gap`: two controls, and a control and a text outside it, are `CONTROL_GAP` apart;
//! - `text`: no text is cut by its container, sticks out of its control, or covers another;
//! - `height`: the controls of one class are the height of its token;
//! - `window`: no control leaves the window sideways.
//!
//! A failure that cannot be fixed is listed in `tests/snapshots/ux_exceptions.txt` with its
//! reason. That list only shrinks: `EXCEPTIONS` only goes down, and an entry that no longer
//! fails is an error.
//!
//! Linux only, like `ux_walkthrough.rs` (egui_kittest is a Linux dev dependency).
#![cfg(target_os = "linux")]

mod shots;

use egui::accesskit::Role;
use egui::Rect;
use nord_gui::modern_ui::components::Class;
use nord_gui::modern_ui::screens::Screen;
use nord_gui::modern_ui::theme::tokens;
use shots::{Control, Shot, Text};
use std::collections::BTreeMap;

const TOLERANCE: f32 = 0.5;
/// Entries of the exception list. This number may only go down.
const EXCEPTIONS: usize = 0;

/// `rule | screen | what` with where it was first seen and the measure.
type Failures = BTreeMap<String, String>;

fn name(c: &Control) -> String {
    let kind = match c.role {
        Role::ComboBox => "drop-down",
        Role::Slider => "slider",
        Role::SpinButton => "number field",
        Role::TextInput | Role::MultilineTextInput => "text field",
        Role::CheckBox => "checkbox",
        Role::ColorWell => "colour swatch",
        _ => "button",
    };
    if c.label.is_empty() || matches!(c.role, Role::SpinButton) {
        kind.to_owned()
    } else {
        format!("{kind} {:?}", c.label)
    }
}

fn fail(all: &mut Failures, shot: &Shot, rule: &str, what: String, measure: String) {
    let key = format!("{rule} | {} | {what}", shot.screen.name());
    all.entry(key)
        .or_insert_with(|| format!("{measure} ({})", shot.at()));
}

/// The distance between two rectangles that share a row or a column; negative when they also
/// overlap on that axis.
fn gap(a: Rect, b: Rect) -> f32 {
    let x = (b.left() - a.right()).max(a.left() - b.right());
    let y = (b.top() - a.bottom()).max(a.top() - b.bottom());
    x.max(y)
}

fn class_height(c: &Control) -> Option<(&'static str, f32)> {
    match (c.class, c.role) {
        (Some(Class::Chip), _) => Some(("chip", tokens::CHIP_MIN.y)),
        (Some(Class::Segment), _) => Some(("segment", tokens::SEGMENT_HEIGHT)),
        (Some(Class::Mini), _) => Some(("mini toggle", tokens::ZONE_BUTTON.y)),
        (Some(Class::NavRow), _) => Some(("sidebar row", tokens::NAV_ROW_HEIGHT)),
        (Some(Class::Switch), _) => Some(("switch", tokens::SWITCH_HEIGHT)),
        (None, Role::ColorWell) => Some(("colour swatch", tokens::CHIP_MIN.y)),
        (None, Role::ComboBox) => Some(("drop-down", tokens::SELECT_FACE)),
        (None, Role::TextInput) => Some(("text field", tokens::TEXT_FIELD_HEIGHT)),
        (None, Role::SpinButton) if c.worded => Some(("number field", tokens::TEXT_FIELD_HEIGHT)),
        (None, Role::Button) if c.worded => Some(("button", tokens::BUTTON_HEIGHT)),
        _ => None,
    }
}

fn check(all: &mut Failures, shot: &Shot) {
    let toast = shot.screen == Screen::Toast;
    let cs = &shot.controls;
    for (i, a) in cs.iter().enumerate() {
        if a.rect.left() < -TOLERANCE || a.rect.right() > shot.width + TOLERANCE {
            fail(all, shot, "window", name(a), format!("{:?}", a.rect));
        }
        if let Some((class, want)) = class_height(a) {
            let h = a.face.height();
            if (h - want).abs() > TOLERANCE {
                fail(
                    all,
                    shot,
                    "height",
                    name(a),
                    format!("{class} {h:.1}, not {want}"),
                );
            }
        }
        for b in &cs[i + 1..] {
            let over = a.rect.intersect(b.rect);
            if over.width() > TOLERANCE && over.height() > TOLERANCE {
                let what = format!("{} + {}", name(a), name(b));
                fail(all, shot, "overlap", what, format!("{over:?}"));
            } else if gap(a.face, b.face) < tokens::CONTROL_GAP - 0.1 {
                let what = format!("{} + {}", name(a), name(b));
                fail(
                    all,
                    shot,
                    "gap",
                    what,
                    format!("{:.1} pt", gap(a.face, b.face)),
                );
            }
        }
    }
    for (i, t) in shot.texts.iter().enumerate() {
        if toast && t.text == "All Notes Off (Panic)" {
            continue;
        }
        let label = format!("{:?}", t.text);
        if !t.clip.expand(TOLERANCE).contains_rect(t.rect) {
            fail(
                all,
                shot,
                "text",
                label.clone(),
                format!("cut by {:?}", t.clip),
            );
        }
        for c in cs {
            if c.role == Role::Slider || matches!(c.role, Role::TextInput) {
                continue;
            }
            if c.face.contains(t.rect.center()) {
                let out = (c.face.left() - t.rect.left()).max(t.rect.right() - c.face.right());
                if out > TOLERANCE {
                    let what = format!("{label} in {}", name(c));
                    fail(all, shot, "text", what, format!("sticks out {out:.1} pt"));
                }
            } else if gap(c.face, t.rect) < tokens::CONTROL_GAP - 0.1 {
                let what = format!("{label} by {}", name(c));
                fail(
                    all,
                    shot,
                    "gap",
                    what,
                    format!("{:.1} pt", gap(c.face, t.rect)),
                );
            }
        }
        for u in &shot.texts[i + 1..] {
            if covers(t, u) && !(toast && u.text == "All Notes Off (Panic)") {
                let what = format!("{label} + {:?}", u.text);
                fail(
                    all,
                    shot,
                    "text",
                    what,
                    format!("{:?}", t.rect.intersect(u.rect)),
                );
            }
        }
    }
}

/// Whether two texts are painted over one another. Text hidden by its clip does not count.
fn covers(a: &Text, b: &Text) -> bool {
    // one word painted twice a hair apart is a heavier weight, not two texts
    if a.text == b.text && a.rect.center().distance(b.rect.center()) < 2.0 {
        return false;
    }
    let over = a.rect.intersect(a.clip).intersect(b.rect.intersect(b.clip));
    over.width() > 1.0 && over.height() > 1.0
}

/// Lines of `tests/snapshots/ux_exceptions.txt`: `rule | screen | what | reason`. A screen
/// or a `what` ending in `*` matches by its start.
fn exceptions() -> Vec<[&'static str; 4]> {
    include_str!("snapshots/ux_exceptions.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut parts = l.splitn(4, " | ");
            let mut next = || parts.next().unwrap_or_default().trim();
            [next(), next(), next(), next()]
        })
        .collect()
}

fn matches(pattern: &str, value: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => value.starts_with(start),
        None => pattern == value,
    }
}

#[test]
fn every_screen_follows_the_geometry_rules() {
    let shots = shots::all();
    let mut found = Failures::new();
    for shot in shots {
        check(&mut found, shot);
    }
    let listed = exceptions();
    assert_eq!(
        listed.len(),
        EXCEPTIONS,
        "fix the failure instead of adding an exception: {listed:?}"
    );
    let mut used = vec![false; listed.len()];
    let mut new = Vec::new();
    for (key, measure) in &found {
        let mut parts = key.splitn(3, " | ");
        let [rule, screen, what] = [(); 3].map(|()| parts.next().unwrap_or_default());
        let hit = listed
            .iter()
            .position(|e| e[0] == rule && matches(e[1], screen) && matches(e[2], what));
        match hit {
            Some(i) => used[i] = true,
            None => new.push(format!("{key} :: {measure}")),
        }
    }
    let stale: Vec<_> = listed
        .iter()
        .zip(&used)
        .filter(|(e, used)| !**used || e[3].is_empty())
        .map(|(e, _)| e.join(" | "))
        .collect();
    assert!(
        new.is_empty(),
        "{} failures:\n{}",
        new.len(),
        new.join("\n")
    );
    assert!(
        stale.is_empty(),
        "exceptions to delete (or give a reason): {stale:#?}"
    );
}

#[test]
fn the_shots_reach_every_screen_both_themes_and_every_view() {
    let shots = shots::all();
    for screen in Screen::all() {
        for light in [false, true] {
            for view in shots::VIEWS {
                let shot = shots
                    .iter()
                    .find(|s| s.screen == screen && s.light == light && s.view.name == view.name);
                let shot = shot.unwrap_or_else(|| panic!("{} not shot", screen.name()));
                assert!(!shot.texts.is_empty(), "{}: nothing painted", shot.at());
                assert!(
                    !shot.controls.is_empty() || screen == Screen::Drop,
                    "{}: no controls",
                    shot.at()
                );
            }
        }
    }
    // a settings tab taller than its dialog is read page by page
    assert!(shots.iter().any(|s| s.page > 0), "nothing was scrolled");
}

/// Every dialog is dismissed by one control, the X at its top right. A second "Close" at the
/// bottom does not belong; Cancel and confirm pairs are not dismiss buttons and may stay.
#[test]
fn every_dialog_closes_with_one_x_at_its_top_right() {
    for shot in shots::all() {
        if !shot.screen.is_dialog() || shot.page > 0 {
            continue;
        }
        let close: Vec<_> = shot
            .controls
            .iter()
            .filter(|c| c.role == Role::Button && c.label == "Close")
            .collect();
        assert_eq!(close.len(), 1, "{}: one Close control", shot.at());
        let x = close[0].rect;
        for c in &shot.controls {
            assert!(
                c.rect.center().y >= x.center().y - 2.0,
                "{}: {} sits above the X",
                shot.at(),
                name(c)
            );
            if (c.rect.center().y - x.center().y).abs() < x.height() / 2.0 {
                assert!(
                    c.rect.right() <= x.right() + TOLERANCE,
                    "{}: {} is right of the X",
                    shot.at(),
                    name(c)
                );
            }
        }
        assert!(!close[0].worded, "{}: an icon, not a word", shot.at());
    }
}
