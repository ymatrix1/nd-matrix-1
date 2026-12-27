# Did the default flips move the native engine away from the LLE?

- **Checked:** 2026-12-24, OS v1.66, release builds, `NS4_WAVE_TABLES` set. `main` at `1d3f2a6f`; flip batch 2 is pull request 1467 at `bff3b829` merged locally into that `main` (one conflict in `sweep_flags.rs`, both sides kept).
- **Sources (local, never committed):** factory bank; `lle_census_native`, `lle_engine_run` (764 oracle runs, none failed). No recording was used. No constant and no default is changed here.
- **Question:** the owner asked whether flipping "verified" switches on really agrees with the LLE. Which programs did a flip move away, which switch did it, and which can the LLE not judge?
- **Data:** [flip-validation-lle-2026-12-24.csv](data/flip-validation-lle-2026-12-24.csv), one row per program.

Every number is **EMPIRICAL**: one note (60, velocity 100), the census window (held 8000 ticks, about 0.33 s).

## 1. States and rule

| Name | Native render |
|---|---|
| `leg` | `main --legacy-all` |
| `b0` | `main` with the 35 opt-outs of flip batch 1 |
| `ref` | `main` (flip batch 1 on) |
| `b2` | flip batch 2 |
| `cut` | `main --synth-fw-cutoff` |

`E` sums how far the level, colour, tail and width gaps of the **effects-off** render are past the census limits, in limits (ASSUMED limits 3, 4, 10, 10 dB). A program moved away when `E` grew by more than 0.3, severely above 1.0 (both ASSUMED). One oracle render per program serves every state.

| Programs | Count |
|---|---:|
| Judged (48 of them mixed, compared with the piano muted) | 225 |
| Not judged: piano only (the oracle's piano tap is a stand-in) | 83 |
| Not judged: sample stand-in or layer octave | 69 |
| Not judged: a silent side or no effects-off pair | 7 |

## 2. Totals

| Step | Moved away | of them severely | Moved closer | Net `E` |
|---|---:|---:|---:|---:|
| `b0` to `ref` (batch 1) | 16 | 4 | 58 | -52.9 |
| `ref` to `b2` (batch 2) | 29 | 6 | 67 | -63.1 |
| `leg` to `ref` (every flip so far) | 52 | 28 | 138 | -353.6 |
| `ref` to `cut` (`--synth-fw-cutoff`) | 17 | 5 | 54 | -63.7 |

Both batches are a net gain against the LLE, and each has programs it made worse.

## 3. Batch 2: what to fix or hold

Attribution: each of the twelve opt-outs alone, on the 29 programs. A switch is named when turning it off brings `E` back by at least 0.3.

| Switch | Programs | Which |
|---|---:|---|
| `synth-filter-law` (cutoff factor 1.0) | **29 of 29** | every program below |
| `synth-unison-sync` | 1 | A `Oo Pad Whl` |
| `sample-pitch` | 1 | E `Helium Whl` |

Worst (effects off, native minus LLE):

| Program | `E` change | What moved |
|---|---:|---|
| A `Oo Pad Whl` | +5.2 | level +0.6 to +12.5 dB, colour 5.7 to 12.0, width +5.5 to -11.3 |
| E `Widthh` | +2.1 | level +4.4 to +9.6 dB |
| C `Ice Pad` | +1.5 | colour 6.1 to 10.1, width -8.7 to -14.6 |

The full list is `ref` against `b2` in the data file (section 7 prints it). `--legacy-synth-filter-law` removes the loss on all of them.

**Recommendation:** hold the cutoff factor out of batch 2, or merge it knowing these 29 and the 17-clip result of pull request 1491. Of the other eleven, only `synth-unison-sync` and `sample-pitch` appear, each on one program that the cutoff factor also moves. Attribution covers only programs that moved away as a whole, so a loss hidden by another switch's gain would not show.

## 4. Batch 1: what to fix or revert (already on `main`)

| Switch | Programs | Which |
|---|---:|---|
| `fixed-osc-ctrl` or `synth-fw-osc-ctrl` (either alone removes it) | 10 | A `Grand Pad`, `NS4 Palette`, `Silk Pad`, `Tines Layer`; B `Coral Whl`; C `Allround Lead`, `Gray Pad Whl`; D `Marimba Pad Whl`; E `Sub Surface`; F `Necklace Upright` |
| `synth-settled-rates` | 4 | A `J3 Open Sky`; E `Steam Piano` (partly); F `Circus Box`, `90s Organ` |
| `pipe2-wave` | 1 | A `Space Drama II` |
| `sample-deemphasis` | 1 | D `Sidechain String` |

The first thing to look at is the Osc Ctrl pair: A `Silk Pad` colour 9.0 to 12.5 dB, B `Coral Whl` 17.7 to 22.7, E `Sub Surface` level and colour +2 to +3 dB. It is one law in two switches. The cause inside the law was not looked for.

## 5. What the LLE cannot judge

| Area | Why | Switches concerned |
|---|---|---|
| Layer and master effects | The oracle runs the FX units at half the firmware rate, so this table reads effects-off renders only | delay, Mod 1, Mod 2, EQ, compressor, PUMP, spring |
| Synth amp cabinet | It sits in the effects chain and the accelerator kick is a stand-in | `synth-cab` |
| Piano | Unity tap, tail not trustworthy | the piano switches |
| Sample programs with a stand-in or a layer octave | The oracle cannot bind them | `sample-pitch` on 69 programs |
| Anything after a second key, a release tail or a tempo change | One note | PUMP restart, delay time fade, arpeggiator, glide, vibrato, sustain |

A silent result for these is not an approval. Wet renders move by 2 dB or more relative to dry between `ref` and `b2` on 15 programs (for example E `J3 Soul Lead`, A `Jazz Guitar II`); they are in the data file and were not judged.

## 6. The guard clips of pull request 1491, and the cutoff

Orchestrator report: the 17-clip mean goes from 3.782 to 4.954 with batch 2, mostly from the cutoff factor, and `--legacy-synth-filter-law` restores seven clips. The same programs on the census note (effects off; `high` is 2.25 to 9 kHz):

| Program | colour `ref` / `b2` / `cut` | high `ref` / `b2` / `cut` | The LLE agrees with |
|---|---|---|---|
| A `Smooth Lead` | 2.6 / 7.2 / 1.3 | +5.5 / -19.0 / +0.7 | the hardware: batch 2 is too dark |
| A `Horizon Whl` (piano muted) | 4.6 / 5.9 / 2.6 | +5.1 / -9.0 / -0.7 | the hardware |
| A `12dB Sweep` | 4.8 / 6.2 / 2.6 | mid +1.4 / -6.1 / -0.9 | mixed: level gap 12.5 / 6.8 / 10.0 is better in `b2` |
| A `Silk Pad` | 12.5 / 7.4 / 3.2 | -17.4 / -10.5 / -3.4 | the flip |
| A `Mega Line Whl` | 6.7 / 2.7 / 3.3 | +11.1 / -0.1 / +1.8 | the flip |
| A `80s Sci Fi` | 3.5 / 2.3 / 2.3 | +0.3 / -2.0 / -2.0 | the flip |
| `ag_zap_saw` | | | not a factory program, not run |

The clips play other notes than the census, so a disagreement in one row may be key dependence.

`--synth-fw-cutoff` over the 225 judged programs, against the default and against batch 2:

| State | Sum of `E` | Median colour gap | Median high gap, absolute | Programs with high past 6 dB |
|---|---:|---:|---:|---:|
| `ref` | 524 | 5.5 | 2.1 | 71 |
| `b2` | 461 | 5.3 | 2.0 | 66 |
| `cut` | 461 | 4.2 | 1.8 | 44 |

On the high band `cut` is closer by more than 3 dB on 43 programs and farther on 13; `b2` 30 and 26. **Against the LLE `--synth-fw-cutoff` is the better of the two cutoff changes** (same total gain, far fewer programs made too dark or too bright). D1314b records that it scores 0.691 worse on the hardware clips, so it is not proposed here as a default.

## 7. Reproduce

```bash
export NS4_WAVE_TABLES=/path/to/OS-CONTAINER
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --jobs 4   # ref + oracle
# every other state: the same command line as lle_full_census uses, another directory
target/release/lle_census_native BK Wcut --ticks 14000 \
  --event 1500:on:60:100 --event 9500:off:60 --synth-fw-cutoff
uv run python tools/lle_flip_compare.py compare --reference W --state leg=Wleg --state b0=Wb0 \
  --state b2=Wb2 --state cut=Wcut --pair b0:ref --pair ref:b2 --pair leg:ref --pair ref:cut \
  --out docs/research/data/flip-validation-lle-2026-12-24.csv
```

`Wb2` comes from the `lle_census_native` of the batch 2 build. `Wb0` takes the 35 opt-outs of section 6 of `flips-to-validate.md` in pull request 1467. For attribution, render the listed programs with `--only-file` and one opt-out, and compare the same way.

## 8. LLE pitch (report from pull request 1511)

The report: the LLE plays a forum program's bass and brass about 1.7 to 1.8 semitones sharp. That file is not on this machine, so it was **not reproduced**.

- `lle_flip_compare.py pitch --work W`: 380 programs measured, 2 flagged, C `Ghost Melody` (+500 cents) and F `5th Poly Arp` (-600 cents). Both gaps are musical intervals; they were not inspected.
- Four factory basses at notes 33, 41 and 48 (a throwaway script, so **ASSUMED** until repeated): three match to 0 cents; D `16th Note Bass` gave unstable offsets with a low correlation.

So the census does not show a general LLE detune. The defect stays open and is specific to something in that program.

## Implications

- "VERIFIED" in a switch record means the law matches the firmware, not that the program sounds closer to the LLE with it on. The census is the second check, and it found 29 programs that batch 2 makes worse and 16 that batch 1 made worse.
- Hold or revisit: `synth-filter-law` (batch 2), the Osc Ctrl pair and `synth-settled-rates` (batch 1).

## Follow-ups

- Find where the Osc Ctrl law and the cutoff factor differ from the LLE per program.
- Get the forum program of pull request 1511 and bisect the pitch on the LLE.
- Judge the effect switches when the oracle runs the FX units at the firmware rate.

## Status on `main` (checked 2026-12-26)

The numbers above are from 2026-12-24 and were not rerun after the merge of `main`.

| Item | State |
|---|---|
| Synth cutoff factor (`synth-filter-law`) | Held out of flip batch 2 by the owner ([D1467](../decisions/D1467-the-native-default-follows-the-firmware-flip-batch-2.md), "Batch 2 without the filter" (translated from Portuguese)) |
| Osc Ctrl pair and settled rates (batch 1) | Still on by default; no owner decision found |
| LLE pitch report of pull request 1511 | Open: needs that program file |

