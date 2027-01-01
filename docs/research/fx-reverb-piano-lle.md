# The piano reverb routine against the LLE, on the same input

- **Checked:** 2026-12-31
- **Sources (local, never committed):** OS v1.66 update file, the factory bank, `lle_engine_run` with the firmware routing and FX call rate. No hardware recording. Numbers and program names only: [fx-reverb-piano-lle.csv](data/fx-reverb-piano-lle.csv).
- **Question:** [reverb-call-rate](reverb-call-rate.md) s4 left `--fx-reverb-piano-routine` opt-in because no piano render could judge it. Can it be judged now?

## 1. Method

`tools/lle_reverb_piano.py`. For every piano-only factory program with a reverb (77), the LLE renders it with all effects off and with only the reverb on (1.25 s, note 60, velocity 100). The effects-off audio goes into the native rack of the program with only the reverb on (`fx_same_input`), once with the 4-frame routine and once with the 2-frame routine. Residual is the power of the sample-aligned difference over the LLE's power.

- The reverb is linear, so the ASSUMED level offset between the two sides cancels.
- 64 programs compare. The other 13 have two sounding piano layers, which `fx_same_input` does not cover.
- To Rotary programs are rendered on the firmware routing like the others: both of their programs have the amp off, so nothing goes To Rotary. On the assumed rotary routing the two Rotor programs read worse (the tap routing cannot judge a piano reverb, [reverb-call-rate](reverb-call-rate.md) s4).

## 2. Result

| | 4-frame routine (old default) | 2-frame routine |
|---|---:|---:|
| Residual, median dB | -15.7 | -21.7 |
| Better / worse / within 0.5 dB | | **61 / 0 / 3** |
| Level gap, median / max abs dB | 0.1 / 2.7 | 0.1 / 1.5 |
| Colour gap, median / max abs dB | 0.7 / 3.5 | 0.3 / 2.2 |
| Tail gap, median / max abs dB | 1.0 / 6.4 | 0.3 / 1.9 |
| Width gap, median / max abs dB | 0.45 / 8.0 | 0.15 / 6.2 |

Every number is **EMPIRICAL**.

### Secondary metrics that move the wrong way

Four Room programs (types 4 and 5) have a better residual but one gap over 1 dB larger:

| Program | Metric | Gap dB, old to new | Residual dB, old to new |
|---|---|---|---|
| `Jealous Upright` | level | 0.3 to -1.5 | 0.9 to -3.3 |
| `Old Room Upright` | level | 0.2 to 1.3 | -2.9 to -6.1 |
| `Slightly Detuned` | width | 1.2 to -3.7 | -4.6 to -8.3 |
| `Velvet Bop` | width | 0.2 to 1.9 | -7.5 to -10.9 |

- By 0.25 s window the 2-frame routine is closer in every window on three of them. `Velvet Bop` is 2.8 dB farther in the first window (-14.5 to -11.7 dB) and 6 to 10 dB closer in the other three.
- In the last window the residual of all four is above 0 dB: the late tails no longer correlate. Turning the reverb ring words off alone moves the same level and width gaps by 0.4 to 4.3 dB, so these gaps are not a finer measure than that. **ASSUMED** reading: the reverb's moving taps are not in phase with the LLE's in the late tail.

## 3. D2026

The switch stays opt-in ([D2149](../decisions/D2149-piano-reverb-routine-stays-opt-in.md)).

| Condition | State |
|---|---|
| Algorithm and mapping `VERIFIED` | multi-tap 2-frame routine word for word on the ten types (`tests_fw_rvbm_piano.rs`, 40-bit path); Spring routine `0x12435C` word for word on 8 cases of 3000 calls (`tests_fw_rvb_piano.rs`, 40-bit path; the test found and fixed a rounding of the core output, [reverb-call-rate](reverb-call-rate.md) s3) |
| LLE proof, committed | `tools/lle_reverb_piano.py` |
| Opt-out | not needed while opt-in |
| Nothing worse without a fix | **not met**: the four secondary gaps of s2, no fix |

## 4. With the switch on

Measured with the routine as default, before the merge of D1763 (pedal noise). The default render does not change.

- **`render_hash`:** only the `engine` segment moves (peak +0.83 dB, RMS -0.33 dB).
- **Factory sweep** (`program_sweep`, 384 programs): 137 renders change, RMS moves 1 dB or more on one (`Silent Upright`, +2.4 dB, peak +3.9 dB) and 3 dB or more on none. NaN, Inf, silent, clipped and clamped counts are unchanged. Only the 64 programs of s2 and `Silent Upright` were compared with the LLE.
- **`Silent Upright`** also sounds a synth layer, so the run of s2 leaves it out. With the synth section switched off in a temporary copy (one-off, not in the tool): residual 1.2 to -2.9 dB, level -4.6 to -0.2 dB, colour 5.3 to 0.9, tail 2.8 to 0.2, width 2.6 to 0.9.
- **CPU:** not measured. The reverb core runs twice as often on piano layers.
- The 17 clip guard was not run (no clips in this environment).

## Implications

- The routine is ready to be the default on the owner's approval.
- Organ layers and the GLOBAL reverb are not touched by the switch.

## Follow-ups

1. The late Room tail: align the moving taps, then judge the four gaps again.
2. The 13 programs with two sounding piano layers are not compared.
3. Measure the CPU cost.

## Reproduce

See the header of `tools/lle_reverb_piano.py`.
