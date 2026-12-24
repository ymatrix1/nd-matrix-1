# Factory A:35 and A:36 against the LLE (issues 1236 and 1237)

- **Checked:** 2026-12-24, `main` at `a720e7c6`, OS v1.66, release build, `NS4_WAVE_TABLES` set for the native side.
- **Sources (local, never committed):** factory bank; `lle_census_native`, `lle_engine_run` (firmware routing, fixed oracle). No video or recording was used, and no constant was changed.
- **Question:** issues 1236 (`M Lead Pad Split`) and 1237 (`Aeon Pad Whl`) report "not like the hardware". Where does the native default differ from the LLE, and which differences are port errors?

Every number is **EMPIRICAL**: two programs, notes 48, 60, 72 at velocity 100, held 3 s, effects off unless said.

## 1. Answer

| Program | What the default does | Cause | Existing opt-in |
|---|---|---|---|
| A:35, keys under C4 (pad, MULTI 1, LP12, Unison 3) | 6 dB too loud, darker spectrum wrong by 5 dB | MULTI oscillator row at 3.8 against the verified 1.6; cutoff word | `--synth-p oracle-rows`, `--synth-fw-cutoff` |
| A:35, keys from C4 (lead, saw, Ladder24, Drive) | 6.5 dB too quiet | Filter Drive stage and its Ladder24 gain not ported in the default | `--synth-filter-drive` |
| A:36 (three layers, one MULTI and one FM) | 6 to 10 dB too loud | MULTI row; raw filter type 3; cutoff word | `--synth-p oracle-rows`, `--synth-stage3`, `--synth-fw-cutoff` |
| Both | Unison gives no stereo width (A:35 pad: oracle wide, native mono) | Unison of the stage waves not ported by default | Separate work (Unison stage) |

So in A:35 the pad is loud and the lead is quiet: about 13 dB of balance error between the two halves of the keyboard.

## 2. Measurement

Level gap (dB, native minus LLE, after the census oracle scale of 10.55 dB) / mean octave colour gap (dB), 0.1 to 2.9 s after note on. `A35` is `M Lead Pad Split`.

| Set | A35 n48 | A36 n48 | A35 n60 | A36 n60 | A35 n72 | A36 n72 |
|---|---|---|---|---|---|---|
| default | +6.3 / 5.1 | +6.2 / 2.8 | -6.5 / 3.0 | +8.6 / 1.9 | -6.4 / 3.1 | +10.4 / 2.8 |
| the four switches | -2.1 / 0.2 | -2.6 / 1.4 | -1.9 / 1.1 | -2.2 / 0.9 | -1.8 / 1.1 | -2.0 / 1.1 |
| the four, effects on | -1.8 / 0.7 | -0.2 / 4.1 | -2.1 / 1.2 | -1.6 / 2.0 | -1.7 / 1.2 | -0.8 / 2.9 |

The four switches: `--synth-fw-cutoff --synth-filter-drive --synth-stage3 --synth-p oracle-rows`.

With them the six effects-off levels span 0.8 dB (17 dB by default). The common offset of about -2 dB is the unknown scale of the oracle host buffer (**ASSUMED**: the 10.55 dB median comes from another set of programs).

## 3. Which switch carries what

One switch at a time, on the branch of pull request 1448 (its drive input fix), effects off:

| Set | A35 n48 | A36 n48 | A35 n60 | A36 n60 |
|---|---|---|---|---|
| `--synth-p oracle-rows` alone | -1.2 / 5.1 | -1.6 / 2.6 | -6.5 / 3.0 | +0.7 / 1.9 |
| `--synth-filter-drive` alone | +6.3 / 5.1 | +6.3 / 2.8 | -2.0 / 2.5 | +8.7 / 2.0 |
| `--synth-fw-cutoff` alone | +5.4 / 0.2 | +6.1 / 3.4 | -6.6 / 1.2 | +8.2 / 2.7 |

- Pull request 1448 is not needed for the level. It takes the A:35 lead colour from 1.1 to 0.5 dB.
- `--synth-settled-rates`, `--synth-unison-sync`, `--synth-unison-weights` and `--synth-fw-env-law` move neither program in this measure.
- `--synth-filter-gain` and `--synth-p coupled` also close the levels partly, but both carry factors fitted to measurements; they are not needed here.

## 4. Why the default was not changed

- The MULTI row (3.8) was fitted to hardware clips behind a filter that lost level ([synth-osc-gain-oracle](synth-osc-gain-oracle.md) s6). Lowering it alone made those clips worse. With the three other switches the balance of these two programs is right, but two programs are not a flip test.
- Flips need the owner (D22). `--synth-fw-cutoff`, `--synth-stage3` and the filter drive are listed as out of scope of flip batch 2.

## 5. Limits

- The LLE is not the instrument. Nothing here was compared with a recording.
- Three notes, one velocity, wheel and pressure at rest.
- Env To Pitch and the Unison stage were left to their own work.

## 6. Reproduce

```bash
export NS4_WAVE_TABLES=/path/to/OS-CONTAINER
target/release/lle_census_native BK W --ticks 96000 --only-file list.txt \
  --event 1500:on:48:100 --event 72000:off:48 [switches]
```

`list.txt` holds `Program/Bank A/M Lead Pad Split.ns4p` and `Program/Bank A/Aeon Pad Whl.ns4p`. For the oracle, build the image directory of each program as `tools/lle_full_census.py` does (`build_world`, variant `dry` for effects off) and run:

```bash
NS4_LLE_FIR_ACCEL=1 target/release/lle_engine_run --dir WORLD --wav lle.wav --runs 1 --ticks 96000 \
  --keep-boot-ports --volume 127 --note-on 1500:48:100 --note-off 72000:48 \
  --fx-reverb off --fx-routing firmware --master-clock
```

## Implications

- Both reports are explained by port gaps that already have opt-in code, except the Unison width.
- A flip of the four switches needs a factory-wide sweep with exactly this set; the sweep of 2026-12-23 scored a different combination.

## Follow-ups

- Score the four switches over the 384 programs and the guard clips.
- Recheck A:35 and A:36 after the Unison stage work.
