# Nord Triple Pedal 2 video: audit of the described behaviours

- **Checked:** 2026-12-27, `main` at `9cdbb32f`.
- **Sources:** video https://www.youtube.com/watch?v=SJROyyBeUI0 (third party, a Stage 4 owner showing the Triple Pedal 2); its automatic subtitles (third party, read from a scratch copy, not committed or quoted); Nord Stage 4 User Manual OS v1.6x Edition N, p.10, p.25-26, p.40, p.49, p.60-61; the update history at https://www.nordkeyboards.com/update-history/nord-stage-4-update-history/; [pedals-firmware](pedals-firmware.md) for what the firmware was run for.
- **Question:** is every behaviour of the video implemented, tested and reachable from the app and plugin?

## Method

1. Read the whole subtitle file and listed each behaviour. Automatic subtitles mishear names (`unicorta` = Una Corda, `pedal tap` = PEDAL TAP), so each one was matched to a manual or update-history entry.
2. For each, found the engine code, the way the app and the plugin reach it, and a test or render that exercises it.
3. Video-era names: its "User Assigned" is the manual's "Panel Assigned" (renamed in OS v1.52, update history), and the manual's Middle list still prints the old name. "Control" for Left and Middle came in v1.52; Layer Scene Toggle in v1.20.

## Result

All the fix PRs below (#1790, #1792, #1794, #1798) are merged.

`CC67` is the Left pedal, `CC66` the Middle, `CC64` the Right. "Before" is `main` on the date above; the last column names the draft PR that closes a gap.

| Behaviour in the video | Before | Evidence | Change |
|---|---|---|---|
| Sustain (Right) | implemented, tested | `engine/tests_pedals.rs` | none |
| Half pedalling (manual, not in the video) | implemented, tested | `cc64_*` tests | none |
| Sostenuto (Middle), notes struck later are not held | implemented, tested (piano; organ and synth hold opt-in `--firmware-sustain-hold`) | `sostenuto_holds_only_the_keys_down_at_the_press` | test added |
| Soft / Una Corda (Left), with sustain at the same time | implemented, tested | `the_soft_pedal_lowers_a_piano_note`, `piano/soft_pedal.rs` | test added |
| Pedal noise on press and release, louder for a hard press | implemented (ASSUMED model; needs PED NOISE on), reachable | `piano/pedal_noise/` tests | owned by #1763, not touched |
| String resonance from a hard press | the noise model sends the press into the freed strings, scaled by pedal speed | same | owned by #1763 |
| A second, plain sustain pedal beside the triple pedal | one `CC64` stream; two physical jacks are not modelled | | none |
| Pedal menu, Left / Middle / Right lists | implemented, tested, in app and plugin | `menus/pedal.rs`, `audio/edits/settings/pedal.rs` | none |
| Pedal menu diagram of the pressed pedals | missing | | #1798 |
| Panel Assigned: Layer Scene II pedal | implemented, tested | `panel_assigned_resolves_to_the_lit_panel_function` | none |
| Panel Assigned: follows Synth Vibrato PED or Pump PED lit on the panel | missing (one fixed target) | | #1794, opt-in `--pedal-follows-panel` (ASSUMED) |
| Layer Scene II Hold and Toggle | implemented; Toggle from a pedal was untested | `layer_scene_toggle_and_rotor_hold_from_the_midi_pedals` | test added; plugin fix #1790 |
| Pump by pedal, loaded program | opt-in `--fx-pump-ped`, engine model | `engine/tests_wah_pedal.rs`; ARM: `tools/arm_pump_ped.py` | #1792, default on (D1792), firmware routine |
| Pump by pedal, Pump with PED chosen on the panel | missing | same | #1792, default on (D1792), engine duck shape |
| Tap tempo (MstClk Tap, PEDAL TAP) | implemented, tested. In the plugin the host transport tempo replaces it | `program_steps_and_tap_tempo_from_the_midi_pedals` | none |
| Synth Vibrato pedal (PED mode) | implemented, not heard by any test | `the_synth_vibrato_pedal_is_heard_in_ped_mode` (analog layer; samples not rendered) | test added |
| Program Up / Down | implemented, tested. In the plugin it acts only while the editor is open | `library/poll.rs` tests | none |
| Rotor Hold and Toggle | implemented. In the plugin the next block undid it | `tests_triple_pedal.rs`, `pedal_vs_host.rs` (#1790) | plugin fix #1790 |
| Right: Sustain + Rotor Hold | implemented, untested | `sustain_rotor_hold_sustains_and_speeds_the_rotor` | test added |
| Right: Sustain + Rotor Toggle | implemented, tested | `engine/tests_pedals.rs` | plugin fix #1790 |
| Organ held by the sustain pedal (SUSTPED on organ) | implemented (SUSTPED per layer) | `engine/tests_pedals.rs` | none |

## Implications

- The engine already had the whole pedal menu. The real gaps were in reaching it: the plugin's block sync, two panel cases and the menu diagram.
- Nothing above was compared with hardware. The ARM harness has no pedal board ([pedals-firmware](pedals-firmware.md) s7), so jack behaviour stays ASSUMED.
- Default or opt-in (the owner's rule: default only when checked against the firmware or LLE): the CC 87 pump press was checked on the ARM, so it is on by default. The Panel Assigned follow rests on the manual only, so it stays opt-in.

## Follow-ups

- `--pedal-follows-panel`: a firmware check needs the pedal jack events in the harness.
- Plugin: Program Up / Down with the editor closed; pedal tap against the host tempo.
- Seen outside the video: since OS v1.30 Una Corda and Sostenuto are sent on the Extern channel (update history); the engine forwards only `CC64`.
