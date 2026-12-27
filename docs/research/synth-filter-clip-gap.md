# Why the chip filter laws score worse on the 17 clips

- **Checked:** 2026-12-27, OS v1.66.
- **Sources (local, never committed):** factory backup v1.66, `lle_engine_run`, `lle_census_native`, `ns4 render-patch`; the clip scores of [pc-bean-items](pc-bean-items.md) s1. The video and its detected notes are on the owner's computer and were not available.
- **Question:** `--synth-filter-law 1.0` with `--synth-fw-env-law` is closer to the LLE, yet the 17 clip mean goes from 3.948 to 4.611. Which clips and switch, and does our port or our test setup miss something?

## 1. Which clips, which switch

| Clip | Loss of the pair | Mostly from | Program morph of the filter |
|---|---:|---|---|
| pad_silk | +3.83 | both, about equally | cutoff on the wheel; filter velocity on |
| mega_line | +3.14 | factor (no filter envelope) | cutoff and resonance on the wheel |
| sine_pluck | +1.84 | factor | cutoff on the wheel; filter velocity on |
| horizon_whl | +1.19 | factor | cutoff, envelope amount and level on the wheel |
| lead_smooth | +0.76 | factor (alone +3.34, the envelope law recovers it) | cutoff on aftertouch |
| sweep_12db | +0.35 | factor | none |

The six lose 11.1 points between them; over 17 clips that is 0.65 of the 0.66 change of the mean, the other clips nearly cancelling.

## 2. What the harness assumes

`tools/synth_validate.py` replays the notes detected in the video at velocity 100, with mod wheel, aftertouch and pedal at 0. None of the four is observed (ASSUMED).

## 3. The port against the LLE

Same program, note 60, velocity 100, effects on; native minus LLE colour gap in dB (EMPIRICAL, one run).

| Program | Wheel | Defaults | The pair |
|---|---:|---:|---:|
| Silk Pad | 0 / 127 | 15.2 / 12.5 | 5.7 / 6.4 |
| Mega Line Whl | 0 / 127 | 7.1 / 5.2 | 4.2 / 4.8 |
| Smooth Lead | 0 / 127 | 3.4 / 3.0 | 1.4 / 2.3 |
| 12dB Sweep (no wheel morph) | 0 / 127 | 5.1 / 5.1 | 2.8 / 2.8 |

The wheel changes the LLE's own colour by 7.1 dB (Mega Line) and 7.5 dB (Silk Pad). The pair stays near the LLE at both ends, so the morph is ported. At the harness's inputs the emulated firmware would miss the recordings too (inference: the LLE was not scored against the clips).

Aftertouch was not run against the LLE.

## 4. What the unobserved inputs are worth

Share of power at 1.5 to 3 kHz of the pair, in dB over the defaults at velocity 100 and wheel 0; note 60, native only.

| Program | Velocity 20 / 40 / 64 / 100 / 127 | Wheel 0 / 32 / 64 / 96 / 127 |
|---|---|---|
| Silk Pad | -3.9 / -3.0 / -0.4 / +10.2 / +14.6 | +10.2 / +12.9 / +16.5 / +18.4 / +20.7 |
| Mega Line Whl | -5.3 at every velocity | -5.3 / -1.7 / +1.6 / +3.9 / +5.1 |
| Horizon Whl | -9.2 at every velocity | -9.2 / -4.4 / -0.6 / +3.7 / +8.3 |
| Smooth Lead | -2.5 at every velocity | -2.5 / -2.6 / -2.8 / -2.9 / -4.0 |

- Silk Pad: the defaults already fit the recording's presence (-0.9 dB). The pair gives the same presence at velocity 64; the harness assumed 100.
- Mega Line and Horizon: the recording is brighter than the pair. A wheel part way up closes the difference, and the harness assumed 0. On Mega Line even the defaults are 6.3 dB darker than the recording.
- Sine pluck is 35 dB off under every option and tells nothing about these switches.
- Smooth Lead and 12dB Sweep are not explained by velocity or wheel; their losses are the two smallest.

## Implications

- No port fault was found for the morphs or the two laws. The clips that carry most of the loss cannot judge the laws without their velocity and wheel.
- This is an explanation, not a proof. The inputs that fit best must not be chosen by score.

## Follow-ups

On the owner's computer, at the repository root (`BK` the factory backup, `W` an empty directory):

1. Look at the video at A:86 (2398 s), A:48 (1372 s) and A:16 (290 s): is the mod wheel up, and how hard are the keys played?
2. Run the sensitivity of the three clips, then `python tools/synth_validate.py summary` on each file:

```bash
cargo build --release -p nord-core --bin ns4
python tools/synth_validate.py run --video PartA.webm --backup BK --workdir W \
    --only pad_silk --variants strip+st+tbl --velocity 64 \
    --extra=--synth-filter-law --extra=1.0 --extra=--synth-fw-env-law --out pad_v64.json
python tools/synth_validate.py run --video PartA.webm --backup BK --workdir W \
    --only mega_line horizon_whl --variants strip+st+tbl \
    --extra=--synth-filter-law --extra=1.0 --extra=--synth-fw-env-law \
    --extra=--cc --extra=1:64@0 --out whl64.json
```

Repeat both without the three law `--extra` flags: the comparison is only fair when the defaults get the same velocity and wheel.
