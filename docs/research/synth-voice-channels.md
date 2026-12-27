# Stacked synth layers start on their own voice channels

- **Checked:** 2026-12-27, OS v1.66, `main` `42acbed6` with this change.
- **Sources (local, never committed):** the OS v1.66 update; the factory backup RevK v1.66; the ARM harness (`tools/arm_voice_pool.py`, `play`); `lle_engine_run --wwatch`; `tools/lle_full_census.py`. Data (derived numbers only): [data/synth-voice-channels.csv](data/synth-voice-channels.csv).
- **Question:** [synth-unison-width](synth-unison-width.md) left open why three identical saw layers read -13.5 dB of width natively against -8.8 dB in the LLE ("the firmware layers do not share start phases. Not traced").

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. What the firmware does

| Fact | Evidence |
|---|---|
| A key gives each sounding poly layer its own voice: A, B, C on voices 0, 1, 2 of the first DSP; the next key takes the next never used ones | VERIFIED (run, ARM: `Cinema Rise`, `12dB Sweep`, `Newschool Old J3`, `Analog Creature`) |
| `Dance Lead` and `4 Osc Funk Bass` differ: each layer posts two key words (voices 0 and 1) on a DSP of its own | VERIFIED (run, ARM). The cause (voice mode) was not isolated |
| Two layers of one key write the single-oscillator lane phases of channels 0 and 1 (`DM(0xC1F81)`, `DM(0xC1FB7)`, store site `0x121B03`), channels 2 and 3 get none | VERIFIED (run, LLE, `12dB Sweep`, one C4) |
| The image gives every channel its own phase words | VERIFIED before ([synth-lane-phases](synth-lane-phases.md)) |

So stacked layers of one key start at different phases. The engine started every layer on its own slot 0, channel 0 (all lane words zero): coherent.

LLE check:

```bash
lle_engine_run --dir WORLD --keep-boot-ports --volume 127 --fx-routing firmware --master-clock \
  --fx-reverb off --note-on 1500:60:100 --ticks 1600 --wwatch pno2:0xC1FB7:1
```

`WORLD` is `lle_full_census.build_world` of the census row, `dry` variant.

## 2. Port

Opt-in `--synth-voice-channels` ([D1871](../decisions/D1871-synth-voice-channels-opt-in.md); `synth/voice_channels.rs`, `engine/voice_channels.rs`), needs the OS update file. Default renders are unchanged.

| Point | In the engine | Tag |
|---|---|---|
| Which channel | never used first, lowest number; then oldest released, else oldest held, over the three layers | VERIFIED rule ([synth-voice-pool](synth-voice-pool.md)), ASSUMED that voice number `n` is channel `n mod 16` on every DSP |
| Start | the main oscillator takes lane x of oscillator 0, the stage lanes and the MULTI / SUPER tables take the channel's words | VERIFIED words; ASSUMED that the engine's VA phase runs the same way as the stage word |
| A reused channel | runs on from the phase and increment of its last note | ASSUMED (the chip advances all four lanes; a voice without Unison carries lane 0 only here) |
| Not covered | Mono, Legato and arpeggiator layers, FM, WAVE, SAMPLES: unchanged | |

## 3. Against the LLE

94 factory programs with two or more enabled synth layers and at least one poly Analog layer without arpeggiator. One C4, velocity 100, the ticks of the full census, default flags with `NS4_WAVE_TABLES`, with and without the switch. 37 programs change. EMPIRICAL, one run each. Level gaps are against the median level gap of the 94.

| Measure (37 changed) | Off: median / mean | On: median / mean | Better / worse by over 0.5 dB | Over the limit, off / on |
|---|---|---|---|---|
| dry level | 3.50 / 3.88 | 3.80 / 3.94 | 10 / 9 | 24 / 23 (3 dB) |
| dry colour | 4.30 / 5.43 | 4.40 / 5.27 | 9 / 6 | 20 / 20 (4 dB) |
| dry width | 2.30 / 5.81 | 2.10 / 5.16 | 11 / 4 | 8 / 5 (10 dB) |
| dry tail | 2.00 / 2.55 | 1.30 / 2.18 | 11 / 8 | 1 / 0 (10 dB) |
| wet level | 3.80 / 4.17 | 3.80 / 3.93 | 10 / 7 | 25 / 22 |
| wet colour | 4.50 / 4.99 | 4.10 / 5.07 | 3 / 8 | 19 / 19 |
| wet width | 0.90 / 3.35 | 0.90 / 3.12 | 6 / 4 | 3 / 2 |
| wet tail | 1.80 / 2.44 | 1.40 / 1.85 | 14 / 5 | 1 / 0 |

Score (census, lower is better): median 1.52 to 1.48; 8 better and 3 worse by over 0.25 (worst: `Big Analog Pluck` 1.32 to 2.20, `Eddie OB` 0.88 to 1.43, `Vintage OB Pad` 1.38 to 1.77).

The gain is small and not uniform. The port is what the firmware shows; it does not make these programs equal.

## 4. The width rank of the census

The 66 programs of 2026-12-24 (44 on 2026-12-27) over 10 dB in width were rendered without the OS update file. 43 of the 44 rendered again with it, default flags: 10 are over 10 dB with effects on. Two of the ten are saw stacks without Unison, and their cause is the layer pan, not the phases:

| Program | Width gap, default | With `--synth-layer-pan` |
|---|---:|---:|
| Newschool Old J3 | -29.8 | -1.6 |
| PWM Pan Pad | -28.9 | -0.1 |

The other eight do not move with that switch: Taped Wurly, Wah EP Ondre J (no synth layer), Bounce Clav, Scream Lead AT, Santoor Pluck, Rich FM Pad Whl, Wind Section 1, Stereo AnaStr II. Not traced here.

## Implications

- `--synth-layer-pan` ([synth-layer-pan](synth-layer-pan.md)) is the larger width lever for stacked layers. Its flip needs the D22 guard.
- A default flip of `--synth-voice-channels` needs the D22 guard (17 clips, 384 sweep); neither was run.

## Follow-ups

- Voice assignment of Mono, Legato and arpeggiator layers.
- Whether MULTI and SUPER phase tables run on between notes.
