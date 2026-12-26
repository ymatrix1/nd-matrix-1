### D1458. Farfisa and Pipe vibrato without the scanner model, opt-in

- **Status:** accepted
- **Decided by:** agent (WP6 c), within the owner's "port and check, flips later" rule
- **Context:** The Farfisa vibrato ran our scanner model (ASSUMED) and the order of its four types was open ([organ-farfisa-vibrato](../research/organ-farfisa-vibrato.md)). The firmware modulates the tone generator instead. On Pipe the firmware detunes the bank copies and runs no scanner, while the engine adds one on top.
- **Decision:** `--farfisa-vibrato on` (off by default) runs the generator's LFO with the rate and depth the ARM writes per program type, and skips the scanner model on that layer. `--pipe-vibrato on` (off by default) skips it on a Pipe layer that plays the bank.
- **Why:** The words are verified on the ARM and the LFO law on the SHARC model of the generator.
- **Alternatives:** Keep the scanner model; tune it to these rates (still the wrong mechanism); make it the default (the sound is not checked, and the default Farfisa source is the legacy bus).
- **Impact:** Two new switches and `organ/farfisa_lfo.rs`; the program's Farfisa type is read on load. Default audio unchanged.
