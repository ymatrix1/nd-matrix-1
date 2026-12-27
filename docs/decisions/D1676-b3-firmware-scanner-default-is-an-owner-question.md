### D1676. The firmware B3 scanner stays opt-in; making it the default is an owner question

- **Status:** superseded by [D1827](D1827-b3-firmware-scanner-by-default-with-an-os-update-file.md) (2026-12-27, when that PR is merged)
- **Decided by:** open. The owner decides whether to flip.
- **Context:** D1580 added `--b3-scanner-only on`: the firmware's scanner sections on the default B3 drawbar sum. It was re-measured against the LLE ([organ-w4-accuracy](../research/organ-w4-accuracy.md)). Two things block a flip: the order (scanner after the tail response) is ASSUMED, and ASSUMED paths stay opt-in (D136 point 4); and the B3 vibrato scenario goes over the 0.8 ms block budget.
- **Decision:** the switch stays off by default. No render changes.
- **Why:** 20 factory B3 programs, C4, median colour gap against the LLE:

| Rotary | native scanner (default) | `--b3-scanner-only on` | processor path |
|---|---:|---:|---:|
| off | 3.82 dB | 0.31 dB | 0.87 dB |
| as programmed | 7.87 dB | 4.61 dB | 4.59 dB |

  CPU, B3 vibrato, p50 per 128 frame block, median of 5 runs on a shared host: 0.79 ms without the switch, 0.84 ms with it.
- **Alternatives:** flip it in `ns4` and the standalone with an OS update file (tried on this branch: 14 of 384 factory programs change, RMS -0.06 to +4.25 dB, no sample at full scale; waits for the order to be settled against the LLE and the scenario to be back under 0.8 ms bit exact, or for the owner to accept both).
- **Impact:** documentation only.
