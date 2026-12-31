# Piano level along a held note, and the extra first voice, against the LLE

- **Checked:** 2026-12-30 (`main` `d7396645`)
- **Sources (local, never committed):** OS v1.66, factory bank v1.66, `lle_engine_run` through the SMP post stage with `--live-return`. `tools/lle_piano_release.py --hold-ticks 60000`: the 69 factory programs whose only sound is piano layer A, note 60, velocity 100, held about 2.5 s, every effect off.
- **Question:** two rows of the gap census ([feature-gap-census](feature-gap-census.md)): the piano gain ramp (`piano.level_slew`, 272 programs) and the extra first voice (`piano.extra_voice`, 250 programs). Do they differ from the LLE, and is there something to port?

## 1. Level along the note

Level of every 100 ms over the second 100 ms of the same render. Gap: mean absolute difference from the LLE's curve, floored at -40 dB. EMPIRICAL.

| Variant | Median | Mean | Within 0.5 dB | Over 1 dB | Moved by more than 0.5 dB from the default |
|---|---:|---:|---:|---:|---:|
| Default | 0.21 | 0.47 | 50 | 8 | |
| `--piano-slew-fw` | 0.21 | 0.47 | 50 | 8 | 0 |
| `--firmware-piano-extra-mute` | 0.21 | 0.47 | 50 | 8 | 0 |

- The median level at 2.3 s is -18.2 dB in the LLE and -18.5 dB in the engine.
- The default (the firmware hold rate, `--legacy-piano-hold-decay` opts out) already gives the held envelope. `--piano-slew-fw` changes the output by about -39 dB of the peak (two programs compared sample by sample) and nothing in this measure. It stays off (owner).
- The largest gaps are not the envelope alone: the two `EGrand 3` programs (`Unstable CP`, `Live CP Grand`) hold almost level in the LLE and fall in the engine; both have Unison on, and the assumed detunes beat within the 100 ms windows. `--piano-unison-fw` does not close them. Not attributed.

## 2. The extra first voice

`--firmware-piano-extra-mute` renders bit for bit as the default (`Velvet Grand`, `Bubbles Mk I`, and by the table above): the voice has not been started since D1486, because the receiver chain counts in SMP voice gain units (`piano/extra_voice.rs`, [piano-engine](../specs/piano-engine.md)). The census row was stale; its rule is removed from `tools/program_gap_voices.py`.

## Implications

- Nothing to port for either row. No sound changed.
- [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) has nothing to flip here.

## Follow-ups

1. The `EGrand 3` held level (the loop rate `F+6` against the LLE, and the Unison beat).

## Reproduce

```bash
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
uv run python tools/lle_piano_release.py --bin target/release --lle-dir DIR --backup BK.ns4b \
    --entries piano.txt --work W --json held.json --jobs 2 --hold-ticks 60000
```
