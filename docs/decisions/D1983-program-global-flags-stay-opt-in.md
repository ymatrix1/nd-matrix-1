### D1983. A program's GLOBAL effect flags stay opt-in

- **Status:** proposed
- **Decided by:** not yet; the owner confirms by merging.
- **Context:** 45 of 384 factory programs store a Compressor, Delay or Reverb GLOBAL flag, applied only with `--program-fx-global` (bean `ns4-fg07`). Earlier notes put the difference at -78 dB or less and the LLE reads Reverb GLOBAL as inaudible at fixed faders.
- **Decision:** No default change. The switch stays off until the native Reverb GLOBAL path is shown to match the LLE on the programs where it differs.
- **Why:** Re-measured on 2026-12-28, the switch changes the native render by more than -78 dB on 35 of the 45 programs, up to +3.66 dB in level, and by -23.7 dB on the very program the LLE compared ([program-globals](../research/program-globals.md) s6). A default changes only when matched to the firmware or LLE (D22).
- **Alternatives:** Flip all three (rejected: an unexplained audible change); flip Compressor and Delay only, which are bit identical on the factory programs (not taken: neither was compared on the LLE, and it splits one switch for no audible gain).
- **Impact:** Loading such a program still shows no GLOBAL mode. STORE keeps the stored flags. Docs only.
