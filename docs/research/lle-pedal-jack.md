# The LLE golden run dropped a held sustain pedal: the firmware's startup read of the pedal jack

- **Checked:** 2026-12-26, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, the factory program `Smooth Lead` as the stored program (`tools/make_program_eeprom.py`), its boot stream (`tools/arm_bulk_tables.py capture --eeprom`), `lle_golden`, `lle_engine_run`.
- **Question:** why does a golden run release a note that the pedal holds, near tick 20,190, and why does the synth tap never release ([synth-sustped](synth-sustped.md) s6)?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. The dropped pedal

The ARM keeps one hold level per pedal in its key manager (`0xC00C73EC`, fourth argument). MIDI CC 64 sets it, and so does the reading of the sustain pedal jack. The LLE has no converter, so the jack samples (group 0 of the buffer at `0x8000F800`, [panel-analog-inputs](panel-analog-inputs.md) s2) stay 0.

Every VERIFIED row of this section is a test of `crates/nord-lle/tests/pedal_jack_fw.rs`. Ticks count from the booted main loop, the first tick being 1.

```bash
NS4_LLE_DIR=DIR cargo test --release -p nord-lle --test pedal_jack_fw -- --nocapture
```

`DIR/arm/` holds the v1.66 `bank0_CODE.bin`, `bank0_SRAM.bin` and `eeprom.bin` with the factory program `Smooth Lead`.

| Case | Result | Status |
|---|---|---|
| No MIDI pedal, jack samples (channels 0 to 5) 0 or `0x80` | last call at tick 20,185, level 0 | VERIFIED (`the_last_reading_follows_the_jack_samples`) |
| No MIDI pedal, samples `0xFF` | last call at tick 20,185, level 4 (the level of CC 64 = 127) | VERIFIED (same test) |
| Calls up to tick 30,000 | only at ticks 18,925 and 20,185 | VERIFIED (same test) |
| CC 64 = 127 at tick 14,000, samples 0 | level 4 at tick 14,002, then level 0 at tick 20,185 | VERIFIED (`a_midi_pedal_is_overwritten_by_the_reading_unless_the_arm_settles_first`) |
| Same with 20,200 ticks run first | level 4 only | VERIFIED (same test) |
| Note 60 struck at 12,000, pedal at 14,000, key up at 16,000 | release words at tick 20,185; with the settle none up to tick 30,000 | VERIFIED (`a_held_synth_note_is_released_at_the_reading_only_without_the_settle`) |

So the firmware reads the jack about 0.84 s after the boot reaches its main loop, and that reading replaces whatever MIDI had set. A pedal pressed before it was cleared there; one pressed after it held. That this is over before anyone can play the keyboard is ASSUMED (the boot time of the instrument is longer). Which of the six channels is the sustain jack was not narrowed. The call at tick 18,925 varies in count and level with the samples and the stored program; what it is for was not traced.

**Fix:** a run that scripts a sustain or sostenuto pedal (CC 64, CC 66) first runs the booted ARM for 20,200 ticks (`nord_lle::pedal_settle`, [D1739](../decisions/D1739-lle-runs-with-a-hold-pedal-read-the-jack-first.md)). These ticks are before engine tick 0, so scripts keep their tick numbers. Runs without such a pedal are unchanged. `lle_golden` (`--sustain`, `NS4_LLE_CC`) and `lle_engine_run` (`--cc`) both do it; the tests `the_golden_world_settles_a_scenario_with_the_pedal` and `a_scripted_hold_pedal_settles_the_arm_before_tick_0` (`nord-tools`, `--bin lle_engine_run`) hold the two call sites.

In the golden run, the key-off word on PNO core 2 now leaves at the pedal lift (tick 36,000, pass 32,552). VERIFIED (run of this command):

```bash
NS4_LLE_SYNTH_TAP=1 NS4_LLE_KEYS="60:100:12000:16000" NS4_LLE_CC="64:127:14000,64:0:36000" cargo run --release -p nord-tools --bin lle_golden -- --dir DIR --scenario pno-key --ticks 42000 --wav OUT
awk '$2=="0xC1DCC"' OUT/pno-key_42000_pno2_posts.txt
```

## 2. The synth tap never released (fixed 2026-12-27)

This is a second, separate thing. The tap (`NS4_LLE_SYNTH_TAP`, `--synth-tap`) reads the voice stage records of PNO core 2, ahead of the amp envelope. Both rows use the command above with `--wav OUT`, no `NS4_LLE_CC`, and read `OUT/pno-key_42000.wav` in 100 ms RMS windows.

| Run | Level | Status |
|---|---|---|
| `NS4_LLE_SYNTH_TAP=1`, `NS4_LLE_KEYS="60:100:12000:16000"` | stays about -34 dB after the key-off | EMPIRICAL |
| `NS4_LLE_FW_ROUTING=1` instead of the tap, `NS4_LLE_KEYS="60:100:2000:9500"` | -39 dB held, falls to -92 dB | EMPIRICAL |

The reason was the tap's reading point, ahead of the amp stage. The tap now reads the bus behind it and releases ([synth-voice-output-stage](synth-voice-output-stage.md) s3). The first row above is the old tap.

## Implications

- Gate and release checks on the LLE can use either the firmware routing or the tap; the tap has no layer level, pan or effects.
- The rows of [synth-sustped](synth-sustped.md) s6 that avoided tick 20,190 stand.

## Follow-ups

- The sustain and switch pedal jacks are still not decoded ([panel-analog-inputs](panel-analog-inputs.md) s1).
- OS v1.68: the tick was not measured.
