# The synth LFO smoother runs once per two SY frames

- Checked date: 2027-01-01, OS v1.66.
- Sources (local, never committed): OS 1.66 images, factory bank, `lle_engine_run`, `tools/lle_lfo_smoother_rate.py`.
- Question: at what rate does ORG core 2 apply the LFO smoother `y = x + c (y - x)` ([synth-lfo-law](synth-lfo-law.md))? The coefficient was verified, the rate was `ASSUMED`.

## Result

| Item | Finding | Tag |
|---|---|---|
| Rate | Each of the six smoothed float outputs (`DM(0xC1E34 + 10 k)` and the word after it for LFO `k` = 0, 1, 2: two lanes of three layers; the two words after each pair are fixed point copies, [org-dsp-map](org-dsp-map.md) s3) is stored 21,700 times per second, against 21,701.2 for half the SY frame rate of 43,402.34 Hz | VERIFIED (run) |
| Engine | `synth/fw_lfo.rs` already uses that rate | VERIFIED (code), no change |

`Dual Gates`, one note, runs of 3,000 and 9,000 ticks; the rate is the difference of the store counts over the difference of the lengths.

```bash
cargo build --release -p nord-tools --bin lle_engine_run
uv run --with numpy python tools/lle_lfo_smoother_rate.py "Dual Gates.ns4p" --lle-dir DIR --work W
```

Limits: the count is on the full-machine simulation, whose pass scheduling follows the firmware's DMA blocks of two frames; it was not measured on hardware.

## Implications

- The census row `synth.lfo.smoother` (105 programs) is removed. The sound does not change.

## Follow-ups

None.
