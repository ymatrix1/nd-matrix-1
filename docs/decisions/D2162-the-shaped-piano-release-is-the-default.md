### D2162. The shaped piano release is the default

- **Status:** accepted 2027-01-01.
- **Decided by:** the owner, 2027-01-01, in chat: "aprovo o release do piano e o cutoff do filtro" ("I approve the piano release and the filter cutoff"), given to the orchestrating session after it reported the numbers, and confirmed in this change's session ("Confirm both tasks").
- **Context:** the shaped release failed [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md) condition 5 ([D2152](D2152-piano-slew-and-release-stay-opt-in-and-the-key-up-rate-joins.md), [piano-release-slew-lle](../research/piano-release-slew-lle.md)): most affected programs move closer to the LLE and a few further.
- **Decision:** `piano_shaped_release` is on by default where `NS4_WAVE_TABLES` names an OS update file. `--legacy-piano-shaped-release` opts out (in `--legacy-all`). A Clavinet follows only its own switch (`--legacy-piano-clav-release`, D1862). `piano_release_time` and `piano_slew` stay opt-in.
- **Why:** the words are VERIFIED on the ARM and the owner approved the flip. Against the current default, 48 of 154 programs move more than 1 dB closer in the first 180 ms and 1 further.
- **Alternatives:** keep it opt-in until the key-up voice is traced (rejected by the owner's approval); flip the release time too (not approved).
- **Impact:** 55 of 384 factory programs change (RMS -0.080 to 0.000 dB). `Shiny Synth Keys` (11.2 to 15.3 dB gap), `Simple Tune`, `Dark Matter Mk I` and `NS4 Palette` are further from the LLE. `render_hash` unchanged by this decision. The 17 clip guard of D22 was not run. No hardware recording was compared. Without the OS update file nothing changes.
