### D1444. The muted extra voice and the harpsichord `X >> 2` are the defaults

- **Status:** proposed
- **Decided by:** the repo owner asked for this pull request (2026-12-24); merging it is the approval (D22)
- **Context:** D1403 added both rules as opt-ins after the per-sound level trace against the LLE ([piano-sound-level](../research/piano-sound-level.md)).
- **Decision:** `PianoLayer::firmware_extra_mute` and `firmware_harpsichord_touch` default to true. `--legacy-piano-extra-mute`, `--legacy-piano-harpsichord-touch` and `--legacy-all` restore the old render.
- **Why:** both are read from the firmware and agree with the LLE: with both on, all 38 factory sounds differ from the LLE by -2.12 to -1.99 dB instead of -9.00 to +2.36 dB.
- **Alternatives:** keep them opt-in (D1403); change the level unit (0.55) in the same pull request (not done: no value for it has been verified).
- **Impact:** 135 of 384 factory programs change in scene I (median -3.95 dB whole mix, `French Harpsi` +3.41 dB); `render_hash` and golden renders unchanged. Against the hardware clips the mean level error is estimated to grow from 1.5 to 6.6 dB, which the D331 guard would reject; the guard itself was not run. On the firmware voice bus the same programs move from 7.5 to 8.3 dB over the firmware to 2.0 dB over it, except `Shimmer Upright` (Timbre Soft and Dyn Comp terms), so the shortfall against the clips is after that tap ([piano-sound-level](../research/piano-sound-level.md) s4.2, OQ20).
