# Mod 2 words of each DSP unit (organ, piano, synth)

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 ARM images (`target/fw_unpacked/`), the settled ARM snapshot, the FX and PNO flat SRAM images (`tools/ns4_dsp_ldr.py --sram`) and boot scripts (`tools/arm_bulk_tables.py capture`), dense captures of `tools/fx_mod2_dense.py` (`--units 3,4,0`), `sharc-fxlive`. Tool: `tools/fx_mod2_unit_port.py`. Builds on [fx-mod2-types](fx-mod2-types.md) s8, [fx-mod2-validation](fx-mod2-validation.md) and [fx-mod-call-rate](fx-mod-call-rate.md).
- **Question:** the native ports play the piano unit's words on every layer. Which words do the organ and synth units have of their own?

## 1. Method

| Step | Command | What it compares |
|---|---|---|
| Context | `words` | Every unit's Mod 2 context for types 0 to 11 (image row, boot messages, ARM messages of the type switch): organ against piano, and the port's synth export against its piano export wherever the firmware units differ |
| Laws | `laws ORGAN.csv PIANO.csv SYNTH.csv` | The delay words the synth unit doubles, at every captured value of `kFx2Amt` and `kFx2Rate`, port against ARM |
| Routine | `null` | The synth export in the SHARC oracle against the native synth stage at twice the frame rate |

The boot messages and the ARM messages override the image row, so the comparison is of what the DSP holds, not of what the ARM sends on an edit.

## 2. Organ unit

| Result | Words |
|---|---|
| Equal to the piano unit | every word the routines read, types 0 to 11, except the row below (VERIFIED); 3,142 words of the dense capture, no difference |
| Own word | `SPIN` (10, 11) `c[35]`: the output gain of the second channel is 0 on the organ unit, 1.0 on piano and synth |
| Different but not read | `PHAS` 0 `c[28]`, `c[32]`, `c[33]`, `c[34]` (checked in the port: output unchanged) |

`c[35]` is **not ported**. The boot log writes 1.0 and then 0 to it; no `kFx2Type`, rotary or Leslie edit in the ARM harness rewrites it. Whether the organ unit's consumer reads the second channel at all (mono sum, duplicate of the first, or stereo) is not traced; porting the 0 into the native stereo organ chain could pan `SPIN` hard left. See OQ21a.

## 3. Synth unit

The synth unit runs the same routines on 4 frames per call at `2 F` = 86,804.69 Hz (organ and piano: 2 frames at `F`), so the calls a second are the same and the per call words (LFO increments, ramps) are equal.

| Types | Own words | In hertz / seconds |
|---|---|---|
| 0 `PHAS` | a second 129 word all-pass table (`c[26]` points at it) | redesigned for `2 F` |
| 1 `PHAS` variation | `c[-26]`, `c[-25]`, `c[12]`, `c[13]` halved | redesigned for `2 F` |
| 2, 3 `FLANG` | swing `c[-16]` and centre `c[-15]` doubled | same times |
| 4 `CHOR` | delays and swings `c[-31]`, `c[-30]`, `c[-29]`, `c[-25]` doubled | same times |
| 5 `CHOR` variation | `c[-28]`, `c[-27]` doubled; two biquads | same times and pole frequencies |
| 6, 7 `VIBE` | the same two biquads (type 6), `c[-1]`, `c[0]`, `c[2]` | tap word `-600` is the piano's: **half as long** |
| 8, 9 `ENS` | depths `c[2]`, `c[3]`, `c[4]` doubled; centre word `-167` is the piano's | same times: the routine reads `c[6] depth - 2 +- lfo depth`, so the doubled depth doubles the centre in frames too |
| 10, 11 `SPIN` | tap offsets `c[-5..-2]` and tap word `c[30]` doubled, crossover `c[15..18]` | same times |

The law delay words are exactly twice the piano's at every captured value (VERIFIED, ratio 2.0).

The one time that is half as long is a static word of the image row, not an ARM write: the `VIBE` tap -600 (`c[-32]`), which the routine puts straight into its address register. A comparison of the ARM's writes alone does not show it. The `ENS` centre -167 (`c[6]`, `c[7]`, `c[10]`) is also the same word on both units, but it is a factor of the depth, not a time (`fx/fw_ens.rs`). Checked with an impulse through the port at amount 127: `VIBE` 6.96 ms on piano and 3.48 ms on synth, `ENS` centred at 2.1 ms on both (`the_vibe_tap_lasts_half_as_long_on_a_synth_layer`, `ens_keeps_its_centre_delay_on_a_synth_layer`).

## 4. Results

`words`: no violation for any type; the organ differs only at `c[35]` of `SPIN`; both `PHAS` tables match.

`laws`: 880 (organ), 882 (piano) and 882 (synth) delay words, worst relative error `2.5e-7`.

`null` (noise at rate 64, amount 64; residual after the best fit gain):

| Type | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Synth stage, dB | -103.6 | -123.2 | -59.1 | -59.0 | -103.8 | -74.2 | -117.6 | -117.5 | -83.0 | -80.7 | -77.6 | -77.2 |
| Same stage with the piano words, dB | -4.2 | 4.0 | 2.8 | 2.8 | 0.5 | -9.1 | -3.1 | -3.4 | 32.1 | 32.3 | 2.2 | 1.8 |

The null checks the native routine running these words, not the words themselves: the oracle is patched with the same export. The words come from the `words` and `laws` steps. The second row is a control: the null is sensitive to the words. `FLANG` is the worst null; the piano unit's `FLANG` nulls at -65.2 dB in the same harness.

## 5. The port

`FirmwareFx::mod2_unit_words` (`--fx-mod2-unit-words`, default off, [D1305](../decisions/D1305-mod2-unit-words-are-opt-in.md)) on the three synth chains:

- the stages are built at `F` and patched with the synth words (`fx/fw_mod2_unit.rs`);
- they run on 4 frame calls at `2 F`, behind a windowed sinc converter from the chain's 48 kHz (`CanonRate::between`);
- the converter adds **0.69 ms** to the whole Mod 2 output of a synth layer, dry part included, while its Mod 2 is on (impulse peak at frame 33 of 48 kHz);
- `FirmwareFx::mod_call_rate` does not apply to these stages (they already make the firmware's calls).

Not verified: no hardware or LLE render (the LLE does not install a program's Mod 2 stage on recall, OQ68).

## Implications

- The default stays: synth layers play the piano words at the piano rate, which gives the same times and frequencies except the `VIBE` tap, twice as long as the firmware's synth unit.
- Factory programs with `VIBE` on a synth layer are where the switch should be audible first.

## Follow-ups

- Hardware clips of `VIBE` on a synth layer against a piano layer, to flip the default.
- Trace what reads the organ unit's second channel after Mod 2 (OQ21a).
