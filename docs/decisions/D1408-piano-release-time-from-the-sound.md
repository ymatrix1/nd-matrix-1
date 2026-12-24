### D1408. The piano release time comes from the sound, as an opt-in

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the engine releases a piano note with 80 ms (180 ms with Soft Release), both ASSUMED. The ARM takes the time from codes in the sound file ([piano-release-time](../research/piano-release-time.md)).
- **Decision:** add `--firmware-piano-release-time`, in no bundle. It plays the code's own time for exponential releases.
- **Why:** the law matches the ARM words within 0.43 % at eleven codes (EMPIRICAL, one-off comparison); the flag is separate from Soft Release because it changes the release of every exponential sound.
- **Alternatives:** fold it into `--firmware-piano-soft-release` (that switch would then change notes without Soft Release); load the ARM's `F16` table at run time (the law is within 0.43 %).
- **Impact:** default renders are bit-identical.
