---
# ns4-0u5u
title: Adopt firmware messages and menu structure
status: in-progress
type: task
created_at: 2026-11-14T04:01:14Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-xc5n
---

## Context

`docs/research/oled-strings-vs-firmware.md` s3, s4, Follow-up 3: the firmware has user-visible messages and menu structure we do not model: `Piano not found` (`0x2CA180`), `Sample not found` (`0x2CA198`), `Please wait...` (`0x2C75D0`), `Pasted` / `Swapped` / `Nothing to Swap with` (`0x283758`, `0x283760`, `0x2837E5`), `Are you sure?` (`0x2C0E38`), `Press to initialize` (`0x2C004C`), `Single Layer` (`0x2C7584`), `Change param to morph` (`0x2C0E5C`), `Clear Morph %s` (`0x2CA154`), `%c Memory Protected` (`0x2837A0`, the `%c` is not decoded). The Output and MIDI menus use one page per channel with `Global` / `Per Program` values in the firmware (`Organ Output Channel`, `Rotary Output Channel`, `Piano Output Channel`, `Synth Output Channel`, `Output Routing Mode`, `Bus Output Channels`); ours use descriptive per-item labels (115 `affix` rows in `docs/research/data/oled-strings-vs-firmware.csv`).

## Higher Goal

The menus and OLED text read like the hardware.

## Acceptance Criteria

- [x] Show the firmware messages in the matching flows (swap, paste, missing piano / sample, init confirm, wait) with tests.
- [x] Decode what `%c` prints in `%c Memory Protected` and use the full message.
- [ ] Output / MIDI menu pages and labels follow the firmware list (keep ids stable), with tests; `python tools/ns4_oled_strings.py check` affix count for `menu` drops.

## Out of Scope

New engine behaviour behind the messages.

## Summary of Changes

2026-12-27: the Modern UI raises the Paste / Swap messages (right-click menu of a layer letter: Copy, Paste, Swap, `bays/layer_clipboard.rs`) and Reset all settings asks `Are you sure?`. Spec 4.5.1. Criterion 1 is met: missing piano / sample, wait, paste, swap and init confirm are drawn and tested.

Done (PR `feat/oled-firmware-messages`): firmware message table `fw_messages.rs` (`Piano not found`, `Sample not found`, `Please wait...`, `Pasted`, `Swapped`, `Nothing to Paste`, `Nothing to Swap with`, `Are you sure?`, `Unable to Paste`, `Memory Protected`, offsets cited, checked against the local firmware by `test_message_strings_are_in_the_firmware`); toast lifetime on the injected frame clock; library loads raise `Piano not found` / `Sample not found` and `Please wait...` while a decode runs; Paste / Swap use the firmware wording, with `Nothing to Swap with` for an empty clipboard; Reset all settings asks `Are you sure?` (second press confirms); `%c` decoded as `0x89` (font glyph, not drawn). Spec: `visual-style-and-panel.md` 4.5.1; research section 8.

Still open in this bean: the Output / MIDI menu page structure (third criterion). No overwrite prompt was added for STORE: the firmware pairing is evidenced only for Reset all settings.

2026-12-24: criterion 1 is recorded in code but not reachable from the current UI (static grep): `program_ui.message` is set (`crates/nord-gui/src/panel/ui_state/program.rs:230`) and no `modern_ui` or plugin code draws it. For criterion 3, `page_label` (`crates/nord-gui/src/panel/bay_program/menu_labels.rs`) is called only by its own tests; the Modern UI takes its titles from `nord_panel::menus` (for example `menus/output.rs:54`).

2026-12-26 sweep: left: criterion 1 is unticked: the messages are set on the model (`program_ui.message`, tests such as `menu_actions.rs`) but no UI code reads them for drawing (grep of `crates/nord-gui/src/modern_ui` and `crates/nord-plugin/src`). Also open: the Output / MIDI menu pages and labels (criterion 3).

2026-12-26 (W20): the Modern UI draws `program_ui.message` as its footer toast (`overlays/fw_message.rs`); `Piano not found`, `Sample not found` and `Please wait...` are reachable there. Criterion 1 stays open: the Modern UI has no control that raises the Paste / Swap / `Are you sure?` messages. Output page titles and MIDI pages 2 and 7 use firmware wording. Criterion 3 stays open: one item per source (`Organ Output Channel` with a `Global` / `Per Program` value) is not adopted, to keep host ids.

2026-12-27 (post-merge review of #1788): Paste and Swap showed the source's KB zone, Aux KB, SUSTPED and PSTICK on the destination while the engine kept the destination's. The panel now leaves them alone; moving them with the layer would be an engine change (`engine/clipboard.rs`).

## Triage 2026-12-29

State at main `48c07c6b`: partial. Criterion 3: per source Global and Per Program items, explained in the midi spec, no decision file.
