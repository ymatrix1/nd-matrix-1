### D1827. The firmware B3 scanner sections are the default with an OS update file

- **Status:** proposed 2026-12-27 (decided when the PR is merged)
- **Decided by:** the owner at merge. The rule applied: "flip everything validated against the LLE as the core default" (owner, 2026-12-22, recorded in [D1158](D1158-b3-key-taper-default-with-the-os-file.md)). The orchestrating session relayed it on 2026-12-27 as "you can turn on everything that is validated" (translated from Portuguese) and asked for this flip.
- **Context:** D1580 added `--b3-scanner-only on`: the firmware's scanner sections on the default B3 drawbar sum. D1676 left the default as a question because of two points that still hold: the order (scanner after the tail response) is ASSUMED, which D136 point 4 reads as opt-in, and the B3 vibrato scenario is over the 0.8 ms budget. What is validated is the output against the LLE, not the order. Merging accepts both points.
- **Decision:** `--b3-scanner-only` is on in `ns4` and the standalone wherever `NS4_WAVE_TABLES` names a readable OS update file, like the organ tables (D1152, D1158). Opt-out `--b3-scanner-only off` or `--legacy-all`. `--b3-processor on` still takes precedence. A new `Stage4Engine`, renders without the file and the plugin are unchanged.
- **Why:** The sections equal the processor bit for bit (D1580). 20 factory B3 programs against the LLE, C4, median colour gap, measured again on `main` of 2026-12-27:

| Rotary | native scanner (before) | firmware sections (after) | processor path |
|---|---:|---:|---:|
| off | 3.82 dB | 0.31 dB | 0.87 dB |
| as programmed | 7.87 dB | 4.61 dB | 4.59 dB |

- **Alternatives:** keep it opt-in until the order is settled and the CPU time is inside the budget (D1676); the whole processor by default (about 0.7 ms per block more); also install it in the plugin (the plugin has no switch to opt out).
- **Impact:**
  - 384 factory programs rendered before and after (notes 48, 64, 67, 72, velocity 90, 2.5 s): 14 change, RMS -0.03 to +4.25 dB, no sample at full scale, no NaN, no error. Table in [organ-w4-accuracy](../research/organ-w4-accuracy.md) section 7.
  - CPU, `ns4 bench`, p50 per 128 block, median of 9 runs pinned to one core of a shared host: `organ-b3-vibrato` 0.854 ms, `organ-b3-scanner-only` 0.897 ms. This host is over the budget without the switch too.
  - Chords match less well than single notes ([organ-b3-scanner-only](../research/organ-b3-scanner-only.md) section 3).
  - `render_hash` runs without the file and is unchanged.
