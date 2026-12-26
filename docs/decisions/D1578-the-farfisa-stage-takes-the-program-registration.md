### D1578. The Farfisa processor stage takes the program's registration

- **Status:** accepted 2026-12-25
- **Decided by:** Claude, under the owner's brief to port the missing level behaviour; no default changes.
- **Context:** the stage behind `--farfisa-processor on` played the registration of the model install for every program and sat 5 to 6 dB under the LLE ([organ-farfisa-tab-law](../research/organ-farfisa-tab-law.md)).
- **Decision:** the stage writes the 21 words of the ARM's tab law when the tab switches change. It is part of the existing opt-in, not a second switch. The tables are read from the user's OS update file (v1.66, v1.68); another version keeps the install registration.
- **Why:** the words are what the firmware sends, bit for bit on 14 programs; a bus gain cannot reproduce a colour difference.
- **Alternatives:** a separate switch (the stage without the words matches no firmware state); storing captured words (D128); a gain on the default `Legacy` Farfisa (tuned to clips).
- **Impact:** `--farfisa-processor on` renders differently; default renders do not. LLE level of the two factory Farfisa programs -5.3 and -6.4 dB to -0.0 and +1.9 dB.
- **Correction 2026-12-26:** the LLE levels in Impact were given without the 6.02 dB to DAC terms: read -11.3 and -12.4 dB to -6.0 and -4.1 dB.
