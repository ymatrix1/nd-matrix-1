# B3 percussion: Soft leaves the drawbars at full level, and where the 12 to 14 dB step came from

- **Checked:** 2026-12-25
- **Sources (local, never committed):** OS v1.66; the ARM booted in the unicorn harness with a program in its store (`tools/arm_bulk_tables.py capture --eeprom`) and the percussion edits (`tools/arm_organ_perc.py`); factory bank v1.66; the LLE (`lle_engine_run --keep-boot-ports`).
- **Question:** why does enabling percussion step the native B3 by 12 to 14 dB more than the LLE ([core-vs-lle-audio](core-vs-lle-audio.md) s9, [organ-level-lle-grid](organ-level-lle-grid.md) row 8)?

## 1. Causes

| # | Finding | Tag |
|---|---|---|
| 1 | The runs that found no percussion in the LLE used `lle_golden`, which replays a `boot_log.jsonl` taken with the default program (percussion off) and drops the recall words of the LLE's own ARM. The firmware does send the block on recall: a boot log taken with `B3 Old Forest` ends with `B44BE` non zero | VERIFIED (run) |
| 2 | With the recall words (`lle_engine_run --keep-boot-ports`) the LLE plays the percussion | EMPIRICAL (run) |
| 3 | The ARM ends a Soft setting with `0xB44C0 = 1.0` and `0xB44EB = 1`: no drawbar dip. Only Normal leaves 0.7. Seen on a level edit (slow, fast, 3rd), on the recall of `B3 Old Forest`, with Soft set before Enable, after Enable off and on again, and after a later speed or harmonic edit | VERIFIED (run, v1.66) |
| 4 | The native default (D1314a) and the processor stage dip Soft by 0.7 (-3.1 dB). All factory programs with percussion on a B3 layer A that were found use Soft | code / VERIFIED (run) |

[organ-percussion-consumer](organ-percussion-consumer.md) and [organ-percussion-path](organ-percussion-path.md) read `0xB44C0 = 0.7` from the Enable edit. That holds for Normal; the Level edit writes the word again.

## 2. Percussion on minus off, note 60 (dB)

Organ only, effects off, 10 to 110 ms after the onset. `H` is the percussion harmonic. EMPIRICAL (run).

| Program | Render | fundamental | H | RMS |
|---|---|---:|---:|---:|
| B3 Old Forest (soft, slow, 2nd) | LLE | +0.0 | +11.0 | +0.4 |
| | native default | -3.1 | +17.2 | -1.8 |
| | native, `--b3-percussion-soft-dry on` | +0.0 | +17.5 | +0.7 |
| | processor stage, soft dry | +0.0 | +16.8 | +0.7 |
| Solo n Walk B3 (soft, fast, 3rd) | LLE | -0.0 | +21.6 | +3.1 |
| | native default | -3.0 | +36.9 | -2.2 |
| | native, soft dry | +0.0 | +36.9 | +0.4 |

**Corrected 2026-12-26:** the held levels first given here left out the 6.02 dB from the host WAV to DAC terms ([lle-amp-stage](lle-amp-stage.md) addendum 19). The step table above is a difference and is unaffected.

Held level against the LLE in DAC terms, organ only, effects off, after D1486 (which added the B3 chain swell):

| Program with Soft percussion | 0.7 dip (legacy) level / colour | ARM's 1.0 level / colour |
|---|---:|---:|
| B3 Old Forest | -4.9 / 2.5 | -2.2 / 2.2 |
| B3 Jazz Split | -4.0 / 2.6 | -1.1 / 3.1 |
| B3 Bassline | -2.1 / 3.5 | +0.2 / 3.2 |
| Solo n Walk B3 | -3.0 / 11.1 | +0.1 / 11.7 |
| B3 Shade | +1.8 / 13.2 | +4.2 / 12.0 |

Level is closer on four of five; `B3 Shade` is dominated by its Leslie drive (colour 12 to 13 dB in both).

## 3. What is left of the step

The partial itself (on minus off, over the fundamental) of `B3 Old Forest` is +2.0 / -0.3 / -5.6 dB at 0, 50, 200 ms in the LLE and +1.1 / +3.9 / -0.1 dB native: within about 4 dB at the first two. The rest of the `H` column is what `H` holds without percussion: the drawbar line at that pitch is lower natively against the fundamental. Nothing was tuned.

## Implications

- Do not judge percussion with `lle_golden`; use `lle_engine_run --keep-boot-ports`.
- The ARM's word is the default since D1598a; `--legacy-b3-percussion-soft-dry` and `--legacy-all` keep the dip. v1.68 recalls `B3 Old Forest` with the same words (VERIFIED (run): `0xB44C0 = 1.0`).

## Follow-ups

1. The drawbar balance at the percussion pitch belongs to the B3 processor work.
2. `lle_golden` still drops the recall words; changing it re-records golden digests.
