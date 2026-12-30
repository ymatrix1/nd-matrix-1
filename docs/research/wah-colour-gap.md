# Wah colour gap, native against the LLE (bean ns4-w929, package W6)

- **Checked:** 2026-12-26, `main` @ `02bccf3c`, OS v1.66, release build.
- **Sources (local, never committed):** factory bank v1.66, v1.66 chip images, `tools/lle_full_census.py run --piano-post-stage`, `lle_engine_run --probe`, a scratch harness that feeds the oracle's effects-off render through `LayerFxChain`, a temporary engine patch for s4 (reverted).
- **Question:** why do the four factory Wah programs differ 10 to 17 dB in colour with matching sources ([lle-mixed-program-piano](lle-mixed-program-piano.md) s7)?

All numbers are **EMPIRICAL**: one deterministic run, note 60, velocity 100. "Colour" is the census mean absolute third-octave gap with effects on, in dB.

**Superseded in part (2026-12-30, [wah-input-level](wah-input-level.md)):** these runs had the oracle's FX cores at half the firmware pass rate. At the firmware rate ([D1742](../decisions/D1742-lle-fx-firmware-pass-rate-default.md)) `Clav LFO Wah Whl` reads 1.4 dB with the rocker filter bypassed and 3.9 dB with it on, not 9.6, with the port unchanged.

## 1. Short answer

| Part of the gap | Cause | State |
|---|---|---|
| A-WAH (`kFx1Type` 6, 7): most of 10 to 17 dB | The piano level into the envelope follower | Closed by #1486 |
| LFO WAH (`kFx1Type` 8): about 3 of 9.6 dB | The oracle calls the routine once per 4 frames, the port once per 2 (OQ38) | Open, no change |
| The rest (A-WAH 4 to 8 dB, WAH about 6 dB) | Not attributed. Level (A-WAH) and LFO phase (WAH) move it | Open |

The routines themselves are ports checked word for word against the oracle ([fx-vs-oracle](fx-vs-oracle.md)). No default is changed.

## 2. The old numbers and today's

| Program | Mod 1 type | At `bb7c7e02` | At `02bccf3c` |
|---|---:|---:|---:|
| Classic Wah Clav | 6 | 17.1 | 4.1 |
| Stereo Wah Clav | 6 | 13.1 | 7.0 |
| Wah EP Ondre J | 7 | 10.1 | 8.1 |
| Clav LFO Wah Whl | 8 | 9.6 | 9.6 |

`bb7c7e02` reproduces the earlier note. The oracle renders of the two commits are byte identical (checked on Classic Wah Clav and Wah EP Ondre J), so only the native side moved. `git bisect --first-parent` on the native renders names merge `4f6fedb1` (#1486).

## 3. A-WAH follows the input level

Stage alone, fed with the oracle's effects-off render, input gain swept and divided out again (reverb off, so these are not census scores):

| Input gain (dB) | -12 | -6 | 0 | +6 | +12 |
|---|---:|---:|---:|---:|---:|
| Classic Wah Clav | 3.0 | 2.8 | 3.8 | 9.0 | 17.9 |
| Stereo Wah Clav | 4.6 | 5.5 | 7.6 | 8.4 | 16.9 |
| Clav LFO Wah Whl (type 8, linear) | 9.7 | 9.7 | 9.7 | 9.7 | 9.7 |

The absolute level of the oracle is unknown, so the remaining A-WAH gap cannot be judged below the level uncertainty.

## 4. LFO WAH call rate

| Fact | Evidence |
|---|---|
| Static words of the oracle instance (`fx1:0xC1884`) equal the port's, including the increment `0x103200` | `--probe` |
| The phase accumulator `c[-31]` advances 22 increments per 88 frames | `--probe` at 12,000, 12,048 and 12,096 ticks |
| So the oracle sweeps at about 2.7 Hz and the port at about 5.4 Hz | both |
| Port in 4-frame calls (`mod1_rest_frames = 4`), stage alone | colour 9.7 to 6.6, 5.4 at the best LFO phase |
| Feeding only 2 of each 4 frames through the port (a model of block count 1 in a 4-frame pass) | 12.0, worse |

End to end, with every chain set to `mod1_rest_frames = 4` (temporary patch):

| Program | Colour, 2-frame calls | Colour, 4-frame calls |
|---|---:|---:|
| Clav LFO Wah Whl | 9.6 | 6.6 |
| Wah EP Ondre J | 8.1 | 5.8 |
| Stereo Wah Clav | 7.0 | 6.2 |
| Classic Wah Clav | 4.1 | 6.1 |

This is not a reason to change the port. The 4-frame pass is the harness's choice (`FRAMES_PER_PASS`), [fx-mod-call-rate](fx-mod-call-rate.md) reads one call per 2 frames from the firmware, and which of the two the instrument does is OQ38.

## Implications

- LFO rates of FX stages in LLE censuses may be half the port's for this reason. Do not read such a colour gap as a port error before OQ38 is settled.
- A level change upstream of an A-WAH changes its colour.

## Follow-ups

1. OQ38: the pass length of the piano unit in the running instrument.
2. A hardware clip of Clav LFO Wah Whl would settle the sweep rate by itself (2.7 against 5.4 Hz).
