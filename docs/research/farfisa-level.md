# Farfisa level against the LLE

- Checked: 2026-12-30
- Sources: `tools/lle_optin_levels.py organ` (sets `farfisa_proc`, `farfisa_proc_no_lfo`), OS update v1.66, factory bank v1.66, `ns4 bench --scenario organ-farfisa`.
- Question: where does the native Farfisa level excess (+7 to +10 dB, [organ-level-per-engine](organ-level-per-engine.md)) come from, and which proven path removes it?

## Result

Native minus LLE, held level and colour in dB. Programs: factory `Tiny Transistor` (A) and `Farfisa II` (C).

| Native set | Tiny Transistor | Farfisa II |
|---|---|---|
| default (native model) | +5.19 / 21.09 | +7.02 / 17.14 |
| `--farfisa-processor on --farfisa-vibrato off` | -0.03 / 1.42 | -1.39 / 1.52 |
| `--farfisa-processor on` (with the generator's LFO) | -0.03 / 0.08 | -0.12 / 1.01 |

Release tail and width were not compared.

Block time of the path on this shared host: mean 1.07 ms, p99 1.49 ms per 128 frames at 48 kHz (deadline 2.667 ms; PRD mean budget 0.8 ms not met, TD-15).

## Implications

- The excess belongs to the native model, not to a gain constant: no scale factor was ported.
- The default does not change. [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) needs a `VERIFIED` algorithm and mapping, and these are still `ASSUMED`: the divider generator was not run on the SHARC machine, its frame rate anchor, the hard key-up step, the LFO frozen while idle ([opt-in-default-audit](opt-in-default-audit.md)). D2026 sends `ASSUMED` parts to the owner.

## Follow-ups

- Owner decision: flip the default with those `ASSUMED` parts and the block time, or keep it opt-in.
- Without that: verify the generator `0x122A71` on the SHARC machine and the key-up behaviour.
