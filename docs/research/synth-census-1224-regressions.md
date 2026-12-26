# The synth programs that get further from the LLE with the six switches

- **Checked:** 2026-12-25, `main` at `c1a761a2` (with #1448 and #1525), OS v1.66, release build. PR #1452 merged locally where named.
- **Sources (local, never committed):** as in [synth-census-1224-causes](synth-census-1224-causes.md). Data (numbers and program names only):
  - [regressions.csv](data/synth-census-2026-12-24-regressions.csv): all 116 programs, one set of columns per run (sections 1, 2 and 4).
  - [regressions-switches.csv](data/synth-census-2026-12-24-regressions-switches.csv): the 13 of section 2 with each switch alone and left out (sections 1 and 2).
  - [filter-off.csv](data/synth-census-2026-12-24-filter-off.csv): section 3.
- **Question:** which switch moves each of these programs away from the LLE, and what is the fault behind it?

Every number is **EMPIRICAL** (one deterministic run against the LLE, the same oracle renders as the causes note). `SW` and the score are as in that note: the worst of level / 3, colour / 4, tail / 10 and width / 10 dB, level being native minus LLE minus 10.7 dB. Sections 1, 2 and 4 are rendered with `NS4_WAVE_TABLES` set (the OS update file, which #1452 needs), so they differ from the causes note, which was rendered without it. Section 3 is rendered without it.

Run names in the CSV files:

| Name | Native switches |
|---|---|
| `main` | none (the default) |
| `sw` | `SW` |
| `swo` | `SW --synth-p oracle` |
| `swv`, `sw_pverified` | `SW --synth-p verified` |
| `sw1452` | `SW`, with #1452 merged |
| `all` | `SW --synth-p oracle`, with #1452 merged |
| `only_X`, `without_X` | switch `X` of `SW` alone, or `SW` without it: `fm` = `--synth-fw-fm`, `sync` = `--synth-unison-sync`, `drive` = `--synth-filter-drive`, `cutoff` = `--synth-fw-cutoff`, `uni` = `--synth-lfo-unipolar`, `st3` = `--synth-stage3` |

## 1. Short answer

1. 13 programs get worse by more than 0.25 with `SW` (effects on), and 68 get better.
2. `--synth-filter-drive` and `--synth-fw-cutoff` move most of them. `--synth-stage3` also moves Super Org Punch, and `--synth-lfo-unipolar` moves PineScape Synth and Analog Creature. `--synth-fw-fm` and `--synth-unison-sync` change none of the 13.
3. No switch is shown to be at fault. Ten of the 13 have a cause below: a wrong wavetable (2), or a default oscillator level row that is already too loud (8), where the switches add about 1 to 2 dB.
4. No code and no default changes here.

## 2. The thirteen, effects on

Score, with level dB / colour dB in brackets for the default and `SW`.

| Program | Default | `SW` | Moved by | Cause | With the fix |
|---|---|---|---|---|---|
| Super Org Punch (D) | 4.60 (-1.4/18.4) | 5.78 (4.8/23.1) | cutoff or stage 3 | SUPER 2..4 wavetable | #1452: 0.95 |
| Dance Lead (C) | 3.92 (3.0/15.7) | 4.28 (2.9/17.1) | cutoff | SUPER 2..4 wavetable | #1452: 2.00 |
| Cut Trough Lead (E) | 2.67 (8.0/2.8) | 3.43 (10.3/3.5) | drive | level row (section 3) | `oracle`: 0.88 |
| Square Shape Pad (E) | 3.23 (9.7/4.4) | 3.77 (11.3/6.7) | drive | level row (section 3) | `oracle`: 1.68 |
| Modern Descender (E) | 1.10 (3.3/3.1) | 1.63 (4.9/4.0) | drive | level row (section 3) | `oracle`: 0.97 |
| Allround Lead (C) | 0.67 (2.0/1.7) | 1.30 (3.9/2.9) | drive | level row (section 3) | `oracle`: 1.03, level now 3.1 dB low |
| Paisley Synth (C) | 1.00 (3.0/3.1) | 1.70 (5.1/3.1) | drive | MULTI level row (section 3) | `verified`: 0.80 |
| Hera Pad Whl (D) | 1.37 (4.1/5.2) | 1.67 (5.0/1.5) | cutoff | level row, from the score only | `oracle`: 1.00 |
| Night Gaunts Whl (C) | 2.50 (7.5/8.7) | 2.77 (8.3/2.9) | drive (cutoff offsets it) | level row, from the score only | `verified`: 0.97 |
| Analog PWM (F) | 1.60 (4.8/2.3) | 1.87 (5.6/2.4) | drive | level row, from the score only | `oracle`: 1.20 |
| Andromeda (C) | 0.72 (1.9/2.9) | 1.67 (5.0/4.0) | drive, cutoff | not diagnosed | `verified`: 1.00 |
| Analog Creature (F) | 1.75 (1.9/5.5) | 2.47 (7.4/2.4) | drive (LFO adds a little) | not diagnosed | `verified`: 2.01 |
| PineScape Synth (E) | 2.05 (-2.2/8.2) | 2.75 (-2.6/11.0) | drive (cutoff and LFO partly offset) | not diagnosed | none |

`oracle` and `verified` are `SW` plus `--synth-p oracle` or `--synth-p verified`; #1452 is `SW` with that PR.

## 3. The level rows

Filter off on **both** sides (`--ablate filter`), `SW`, effects off. The default P rows are the fitted built-in table.

| Program | Level dB, default rows | `--synth-p verified` | `--synth-p oracle` |
|---|---:|---:|---:|
| Allround Lead | +7.9 | -0.0 | -0.0 |
| Paisley Synth | +7.3 | -0.2 | +7.3 |
| Modern Descender | +8.1 | +0.2 | +0.2 |
| Square Shape Pad | +11.9 | +3.9 | +3.9 |
| Cut Trough Lead | +11.4 | +11.4 | +3.4 |

The fitted rows were set against hardware clips while the native filter was quieter than the LLE's (D194, D201). With the filter out of the path the excess shows in full. This is a fitted constant, not a switch fault. It is not retuned here.

## 4. All 116 synth-only programs

115 give a comparison. `oracle` is `--synth-p oracle`, `verified` is `--synth-p verified`.

| Set | Effects | Median abs level dB | Score at most 1 | Under 3 | 6 or more | Closer / further than default |
|---|---|---:|---:|---:|---:|---|
| default | on | 3.9 | 10 | 76 | 8 | |
| `SW` | on | 2.9 | 30 | 99 | 1 | 68 / 13 |
| `SW` + `oracle` | on | 2.4 | 34 | 102 | 1 | 75 / 10 |
| `SW` + `verified` | on | 2.9 | 27 | 101 | 1 | 70 / 13 |
| `SW` + #1452 | on | 2.8 | 31 | 101 | 1 | 70 / 11 |
| `SW` + #1452 + `oracle` | on | 2.3 | 35 | 104 | 1 | 77 / 8 |
| default | off | 3.8 | 7 | 71 | 8 | |
| `SW` + #1452 + `oracle` | off | 2.1 | 46 | 105 | 0 | 76 / 6 |

The last set still has 8 programs further than the default with effects on: 5th Poly Arp, Burning Lead, Andromeda, PWM and Noise, Analog Creature, Paisley Synth, PineScape Synth, Allround Lead. 5th Poly Arp, Burning Lead, PWM and Noise and Analog Creature are not diagnosed here.

## Implications

- #1452 closes the two SUPER regressions, one of them large (Super Org Punch).
- A default flip of drive or cutoff should go with the level rows, not alone: the fitted rows and the quiet filter offset each other.
- Against `SW`, adding `--synth-p verified` moves 17 programs closer and 14 further, so the verified words alone are not the whole level path. No flip follows from this note.

## Follow-ups

- Andromeda, Analog Creature and PineScape Synth: ablate per layer.
- Filter-off renders for Hera Pad Whl, Night Gaunts Whl and Analog PWM, to confirm the level row.
- Find the level between the verified words and the LLE for the rows where `oracle` and `verified` differ.
- The four programs of section 4 that are not diagnosed.
