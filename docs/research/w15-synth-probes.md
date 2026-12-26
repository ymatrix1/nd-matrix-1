# Synth probes: stage Unison words, SY key messages, quiet programs (package W15)

- **Checked:** 2026-12-26, `main` at `1597fe8f`, OS v1.66.
- **Sources (local, never committed):** `bank0_CODE.bin` / `bank0_SRAM.bin`, the five DSP images and the factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (public downloads, `AGENTS.md`). Tools: `tools/synth_unison_words.py`, `tools/sy_key_series.py`, `tools/quiet_programs.py`, `tools/quiet_filter_ablation.py` (all new, with tests), `lle_engine_run`, `ns4 render-patch`. Data (numbers, addresses and program names only, D20, D128): [synth-unison-words.csv](data/synth-unison-words.csv), [sy-key-series.csv](data/sy-key-series.csv), [quiet-programs.csv](data/quiet-programs.csv), [quiet-filter-ablation.csv](data/quiet-filter-ablation.csv).
- **Question:** remaining-work package W15 (beans `om1b`, `dxud`, `af6y`, `vxq7`). Research only: no engine file changed.

## 1. Short answer

| Item | Answer | Tag |
|---|---|---|
| `om1b`: how does `kOscUnison` reach the stage words? | The ARM handler stores the knob value 0..3 in **both** pending words, `a = b = Unison`, on all three synth layers | VERIFIED (run) |
| `om1b`: does the port compose the right words? | Yes. 296 of 296 (74 types x 4 settings) slot blocks equal the port's composition of the committed rows | VERIFIED (run) |
| `dxud`: phase-averaged level of the Unison lane mix | 0.000 dB against Unison 0 at 1, 2 and 3, for all 34 single-oscillator stage types on the panel | VERIFIED words, arithmetic |
| `af6y`: what does the SY get for a key? | 23 words per voice at key down (`reset`, `prepare`, 10 passes later `go`). **Nothing** during hold, at release or at pedal up | VERIFIED (run), 3 programs |
| `vxq7`: why is 5th Poly Arp silent? | The hold. Its first step comes at 0.253 s, after the census's 0.25 s; with a 4 s hold it peaks at -12.5 dBFS | VERIFIED (run) |
| `vxq7`: how many programs are really quiet? | 5 of 384 stay under -35 dBFS with a 4 s hold (15 with 0.25 s) | EMPIRICAL |
| `vxq7`: cause of the programs far under the LLE | The native **filter path**: with the filter off on both sides 7 such programs move to -9 .. 0 dB of the census median (from -47 .. -11) | EMPIRICAL |

## 2. Unison words (`om1b`)

`tools/synth_unison_words.py capture` dispatches edit id `0x12C` (`Edt_Syn_kOscUnison`) on the booted firmware, reads `[strip + 0x9C]` and `[strip + 0xA0]`, then runs the apply function (`0xC01CE7D8`) for every wave type with what it read.

| Check | Result |
|---|---|
| Pending words at knob 0, 1, 2, 3 (layers A, B, C) | `(0,0)`, `(1,1)`, `(2,2)`, `(3,3)` |
| Slot block against base row + `(u,0)` + `(0,u)` rows of [data/synth-p-words.csv](data/synth-p-words.csv) | equal in all 296 cases |
| Copies of the block sent to other chips | equal to the ORG core 2 words in all 296 cases |
| Words outside the block that depend on Unison | only for types 49 to 53, which no panel wave selects ([synth-wave-types.csv](data/synth-wave-types.csv)) |

This closes the "`a = b = Unison` is ASSUMED for the other stage types" row of [synth-stage-unison](synth-stage-unison.md), and the earlier gap that [synth-p-writer](synth-p-writer.md) had captured `a` and `b` only one at a time. Start phases and lane routing of the added lanes are **not** covered by this: they stay as that note says.

## 3. Unison level (`dxud`)

For lanes of unrelated phase the output power is `P[16]^2 * sum(own^2 + cross^2)` over two oscillators and two lanes. From the words of section 2 (`python tools/synth_unison_words.py levels`, no firmware needed) every single-oscillator stage type on the panel gives 0.000 dB at Unison 1, 2 and 3: a rotation by `pi / 8` keeps the power, and the second oscillator comes with `P[16]` 3 dB down.

This is the long-run level. A short note with coherent start phases can differ (the LLE stage sweep in [synth-stage-unison](synth-stage-unison.md) shows -0.5 to +0.1 dB over the first 0.45 s). MULTI and SUPER mix more voices and are not covered by the formula. No hardware recording.

## 4. SY key messages (`af6y`)

`tools/sy_key_series.py` subtracts a run without a key from runs with one. Programs: Acoustic Guitar, String Quintet (one sample layer), Mm-Oh Choir Whl (two). Scripts: held, released, velocity 30, three-note chord, repeated key, sustain pedal.

One voice, pass counted from the first message:

| Pass | Voice record words (`0x92400 + 0x38 k + offset`) | Other words |
|---:|---|---|
| 0 | state `+0x14` = `reset` | |
| 1 | `reset`; `+0x16`; `+0x20`, `+0x21`; `+0x0A .. +0x0F` (start, loop, end); `+0x13`; state `prepare`; `+0x33`; `+0x3B`; `+0x32` | `0x921A6 + k` |
| 11 | `+0x34`, `+0x35`; state `go` | `0x9219E + k`, `0x921AC + k`, `0x921B2 + k` |

| Observation | Tag |
|---|---|
| Release, and pedal up after a pedal-held release, add **no** SY message: released and pedal runs equal the held run word for word. The release did reach the firmware (one more PNO core 2 key word) | VERIFIED |
| Velocity 30 sends the same SY words as velocity 100, values included | VERIFIED, these 3 programs |
| A second layer is the next voice, 10 passes later (Choir: `go` at 11 and 21) | VERIFIED |
| Chord keys 20 ticks apart start 18 passes apart, one voice per key and layer | VERIFIED |
| A repeated key takes a new voice. No message frees or stops the old one | VERIFIED |

So the SY is told only how to start a voice. Hold and release live on the voice side (PNO core 2, [synth-sample-loop-words](synth-sample-loop-words.md) s6). Not run: mono or legato, pitch bend and other controllers during a hold, voice stealing, sample Unison.

## 5. Quiet programs (`vxq7`)

`tools/quiet_programs.py`, default options, key 60 velocity 100:

| Class | Programs | Which |
|---|---:|---|
| Over -35 dBFS at both holds | 369 | |
| Under only with the 0.25 s hold | 10 | 5th Poly Arp, Dramatic Opening, ScissorSplit Whl, Time Warp Saw, J3 80 Underscore, Heart Strings II, Arctic Choir Whl, Vintage OB Pad, Choral Pad, Vox Im Down (-34.8 with the long hold) |
| Under with both holds | 5 | Glow Chords Whl (-53.3), ZigZag Arp J3, Danceflr Peak MW, Vox DC5, Vox Inna-Gadda (-36.7 to -38.9) |

A low dBFS is not a fault by itself: the two Vox programs are just as quiet in the LLE (held level -51.7 and -51.3 dBFS, native -45.4 and -45.2).

### Filter ablation

Programs under the census median that are synth programs, effects off, census note timing. dB relative to the median gap of the census (native minus LLE, +10.7 dB, [data/census-2026-12-24.csv](data/census-2026-12-24.csv)); 0 = as loud as the typical program.

| Program | Stored | `--synth-fw-cutoff` | `--synth-filter-drive` | Both | Filter off on both sides |
|---|---:|---:|---:|---:|---:|
| Dramatic Opening | -46.8 | -43.6 | -44.1 | -40.9 | -4.1 |
| Glow Chords Whl | -34.7 | -13.2 | -30.1 | -8.7 | -0.1 |
| Danceflr Peak MW | -20.4 | -20.4 | -20.4 | -20.4 | -3.3 |
| ZigZag Arp J3 | -18.6 | -16.6 | -14.0 | -12.2 | -8.8 |
| ScissorSplit Whl | -17.2 | +0.1 | -17.2 | +0.1 | -1.8 |
| Time Warp Saw | -14.4 | -11.2 | -14.4 | -11.2 | -0.6 |
| J3 80 Underscore | -11.0 | -9.0 | -11.0 | -9.0 | -6.1 |
| Arctic Choir Whl (control, not under) | +4.1 | +7.6 | +4.1 | +7.6 | +9.8 |

- ScissorSplit Whl is explained by `--synth-fw-cutoff` alone, and Glow Chords Whl mostly by it (26 of 35 dB with `--synth-filter-drive`). That default has a failed clip guard (D1296), so it is the owner's decision.
- Danceflr Peak MW and Dramatic Opening are not explained by any option. Danceflr's LLE level is the same with the filter on and off, so the firmware's filter is effectively open in this window and the native one is not. No `--synth-*` filter or envelope option run on it moved the level (only `--synth-filter-gain` did, by 4.6 dB). The word or law responsible was not traced.
- Not the filter alone: ZigZag Arp J3 and J3 80 Underscore stay 9 and 6 dB under with it off.

## Implications

- The stage Unison words need no more capture. What is left for `--synth-stage-unison` is start phases, the D1467 question on `--synth-unison-sync`, and a hardware recording.
- The provenance comments in `synth/p_unison.rs` can move `a = b = Unison` to VERIFIED for all types (engine file, not edited here).
- A native model of SY hold or release messages is not needed: there are none.
- The chain-tap census causes 6 and 7 are answered: hold length for the arp, the filter path for the faults.

## Follow-ups

1. Trace the native filter envelope and cutoff against the LLE on Danceflr Peak MW and Dramatic Opening (bean `ns4-q7fe`).
2. Run the filter ablation over all synth programs with `level_rel` under -10 dB, not only these eight (bean `ns4-q7fe`).
3. Hardware: Unison 0..3 on a saw and on a SHAPE wave.
4. SY series under mono / legato, controllers during a hold and voice stealing.

## Reproduce

`DIR` is the LLE image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6, `BK` the factory backup, `P` its extracted `Program/`.

```bash
C=target/fw_unpacked
cargo build --release -p nord-core --bin ns4
cargo build --release -p nord-tools --bin lle_engine_run --bin lle_census_native
uv run --with unicorn --with capstone python tools/synth_unison_words.py capture $C/bank0_CODE.bin $C/bank0_SRAM.bin \
    --cache target/settled.snap --out docs/research/data/synth-unison-words.csv          # about 6 min
uv run python tools/sy_key_series.py --lle-dir DIR --work target/sy_key --backup BK \
    --program "Bank A/Acoustic Guitar" --program "Bank A/String Quintet" \
    --program "Bank A/Mm-Oh Choir Whl" --out docs/research/data/sy-key-series.csv
uv run python tools/quiet_programs.py --ns4 target/release/ns4 --backup BK --programs P \
    --out docs/research/data/quiet-programs.csv                                          # about 12 min
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK --only-file names.txt
uv run python tools/quiet_filter_ablation.py --work W --lle-dir DIR \
    --out docs/research/data/quiet-filter-ablation.csv
```
