### D2152. The piano slew and release switches stay opt-in, and the key-up rate word joins them

- **Status:** accepted 2027-01-01 (pull request 2152 merged); superseded in part by [D2162](D2162-the-shaped-piano-release-is-the-default.md): the shaped release is the default.
- **Decided by:** agent, applying [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md)
- **Context:** rows 1 and 2 of the [gap census](../research/feature-gap-census.md) are opt-ins. D2026 allows a default flip when the algorithm and mapping are VERIFIED and no program gets worse against the LLE without an explanation and a fix. The key-up voice also turned out to decay by the word of its own stroke, where the engine uses one word for every sound.
- **Decision:** `--piano-slew-fw`, `--firmware-piano-release-time` and `--firmware-piano-shaped-release` stay opt-in. The stroke's key-up word is ported as the opt-in `--firmware-piano-keyup-rate`.
- **Why:** each fails a condition ([piano-release-slew-lle](../research/piano-release-slew-lle.md)). The key-up word is VERIFIED, and alone moves 10 programs over 1 dB further from the LLE in some span, cause not found.
- **Alternatives:** make the key-up word the default because it matches the ARM (rejected: D2026 condition 5); flip the shaped release for the programs that improve (rejected: same condition).
- **Impact:** default renders are unchanged.
