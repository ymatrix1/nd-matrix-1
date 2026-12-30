### D2124. The pitch LFO only goes up, except with the triangle

- **Status:** proposed 2026-12-30
- **Decided by:** this session under the standing approval [D2026](D2026-standing-approval-for-firmware-proven-sound-changes.md); it takes effect when the review passes.
- **Context:** The engine swung the pitch LFO both ways around the note for every wave. The DSP adds an offset of 1 to the LFO wave for every destination and wave except pitch with the triangle ([synth-lfo-pitch-range](../research/synth-lfo-pitch-range.md)).
- **Decision:** `SynthLayer::fw_lfo_pitch_unipolar` is on by default: saw, saw down, square and S&H go from the note up to the table depth. `--legacy-synth-lfo-pitch-unipolar` and `--legacy-all` restore the centred swing.
- **Why:** The words are read from the running machine for all 15 destination and wave pairs, and the native pitch range then matches the LLE audio.
- **Alternatives:** Opt-in (rejected: D2026 covers a `VERIFIED` change proven on the LLE with an opt-out).
- **Impact:** Sound changes only for a pitch LFO with a wave other than the triangle: 2 factory programs; at rest only `5th Poly Arp` changes over the 384 (`ScissorSplit Whl` puts the amount on the wheel). Against the LLE its colour gap goes from 10.3 to 7.8 dB and width from -4.0 to 0.5 dB; the signed low band mean moves from -6.7 to -13.8 dB only because the old render had a spurious 175 Hz note that cancelled the other bands: the mean absolute gap under 225 Hz falls from 15.5 to 13.8 dB and the fundamental now matches ([synth-lfo-pitch-range](../research/synth-lfo-pitch-range.md)). `render_hash` is unchanged. The 17 clip guard was not run.
