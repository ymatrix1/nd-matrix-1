# Piano release row: what became default and what did not

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 in the unicorn harness; factory backup v1.66; `lle_full_census.py` on the 83 piano-only programs (79 compare); `optin_sweep` on the 384 factory programs.
- **Question:** row 4 of [audio-remaining](audio-remaining.md): which release, key-up, Soft Release, Dyn Comp and Unison switches are checked well enough to be default, and why did the key-up clip?

## 1. Against the LLE

Native minus LLE on the dry renders of 79 piano-only programs (bus tap, note 60). EMPIRICAL, one run each, measured before the piano level batch (#1486) reached `main`.

| Native variant | Tail over 10 dB | Median tail gap (dB) | Score at 1 or under |
|---|---:|---:|---:|
| old default | 61 | 11.5 | 8 |
| key-up | 7 | 6.4 | 32 |
| key-up and release time | 6 | 6.5 | 31 |
| key-up and shaped release | 3 | 6.2 | 32 |
| key-up and Soft Release | 7 | 6.4 | 32 |
| key-up and Unison | 5 | 6.5 | 32 |
| key-up and Dyn Comp law | 6 | 6.3 | 30 |

The same method on `main` with the piano level batch (#1486), old default against new:

| | Tail over 10 dB | Median tail gap (dB) | Median dry level gap (dB) | Score at 1 or under | Median score |
|---|---:|---:|---:|---:|---:|
| old default | 59 | 11.6 | 2.4 | 12 | 1.37 |
| key-up and Dyn Comp law | **5** | **0.9** | 1.4 | 33 | 1.15 |

## 2. Decisions per switch

| Switch | Result | Default now |
|---|---|---|
| `--piano-keyup-fw` | ARM words VERIFIED (D226, D1107); LLE: 67 programs closer in the tail, 1 further | **on** (`--legacy-piano-keyup`) |
| `--firmware-piano-dyn-comp-law` | ARM VERIFIED (dyncomp research s6); LLE, 55 changed programs: dry level closer on 29 and further on none, tail closer on 24, score 13 closer and 6 further | **on** (`--legacy-piano-dyn-comp-law`) |
| `--firmware-piano-release-time` | over the key-up: 4 tails closer, 2 further | off: no clear gain; update rate ASSUMED |
| `--firmware-piano-shaped-release` | 7 tails closer, 10 further, the further ones on electric pianos | off: not validated |
| `--firmware-piano-soft-release` | no change but 1 program further | off: base time ASSUMED |
| `--piano-unison-fw` | 6 programs change; colour closer on 5, width mixed | off: too little evidence, side of each pan ASSUMED |
| String Res level word | read by the resonance voices ([piano-resonance-voices](piano-resonance-voices.md)) | with that switch |

## 3. Why the key-up clipped

The key-up level is the firmware's ratio to the note. The engine played piano about 7 dB hotter than the firmware sets it, so a held chord already peaked at 0.86 to 1.0 and four key-up voices started on top of it in the same sample. Before the level batch, four programs clamped 1 to 11 more samples with the key-up. The level batch (#1486, now on `main`) gives most of the headroom. Five programs still clamp (section 4): electric pianos whose release goes through wah, drive or rotary and reads 2 to 10 times over the onset. The LLE tail of those programs is higher still than the native one (Wah EP Ondre J: native minus LLE -11 dB before, -0.6 dB after), so the level of the key-up is not the fault; the engine has no room after those effects.

## 4. Sweep

`optin_sweep`, 384 factory programs, notes 48 55 64 72 at velocity 100, 2 s, against `main` `5a650d32`.

| Check | Value |
|---|---|
| Both opt-outs against `main` | identical audio, 384 of 384 |
| Programs that change | 142 |
| RMS over 0.5 dB / 3 dB or more | 118 / 4 (largest +10.7) |
| NaN, new silence | 0, 0 |
| Key-up alone | 140 change, 1 by 3 dB or more |
| Dyn Comp law alone | 62 change, 16 by 3 dB or more (largest -6.5) |
| More clamped samples | Spin Wurly II 0 to 19, Wah EP Ondre J 0 to 11, J3 E Pno Pad 0 to 10, Rotor EP 0 to 3, Vintage Pan Mk I 0 to 2 |

Renders (`ns4 render-patch`, note 60, velocity 100, 2 s, released at 1 s), RMS before and after, and the level of the difference against the old render:

| Program | Switch | RMS before / after | Difference |
|---|---|---|---:|
| French Harpsi | key-up | -56.3 / -39.1 dB | +17.2 dB |
| Cinematic Grand | Dyn Comp law | -27.1 / -32.3 dB | -6.3 dB |
| Wah EP Ondre J | key-up | -37.3 / -28.4 dB | +8.2 dB |

French Harpsi is loud on release on the LLE too (native minus LLE -25.8 dB before, +4.8 dB after).

## 5. What keeps the engine behaviour

| Case | Kept |
|---|---|
| No level model or no key-up record (SFZ, WAV, synthetic) | level `0.30 * note`, decay 1.15 s (test `without_a_level_model_the_key_up_keeps_the_engine_level_and_decay`) |
| Library older than version 6 | engine Dyn Comp (the firmware gate is EMPIRICAL) |
| Harpsichord without `--firmware-piano-harpsichord-touch` | engine Dyn Comp |

## 6. The 17 clip guard

The guard (`tools/synth_validate.py`) renders synth clips, so the two piano switches are not reached. Its mean stays that of `main`, 3.782 when last measured ([guard-17-states](guard-17-states.md)). Not run here: the clips are local to the owner.

## Implications

- The key-up row of section 2 holds again: D1760 made it opt-in for a time, and [D1912](../decisions/D1912-piano-key-up-follows-the-smp-level-meter.md) made it the default again ([piano-keyup-release-swell](piano-keyup-release-swell.md)).
- The piano tail now agrees with the LLE on most piano programs without a switch.
- Nothing here was compared with a recording of the instrument.

## 7. Measured again with the live key-up

2026-12-29: release time, shaped release, Unison, attack and level against the LLE in [piano-release-lle-2026-12](piano-release-lle-2026-12.md). It replaces the shaped release row of section 2 as evidence. No default changed.

## Follow-ups

1. Why shaped release moves some electric pianos away from the LLE.
2. A recording of one key-off and of Dyn Comp 3.
