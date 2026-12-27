### D1862. A released Clavinet takes the firmware's shaped release by default

- **Status:** accepted 2026-12-27 (merged after review under the rule below).
- **Decided by:** the owner's rule (translated from Portuguese): "you can go on flipping whatever is validated against the firmware", applied by the agent of the piano lane and merged after an independent review. The owner did not review the numbers below one by one.
- **Context:** with the key-up level matched, the only piano programs still more than 10 dB from the LLE after the note off were six Clavinet programs: the firmware silences a released Clavinet within about 10 ms and the engine let it ring ([piano-shaped-release](../research/piano-shaped-release.md)).
- **Decision:** `firmware_clav_release` on by default: class 4 sounds take the shaped release when an OS update file is named. `--legacy-piano-clav-release` opts out (in `--legacy-all`). Electric pianos and the other shaped sounds stay behind `--firmware-piano-shaped-release`.
- **Why:** the words are VERIFIED on the ARM; the LLE release curve matches; in the shipped configuration 6 programs move closer to the LLE and none further.
- **Alternatives:** flip the shaped release for every shaped sound (rejected for now: under the default key-up 32 electric piano programs move further in the tail, and recordings agree with the slower tail); keep opt-in (rejected: the Clavinet case is validated).
- **Impact:** 7 of 384 factory programs change (RMS -0.02 to -0.18 dB in a 1 s render); with the opt-out all 384 render as before. Needs the user's OS update file. No hardware recording was compared.
