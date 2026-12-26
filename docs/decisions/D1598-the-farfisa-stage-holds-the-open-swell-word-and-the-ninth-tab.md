### D1598. The Farfisa stage holds the open swell word and the ninth tab's key weight

- **Status:** accepted 2026-12-26
- **Decided by:** Claude, under the owner's brief to keep porting; only the opt-in stage changes.
- **Context:** with the tab law the stage still sat 4 to 6 dB under the LLE in DAC terms. Its image holds the swell word of the boot pedal, and a key wrote three of the four weights the firmware holds ([organ-farfisa-tab-law](../research/organ-farfisa-tab-law.md) section 5).
- **Decision:** write `0xC2C40 = 1.5` (pedal open, as every level law assumes) and the fourth weight at `+ 0x135`.
- **Why:** both are what the LLE holds during a note.
- **Alternatives:** a gain on the stage output (would not restore the ninth tab's colour).
- **Impact:** `--farfisa-processor on` only. `Farfisa II` -6.0 to -1.3 dB (colour 3.5 to 1.4), `Tiny Transistor` -4.1 to +0.0 dB against the LLE.
