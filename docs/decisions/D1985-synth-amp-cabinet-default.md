### D1985. The synth units' amp cabinet stays opt-in; To Rotary keeps its two switches opt-in

- **Status:** proposed 2026-12-29 (decided when pull request 1985 is merged)
- **Decided by:** the task of the orchestrating session asked to compare and decide bean `ns4-fg21`; the merge decides. The owner has not approved a default flip of this cabinet.
- **Context:** synth layers with a Twin, JC or Small amp play the organ unit's cabinet by default. The synth units install their own routine and words, about 6 dB louder ([fx-synth-cabinet](../research/fx-synth-cabinet.md)). The port is opt-in since [D1248](D1248-synth-units-amp-cabinet-is-ported-opt-in.md). Factory renders: s8 of the research note. `leslie_bus` and `to_rotary_no_drive` are the two To Rotary switches.
- **Decision:** `synth_cab`, `leslie_bus` and `to_rotary_no_drive` all stay opt-in. No default render changes.
- **Why:**

| Switch | What blocks the default |
|---|---|
| `synth_cab` | the step from `2F` to `F` is ASSUMED and the port is tagged EMPIRICAL (no test compares it with the oracle), which the flip rule keeps opt-in ([orchestration-notes-2026-12](../research/orchestration-notes-2026-12.md)); it needs the owner's acceptance ([opt-in-default-audit](../research/opt-in-default-audit.md)) |
| `leslie_bus` | the piano / synth feed into the Leslie has no firmware or LLE reference (D22 condition 2); it moves `Rotor EP` by -7.2 dB and `Rotor Clav` by -7.8 dB |
| `to_rotary_no_drive` | no firmware word says whether type 7 drives; both factory programs render byte identical with and without it |

- **The one regression, `Silent Upright`** (LLE census score 5.17 to 7.13, rows of `census-fwroute-2026-12-26-wave-env.csv` and `-synth-cab.csv`): the cabinet raises the effects part of the gap from 4.9 to 10.9 dB (`fx_level`) on a synth source that is already 20.3 dB over the oracle with effects off (`dry_level`, identical in both runs, census units). The source excess is the band pass at top cutoff running at the host rate instead of the chip's ([synth-filter-2f](../research/synth-filter-2f.md), opt-in `synth_filter_2f`). So the added level is the cabinet's own, on top of a source error. The cabinet's share of it has not been checked against the hardware.
- **Alternatives:** default on with an update file (the first form of this pull request; withdrawn after review: ASSUMED step and no owner approval); normalise the level to the organ cabinet (rejected: no evidence, D1248).
- **Impact:** none on audio. For the owner: with an update file the flip would change 7 of 384 factory programs, 6 by more than 0.5 dB and at most +5.9 dB RMS; against the LLE 6 score better and 1 worse ([census-families-2026-12-26](../research/census-families-2026-12-26.md) s6).
