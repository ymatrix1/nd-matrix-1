# Analog inputs of the host firmware: mod wheel, pedals, aftertouch, Master Level

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin`, `bank0_SRAM.bin` and `bank1_CODE.bin` (service image), run in `nord-arm` / `unicorn`; factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`. Derived facts only.
- **Question:** how are the panel wheel and the pedal jacks read and by what law (`audio-remaining.md` row 22); is Master Level read by a converter and applied digitally, with which taper?

## 1. Result

| Input | Path | Law | Tag |
|---|---|---|---|
| Master Level | converter, digital | DSP word `DM(0xB6518)` (FX core 1) = `(v / 127)^2`, `v = raw >> 1` | `VERIFIED` (test) |
| Mod wheel | converter, digital | `v = raw >> 1`; every step of `v` is applied (checked upwards, one program) | `VERIFIED` (tool and test) |
| Aftertouch | converter, two sensors | `min(127, max(table_a[raw_a >> 1], table_b[raw_b >> 1]))` | `VERIFIED` (function); the tables are calibration |
| Expression / control / swell pedal | converter, function of the detected pedal | s4 | `VERIFIED` (function); not reached end to end |
| Pitch stick | converter | calibration table, then an adaptive one-pole smoother | disassembly only, `ASSUMED` |
| Sustain and switch pedals | converter records | not decoded | open |

The pots are not in the audio path as far as the firmware shows: the Master Level position arrives as a number and leaves as a DSP gain word. Whether an analog stage exists after the DAC cannot be shown by firmware.

This corrects [firmware-gesture-timings](firmware-gesture-timings.md) s5 ("there is no ADC"): the samples arrive in SRAM without any register access of the ARM code that was watched, and the harness stubs never wrote them.

## 2. Where the samples come from

Writing a byte of the buffer below changes what the firmware sends (input 0 and the wheel, `VERIFIED` by `tests/panel_analog_fw.rs`). The routine addresses, the period, the sizes and the full input map were read with one-off hooks that are not committed: `ASSUMED`.

- Every 8 ticks the SRAM routine `0x800011A8` asks a reader object (`0xC005B3B8`) for 40 bytes at `0x8000C160` (10 main board records of 4 bytes); a second routine compares the panel records at `0x8000C060 + n`.
- The reader takes each destination from one byte of a 64 byte buffer at `0x8000F800` (`group * 8 + channel`), after a data cache invalidate, so something outside the ARM core fills it. Which peripheral does is not traced (`ASSUMED` a converter behind DMA).
- Panel pots: logical inputs 0 to 42 are groups 1 to 7 with 6, 8, 2, 6, 6, 7 and 8 channels. Input 0 is Master Level (s5). The service image lists 43 panel controls (Master Level, Rotary Drive, the layer levels, the nine drawbars, ..., Reverb Amount), which matches the count; only Master Level was identified by its effect, so the other 42 addresses are `ASSUMED`.
- Main board (10 records): wheel at group 1 channel 7, aftertouch at group 0 channels 6 and 7, the pedal inputs in group 0.

## 3. Wheel sample against MIDI CC1 at full travel (`VERIFIED`, two programs)

With factory programs E:45 `Vibra-Spin Whl` and C:42 `EP Chop Whl` in the program store, the panel wheel at raw 254 and MIDI `CC1 = 127` send identical DSP words. Both programs send 3 words with no input at all (the control run); over that run the wheel and CC1 change the same 12 and 20 words. `tests/panel_analog_fw.rs::the_panel_wheel_sends_what_midi_cc1_sends`; the step behaviour is `every_seven_bit_step_of_the_wheel_is_applied` (all 127 steps upwards from rest, on C:42 only; a downward sweep was not checked). So at full travel the morph result measured through MIDI ([morph-census](morph-census.md)) holds for an injected wheel sample; other positions were not compared with CC1, and the physical wheel is not observed.

## 4. Conversion laws

The addresses of the tool and of this note are OS v1.66 only. They are not in `data/arm-addr-v166-v168.csv` and no v1.68 counterpart was looked for; the tool refuses another image.

Check: `uv run --with unicorn python tools/arm_analog_laws.py check target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin` calls each firmware function on synthetic inputs (wheel 256, expression 16,384, aftertouch 5,408, over tables below 127 and a clipping pair: no difference from the model).

Expression pedal (`0xC0071BE8`), `x = raw * (gain + 64)`:

| Detected kind | Value |
|---|---|
| 0, 1, 2 | `min(127, x >> 7)`; 127 when `x >= 0x3FC0` |
| 3, sub 0 | `(255 - clamp(level * 272 / ref, 0, 255)) >> 1` |
| 3, sub 1 | `min(127, (level * 255 / ref) >> 1)` |

`level = 255` when `x >= 0x3FC0`, else `x >> 6`. `gain` is the pedal gain setting, `ref` a measured full-scale sample. Which menu entry gives which kind is not traced.

## 5. Master Level

- On a sweep of one raw step at a time, up and down, every word sent is `(v / 127)^2` with `v = raw >> 1` of the present sample, and a word is sent at least every third raw step, so the level trails `raw >> 1` by one step at most (`tests/panel_analog_fw.rs::a_one_step_sweep_sends_the_current_sample_at_least_every_third_step`). Why the pot skips samples is not traced.
- Over MIDI the same word is written by the volume event ([piano-receiver-scale](piano-receiver-scale.md) s5, sender A). The 128 entry taper of that note (sender B) belongs to the programmable `Fnc_Volume` function, not to this pot: the pot sends the square alone.
- **What the port does today** (read from the code; no default change here, D22):
  - Standalone app: multiplies the output by the slider value (`nord-gui/src/audio/callback.rs`), -6.0 dB at half travel against -11.9 dB on the firmware.
  - Plugin: folds Master Level into each layer level (`nord-plugin/src/core_sync.rs`, `sync_levels`) and `engine/mix.rs` applies the layer law to the product. With the default options piano and synth layers therefore already get the square (-11.9 dB at half), as do organ layers under the firmware level law (B3 wheels, Vox, firmware Pipe). Organ layers on a Legacy path (for example Farfisa) stay linear.

## 6. Physical calibration against laws

| Calibration of a sensor (cannot come from the image) | Law in the firmware |
|---|---|
| Mechanical travel to raw sample, for every input | `>> 1` |
| Aftertouch tables, pitch stick table and rest position | maximum of the two sensors; smoothing |
| Pedal reference sample and detected type | the formulas of s4 |

## Implications

- `audio-remaining.md` row 22: an injected wheel sample at full travel equals CC1 = 127 on two programs. The pedal jack stays unobserved end to end.
- The LLE engine can take knobs and the wheel as `PanelEvent::Analog` ([lle-io](../specs/lle-io.md)).

## Follow-ups

- Simulate a connected pedal (detection state machine `0xC0071CA4`) and run the jack end to end; decode the sustain and switch inputs.
- Name the other 42 pot inputs by their effect.
- Owner: whether the standalone app's Master Level (and the Legacy organ paths in the plugin) follows `(v / 127)^2`.
