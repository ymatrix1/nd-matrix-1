# Fine / coarse tune, PURE waves and SYNC pulses against the firmware

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` / `bank0_SRAM.bin` in the ARM harness (settled snapshot), ORG core 2 image (`tools/ns4_dsp_images.py`, `tools/ns4_dsp_ldr.py --sram`), `sharc-org`.
- **Question:** are the synth scales the engine assumes (oscillator tune, PURE pulse widths, PURE sine / triangle, SYNC pulse 33 / 10) the firmware's?

## 1. Short answer

| Item | Firmware | Engine before | Tag |
|---|---|---|---|
| Fine / coarse tune | common word 0 `= (coarse + fine / 100) x 2^24` (Q8.24 semitones) | `fine + 100 coarse` cents: equal | VERIFIED (ARM run) |
| PURE pulse widths | `2 x DM(0xC15AE) / 2^32` = 1/2, 1/3, 1/10 | 0.5, 0.33, 0.10, polyBLEP, with DC | VERIFIED (ARM words, oracle stage) |
| SYNC pulse 33 / 10 | stage `0x122C5C` with words `0x55555580`, `0x73333300` | the idle word of SYNC square | VERIFIED (ARM words, oracle stage) |
| PURE sine / triangle | stages `0x120CD0`, `0x121183` | `sin` / naive triangle | VERIFIED (oracle stage) |

## 2. Tune

`tools/synth_tune_law.py` sets both value cells of layer A and dispatches `kOscTuneCoarse` (0x12A) and `kOscTuneFine` (0x129) in both orders, checking every word sent. Each id sends the sum of the values applied so far: the first carries its own term alone, the second the sum.

```
uv run --with unicorn --with capstone python tools/synth_tune_law.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/settled.snap
487 coarse/fine pairs, 5844 words, 0 mismatches, worst 1 steps of 2^-24 semitone
```

So the two ids do not overwrite each other. This corrects "the last write wins" in [synth-knob-laws](synth-knob-laws.md). The same law at program recall, which also covers the stored fields, is VERIFIED in [synth-knob-laws](synth-knob-laws.md#program-recall-of-the-tune-word).

## 3. Pulse words

The strip apply function writes `DM(0xC15AE)` per wave type ([data/synth-p-words.csv](data/synth-p-words.csv)). A re-run of `tools/synth_p_writer.py capture --variants 1` reproduced the rows of types 3, 4, 5, 30, 31, 32 exactly. No other wave of the two categories has a row.

## 4. Stages

`python tools/synth_wave_oracle.py --image <core2_sram.bin> --stage <pc>` (random pitch ratios, weights, gain, phases and pulse words):

| Stage | Result |
|---|---|
| `0x120CD0` sine | 320 of 320 output words equal |
| `0x121183` triangle | 320 of 320 |
| `0x121B99` pulse | 320 of 320 |
| `0x122C5C` SYNC 3..5 | 320 of 320 |

Port: `synth/fw_pure.rs`. It is not bit exact: against the models it stays under 2e-6 (sine) and 2e-5 (the rest) on the grid of `tools/synth_stage_golden12.py` (8 start phases over the cycle, 8 increments from 0.002 to 0.47 cycles per sample, through the fades). Forms used:

- sine: `g u (c12 + q (c14 + q (c16 + q c18)))`, `u = 4 |frac(t + 3/4) - 1/2| - 1`, `q = u^2`, `g = 2.1701.. (B + clip(A - f, +-B))`, `f = 2 i`.
- triangle: `g(i) (P(t, f 4/3) - P(t - 1/2, f 16/9))`, `P(p, r) = xo^2 - (1 - min(1, |x / 2f|))^3 r`, `x = 2 p` wrapped to `[-1, 1)`, `xo = 2 p - 1`.
- pulse: `g(i) (s(t) - s(t - d))`, `s` the firmware saw core, `d` the duty.

`i` is cycles per SY frame, so fades and windows keep their Hz at any engine rate.

## 5. Factory sweep, switch off against on

`program_sweep` over the 384 programs of the factory backup (engine defaults, 96,000 frames per program), once without and once with `--synth-pure-waves`, in shards of 16 programs (`--every 24 --skip 0..23`). 11 programs differ, 373 render identical statistics, no panic, NaN or Inf appears with the switch on.

| Program | RMS off | RMS on | RMS change dB | Peak off | Peak on |
|---|---|---|---|---|---|
| Bank A/Pinky Lead | 0.14815 | 0.14778 | -0.022 | 0.6146 | 0.6188 |
| Bank B/Sync Pulse Whl | 0.21647 | 0.21073 | -0.233 | 0.7077 | 0.6625 |
| Bank B/Unity Whl | 0.07788 | 0.07362 | -0.489 | 0.3872 | 0.4006 |
| Bank C/Lyle Lead J3 | 0.02690 | 0.02676 | -0.045 | 0.0588 | 0.0577 |
| Bank D/Chip Bass | 0.00952 | 0.00946 | -0.057 | 0.1291 | 0.1246 |
| Bank D/Hera Pad Whl | 0.15289 | 0.14960 | -0.189 | 0.6187 | 0.6348 |
| Bank D/Rose Synth Piano | 0.04075 | 0.04075 | +0.000 | 0.2744 | 0.2744 |
| Bank E/Flammable AT | 0.08374 | 0.08374 | +0.000 | 0.2741 | 0.2741 |
| Bank E/J3 Soul Lead | 0.03011 | 0.03017 | +0.017 | 0.1196 | 0.1201 |
| Bank F/Circus Box | 0.02245 | 0.02245 | -0.001 | 0.3263 | 0.3262 |
| Bank F/ZigZag Arp J3 | 0.00309 | 0.00309 | -0.008 | 0.0130 | 0.0123 |

These are level statistics, not a listening check and not the D22 clip score.

## Implications

- Tune needs no code change.
- `--synth-pure-waves` renders PURE sine, triangle, pulses and SYNC pulses as the firmware does (D1304, opt-in). The PURE stages do not read Osc Ctrl; the SYNC pulse stage does, as its spread word.
- Level (`P[16]` 0.175 / 0.2 / 0.25 per pulse) stays with the P table.

## Follow-ups

1. Default flip: run the D22 17 clips with and without `--synth-pure-waves`.
2. SHAPE saw (`0x12169D`) is a separate opt-in ([synth-shape-saw](synth-shape-saw.md)).
