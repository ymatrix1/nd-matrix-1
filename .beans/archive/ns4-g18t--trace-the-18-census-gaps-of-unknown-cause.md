---
# ns4-g18t
title: 'Trace the 18 census gaps of unknown cause to a firmware path'
status: completed
type: task
priority: high
created_at: 2026-12-27T06:00:00Z
updated_at: 2026-12-27T23:00:00Z
parent: ns4-tg1t
---

**Context**: the census of 2026-12-27 left 18 large gaps with no switch that closes them ([audio-remaining](../../docs/research/audio-remaining.md) s5.4).

**Higher Goal**: every large gap has a named side (source, effects, routing, LLE) and a proof.

**Acceptance Criteria**
- [x] The 18 re-scored on current `main` with fresh LLE renders
- [x] Each remaining gap: side and proof, fix ported when the firmware settles it, else the blocker recorded here

**Out of Scope**: flipping a default without the D22 numbers; tuning a constant.

## Re-score on `main` at `987ad01f9` (new LLE defaults, level offset of the 2026-12-27 run)

| Closed (score under 3) | Score before to now |
|---|---|
| Dramatic Opening (D) | 9.3 to 1.1 |
| EP Steps (F) | 4.1 to 0.6 |
| Steam Piano (E) | 3.5 to 1.0 |
| Rose Synth Piano (D) | 3.1 to 1.3 |
| Boxxx (A) | 4.8 to 1.7 |
| Gray Pad Whl (C) | 3.7 to 2.5 |
| PWM Pan Pad (B) | 3.1 to 2.9 |

These closed with defaults merged after the census (D1595 among them); the single cause of each was not isolated.

| Open | Score now | Side | State |
|---|---:|---|---|
| Unclocked Pad (F) | 6.0 | source, filter cutoff law | traced: all of it is layer A; `--synth-fw-cutoff` or `--synth-fw-filter` gives dry +1.8 dB, colour 0.2. Known opt-in, owned by the cutoff work |
| Silent Upright (F) | 5.1 | source, band pass rate | traced and ported opt-in ([synth-filter-2f](../../docs/research/synth-filter-2f.md)); mid band and default open (no D22 clips) |
| TapePiano AT (C) | 4.3 | source, LP+HP stage at cutoff 0, RES 127 | side shown, cause open (below) |
| PineScape Synth (E) | 3.8 | source | layers alone: A colour 11.1, B +14.3 dB (quiet), C +8.6 dB; not traced |
| Favorite Video (B) | 3.6 | source | layer C is the same patch as TapePiano AT (native -17.8 dB); layer A colour 10.7 not traced |
| Helium Whl (E) | 3.6 | source | layer A alone +7.4 dB (colour 3.4); not traced |
| Amped Phase Clav (D) | 3.5 | effects (dry matches, tail +35 dB) | not traced |
| Clean Marimba AT (F) | 3.4 | effects (dry matches) | not traced |
| Wah EP Ondre J (E) | 3.0 | effects | not traced |
| Solo n Walk B3 (B) | 3.0 | source (organ, dry colour 12.8) | not traced |
| Bubbles Mk I (A) | 3.0 | effects (dry matches) | not traced |

The "Side" of the open rows other than `Silent Upright` rests only on the effects-off render; it is not yet a proof of a mechanism.

## LP+HP stage at cutoff 0 (TapePiano AT, Favorite Video layer C)

White noise, stored filter type 3, cutoff 0, RES 127, filter envelope 0 (main at `987ad01f9`, LLE renders of 2026-12-27).

| Measurement | Result |
|---|---|
| LLE, band ratio filtered over `--ablate filter` | flat, -11 to -12 dB from 200 Hz to 21.5 kHz: the stage's direct gain `kc` = 0.2545 |
| Native, same ratio | notch, -72 dB at 1.6 kHz |
| Words in the LLE frame (`--probe`, DM `0xC2924` / `0xC2926`, org2 and pno2) | `R` = 0.000497, position word `0x7FFFD240` (127.999): what native passes |
| Equations of `synth-filter-t3.md` s2 run in float on those words, white noise up to amplitude 1 | the notch, not flat |
| Native with the layer's resonance set to 0, against the unchanged LLE render | dry level +0.2 dB, colour 2.5 dB (from -17.9 and 17.9) |

So the LLE stage behaves as position 0 although its frame holds 127.999. Manual p.31-32: with LP+HP the RES knob is the high pass cutoff. **Blocker:** a SHARC trace of stage `0x1257B2` in the full emulation at this program, to see which position word and state the running voice uses. Nothing was ported: forcing position 0 would be tuning to the LLE without the mechanism.

## Not looked at yet

Amped Phase Clav, Clean Marimba AT, Wah EP Ondre J, Bubbles Mk I (effects side), Solo n Walk B3 (organ).

Still to run: the factory census with `NS4_LLE_OUTPUT_AA=1` ([lle-output-alias](../../docs/research/lle-output-alias.md)).

## Summary of Changes

- The LP+HP blocker above is resolved: the stage runs as modelled, the LLE host step folded the top octave ([lle-output-alias](../../docs/research/lle-output-alias.md), D1905). Nothing to port.
- Rerun on `df9a4ac2`: 37 large gaps, 31 closed by a ported switch, the OS update file or a diagnostic P table, 1 an oracle artifact, 5 without a switch ([census-gap-causes](../../docs/research/census-gap-causes.md), [per program](../../docs/research/data/census-2026-12-27b-gaps.csv)).
- Blockers of the five (the "Not looked at yet" list above is superseded):
  - Big Felt Pad Whl (E): LLE piano silent; native synth layer B +19.5 dB not traced.
  - Breath Pad (E): the LLE loses 7.5 dB when the three layers play together.
  - Piano Soft Orch (C): the native piano is louder inside the program than alone, the firmware's is not; cause in the native layer gating not found.
  - Amped Phase Clav (D): the LLE dry render holds nothing after the note off, so the release is not comparable yet.
  - Slow Octaves (E): sample layer B +10.6 dB; not the filter.
- No engine change, no default flip.
