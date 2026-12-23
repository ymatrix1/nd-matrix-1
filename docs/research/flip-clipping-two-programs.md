# The two programs that start clipping with the #1314 default flips

- **Checked:** 2026-12-23. Port: `main` at `58537920` and PR 1314 at `617b9a1e`. OS v1.66, release build.
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, OS v1.66 images, `program_sweep`, `lle_census_native`, `lle_engine_run` through `tools/lle_full_census.py` (`run_oracle`). Two throwaway patches, not committed: the port's final clamp divided by 8 (to read the level ahead of it), and `NS4_LLE_FX_EDIT=1BC=<amount << 16>` added to the `--fx-reverb` edits of `lle_engine_run`.
- **Question:** `Bank F/Synth Clarinet` (328 samples) and `Bank F/Unclocked Pad` (87) clip with the #1314 flips on. Would the firmware saturate too, or is the port too loud, and where?

Tags follow `.agents/rules/provenance-in-code.md`. Every number is **EMPIRICAL**: one deterministic render of a harness. The simulator is not the instrument. Chord: notes 48, 55, 64, 72 at velocity 100, in 2 s renders (`program_sweep` releases them at 1.5 s, the other renders hold them).

## 1. Short answer

1. **The simulated firmware does not saturate.** At the DAC it peaks at -10.3 dBFS (Synth Clarinet) and -19.2 dBFS (Unclocked Pad). No hardware measurement exists.
2. **The port had no headroom before the flips.** On `main` the two programs peak at -0.05 and -0.02 dBFS ahead of the clamp. Any added level clips them.
3. **The port is louder than the simulator with no effects at all** (section 3), so the excess is in the source and level mapping, ahead of delay and reverb.
4. **Synth Clarinet is mostly the delay ping-pong switch, not the ring words.** Unclocked Pad is the ring words.

## 2. Which switch

`program_sweep` render (48 kHz, 96,000 frames). "Only X" is the #1314 build with the other 19 new `--legacy-*` opt-outs passed. With all 20 passed, the render equals `main` (same clip count, peak and RMS).

| Configuration | Synth Clarinet: clipped samples | peak ahead of clamp, dBFS | Unclocked Pad: clipped | peak, dBFS |
|---|---|---|---|---|
| `main` default | 0 | -0.05 | 0 | -0.02 |
| #1314, all on | 328 | +1.62 | 87 | +0.90 |
| #1314, ring words opted out | 165 | +0.90 | 0 | -0.43 |
| only reverb ring words | 20 | +0.47 | 80 | +0.71 |
| #1314, delay ping-pong opted out | 19 | +0.45 | 86 | not measured |
| only delay ping-pong | 74 | +0.72 | not measured | not measured |
| only delay feedback rate | 0 | -0.05 | not measured | not measured |

- Synth Clarinet with both ping-pong and ring words opted out clips 0 samples.
- On `main`, `program_sweep` ignores flags it does not know (`--fx-reverb-ring-words` included) without an error. `lle_census_native` does read them.

## 3. Port against the simulator

Simulator: `--fx-routing firmware --master-clock --volume 127`, chips PNO, ORG, FX (and SY for the Pad's sample layer), `NS4_LLE_FIR_ACCEL=1`, 48,000 ticks. DAC level = host + 6.02 dB ([master-stage-clamp](master-stage-clamp.md)). Port: `lle_census_native` at 43,402 Hz. Port unit = DAC fraction is **ASSUMED** (OQ20, OQ24).

| Render, dBFS | Synth Clarinet peak | RMS | Unclocked Pad peak | RMS |
|---|---|---|---|---|
| Simulator, type only or type + amount | -10.29 | -19.57 | -19.17 | -35.64 |
| Simulator, no reverb edit | -10.30 | -19.57 | -19.17 | -35.64 |
| Port, per-layer effects off | -0.34 | -9.24 | -3.95 | -14.86 |
| Port, `main` default | 0.00 (clamped) | -9.64 | -0.09 | -14.17 |
| Port, `main` + ring words | 0.00 (clamped) | -9.55 | 0.00 (clamped) | -13.21 |

- **The simulator's effects are effectively absent here.** The reverb adds -50 dB (Clarinet) and -32 dB (Pad) relative to the run without it, even with the amount sent. The delay was not verified to run. So the simulator figures are dry figures.
- That does not change the verdict: the port's whole effects chain, flips included, adds 2 dB (Clarinet) and 5 dB (Pad) of peak over its dry render, against 10 dB and 19 dB of simulator headroom. The ported reverb's wet level matched the LLE within 0.5 dB on the piano path, where the LLE does run it ([reverb-lle-double](reverb-lle-double.md)).
- **Gap with effects off:** 10.0 dB peak and 10.3 dB RMS (Clarinet), 15.2 and 20.8 dB (Pad).
- The Clarinet gap is close to the -10.4 dB FX1 stage that the port does not model by design ([absolute-level-chain](absolute-level-chain.md)). This is consistent, not proof: over the 116 synth-only programs of [native-vs-lle-full-sound](native-vs-lle-full-sound.md), port minus simulator at the DAC is +2.9 dB median, -7.9 (p10) to +12.0 (p90). There is no single offset to remove.
- The Pad figure is weak. The census marks it `oracle limit: sample octave`, and it mixes a sample layer and arpeggiated layers. Do not read its gap as a port level error.

## Implications

- The two new clipping programs do not show that the ping-pong law or the ring words are wrong. They were already at full scale.
- Opting those switches out would hide the symptom and leave the level question open.
- A trim or an FX1-like stage in the port would move every program. That is a level calibration decision (D22, OQ24), and one chord on two programs does not support it.

## Follow-ups

- Make `program_sweep` reject unknown flags.
- Report `master_bus.clamped_frames` in the sweep: the output filter can smooth a short overshoot below the 0.99999 threshold of `clipped`.
- Find why the reverb barely reaches the output of a synth program in `lle_engine_run`, even with the send amount set.
- Hardware: record these two programs on a keyboard at maximum volume against a known full-scale reference (OQ24).
