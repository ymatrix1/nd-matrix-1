# What the delay writes into its line: level ratio and packed storage

- **Checked:** 2026-12-22
- **Sources (local, never committed):** OS v1.66 update, the FX core 1 flat SRAM image, the ARM boot log (`tools/arm_bulk_tables.py capture`), the ARM harness with the stage install rig (`tools/fx_enable.py`), the `sharc-fx` oracle. Only derived numbers are committed. Builds on [fx-routine-models](fx-routine-models.md) s3 and [fx-delay-feedback-words](fx-delay-feedback-words.md).
- **Question:** the engine delay runs the firmware send matrix, feedback all-passes and time law, but not the whole routine. Which of the rest is audible?

## 1. The words of a delay unit

Context of a synth unit (`c[0]` = DM `0xC1D0A`, FX DSP), a piano unit (`0xC1DDC`, FX DSP) and an organ unit (`0xB289A`, piano DSP core 1), image values with the ARM's boot writes over them. All three hold the same words:

| Words | Value | Effect |
|---|---|---|
| `c[5]` waveshaper mix | 0 in Digital mode (ARM write) | no shaper in Digital mode; Analog mode writes 1.0 (`kDlyMode`, not part of this stage) |
| `c[-1] c[0] c[1]` damping filter | 1, 0, 0 in Digital mode (ARM) | identity in Digital mode; Analog mode writes a low-pass |
| `c[0xB]` meter decay, `c[0xE]` ratio smoothing | `0x3F7FF2E4` (image) | used below |
| `c[0x24]`, `c[0x25]` ratio clamps | 1.5, 0.25 (ARM) | used below |

VERIFIED: `boot_log.jsonl`, the ARM's ratio clamp writes; image words read from the flat SRAM image of each DSP (`tools/ns4_dsp_ldr.py --sram`, word `address * 4`).

## 2. The level ratio

Per call (two frames), with `sends` the matrix output and `fed` the sends after the `kDlyFbkFilt` all-passes:

```
R    = clamp(max(P7), 0.01, 1) / max(P9, 0.01)
r    = clamp(R (1 - k) + r k, 0.25, 1.5)
line = fpack(fed * r)                      ; 16-bit float
P9   = max(P9 d, |fed|) ;  P7 = max(P7 d, |sends|)
```

So the firmware's feedback filter does **not** make each repeat quieter: the ratio gives the loss back, up to +3.5 dB per pass. The engine had the filter without it.

`fx/fw_delay_line.rs` is this stage. It matches the routine port `FwDelay` (oracle golden) on the ratio state (equal) and the packed line words (equal) over 6,000 calls.

## 3. Audible effect

Chain run, 48 kHz, filter Low-pass, `kDlyFbkAmt` 0.8, a 50 ms 1.5 kHz burst; energy of each repeat with the stage against without it:

| Repeat | 1 | 2 | 3 |
|---|---:|---:|---:|
| With `delay_line` | +0.6 dB | +4.2 dB | +7.6 dB |

## 4. Still not the whole routine

- End to end null with all parts on: [fx-delay-routine-null](fx-delay-routine-null.md).
- The engine sample scale is within 1.7 dB of the bus scale on synth and piano units and not on organ units; `--fx-delay-bus-scale` runs the stage at the firmware's ([fx-delay-bus-and-colour](fx-delay-bus-and-colour.md) s2). The block counts of the synth and organ routines are measured (s5).
- The words are the same on every unit. The meters decay once per block of 2 frames and the ratio is smoothed once per call ([fx-unit-rates](fx-unit-rates.md)): the meters fall to 1/e in 0.12 s on a synth unit and 0.23 s on a piano or organ unit, the ratio in 0.23 s on all. Corrected 2026-12-22: earlier versions assumed half these sample rates.
- **Feedback effects** (`kDlyFbFxType`): the second stage record after the delay processes the whole delay output, dry signal included. All five are ported as opt-ins ([fx-delay-chorus](fx-delay-chorus.md), [fx-delay-ens](fx-delay-ens.md), [fx-delay-vibe](fx-delay-vibe.md), [fx-delay-flam](fx-delay-flam.md), [fx-delay-space](fx-delay-space.md)); no hardware recording confirms it.
- The organ unit's variant `0x1208D9` reads other time words; its level stage is the one above (s5).

## 5. The level stage of `0x1208AF` and `0x1208D9` on the oracle

Added 2026-12-23. `python tools/fx_delay_level.py synth|organ <core 1 image>` calls the synth routine (FX image) or the organ routine (piano image) 3,000 times on synthetic words and noise from under the 0.01 floor to 8, with a silent read side, and compares the state with a model of the stage. Each unit runs twice: with the image's smoothing word `c[0xE]` and with 0.9, which drives the ratio into both clamps.

| Unit | Routine | Blocks of 2 frames a call | Meters and ratio | Line words | As one block a call |
|---|---|---:|---:|---:|---:|
| Synth | `0x1208AF` | 2 | 1.4e-4 relative | within 1 `fpack` step | 1.9 relative, rejected |
| Organ | `0x1208D9` | 1 | 1.0e-4 relative | within 1 `fpack` step | (is the model) |

- VERIFIED: the ratio is smoothed once a call and serves both blocks of a synth call; the peak meters update once a block.
- The remaining error is in the meters after long pure decay and grows with the number of blocks.
- This is what `fx/fw_delay_line.rs` already does: meter decay per block at the unit's sample rate, ratio smoothing per call. No behaviour change.
- Not covered: the waveshaper, the interpolated read side and the organ routine's time words (`c[20]` to `c[27]`, `c[33]`), which the run leaves inert.

## 6. Against the LLE, the delay alone on the same input

Added 2026-12-31, OS v1.66; states renamed and rerun 2027-01-01. `tools/lle_delay_line.py`: the method of [fx-delay-analog](fx-delay-analog.md) s5 on every factory program with a delay and one sounding source (54). Numbers: [fx-delay-line-lle.csv](data/fx-delay-line-lle.csv). Every number is **EMPIRICAL**.

| State | Residual, median dB | Closer / farther than neither port (0.5 dB) | Tail gap, median abs dB |
|---|---:|---|---:|
| `engine` (neither, the old default) | -21.7 | | 0.3 |
| `line` | -22.45 | 14 / 1 | 0.2 |
| `analog` | -24.75 | 10 / 0 | 0.25 |
| `both` (the default, [D2150](../decisions/D2150-delay-line-and-analog-mode-defaults.md)) | -25.0 | 23 / 0 | 0.1 |
| `both_bus` (`both` with `delay_bus_scale`) | -25.0 | 23 / 0 | 0.1 |

- Largest gains of the line stage: `Concert Grand` -18.8 to -28.7 dB, `Chamber Upright` -17.9 to -24.7, `Live CP Grand` -13.8 to -19.0. Of the Analog model: `Resonant Peaks` -8.3 to -27.6.
- The bus scale moves no residual of `both` by more than 0.2 dB.
- The line stage alone is farther on `Flammable AT` (-31.5 to -30.8 dB, an Analog delay) and, at the threshold, on `Widthh` (-0.8 to -0.3 dB, tail gap 2.4 to 3.6 dB). With both ports they read -34.7 and -1.7 dB.
- Still a little farther under `both`, inside 0.5 dB: `Clean Marimba AT` (2.0 to 2.4 dB, a delay feedback effect, [fx-delay-analog](fx-delay-analog.md) s5). Two other gaps grow by 0.5 dB or more: `Vintage Vox J3` tail -14.0 to -15.1 dB (its feedback effect, same note) and `Short Chords` tail 0.2 to 0.7 dB with a better residual (-31.4 to -34.0 dB).
- `compare` exits 1 only when `both` is farther than `engine` on a program.
- `Rotor Clav` is a To Rotary program, rendered here on the firmware routing (both programs have the amp off): its Analog reading is -28.1 dB, against -21.9 dB on the rotary routing of [fx-delay-analog-lle.csv](data/fx-delay-analog-lle.csv). The other 19 Analog programs read within 0.3 dB of that CSV.

### D2026

| Condition | State |
|---|---|
| Algorithm and mapping `VERIFIED` | yes (s2, s5; [fx-delay-analog](fx-delay-analog.md)) |
| `ASSUMED` part | the engine sample as the FX bus sample: **approved by the owner** (D2150) |
| LLE proof, committed | `tools/lle_delay_line.py` |
| Opt-out | `--legacy-delay-line`, `--legacy-delay-analog` |
| Nothing worse | no program farther by more than 0.5 dB with both |
| `render_hash`, sweep, guard | `render_hash` unchanged; 144 of 384 renders change, none by 1 dB RMS (largest +0.84 dB, `Lush 12db Pad`), no NaN, silence or new clipping; 17 clip guard **not run** |

Programs with several sounding sources are not compared.

**Ping-pong on organ units** (`delay_ping_pong_analog`) stays opt-in. No factory program has a ping-pong delay on a sounding organ layer, and the ARM capture leaves the organ unit's send matrix straight ([fx-delay-feedback-words](fx-delay-feedback-words.md) s3). On Analog delays the crossed matrix now comes with the default.

## Implications

- `FirmwareFx::delay_line` (on by default since D2150) adds the stage. It applies to every program with the delay on (148 in the factory bank); it changes the sound most where the filter is not Off.

## Follow-ups

1. A recording of a filtered delay with high feedback would confirm the level of the repeats.
2. A hardware recording of a single short note with a feedback effect: is the dry note processed?
