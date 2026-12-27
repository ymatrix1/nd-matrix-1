//! Physical control counts of the panel against the inventory (`ns4-3n0d`,
//! `docs/specs/control-inventory.md` section 5.1).
//!
//! An inventory entry is a function; several printed functions can sit on one physical control.
//! The counts here compare physical controls, so the entries that share a control are listed and
//! subtracted, and controls of the render without an entry are listed and added.

use super::all_controls;
use crate::types::{Access, ControlKind as K, Section as S};

/// `Direct` entries that are a second function of a control another entry already counts.
const SHARED_CONTROL: [(&str, &str); 6] = [
    ("organ.vibrato_on.b", "organ.vibrato_on.a"),
    ("piano.string_res", "piano.soft_release"),
    ("synth.voice.priority", "synth.voice.mode"),
    ("amp.filter", "amp.model"),
    ("amp.to_rotary", "amp.model"),
    ("amp.res", "amp.mid"),
];

/// Controls on the render with no inventory entry: section, kind, printed legend.
const NO_ENTRY: [(S, K, &str); 1] = [(S::Synth, K::Button, "FILTER ON")];

/// EMPIRICAL: counted by eye on the public straight-on render
/// `NS4_HA88_TopDown-01_241008.jpg` (nordkeyboards.com, 11600 x 3866 px, SHA-256
/// `7f581c4e9d07fa5a0c183cef8a0040d72e7a4a6165bcb4498fb1725bf6e39006`, never committed),
/// checked 2026-12-27. LEDs are not counted: the inventory groups them.
const RENDER: [(S, &[(K, usize)]); 7] = [
    (
        S::Master,
        &[(K::Knob, 2), (K::Button, 3), (K::Wheel, 1), (K::Stick, 1)],
    ),
    (
        S::Organ,
        &[
            (K::Button, 13),
            (K::Fader, 2),
            (K::Drawbar, 9),
            (K::LedLadder, 11),
        ],
    ),
    (
        S::Piano,
        &[
            (K::Button, 11),
            (K::Encoder, 1),
            (K::Fader, 2),
            (K::LedLadder, 2),
        ],
    ),
    (
        S::Program,
        &[(K::Button, 28), (K::Encoder, 1), (K::Oled, 1)],
    ),
    (
        S::Synth,
        &[
            (K::Button, 24),
            (K::Knob, 10),
            (K::Encoder, 3),
            (K::Fader, 3),
            (K::LedLadder, 3),
            (K::Oled, 1),
        ],
    ),
    (S::Effects, &[(K::Button, 18), (K::Knob, 14)]),
    (S::Keybed, &[(K::Key, 1)]),
];

const PHYSICAL: [K; 9] = [
    K::Button,
    K::Knob,
    K::Encoder,
    K::Fader,
    K::Drawbar,
    K::LedLadder,
    K::Oled,
    K::Wheel,
    K::Stick,
];

#[test]
fn physical_counts_match_the_render_after_the_listed_differences() {
    let all = all_controls();
    for (section, counted) in RENDER {
        for kind in PHYSICAL.into_iter().chain([K::Key]) {
            let entries = all
                .iter()
                .filter(|c| c.section == section && c.kind == kind && c.access == Access::Direct)
                .filter(|c| !SHARED_CONTROL.iter().any(|(id, _)| *id == c.id))
                .count();
            let missing = NO_ENTRY
                .iter()
                .filter(|(s, k, _)| *s == section && *k == kind)
                .count();
            let render = counted
                .iter()
                .find(|(k, _)| *k == kind)
                .map_or(0, |(_, n)| *n);
            assert_eq!(entries + missing, render, "{section:?} {kind:?}");
        }
    }
}

#[test]
fn shared_controls_are_direct_entries_next_to_their_counted_partner() {
    let all = all_controls();
    let find = |id: &str| all.iter().find(|c| c.id == id).expect("listed id exists");
    for (id, partner) in SHARED_CONTROL {
        let (a, b) = (find(id), find(partner));
        assert_eq!(a.access, Access::Direct, "{id}");
        assert_eq!(b.access, Access::Direct, "{partner}");
        assert_eq!(a.section, b.section, "{id}");
    }
}
