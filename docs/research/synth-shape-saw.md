# Synth Shape saw and Shape triangle words

Checked: 2026-12-23 (OS v1.66).

Sources: ORG core 2 stages `0x12169D` and `0x1212D3` in the SHARC oracle (`tools/synth_wave_oracle.py`), model `tools/synth_wave_model.py`.

Question: what do SHAPE wave 1 (saw) and wave 0 (triangle) play, and which word does Osc Ctrl give them?

## 1. Shape saw (VERIFIED)

```bash
python3 tools/synth_wave_oracle.py --image target/dsp/dsp_image_2_ORG.d/core2_sram.bin --stage 0x12169D
```

320 of 320 output words equal at random `s5`. Each oscillator is two half-amplitude calls of the saw helper `0x12501F`, the second offset by `2 FIX(-s5 2^30)` phase words:

```text
a    = 2 i_sy                          i_sy: increment in cycles per SY frame
g    = C (B + clip(A - a, +-B))        the saw helper fade
out  = g / 2 (saw(p) + saw(p - s5 / 2))
s5   = Osc Ctrl knob / 127, plus modulation (s3)
```

At knob 0 it is the plain saw. At 127 it is the saw an octave up. The engine played a plain saw at every knob position.

## 2. Shape triangle (VERIFIED, no change)

`--stage 0x1212D3`: 320 of 320 words equal. Its shape word is `clip(s17 + s19, 1)` with `s17 = knob / 127` (s3; [synth-osc-ctrl-law](synth-osc-ctrl-law.md) has the control words). The default table's SHAPE row multiplies the knob by 1.0, so the engine already gives the stage the firmware word. The row's gain and cutoff factor stay empirical.

## 3. The knob word (VERIFIED)

A `kOscCtrl` edit writes `-0.5 + knob / 127` to `DM(0xE02EE)` ([synth-knob-laws](synth-knob-laws.md)). With that word sent to the oracle and no modulation, `s5 = DM(-5, I2)` and `s17 = DM(17, I2)` of a sounding voice are both `knob / 127`:

```bash
python3 tools/synth_shape_knob.py --image target/dsp/dsp_image_2_ORG.d/core2_sram.bin
```

128 of 128 knob positions, worst error 5.7e-6 (about 9 minutes). Not traced: a program load (not a knob edit) writing the same word.

`tools/synth_wave_oracle.py` now draws a random `s5` for Shape saw, Shape square, Super, Super 1, Multi and Misc 1 too; each stays 320 of 320 words equal.

## 4. Implications

- `--synth-fw-shape` plays stage `0x12169D` for SHAPE wave 1 ([D1291](../decisions/D1291-synth-shape-saw-stage-opt-in.md)).
- The census item "Shape triangle uses a fitted shape word" needs no engine change.

## 5. Follow-ups

- A hardware recording of a Shape saw sweep would confirm the level against the plain saw.
