# Stage Unison on against off, over the factory bank

- **Checked:** 2026-12-26, OS v1.66.
- **Sources (local, never committed):** factory bank; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `lle_census_native` with and without the switch; `lle_engine_run` (dry variant); `lle_census_audio.compare`.
- **Question:** [D1260](../decisions/D1260-stage-unison-opt-in.md) left the default open until the switch was compared with the LLE. Does it move the engine towards the LLE?

Every number is **EMPIRICAL**: one note (60, velocity 100), one deterministic run each, effects off. The LLE is not the instrument.

## Method

123 factory programs have an enabled Analog layer with Unison above 0. 107 of them render differently with the switch and sound on both sides. Gaps are native minus LLE, absolute value, in dB. "Better" and "worse" count programs whose gap moves by more than 0.5 dB.

## Result

| Gap | Median off | Median on | Mean off | Mean on | Better | Worse |
|---|---:|---:|---:|---:|---:|---:|
| Width (side over mid) | 14.72 | 1.84 | 14.20 | 3.55 | 86 | 9 |
| Colour | 7.11 | 7.07 | 8.43 | 8.00 | 47 | 16 |
| Tail | 2.71 | 1.73 | 3.19 | 2.53 | 48 | 32 |

Level: the census offset between the two engines is about 10.7 dB. The mean distance of a program's level gap from the median gap goes from 4.39 to 3.75 dB. The median level of the changed programs rises by 0.96 dB (range -3.8 to +12.2).

No render holds a NaN or infinity; the highest peak goes from 0.675 to 0.849.

## Where it gets worse

| Program | Width gap off | on |
|---|---:|---:|
| A `Digi Keys Pad` | -4.0 | 9.3 |
| F `Big Synth Whl` | 7.4 | -11.5 |
| F `Eddie OB` | -4.0 | -11.5 |
| E `PineScape Synth` | -7.3 | 9.5 |
| E `Breath Pad` | -0.5 | -5.4 |

Causes not looked at. These are whole programs, so another layer can be part of the gap.

## Implications

Default on with a readable OS update file, as the organ tables ([D1666](../decisions/D1666-stage-unison-default.md)). Without the file the lanes start from an ASSUMED spread that made SUPER 6 to 20 dB too wide ([synth-stage-unison](synth-stage-unison.md)), so the default stays off there.

## Follow-ups

- The five programs above.
- No hardware clip of one unison stage layer alone.
