### D1769. Sample pitch and loop follow the firmware by default

- **Status:** accepted 2026-12-27 (merged after review under the approval below)
- **Decided by:** repo owner, relayed with the task (translated from Portuguese): "turn on everything that is validated". The owner did not review the numbers below one by one; the merge followed the orchestrator review.
- **Context:** [audio-remaining](../research/audio-remaining.md) rank 5. `--sample-pitch fw` and `--sample-loop-fw` were opt-in, and the default picked the wrong zone on about a quarter of the sample voices. Each switch mixed verified behaviour with `ASSUMED` parts ([sample-pitch-census](../research/sample-pitch-census.md) section 11).
- **Decision:** on by default: the zone by the key with the layer octave, the pitch table step, the coarse and fine tune, the sample's fine tune, the kernel key, the Fast Atk start and fade-in, No Dyn keeping the program velocity, vibrato / glide / Legato moving the step, and the sample loop with its decay and seam. Opt-outs: `--sample-pitch equal` or `--legacy-sample-pitch`, `--legacy-sample-loop`, both under `--legacy-all`. Still opt-in, now with their own switches: `--sample-unison-fw` (Unison on neighbouring zones) and `--sample-octave-slots-fw` (Mono / Legato octave zones).
- **Why:** against the LLE, no voice without Unison moves further away and 890 of 922 move closer (table below). The loop the engine reads is the one in the SY ring. The two parts left out shape the sound through `ASSUMED` choices (OQ80: output side, slot fade, read position; 10 ms linear crossfade).
- **Alternatives:** flip both switches whole (rejected: `ASSUMED` parts). Keep the pitch opt-in because of the 13 voices over 1 cent (rejected: the old default has 37, and none of the 13 gets worse). Keep vibrato, glide and Legato off with the octave slots (rejected: moving the step is verified, and the old default did not move the pitch at all).
- **Impact:**

| LLE census, 603 runs (113 programs) | Voices | Within 0.02 cents | Same zone | Over 1 cent | Same kernel |
|---|---:|---:|---:|---:|---:|
| no Unison, before | 922 | 37 | 682 | 37 | 686 |
| no Unison, after | 922 | 909 | 921 | 13 | 921 |
| Unison, before | 135 | 8 | 67 | 15 | 98 |
| Unison, after | 135 | 110 | 98 | 10 | 125 |

  18 Unison voices in 5 programs read further from the LLE. All 18 are LLE voices on a neighbour zone, which the default does not play (before and after), so the census pairs them with a copy or with another layer: 4 to 6 voices of `Soul Bass Split` and `B3 Meditation II` are an octave off on both sides and now pair with a different kernel; `Santoor Pluck`, `Wind Section 1` and `Wind Section 2` move by under 0.2 cents against a detuned neighbour.

| 384 programs, notes 48 55 64 72, 2 s, against the old default | Change | Over 0.5 dB RMS | 1 dB or more | 3 dB or more | Largest | NaN, Inf, new silence, more clipping |
|---|---:|---:|---:|---:|---|---|
| New default | 110 | 15 | 11 | 1 | +3.96 (`Heart Strings II`) | 0 |
| Loop only | 39 | 0 | 0 | 0 | +0.03 | 0 |
| New default plus the two opt-ins (for comparison) | 110 | 22 | 20 | 5 | +5.18 (`Wind Section 2`) | 0 |

  With `--legacy-sample-pitch --legacy-sample-loop`, all 384 renders are bit identical (audio hash) to the old default built from the base branch.

  `render_hash`: only the `synth` segment moves (its sample notes), peak 0.435102 to 0.428947; with both legacy switches the whole stream is the old one. The 17 clip mean (`synth_validate.py`) was not run: the video is not in this environment. Those clips hold no sample layer, and an earlier run changed 0 of 17 with either switch ([d22-guard-video-clips](../research/d22-guard-video-clips.md)). The hardware segments of D1158 were not measured again, and there is no hardware recording. Spec [synth-engine](../specs/synth-engine.md).
