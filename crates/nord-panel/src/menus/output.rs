//! Output menu, 6 pages (manual OS v1.6x p.59). SHIFT + Program 5.
//!
//! Routing is modelled by the engine's `OutputRouting` (`engine/output_routing.rs`): the mode, the
//! four bus outputs and the per section / layer output or bus. `Mono Output` stays the mono
//! downmix (`sys_mono`) of the Main pair, the emulator's form of "a bus on a single output".
//!
//! Page titles are the firmware's (VERIFIED: strings at `0x2C21CC..0x2C22D8`, checked by
//! `test_the_menu_page_titles_are_the_firmware_pool_strings` in
//! `tools/tests/test_verified_fw_ui_values.py`; frames in `docs/research/arm-oled-render.md` s14). The firmware
//! has one item per source whose value follows the routing mode; this model keeps one item per
//! mode so ids stay stable, and names it `<source> (<mode>)`.

use super::{Menu, MenuItem as I, MenuPage};
use crate::types::Binding::{Bound, UiOnly};

const MODE: &[&str] = &["Global", "Per Program"];
/// Output choices of Global mode.
const OUT: &[&str] = &["1-2", "3-4", "1", "2", "3", "4", "12+34"];
/// Output choices with the "follows the layer to the left" arrow (Layer B/C, Rotary).
const OUT_ARROW: &[&str] = &["1-2", "3-4", "1", "2", "3", "4", "12+34", "<-"];
const OUT_AUTO: &[&str] = &["1-2", "3-4", "1", "2", "3", "4", "12+34", "Auto"];
/// Bus choices of Per Program mode.
const BUS: &[&str] = &["Main", "Sub I", "Sub II", "Sub III"];
const BUS_ARROW: &[&str] = &["Main", "Sub I", "Sub II", "Sub III", "<-"];
const BUS_AUTO: &[&str] = &["Main", "Sub I", "Sub II", "Sub III", "Auto"];

const ARROW: &str = "the arrow follows the layer to the left; its glyph is lost in the PDF text";

pub(super) const PAGES: &[MenuPage] = &[
    MenuPage {
        menu: Menu::Output,
        page: 1,
        title: "Output Routing Mode",
        items: &[I::choice(
            "output.1.routing_mode",
            "Output Routing Mode",
            MODE,
            0,
            59,
            Bound("engine:output_routing.mode"),
        )],
    },
    MenuPage {
        menu: Menu::Output,
        page: 2,
        title: "Bus Output Channels",
        items: &[
            I::choice("output.2.bus_main", "Main", OUT, 0, 59, Bound("engine:output_routing.bus_outputs")),
            I::choice("output.2.bus_sub1", "Sub I", OUT, 1, 59, Bound("engine:output_routing.bus_outputs")),
            I::choice("output.2.bus_sub2", "Sub II", OUT, 4, 59, Bound("engine:output_routing.bus_outputs")),
            I::choice("output.2.bus_sub3", "Sub III", OUT, 5, 59, Bound("engine:output_routing.bus_outputs")),
            I::toggle("output.2.mono", "Mono Output", false, 59, Bound("sys_mono")).assumed(
                "manual p.59 describes Mono Output as a bus on a single output; this switch is the emulator's stereo-pair equivalent",
            ),
        ],
    },
    MenuPage {
        menu: Menu::Output,
        page: 3,
        title: "Organ Output Channel",
        items: &[
            I::choice("output.3.organ_out", "Organ (Global)", OUT, 0, 59, Bound("engine:output_routing.global_out"))
                .assumed("Global-mode default not stated; 1-2 assumed"),
            I::choice("output.3.organ_bus", "Organ (Per Program)", BUS, 0, 59, Bound("engine:output_routing.bus")),
            I::choice(
                "output.3.rotary_out",
                "Rotary (Global)",
                OUT_AUTO,
                7,
                59,
                Bound("engine:output_routing.global_out"),
            ),
            I::choice(
                "output.3.rotary_bus",
                "Rotary (Per Program)",
                BUS_AUTO,
                4,
                59,
                Bound("engine:output_routing.bus"),
            ),
        ],
    },
    MenuPage {
        menu: Menu::Output,
        page: 4,
        title: "Piano Output Channel",
        items: &[
            I::choice("output.4.piano_a_out", "Piano A (Global)", OUT, 0, 59, Bound("engine:output_routing.global_out"))
                .assumed("Global-mode default not stated; 1-2 assumed"),
            I::choice("output.4.piano_a_bus", "Piano A (Per Program)", BUS, 0, 59, Bound("engine:output_routing.bus")),
            I::choice(
                "output.4.piano_b_out",
                "Piano B (Global)",
                OUT_ARROW,
                7,
                59,
                Bound("engine:output_routing.global_out"),
            )
            .note(ARROW),
            I::choice(
                "output.4.piano_b_bus",
                "Piano B (Per Program)",
                BUS_ARROW,
                4,
                59,
                Bound("engine:output_routing.bus"),
            )
            .note(ARROW),
        ],
    },
    MenuPage {
        menu: Menu::Output,
        page: 5,
        title: "Synth Output Channel",
        items: &[
            I::choice("output.5.synth_a_out", "Synth A (Global)", OUT, 0, 59, Bound("engine:output_routing.global_out"))
                .assumed("Global-mode default not stated; 1-2 assumed"),
            I::choice("output.5.synth_a_bus", "Synth A (Per Program)", BUS, 0, 59, Bound("engine:output_routing.bus")),
            I::choice(
                "output.5.synth_b_out",
                "Synth B (Global)",
                OUT_ARROW,
                7,
                59,
                Bound("engine:output_routing.global_out"),
            )
            .note(ARROW),
            I::choice(
                "output.5.synth_b_bus",
                "Synth B (Per Program)",
                BUS_ARROW,
                4,
                59,
                Bound("engine:output_routing.bus"),
            )
            .note(ARROW),
            I::choice(
                "output.5.synth_c_out",
                "Synth C (Global)",
                OUT_ARROW,
                7,
                59,
                Bound("engine:output_routing.global_out"),
            )
            .note(ARROW),
            I::choice(
                "output.5.synth_c_bus",
                "Synth C (Per Program)",
                BUS_ARROW,
                4,
                59,
                Bound("engine:output_routing.bus"),
            )
            .note(ARROW),
        ],
    },
    MenuPage {
        menu: Menu::Output,
        page: 6,
        title: "OUTPUT OVERVIEW",
        items: &[I::action(
            "output.6.show_outputs",
            "Out (show physical outputs)",
            59,
            UiOnly("display toggle; the overview edits the settings of pages 3-5"),
        )],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_six_pages_and_bus_defaults_match_the_manual() {
        assert_eq!(PAGES.len(), 6);
        let defaults: Vec<_> = PAGES[1].items[..4].iter().map(|i| i.default).collect();
        // Main 1-2, Sub I 3-4, Sub II 3, Sub III 4 (manual p.59)
        use super::super::Value::Index;
        assert_eq!(defaults, vec![Index(0), Index(1), Index(4), Index(5)]);
        assert_eq!(OUT[4], "3");
        assert_eq!(OUT[5], "4");
    }
}
