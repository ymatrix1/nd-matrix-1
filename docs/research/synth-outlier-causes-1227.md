# A cause for each quiet program and colour outlier of the synth (bean ns4-fsy1)

- **Checked:** 2026-12-27, `main` at `0c1d3139`, OS v1.66, release build.
- **Sources (local, never committed):** factory bank and OS update named in `AGENTS.md`; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, `lle_census_native`, `lle_engine_run` with `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`. Data (numbers and program names only): [synth-outliers-2026-12-27.csv](data/synth-outliers-2026-12-27.csv).
- **Question:** which of the outliers named by the bean are still open on current `main`, and what is the cause of each?

Every number is **EMPIRICAL**: one deterministic run per program, note 60, effects off unless said. The LLE is not the instrument.

## 1. Short answer

1. With an OS update file, most of the old outliers are closed on current `main`.
2. What is left, by state:
   - **Gated by an opt-in switch:** the filter cutoff law and the fitted oscillator level rows (s2).
   - **Not comparable:** arpeggios with a Random order (s5).
   - **Open:** the LP+HP residue at maximum resonance on TapePiano AT (s3), the floor between partials on Dance Lead and Scream Lead AT (s4), and the colour of Dramatic Opening, ZigZag Arp J3 and Time Warp Saw, put on arp and LFO start and not rerun here (s2).
3. No default changes and no new sound path.

## 2. The 20 programs

Columns are level / colour in dB. Level is native minus LLE minus 9.8 dB, the census median of [census-families-2026-12-26](census-families-2026-12-26.md) section 6 (the scale is **ASSUMED**). "No file" is without `NS4_WAVE_TABLES`; the other columns set it. `cut` is `--synth-fw-cutoff`, `rows` is `--synth-p oracle-rows`.

| Program | No file | Default | `cut` | `cut` + `rows` | Cause of what is left, or of the old gap |
|---|---|---|---|---|---|
| Dramatic Opening | -2.0 / 5.6 | -1.9 / 5.6 | -1.6 / 6.4 | -1.6 / 6.4 | closed in level; colour goes with arp and LFO start ([synth-census-1224-causes](synth-census-1224-causes.md) s3, not rerun) |
| Glow Chords Whl | +1.2 / 4.0 | +2.2 / 2.3 | +2.2 / 2.3 | +0.2 / 2.3 | closed |
| TapePiano AT (synth) | -17.6 / 17.9 | -17.6 / 17.9 | -17.6 / 17.9 | -17.6 / 17.9 | filter resonance at maximum, section 3 |
| 70s CP Strings | +0.4 / 10.5 | -1.0 / 1.8 | -1.4 / 2.1 | -1.4 / 2.1 | closed with the OS file |
| Super Org Punch | +3.8 / 28.1 | -1.2 / 3.6 | -1.2 / 3.6 | -1.2 / 3.6 | closed with the OS file |
| Dance Lead | +2.8 / 22.2 | +0.1 / 9.3 | -0.5 / 7.7 | -0.5 / 7.7 | OS file, then the floor between partials, section 4 |
| Short Chords | -16.9 / 8.3 | -6.8 / 13.4 | -1.0 / 0.2 | -1.0 / 0.2 | cutoff law (cutoff at its minimum, envelope 0.71) |
| ZigZag Arp J3 | -13.1 / 7.0 | -2.1 / 6.8 | -1.3 / 5.1 | -1.3 / 5.1 | level closed with the OS file; colour as Dramatic Opening |
| Danceflr Peak MW | -2.4 / 3.3 | -1.1 / 3.6 | -1.1 / 3.6 | -1.1 / 3.6 | closed |
| Time Warp Saw | -2.2 / 7.3 | -2.2 / 7.3 | -1.1 / 6.1 | -1.1 / 6.1 | level closed; colour as Dramatic Opening |
| Aeon Pad Whl | +6.2 / 8.6 | +6.6 / 8.3 | +5.3 / 1.7 | -1.9 / 1.5 | colour: cutoff law; level: oscillator rows |
| Burning Lead | +6.8 / 0.1 | +6.8 / 0.1 | +6.8 / 0.1 | -1.2 / 0.1 | oscillator rows |
| Scream Lead AT | +1.3 / 15.4 | +0.1 / 11.7 | -1.2 / 5.4 | -1.2 / 5.4 | cutoff law, then the floor between partials, section 4 |
| Synth Clarinet | -1.2 / 1.8 | -1.2 / 1.8 | -1.2 / 1.8 | -1.2 / 1.8 | closed |
| Wooden Queen | -1.9 / 3.3 | -1.9 / 3.3 | -1.2 / 0.0 | -1.2 / 0.0 | closed |
| Flammable AT | +6.7 / 0.0 | +6.7 / 0.0 | +6.7 / 0.0 | -1.3 / 0.0 | oscillator rows |
| ScissorSplit Whl | -15.2 / 10.9 | -16.2 / 11.6 | +0.0 / 1.7 | +0.0 / 1.7 | cutoff law (the HighPass sine layer is the one sounding at note 60) |
| Unclocked Pad | +19.0 / 13.8 | +19.0 / 13.8 | +7.8 / 13.5 | +4.3 / 13.4 | Random arp order, section 5 |
| Boxxx | +6.9 / 8.2 | +6.9 / 8.2 | +2.3 / 1.5 | +2.3 / 1.5 | cutoff law; kick pitch and layer B level: bean `ns4-p3gt` |
| Dual Gates | +4.9 / 7.8 | +4.4 / 7.2 | +5.1 / 1.6 | -2.4 / 1.7 | colour: cutoff law; level: oscillator rows |

**Width.** Default with the OS file: every program is within 3.6 dB. Without it, Super Org Punch, Dance Lead, Danceflr Peak MW, ScissorSplit Whl, Aeon Pad Whl and Dual Gates are 13 to 27 dB narrower: the gate is the OS file (unison stages and start phases are read from it).

## 3. TapePiano AT

One synth layer: LP+HP (raw filter type 3), cutoff at its minimum, resonance at maximum. Effects off, both sides changed the same way.

| Change on both sides | Level dB | Colour dB |
|---|---:|---:|
| none | -17.6 | 17.9 |
| resonance 0 (`--ablate res0`) | -2.0 | 2.3 |
| filter off (`--ablate filter`) | -2.1 | 1.3 |
| filter envelope amount 0 | -17.6 | 17.9 |
| drive 0 | -17.7 | 18.3 |
| keyboard tracking 0 | -17.6 | 17.9 |

The gap needs the resonance. With it, the LLE output is a broadband residue with no tone (third octaves rise about 3 dB per octave, -45 dBFS held), and the native one is 8 dB weaker with another tilt. **Named cause:** the LP+HP stage at maximum resonance. Which operation makes the LLE's residue is **not identified**. The layer is very quiet on both sides, so no switch is proposed.

## 4. Dance Lead and Scream Lead AT

With `--synth-fw-cutoff` the third-octave bands that hold partials agree within 1 dB up to 8 kHz (Dance Lead, layers A and B alone and the whole program; Scream Lead AT the whole program). The colour figure left over comes from the bands between partials, where native is 8 to 15 dB higher, at 30 to 45 dB under the total. **ASSUMED:** aliasing or oscillator noise of the native render; not traced.

## 5. Unclocked Pad

Both arpeggiated layers store direction Random ([arm-native-event-diff-causes](arm-native-event-diff-causes.md)), and the arpeggiator is free of the Master Clock, so no note sequence can be compared. With `--synth-fw-cutoff`: the whole program with the arpeggiator off on both sides is +1.5 dB / 2.0 dB; layer A alone with it on is +2.1 dB / 0.2 dB.

## 6. Why no default changes

| Switch | State |
|---|---|
| `--synth-fw-cutoff` | Kept off by the owner: fails the hardware clip guard (D1296) |
| `--synth-p oracle-rows` | The default rows are fitted to hardware clips; the LLE rows made those clips worse ([synth-census-1224-regressions](synth-census-1224-regressions.md) s3, [fw-lfo-gen-default](fw-lfo-gen-default.md) s4) |

## 7. Reproduce

```bash
export NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1 NS4_WAVE_TABLES=OS-CONTAINER
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --jobs 4 --only-file list.txt
uv run python tools/lle_census_metrics.py measure --work W --out X.csv
# a switch: native only, against the same oracle renders (copy W/lle and W/oracle.stamp into W2 first)
target/release/lle_census_native BK.ns4b W2 --ticks 14000 --only-file list.txt \
  --event 1500:on:60:100 --event 9500:off:60 --synth-fw-cutoff
# ablation: native with --ablate into a new directory, then `lle_full_census.py run` on that directory
target/release/lle_census_native BK.ns4b A --ticks 14000 --only-file list.txt \
  --event 1500:on:60:100 --event 9500:off:60 --ablate a,noarp
```

`list.txt` holds the entry names of the table. `DIR`, `W` and `A` hold vendor-derived files and stay out of the repository.

## Implications

- Closed or gated (OS file, `--synth-fw-cutoff`, `--synth-p oracle-rows`): most of the bean's programs.
- Not closed by any gate: TapePiano AT (s3), the rest of the colour of Dance Lead and Scream Lead AT (s4), the arp and LFO start colour of Dramatic Opening, ZigZag Arp J3 and Time Warp Saw (s2), and Unclocked Pad, which cannot be compared (s5).
- The two switches that are off by default both wait for hardware evidence, not for more LLE work.

## Follow-ups

- A hardware recording of a low cutoff program (Short Chords or ScissorSplit Whl) would settle the cutoff law.
- The LP+HP residue at maximum resonance, and the floor between partials, are not traced.
- The arp and LFO start of s2 need a rerun of the arp and LFO ablation on current `main`.
