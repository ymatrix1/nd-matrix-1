# Factory A:35 and A:36 against the LLE (issues 1236 and 1237)

- **Checked:** 2026-12-24, `main` at `1d3f2a6f` (every table), OS v1.66, release build, `NS4_WAVE_TABLES` set for the native side.
- **Sources (local, never committed):** factory bank; `lle_census_native`, `lle_engine_run` (firmware routing). No video or recording was used, and no constant was changed.
- **Question:** issues 1236 (`M Lead Pad Split`) and 1237 (`Aeon Pad Whl`) report "not like the hardware". Where does the native default differ from the LLE, and which differences are port errors?

Every number is **EMPIRICAL**: two programs, notes 48, 60, 72 at velocity 100, the census window (held about 0.33 s).

## 1. Answer

| Program | What the default does | Switch that closes most of it |
|---|---|---|
| A:35 below C4 (note 48) | 7 dB too loud, colour gap 9.7 dB, no stereo width (oracle wide) | level: `--synth-p oracle-rows`; colour: `--synth-fw-cutoff` |
| A:35 from C4 (notes 60, 72) | about 6 dB too quiet, colour gap 3.5 to 4.6 dB | level: `--synth-filter-drive`; colour: `--synth-fw-cutoff` |
| A:36 (three layers) | 10 to 11 dB too loud at notes 60 and 72, no stereo width | `--synth-p oracle-rows`, then `--synth-stage3` (note 60) and `--synth-fw-cutoff` |

## 2. Measurement

Level gap (dB, native minus LLE, with the census oracle scale of 10.2 dB taken out) / colour gap (dB), effects off.

| Set | A35 n48 | A35 n60 | A35 n72 | A36 n48 | A36 n60 | A36 n72 |
|---|---|---|---|---|---|---|
| default | +6.9 / 9.7 | -5.6 / 3.5 | -6.2 / 4.6 | +4.5 / 7.7 | +11.4 / 3.8 | +10.2 / 3.2 |
| `--synth-fw-cutoff` | +5.4 / 1.1 | -5.9 / 0.8 | -6.0 / 1.2 | +6.0 / 2.8 | +9.6 / 1.4 | +6.7 / 4.1 |
| `--synth-filter-drive` | +6.9 / 9.7 | -1.0 / 3.5 | -1.6 / 4.5 | +4.6 / 7.6 | +11.5 / 3.7 | +10.4 / 3.2 |
| `--synth-stage3` | +6.9 / 9.7 | -5.6 / 3.5 | -6.2 / 4.6 | +4.2 / 7.9 | +6.4 / 7.9 | +8.8 / 3.8 |
| `--synth-p oracle-rows` | -0.6 / 9.7 | -5.6 / 3.5 | -6.2 / 4.6 | -3.3 / 7.9 | +3.6 / 4.0 | +2.6 / 3.3 |
| all four | -2.1 / 1.1 | -1.2 / 0.8 | -1.4 / 1.1 | -4.1 / 2.6 | -2.4 / 1.3 | -1.9 / 3.6 |

Width gap of the default, effects off: A35 n48 -21.9 dB; A36 -15.7, -18.4, -21.6 dB. No set in the table changes it.

With all four the level gaps span 2.9 dB (17.6 dB by default). The scale is **ASSUMED**: it is the median of another set of programs.

## 3. Why the default was not changed

- The MULTI oscillator row (3.8 against the verified 1.6, [synth-osc-gain-oracle](synth-osc-gain-oracle.md) s6) was fitted to hardware clips behind a filter that lost level. Lowering it alone made those clips worse.
- Flips need the owner (D22), and two programs are not a flip test.
- `--synth-stage3` alone raises A36 colour at note 60 from 3.8 to 7.9 dB; it helps only together with the others.

## 4. Limits

- The LLE is not the instrument. Nothing here was compared with a recording.
- Three notes, one velocity, wheel and pressure at rest, attack only.
- Env To Pitch and the Unison stage were left to their own work.

## 5. Reproduce

`list.txt` holds `Program/Bank A/M Lead Pad Split.ns4p` and `Program/Bank A/Aeon Pad Whl.ns4p`; `N` is 48, 60 or 72.

```bash
export NS4_WAVE_TABLES=/path/to/OS-CONTAINER
uv run python tools/lle_flip_compare.py note --work WN --note N --only-file list.txt --lle-dir DIR --backup BK
target/release/lle_census_native BK WN-cut --ticks 14000 --only-file list.txt \
  --event 1500:on:N:100 --event 9500:off:N --synth-fw-cutoff        # one directory per set
uv run python tools/lle_flip_compare.py compare --scale 10.2 --reference WN --state cut=WN-cut --out n.csv
```

## Implications

- Both reports are largely explained by port gaps that already have opt-in code, except the Unison width.
- A flip of the four switches needs a factory-wide sweep with exactly this set.

## Follow-ups

- Score the four switches over the 384 programs and the guard clips.
- Recheck A:35 and A:36 after the Unison stage work.
