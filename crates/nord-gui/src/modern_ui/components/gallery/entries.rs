//! The states shown in the gallery.

use super::more::{containers, icons};
use crate::modern_ui::components::*;
use crate::modern_ui::theme::{accent_organ, accent_piano, accent_synth};
use egui::Ui;

pub(super) type Draw = Box<dyn Fn(&mut Ui)>;

pub(super) struct Entry {
    pub component: &'static str,
    pub states: Vec<(&'static str, Draw)>,
}

pub(super) fn state(name: &'static str, draw: impl Fn(&mut Ui) + 'static) -> (&'static str, Draw) {
    (name, Box::new(draw))
}

pub(super) fn entry(component: &'static str, states: Vec<(&'static str, Draw)>) -> Entry {
    Entry { component, states }
}

fn power(on: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        let accent = accent_organ();
        PowerButton {
            on,
            accent,
            id: None,
        }
        .show(ui);
    }
}

fn layer_power(on: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        let accent = accent_organ();
        LayerPower {
            on,
            accent,
            id: None,
        }
        .show(ui);
    }
}

fn knob(label: &'static str, value: f32, morph_highlight: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        Knob {
            label,
            value,
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "%",
            shown: None,
            accent: accent_synth(),
            diameter: 30.0,
            morph_highlight,
            id: None,
        }
        .show(ui);
    }
}

fn fader(value: f32) -> impl Fn(&mut Ui) {
    move |ui| {
        let (accent, height) = (accent_piano(), 90.0);
        Fader {
            value,
            accent,
            height,
            id: None,
        }
        .show(ui);
    }
}

fn drawbar(value: u8, is_white: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        Drawbar {
            value,
            footage: "8'",
            is_white,
            height: 70.0,
            leds: 0,
            id: None,
        }
        .show(ui);
    }
}

fn chip(active: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        Chip {
            label: "B3",
            active,
            accent: accent_organ(),
            id: None,
        }
        .show(ui);
    }
}

fn layer(active: bool) -> impl Fn(&mut Ui) {
    move |ui| {
        LayerButton {
            label: "A",
            active,
            accent: accent_organ(),
            id: None,
        }
        .show(ui);
    }
}

fn morph(active: bool, assigning: bool, level: f32) -> impl Fn(&mut Ui) {
    move |ui| {
        MorphPill {
            label: "Mod Wheel",
            active,
            assigning,
            level,
            id: None,
        }
        .show(ui);
    }
}

fn zones(lit: [bool; 4]) -> impl Fn(&mut Ui) {
    move |ui| {
        ZoneButtons {
            lit,
            accent: accent_piano(),
            split_on: true,
            id: None,
        }
        .show(ui);
    }
}

fn flags(on: [bool; 3]) -> impl Fn(&mut Ui) {
    move |ui| {
        let accent = accent_piano();
        PedalFlags {
            on,
            accent,
            id: None,
        }
        .show(ui);
    }
}

fn octave(value: i8) -> impl Fn(&mut Ui) {
    move |ui| {
        OctaveStepper { value, id: None }.show(ui);
    }
}

pub(super) fn entries() -> Vec<Entry> {
    let mut all = vec![
        entry(
            "power",
            vec![state("off", power(false)), state("on", power(true))],
        ),
        entry(
            "layer_power",
            vec![
                state("off", layer_power(false)),
                state("on", layer_power(true)),
            ],
        ),
        entry(
            "led",
            vec![
                state("off", |ui| {
                    LedDot {
                        on: false,
                        accent: accent_piano(),
                    }
                    .show(ui)
                }),
                state("on", |ui| {
                    LedDot {
                        on: true,
                        accent: accent_piano(),
                    }
                    .show(ui)
                }),
            ],
        ),
        entry(
            "badge",
            vec![
                state("brand", |ui| BrandBadge { size: 26.0 }.show(ui)),
                state("note", |ui| {
                    NoteBadge {
                        accent: accent_piano(),
                    }
                    .show(ui)
                }),
            ],
        ),
        entry(
            "morph_pill",
            vec![
                state("idle", morph(false, false, 0.0)),
                state("active", morph(true, false, 0.5)),
                state("assigning", morph(false, true, 0.0)),
            ],
        ),
        entry(
            "chip",
            vec![state("off", chip(false)), state("on", chip(true))],
        ),
        entry(
            "primary_button",
            vec![state("rest", |ui| {
                PrimaryButton {
                    label: "Open Quick Setup",
                    width: 130.0,
                    height: 24.0,
                    id: None,
                }
                .show(ui);
            })],
        ),
        entry(
            "select",
            vec![state("closed", |ui| {
                Select {
                    salt: "gallery",
                    value: 1,
                    options: &[("Off", 0), ("Chorus", 1)],
                    width: 96.0,
                    accent: accent_piano(),
                    id: None,
                }
                .show(ui);
            })],
        ),
        entry(
            "knob",
            vec![
                state("min", knob("Rate", 0.0, false)),
                state("middle", knob("Rate", 0.5, false)),
                state("max", knob("Rate", 1.0, false)),
                state("morphed", knob("Rate", 0.5, true)),
                state("bare", knob("", 0.5, false)),
            ],
        ),
        entry(
            "fader",
            vec![
                state("empty", fader(0.0)),
                state("half", fader(0.5)),
                state("full", fader(1.0)),
            ],
        ),
        entry(
            "drawbar",
            vec![
                state("in", drawbar(0, true)),
                state("half white", drawbar(4, true)),
                state("half dark", drawbar(4, false)),
                state("out", drawbar(8, true)),
            ],
        ),
        entry(
            "scope",
            vec![state("analog", |ui| {
                Scope {
                    cutoff: 0.6,
                    resonance: 0.25,
                    shape: 0.5,
                    title: "Analog",
                }
                .show(ui);
            })],
        ),
        entry(
            "sound_field",
            vec![state("rest", |ui| {
                SoundField {
                    label: "B3 Classic",
                    accent: accent_organ(),
                    width: 180.0,
                    id: None,
                }
                .show(ui);
            })],
        ),
        entry(
            "layer_button",
            vec![state("off", layer(false)), state("on", layer(true))],
        ),
        entry(
            "zone_buttons",
            vec![
                state("none", zones([false; 4])),
                state("lower two", zones([true, true, false, false])),
            ],
        ),
        entry(
            "pedal_flags",
            vec![
                state("off", flags([false; 3])),
                state("sustain", flags([true, false, false])),
            ],
        ),
        entry(
            "octave",
            vec![
                state("down", octave(-2)),
                state("zero", octave(0)),
                state("up", octave(2)),
            ],
        ),
    ];
    all.extend(icons());
    all.extend(containers());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_names_are_unique_and_have_states() {
        let all = entries();
        let mut names: Vec<_> = all.iter().map(|e| e.component).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(all.iter().all(|e| !e.states.is_empty()));
    }
}
