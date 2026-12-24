### D1374. The B3 Bass leakage is its own opt-in switch

- **Status:** accepted
- **Decided by:** coordinating session's task (port what can be ported, opt-in, default bit identical)
- **Context:** The ARM routine `0xC00BD9E0` adds tonewheel leakage to the Bass window words after the global Tonewheel Mode of the Sound menu ([organ-bass-allocator](../research/organ-bass-allocator.md) s5). The Bass stage (`--b3-bass-processor on`) did not.
- **Decision:** `--b3-bass-leak on` (default off) adds it. The matrix is read from the user's OS file. The organ and piano cabinet `0x122A1D` is not transliterated ([fx-type-map](../research/fx-type-map.md) s10).
- **Why:** The stage keeps rendering what it rendered before unless asked. The wheel law switch (`--b3-wheel-law`) is on by default with an OS file, so reusing it would have changed the stage. A cabinet port would reproduce the response already in use.
- **Alternatives:** Always run the leakage in the stage (changes its output). Reuse `--b3-wheel-law` (same). Port the cabinet as words plus equation (no sound change).
- **Impact:** 4 of 384 factory programs sound a B3 Bass layer and change only with both Bass switches on, by about -65 dB. The default audio is unchanged.
