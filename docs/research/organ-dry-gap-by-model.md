# Organ dry colour, native against the LLE, by model

**Checked:** 2026-12-23, this change on `main`. **Sources (local, never committed):** the factory bank `.ns4b` v1.66, the v1.66 OS update file (`NS4_WAVE_TABLES`), the LLE (`lle_engine_run`, full ARM and SHARC, chips PNO, ORG, FX, with the stereo organ lane of D1404, [lle-fx-routing](lle-fx-routing.md) s9; every number here was re-measured after that fix). **Question:** how far is the native organ from the firmware, per model, and what explains it?

## Method

| Item | Value |
|---|---|
| Programs | the 38 factory programs with a sounding organ; piano and synth layers muted (`lle_census_native --organ-only`) |
| Note | 60, velocity 100, on at tick 1500, off at tick 9500, 14,000 ticks |
| Signal | dry: effect slots off on both sides. Rotary / Leslie stays as the program sets it |
| Metric | third-octave colour of `tools/lle_census_audio.py`: mean absolute gap, dB, over the bands where either render is within 45 dB of the oracle's top band, both floored 60 dB below the oracle's peak. `c9` = the same below 9 kHz |
| Scored | 33 programs; 5 are silent in the oracle (`Ballad Layer Whl`, `Wormhole Organ`, `Nox Split`, `24 Frames J3`, `J3 Grand Layers`) |

The native default render changes when `NS4_WAVE_TABLES` is set (tables are loaded from the file), so every run here sets it. `B3 Bassline` scored 10.6 dB without it and 7.7 dB with it (against the oracle before D1327a).

## The oracle had to be fixed first

The firmware routing lost organ samples twice over ([lle-fx-routing](lle-fx-routing.md) s9). First it copied one of the two tone passes per FX pass, which put images at `10,850.6 Hz +- f` and dulled the treble. D1327a took both passes but only their left words, so the right output lost the rotary. The lane is stereo, and the copy now takes one stereo sample of each pass. Every number below is against that oracle.

| Medians, dB | Pipe1 | Vox | Pipe2 (option) | Farfisa (options) | B3 (options) | B3, rotary off (options) |
|---|---|---|---|---|---|---|
| Before D1327a | 3.9 | 4.2 | 3.1 | 6.7 | 9.3 | 5.4 |
| D1327a (left words only) | 0.0 | 4.1 | 0.1 | 6.0 | 4.8 | 0.9 |
| Stereo lane | 0.0 | 4.1 | 0.1 | 5.9 | 4.3 | 0.9 |

Width (side over mid, native minus oracle, median of the absolute gap) with the rotary as programmed: B3 2.6 dB default and 2.3 dB with the B3 options and `--leslie firmware` (17 programs), B3 with a Bass layer 2.3 and 1.7 dB (3). It is 0.0 dB with the rotary off. The D1327a oracle was near mono on rotary programs, an artefact of that copy.

## Result by model (medians, dB)

| Model | Programs | Default | Best opt-in | Options | `c9` default, best |
|---|---|---|---|---|---|
| Pipe1 | 2 | 0.0 | 0.0 | none needed | 0.0, 0.0 |
| Vox | 7 | 4.1 | 4.1 | none | 0.1, 0.1 |
| Pipe2 | 2 | 14.5 | **0.1** | `--pipe2-wave on` (new) | 14.5, 0.1 |
| Farfisa | 2 | 19.4 | **5.9** | `--tone-source farfisa --farfisa-processor on` | 19.3, 5.4 |
| B3 | 17 | 7.4 | **4.3** | `--b3-processor on --b3-scanner on` | 7.4, 4.3 |
| B3 with a B3 Bass layer | 3 | 9.3 | 3.8 | the B3 options and `--leslie firmware` | 9.3, 3.8 |

`--leslie firmware` with the B3 options gives 4.1 for the B3 row: it helps some programs and worsens others.

## B3 with the rotary off on both sides (medians, dB)

| Set | Programs | Default | `--b3-processor on` | and `--b3-scanner on` |
|---|---|---|---|---|
| B3 | 15 | 4.1 | 4.2 | **0.9** |
| B3 with a B3 Bass layer | 3 | 5.4 | 5.3 | **1.9** |

Programs: the 21 factory `B3` programs with rotary on (18 sound in the oracle), with `rotary_enabled` cleared in the organ-only copy for this run only (a local edit, not a tool option). With the two options, 17 of the 18 are within 2.4 dB; the other is `B3 Dual Samba` (the octave limit below). Vibrato makes no difference: 0.9 dB with it (12 programs), 1.1 without (6).

## Per program, rotary as programmed (dB)

| Program | Model | Default | `--b3-processor` + `--b3-scanner` | and `--leslie firmware` |
|---|---|---|---|---|
| B3 Chords n Solo | B3 | 9.7 | 2.2 | 3.2 |
| B3 Jazz Split | B3 | 3.8 | 1.5 | 3.1 |
| B3 Old Forest | B3 | 1.8 | 2.9 | 2.9 |
| B3 Praise Split | B3 | 8.8 | 4.7 | 5.3 |
| B3 Shade | B3 | 7.7 | 9.7 | 12.0 |
| NS4 Palette | B3 | 10.6 | 3.8 | 3.7 |
| The Gospel II | B3 | 11.1 | 4.3 | 4.1 |
| B3 Dual Samba | B3 | 19.9 | 20.5 | 18.4 |
| B3 70s Rock | B3 | 12.1 | 12.1 | 13.5 |
| B3 Reggae | B3 | 7.4 | 2.0 | 4.4 |
| Windhoek B3 II | B3 | 3.3 | 3.3 | 5.4 |
| B3 Squabble | B3 | 7.0 | 3.5 | 3.6 |
| B3 Synth Layer | B3 | 7.3 | 4.9 | 7.2 |
| Church Layer 1 | B3 | 8.4 | 5.0 | 3.4 |
| Ready ta Scream | B3 | 7.4 | 7.9 | 11.7 |
| Vibra Spin Whl | B3 | 7.2 | 0.9 | 0.9 |
| B3 Meditation II | B3 | 5.2 | 5.1 | 1.8 |
| B3 Bassline | B3 + Bass | 3.5 | 3.3 | 2.2 |
| Solo n Walk B3 | B3 + Bass | 9.3 | 7.7 | 10.9 |
| B3 Praise Bass | B3 + Bass | 9.4 | 4.4 | 3.8 |

| Program | Model | Default | Model option |
|---|---|---|---|
| Space Drama II | Pipe2 | 17.1 | 0.0 |
| Cathedral Pipes | Pipe2 | 12.0 | 0.2 |
| Tiny Transistor | Farfisa | 21.6 | 6.4 |
| Farfisa II | Farfisa | 17.1 | 5.5 |
| Rehearsal Pipes, 90s Organ | Pipe1 | 0.0 | none |
| Vintage Vox J3, Vox Inna Gadda, Vox DC5 | Vox | 0.0 to 0.1 | none |
| Door Knob, Vox Im Down, Vox Rising Sun, Vox Like Me | Vox | 4.1 to 5.0 (`c9` about 0.1) | none |

## What explained the difference

| Finding | Status |
|---|---|
| The oracle lost one organ pass in two, then the right channel. Fixed in `nord_lle::fw_route::organ` ([lle-fx-routing](lle-fx-routing.md) s9) | VERIFIED (run) |
| Pipe2 reads the `y` column of the bank's wave table; the native engine played the `x` wave of Pipe1. Ported as `--pipe2-wave on` | VERIFIED (run): 0.0 and 0.2 dB, Pipe1 unchanged |
| The B3 stage cut both weight windows at the Bass limits (56 and 68 words). The B3 processor reads 80 of each. Drawbar 9 of key 60 (word 60) was silent. Fixed; `b3-fw-keys.csv` rebuilt from our own ARM capture: 0 rows changed, rows only added | VERIFIED (run) |
| Farfisa is mostly covered by the two existing opt-ins | VERIFIED (run) |

### The B3 key increments are two firmware tables

| Value of the former `b3-fw-keys.csv` | Is | Checked |
|---|---|---|
| window 1 increment | `key taper byte x 127 / 2^19` ([organ-key-taper](organ-key-taper.md)) | bit exact, 765 of 765 cells |
| step of `S` | a quarter of the same | bit exact, 765 of 765 |
| window 2 increment | `percussion key weight byte x 127 / 2^19` ([organ-percussion-key-weights](organ-percussion-key-weights.md)) | bit exact, 85 of 85; keys 103..108 write the word an octave down |

So the file held firmware tables in another encoding (D128). It now holds window positions only, and `organ/b3_fw_key_tables.rs` computes the values from the user's OS update file (D1327b). The 76 native B3 renders with `--b3-processor on --b3-scanner on` are byte identical before and after (VERIFIED (run)). Git history before this change still holds the values.

## What is left

| Item | Evidence | State |
|---|---|---|
| Rotary / Leslie | B3 median 0.9 dB with the rotary off; as programmed 4.3 dB with the default Leslie, 4.1 dB with `--leslie firmware` | 2026-12-24: with the cabinet tables the level follows and the four drive programs are left (re-run below); rotor phase still not aligned |
| Farfisa | 6.4 and 5.5 dB with the options | open |
| Vox above 9 kHz | four programs: at C4 the native render has partials at 48 and 64 times the note (12.6, 16.7 kHz) that the LLE does not have; the LLE has one at 9.1 kHz | closed 2026-12-24: the oracle takes every second organ sample unfiltered ([lle-fx-routing](lle-fx-routing.md) s9) and the partials fold (re-run below) |
| Organ octave shift | the firmware limits it (below) | ported as `--organ-octave-limit` ([organ-octave-limit](organ-octave-limit.md)) |
| `B3 Dual Samba` | 18 to 20 dB in every mode; both layers store +2 and play +1 in the LLE at note 60 | the octave limit ([organ-octave-limit](organ-octave-limit.md)) |

### The firmware limits the organ octave shift

Probe: copies of `B3 Dual Samba` with a stored shift of -6..+6 (the file field is wider than the -2..+2 the parser keeps), played by the LLE (pitch only, so the lane fix does not matter).

| Split | Note | Stored shift | Shift heard |
|---|---|---|---|
| off (one layer, 8' only, no vibrato, no rotary) | 48 to 84 | -2, -1, 0, +1, +2 | -1, -1, 0, +1, +1 |
| off | 36 | -2, -1, 0, +1, +2 | 0, 0, 0, +1, +1 (lowest key) |
| on, point 60 | 48, 55, 59 (lower zone) | +2, +3 | +2, +3 |
| on, point 60 | 60, 61, 67 (upper zone) | +2, +3 | +1 |
| on, point 72 | 60 (lower zone) | +2 | +2 |

So the limit depends on the zone of the key. The native engine applies the stored shift (-2..+2) to every key. The rule was derived later: [organ-octave-limit](organ-octave-limit.md).

## Reproduce

Each configuration takes its own work directory, so the files keep the untagged names that `tools/lle_full_census.py` and `lle_census_audio` read:

```bash
cargo run --release -p nord-tools --bin lle_census_native -- "$BACKUP" "$WORK" --event 1500:on:60:100 --event 9500:off:60 --ticks 14000 --organ-only --pipe2-wave on
```

The other configurations replace `--pipe2-wave on` with the options of the table above (none for the default). `BACKUP` is the factory bank, `NS4_WAVE_TABLES` the OS update file, `LLE` the oracle image directory of `lle-full-program-census` (that note is not in the repository). The oracle renders and the score (run in `tools/`, after `cargo build --release -p nord-tools --bin lle_engine_run`):

```bash
python -c 'import sys, pathlib, lle_full_census as c, lle_census_audio as a
work, lle = map(pathlib.Path, sys.argv[1:3])
for row in c.load_index(work):
    if "error" in row:
        continue
    c.run_oracle(work, lle, pathlib.Path("../target/release/lle_engine_run"), row, "dry")
    o = a.measure(a.read_wav(c.paths(work, row["slug"], "dry")[0]))
    n = a.measure(a.read_wav(work / "native" / (row["slug"] + ".dry.wav")))
    gap = a.compare(n, o)
    print(row["slug"], round(gap["colour"], 1), round(gap["colour9"], 1))
' "$WORK" "$LLE"
```

The rotary-off row was made with a local edit; `lle_census_native --ablate rotary` now does it.

## Re-run 2026-12-24: level, the Leslie cabinet tables and the Vox fold

`main` at `e2dde56d`, after the Leslie cabinet tables (#1436; the default renders and the oracle binary were built at `5634a758`, only synth code changed between). The 23 organ-only programs of the census (whole program, not `--organ-only`), note and timing as above, `NS4_WAVE_TABLES` and `NS4_LESLIE_TAIL` both naming the v1.66 update file. Gaps are effects off. Level is each program's gap minus the median gap (+12.9 dB, the same in the four rows). All EMPIRICAL (run).

| Native render | Median colour dB | Mean absolute level gap dB |
|---|---:|---:|
| default | 7.1 | 2.3 |
| `--b3-processor on --b3-scanner on` | 4.2 | 1.4 |
| `--leslie firmware` | 4.9 | 1.6 |
| all three | 4.1 | 0.9 |

The level and colour outliers of bean `ns4-fso1`, default to all three (level dB / colour dB):

| Program | Default | All three | What is left |
|---|---|---|---|
| B3 Squabble | -7.8 / 7.0 | +0.4 / 1.1 | nothing |
| B3 Praise Split | -7.2 / 8.8 | +0.1 / 0.8 | nothing |
| The Gospel II | -4.2 / 11.1 | -0.1 / 0.9 | nothing |
| B3 Dual Samba | -2.6 / 8.4 | +0.6 / 4.7 | the Leslie (0.5 dB with the rotary off) |
| B3 70s Rock | +4.4 / 12.1 | -3.6 / 10.6 | the Leslie drive (0.3 dB with the rotary off) |
| B3 Shade | +2.9 / 8.7 | -4.1 / 9.0 | the Leslie drive (1.9 dB) |
| Ready ta Scream | +3.8 / 7.4 | -2.1 / 8.6 | the Leslie drive (0.4 dB) |
| Tiny Transistor, Farfisa II | +1.0 / 21.6, +0.2 / 17.1 | unchanged | Farfisa, below |

The drive programs are the case of [leslie-cab-tables](leslie-cab-tables.md) section 3: the organ level entering the Leslie drive stage.

### Vox above 9 kHz is the oracle's 2:1 copy

Follow-up 3 asked to check the oracle. With the rotary off, the native partials above 10.85 kHz appear in the oracle at `21,701 Hz - f` with the same level (dB under the 261.6 Hz partial):

| Program | Native 12.6 kHz | Oracle 9.1 kHz | Native 16.7 kHz | Oracle 5.0 kHz |
|---|---:|---:|---:|---:|
| Door Knob | -22.7 | -22.8 | -28.6 | -28.4 |
| Vox Like Me | -41.7 | -42.0 | -47.6 | -47.3 |

The ARM of the oracle sends the same key weights and tone words as the native engine uses (`--dump-msgs` on Door Knob: rows 24, 36, 48, 60, 67, 72, 76, 84 and `DM 0x95FC6 / 7` = 0.6668 / 0.2506). The partials come from the seventh drawbar with the tone word on. With the native spectrum folded at 10.85 kHz and only the bands below it compared, the four Vox programs with a gap (4.1 to 5.0 dB over the full band) read 0.0 dB. No native change follows.

The table and the two readings above are one-off measurements: the `--dump-msgs` capture and the comparison script are not in the repository. Method: the rotary-off renders of both sides, census held window, Hann window, a partial is the strongest bin within 9 Hz; the fold adds the power of each native bin above 10,850 Hz to the bin at `21,701 Hz - f` before the third-octave bands below that frequency are compared. The four partial levels of Door Knob and Vox Like Me were read again on `main` at `c244f1ab6` and did not change.

### Farfisa

| Item | Value |
|---|---|
| Colour with the rotary off | 21.6 and 17.1 dB default; 6.4 and 5.4 with `--tone-source farfisawheels --farfisa-processor on`; 5.3 and 4.9 with `--farfisa-vibrato on` added (#1458) |
| Level with the stage and vibrato, rotary off | 17 and 15 dB under the offset of the other models; `level_law()` resolves to `Legacy` (gain 1.0) on the Farfisa model |
| Why `--organ-level` did nothing by default ([organ-level-per-engine](organ-level-per-engine.md) finding 3) | the default Farfisa source is `Legacy` (`organ/types.rs`), and the level laws act only on the firmware paths |
| `--organ-level firmware` on the stage | adds `K` (+8.9 dB); 8 and 6 dB still under, not attributed |

Tiny Transistor first, Farfisa II second. All values in this table were read with the commands below on `main` at `c244f1ab6` plus `--ablate rotary`. The last 5 dB of colour is not attributed. The level belongs to the organ level law work.

### Reproduce this section

`organ.txt` lists the 23 archive entries; `LLE` is the oracle image directory; run from the repository root.

```bash
export NS4_WAVE_TABLES=OSFILE NS4_LESLIE_TAIL=OSFILE
python tools/lle_full_census.py run --work W --lle-dir LLE --backup BANK --only-file organ.txt
cargo run --release -p nord-tools --bin lle_census_native -- BANK P --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file organ.txt --b3-processor on --b3-scanner on --leslie firmware
cp -r W/lle P/
python tools/lle_census_metrics.py measure --work P --out p.csv
```

Rotary off on both sides (the rotary-off values above). `P0` is the default run; the other directories add the switches of one Farfisa row. The oracle renders once, from the ablated programs of `P0`. Same two exports as above.

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
run() { out=$1; shift; target/release/lle_census_native BANK "$out" --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file organ.txt --ablate rotary "$@"; }
F="--tone-source farfisawheels --farfisa-processor on"
run P0
run P1 $F
run P2 $F --farfisa-vibrato on
run P3 $F --farfisa-vibrato on --organ-level firmware
python tools/lle_full_census.py run --work P0 --lle-dir LLE --backup BANK --only-file organ.txt
for p in P1 P2 P3; do cp -r P0/lle $p/; done
for p in P0 P1 P2 P3; do python tools/lle_census_metrics.py measure --work $p --out $p.csv; done
```

Colour is the `dry_colour` column; a level is `dry_level` minus the median `dry_level` of the 23 rows.

## Implications

- The organ defaults and `render_hash` are unchanged; every gain in the engine needs an option.
- With its options the median gap is under 1 dB for Pipe, for Vox below 9 kHz and for the B3 without a Bass layer with the rotary off (1.9 dB with one). The Leslie is the largest B3 gap left.
- Organ scores made against the LLE before the stereo lane fix are not comparable, the organ-involving rows of earlier censuses included.

## Follow-ups

1. Done: the organ octave limit ([organ-octave-limit](organ-octave-limit.md)).
2. Align the rotor phase (or compare over several rotor turns) before attributing the B3 rotary gap.
3. The Farfisa residual against the oracle (the Vox partials are closed, re-run below).
