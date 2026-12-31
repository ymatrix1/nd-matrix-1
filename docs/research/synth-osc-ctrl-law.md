# Osc Ctrl: knob, LFO and oscillator envelope

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 ORG core 2 SRAM image; `sharc-org`, `sharc-disasm`; ARM recall of 20 factory programs on the unicorn harness (`tools/arm_program_load.py`).
- **Question:** what does the DSP hand the oscillator stages as Osc Ctrl, and which stages read it?

## 1. The control words

The ORG core 2 pass (pc `0x126935..0x126960`) builds, per channel:

```text
s5  = clip((w8 + o) + (w10 + p) lfo + w20 env, +-0.5) + 0.5     DM(-5, I2),  lane x 0xC1F91
s17 = clip(w8 + o, +-0.5) + 0.5                                 DM(17, I2),  0xC1FA7
s19 = clip((w10 + p) lfo + w20 env, +-1)                        DM(19, I2),  0xC1FA9
```

| Term | Meaning | Evidence | Tag |
|---|---|---|---|
| `w8` | strip copy of common word 6, `-0.5 + knob / 127` (`kOscCtrl`) | probe cases; the ARM law is in [synth-osc-ctrl-fixed](synth-osc-ctrl-fixed.md) | VERIFIED |
| `w10` | strip copy of common word 8, the LFO depth | probe cases, ARM recall (s2) | VERIFIED |
| `lfo` | smoothed `wave + DM(0xC13A9)`, read at `DM(0xC1E34)`; the offset word is per stage (s2) | probe cases, [synth-lfo-output](synth-lfo-output.md) | VERIFIED |
| `env` | oscillator envelope chain `DM(0xC1192)`, already scaled by common word 12 (`Env Amt / 60`); both signs in s1.1 | probe cases | VERIFIED |
| `w20` | strip word 20: 1 when the envelope points at Osc Ctrl, 0 when it points at pitch | ARM recall | VERIFIED |
| `o`, `p` | second offsets (`DM(0xC271A)`, `DM(0xC271C)`) | zero in the runs; other writers not searched | ASSUMED zero |

Command (7 cases of knob, depth, envelope amount and LFO offset against the law fed the oracle's own `lfo` and `env`, then 6 runs of the envelope chain of s1.1; worst error 7.8e-6):

```bash
python tools/synth_osc_ctrl_law.py --image DIR/core2_sram.bin
```

### 1.1 The envelope term at both signs

For the amount `a = Env Amt / 60` and the envelope level `L`:

```text
env = G/128 (a L)            a >= 0
env = G/128 (|a| (1 - L))    a < 0
```

A negative amount starts at `|a|` and closes as the envelope rises. With Osc Env velocity `G` is the `g` of the key word, whose byte 1 is `0x80 + g` ([keydown-zones](keydown-zones.md) s7), and reads 128 at 127; without it the factor is 1. VERIFIED, `tools/synth_osc_ctrl_law.py`.

| Evidence | Detail |
|---|---|
| The word that does it | strip word 24 (`DM 0xE0018`) `= -1.0`, sent at every program recall (7 captures with `tools/arm_dsp_capture.py`, ORG core 2). Without it the chain reads `a L` at both signs |
| Sign | flipping the sign of `Chrome Layer` C (`-21` to `+21`) changes one ARM word, common word 12 |
| Velocity | with the flag on, the ARM sends the amount to `0x182` and 0 to common word 12; at key byte 64 the whole term is halved |
| Whole program | the full recall of `Helium Whl` (A, `-9`) in the oracle: the `-9` and `+9` terms add to `0.15` at every pass, before the key, held and released |

The probe of 2026-12-23 before this section did not send word 24 and so read `a L` for negative amounts (D1273). The FM port of the open pull request ymatrix1/nd-matrix-1#1313 reads `a L + |a|` from the LLE, which agrees; with velocity it scales `L` alone, which these runs do not support.

The chain also carries the term with `w20 = 0` (envelope aimed at pitch). Whether the pitch stage reads this chain, and so what Env To Pitch does with a negative amount, is not checked.

`w8` closes the link marked ASSUMED in `synth/p_stage_words.rs`: the word the ARM writes to `DM(0xE02EE)` is the one that reaches `s5`.

## 2. The LFO depth and offset words depend on the stage

ARM recall of 20 factory programs, common word 8 against the stored LFO amount `A` (0..127) and the offset word `DM(0xC13A9 + 0x50 layer)`, LFO destination Osc Ctrl:

| Stage | Depth word | Offset | Effective law |
|---|---|---|---|
| Shape triangle `0x1212D3`, Shape square `0x121AB5` (4 layers) | `A / 127` | 0 | `s19` term `-A/127 .. A/127` (bipolar) |
| every other stage (saw, Shape saw, Shape sine, sync, multi, super, FM) | `A / 254` | 1 | `s5` term `0 .. A/127` (upward only) |

With another destination the depth word is 0. For the pitch destination the offset is 0 with the triangle and 1 with every other wave ([synth-lfo-pitch-range](synth-lfo-pitch-range.md); the recall above saw only the 0). This narrows the "1.0 for every destination" reading of [synth-lfo-output](synth-lfo-output.md), which was taken on the edit path of one program.

## 3. Which stages read it

| Stages | Reads | Evidence |
|---|---|---|
| Shape saw `0x12169D`, Shape 3 / 4, Shape sine, Sync 1..8, Sub, Multi, Super, Misc 2 | `s5` | bit exact at random `s5` in `tools/synth_wave_oracle.py` |
| FM `0x124269`, `0x12453F` | `s5` | listing: `R4 = DM(-5, I2)` (`sharc-disasm` at twice the pc) |
| Shape triangle `0x1212D3`, Shape square `0x121AB5` | `s17`, `s19` | stage models, bit exact |
| Pure sine, triangle, saw, pulse, noise, Misc 0, Misc 1 | neither | models without a control input stay bit exact at random `s5` (160 of 160 words each, same tool with the stage added to `S5_STAGES`) |
| WAVE `0x1247B6`, Samples `0x124B6D` | neither | listing: no access to `DM(-5, I2)` |

Shape square width: `W = clip(clip(s17, room) + s19, 1)`, `room = 1 - min(1, 5.5 a)`. Shape triangle: `W = clip(s17 + s19, 1)` before its own pitch factor. Shape saw: second saw shifted by `2 FIX(-s5 2^30)` phase words.

## Implications

- `--synth-fw-osc-ctrl` (`SynthLayer::fw_osc_ctrl`, default off) plays sections 1 to 3 on the modelled stages; spec [synth-engine](../specs/synth-engine.md) 4.9.
- LFO or Osc envelope to Osc Ctrl doing nothing on a sample, WAVE, pure, noise or Misc 0 / 1 layer is what the firmware does.
- The knob itself reaches Shape square: the default engine plays a fixed 0.5 there.

## Follow-ups

- The LFO wave shapes and the one-pole smoother of `lfo` (coefficient `0x3F7DA3C2`) are not ported here.
- The velocity factor of the envelope (`G / 128`) is VERIFIED on this destination by [synth-velocity](synth-velocity.md) s8.
- Writers of the second offsets `o`, `p` (morph or controller paths).
