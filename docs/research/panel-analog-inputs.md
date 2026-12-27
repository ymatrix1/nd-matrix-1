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
- Panel pots: logical inputs 0 to 42 are groups 1 to 7 with 6, 8, 2, 6, 6, 7 and 8 channels (`VERIFIED` for all 43, s7). Input 0 is Master Level (s5).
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

`level = 255` when `x >= 0x3FC0`, else `x >> 6`. `gain` is the pedal gain setting, `ref` a measured full-scale sample. Both pedal jacks are kind 3; the menu entry picks the sub-type (s8).

### 4.1 What the pedal menu "Type" settings select (2026-12-27, static reading of v1.66)

The manual (OS v1.6x p.60) offers Swell and Control pedal types `Nord EP`, `Roland`, `Yamaha`, `Korg`, `Fatar`, `Nord SP-2`, and Sustain types `Nord SP-1`, `Nord SP-2`, `Nord TP-1`, `Normally Open`, `Normally Closed`.

| Observation | Where | Tag |
|---|---|---|
| Both expression pedal objects are built with category 3 (`+0x38`) and take the type index at `+0x3C` | `0xC0075AD0`, called from `0xC024CEBC` and `0xC024CF04` | disassembly only |
| Type index 0 reads `(255 - clamp(level * 272 / ref, 0, 255)) >> 1`; other indices read `(level * 255 / ref) >> 1`, both linear in `level` | `0xC0071BE8` | `VERIFIED` (function, s4) |
| The detection machine uses the index to choose how the jack is driven and how `ref` is sampled | `0xC0071CA4` | disassembly only |

So no per-brand response curve was found: the types describe the wiring of the jack. The engine takes pedal positions as MIDI values, so there is nothing to port for them. Which menu entry is which index was not traced.

The menu `GAIN` (1 to 10, stored 0 to 9) is a separate matter. The conversion multiplies the raw sample by `gain + 64`. If the stored value reaches that field unscaled, the whole range is 1.0 to 1.14, while the engine multiplies by 1 to 10 (`engine/pedals.rs`, `scaled`, `ASSUMED`). The writer of the field was not found, so the scale is **open** and the engine is unchanged.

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

## 7. Which input is which control, and the LEDs (2026-12-24, OS v1.66)

Check (10 to 20 minutes): `uv run --with unicorn python tools/arm_panel_controls.py check target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin`, after `tools/arm_screens.py boot`.

### 7.1 Control ids (`VERIFIED`)

The firmware posts an event of tag `0xC053F9C8` when a pot moves; its id is the logical input `n`, for all 43. That id is the control id. Names (`nord-core/src/lle_io/panel_pots.rs`) are the labels of the service image's control table (`bank1_CODE` from `0xC00A0778`, rows of 36 bytes, word `+4` an LED address).

| Inputs | Named by |
|---|---|
| 0 | its DSP word (s5) |
| 1 to 5, 16 to 42 | the popup title with organ and synth switched on (matrix keys `(2,0,2)`, `(1,1,6)`) |
| 6 to 14 (drawbars 1 to 9) | the 8 LED bar that follows the input, at `0xE0, 0x08, 0x28, 0x48, 0x68, 0x88, 0xA8, 0xC8, 0xE8` |
| 15 | unnamed: no table row, no popup |

### 7.2 Drawbar direction (`VERIFIED`)

A drawbar's sample 0 lights 8 LEDs (position 8), 255 none. Position `k` = sample `(1 - k / 8) * 65535 >> 8` lights `k` LEDs, for `k` 0 to 8 in both directions of travel.

### 7.3 LEDs (`VERIFIED` scan, board population unknown)

The SRAM scan `0x800015A8..0x800016BC` drives 8 row strobes (`0x60000016`) and loads one word or byte per row from four buffers:

| Port | Columns | Buffer (8 words) |
|---|---:|---|
| `0x60000010` | 32 | `0x8000C0C0` |
| `0x60000014` | 8 | `0x8000C0E0` |
| `0x60000020` | 32 | `0x8000C100` |
| `0x60000024` | 8 | `0x8000C120` |

640 positions, address `port << 8 | row << 5 | column`. A 0 bit is lit: switching Delay, Reverb, Mod 1, Mod 2 or the compressor on only clears bits.

## 8. Control and Swell Pedal Type (checked 2026-12-27, OS v1.66)

Question: which curve does each Pedal menu TYPE entry select (manual p.60)? Answer: none but SP-2's. There is no per-brand table.

The handlers of `Edt_Sys_kPedalExpressionType` (`0xC0107C20`) and `Edt_Sys_kPedalSwellType` (`0xC0107AF4`) write a sub-type into the pedal object; the converter of s4 reads only `sub == 0` or not (`VERIFIED`: the `check` command runs both handlers and then the converter for all 256 samples, 10 gains and 3 references: 84,480 inputs, 0 differ from the model).

| Menu entry | Sub-type (control / swell) | Converter law |
|---|---|---|
| Nord EP | 6 / 6 | `level * 255 / ref` |
| Roland EV7 | 2 / 2 | same |
| Yamaha FC7 | 3 / 3 | same |
| Korg | 4 / 4 | same |
| Fatar SL | 6 / 6 | same |
| Nord SP-2 (control only) | 0 / none | inverted, scaled by 272 |

| Finding | Tag |
|---|---|
| Both jacks are built as kind 3 (constructor `0xC0075AD0`, calls at `0xC024CEBC` and `0xC024CF04`) | read from the listing |
| The sub-types 2, 3, 4 and 6 differ in the detection step (`0xC0071CA4`): it passes different codes to the jack's driver object, so the pedals are wired differently | read from the listing; the codes are not decoded |
| SP-2: with the sample falling as the pedal is pressed, output 0 over the first 1/16 of travel, then linear to 127 | `VERIFIED` (function); the direction of the sample is `ASSUMED` from the inversion |
| GAIN is an integer 0 to 9 (menu 1 to 10) and multiplies the sample by `(64 + gain) / 64`, at most 1.14 | `VERIFIED` (function and handler `0xC0107C4C`, `0xC01072DC`) |

Port: `engine/pedal_jack.rs`. A host sends the travel as `CC11`, so only SP-2 changes it; Swell Pedal Type stays without effect, as on the instrument apart from the wiring.

**Open:** the engine applies GAIN as `value * gain` with gain 1 to 10 (`engine/pedals.rs`), up to 10 times, against the firmware's 1.14. Gain 1, the default, is the identity in both. Not changed here (bean `ns4-pgan`).

## Implications

- `audio-remaining.md` row 22: an injected wheel sample at full travel equals CC1 = 127 on two programs. The pedal jack stays unobserved end to end.
- The LLE engine can take knobs and the wheel as `PanelEvent::Analog` ([lle-io](../specs/lle-io.md)); the plugin bridge sends the pot ids of s7.

## Follow-ups

- Simulate a connected pedal (detection state machine `0xC0071CA4`) and run the jack end to end; decode the sustain and switch inputs.
- Pedals, aftertouch and the pitch stick have no `Analog` id; the LLE mirrors no LEDs yet (s7.3 gives the buffers).
- What input 15 is: it posts its event and shows nothing in the states tried.
- Owner: whether the standalone app's Master Level (and the Legacy organ paths in the plugin) follows `(v / 127)^2`.
