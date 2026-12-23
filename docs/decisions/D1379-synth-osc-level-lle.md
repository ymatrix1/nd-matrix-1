### D1379. Emulator oscillator levels are an opt-in P table

- **Status:** accepted
- **Decided by:** agent (opt-in; a default flip is the owner's call)
- **Context:** The default `P` table (`synth/p_table.rs`) holds EMPIRICAL gain rows. Against full-sound LLE renders, MULTI plays 4.8 to 8.5 dB and sine, triangle, SUB OSC and SYNC about 8 dB above their saw-relative emulated level ([synth-osc-level-lle](../research/synth-osc-level-lle.md)).
- **Decision:** `--synth-p lle` takes each ANALOG wave's level from the firmware `P` words and applies no per-row or per-type cutoff factor. Layers with no measured level (sample, FM, wavetable) keep the default table. `--synth-noise-row-oracle` and `--synth-super-lp24` have no effect on measured layers. The default stays.
- **Why:** The levels are measured against the firmware, but the hardware video clips scored worse with oracle-level MULTI and SUPER rows ([synth-rows-unison](../research/synth-rows-unison.md)), and the rest of a real program's balance gap comes from Unison and the envelope law.
- **Alternatives:** Refit the default rows (would tune on evidence the clips contradict). Change `--synth-p oracle` (it reads the oscillator stage alone and is used by D140 and D194 checks).
- **Impact:** New option only; default render unchanged.
