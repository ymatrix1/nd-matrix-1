# Piano release and slew opt-ins against the LLE, and the key-up rate word

- **Checked:** 2026-12-31 (`main` `fcafb8eb`)
- **Sources (local, never committed):** OS v1.66 (ARM and DSP images), factory bank v1.66, `tools/arm_piano_keyup.py`, `tools/lle_piano_release.py` (LLE: `lle_engine_run`, firmware routing, `--live-return`), `optin_sweep`.
- **Question:** can `--piano-slew-fw`, `--firmware-piano-release-time` or `--firmware-piano-shaped-release` become the default under [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) (rows 1 and 2 of the [gap census](feature-gap-census.md))?

## 1. Answer

No. All three stay opt-in. No default sound changes.

| Switch | Algorithm and mapping | Why it stays opt-in |
|---|---|---|
| `--piano-slew-fw` | Held note VERIFIED (ramp, rate word D1383). **Release not VERIFIED**: it writes one `F16` (44 ms) for every sound and ignores the sound's release code | The owner preferred the default by ear on 2026-11-15 (D136 case 4, D2026); release mapping; 41 programs further |
| `--firmware-piano-release-time` | **Not all VERIFIED**: the code law is VERIFIED on ARM words within 2.2 %; the classes that read the record code are EMPIRICAL; the timed-ramp update rate is ASSUMED | Condition 1; condition 5: 34 programs further |
| `--firmware-piano-shaped-release` | VERIFIED ([piano-shaped-release](piano-shaped-release.md)) | Condition 5: `Shiny Synth Keys`, `Dark Matter Mk I`, `Simple Tune` further by over 1 dB, `NS4 Palette` by 0.8 dB |

**Later, D2162:** the owner approved the shaped release as the default on 2027-01-01; the table above is the state under D2026 alone. Side names in this note and its data file are relative to the default before D2162 (`legacy_shaped` in the tool now; its `release_time` now includes the shaped release).

## 2. Against the LLE

155 factory programs with a sounding piano, organ and synth layers cut on both sides (`--ablate pianosolo`), every effect off, note 60, velocity 100, note off at tick 9,500 of 33,500. 154 are scored (one is silent). Gap: mean absolute difference of the 10 ms release curves, dB, floored at -60 dB. Closer and further: more than 1 dB from the default. EMPIRICAL: one note, against the LLE, not the instrument. Programs with two pianos keep both natively, the LLE binds one.

| Span after note off | Variant | Median | Mean | Closer | Further |
|---|---|---|---|---:|---:|
| 0 to 180 ms | `--piano-slew-fw` | 4.22 to 4.52 | 8.82 to 7.70 | 85 | 25 |
| 0 to 180 ms | Release time | 4.22 to 3.67 | 8.82 to 8.20 | 40 | 17 |
| 0 to 180 ms | Shaped release | 4.22 to 3.51 | 8.82 to 4.35 | 48 | 1 |
| 0 to 180 ms | Release time and shaped | 4.22 to 2.85 | 8.82 to 3.68 | 83 | 18 |
| 100 to 300 ms | `--piano-slew-fw` | 7.96 to 5.88 | 13.97 to 8.24 | 104 | 28 |
| 100 to 300 ms | Release time | 7.96 to 5.35 | 13.97 to 12.30 | 61 | 20 |
| 100 to 300 ms | Shaped release | 7.96 to 4.32 | 13.97 to 6.00 | 49 | 2 |
| 100 to 300 ms | Release time and shaped | 7.96 to 2.66 | 13.97 to 4.19 | 105 | 22 |
| 300 to 600 ms | `--piano-slew-fw` | 6.97 to 1.96 | 7.16 to 3.50 | 85 | 19 |
| 300 to 600 ms | Release time | 6.97 to 4.44 | 7.16 to 6.22 | 44 | 19 |
| 300 to 600 ms | Shaped release | 6.97 to 2.84 | 7.16 to 4.44 | 44 | 0 |
| 300 to 600 ms | Release time and shaped | 6.97 to 1.89 | 7.16 to 3.50 | 85 | 19 |

`--piano-slew-fw` also loses the default Clavinet release: 6 Clavinet programs go from a gap of 0.0 to 0.6 dB to 38 dB (`Stereo Wah Clav`, `Snappy D6`, `Clav LFO Wah Whl` and three more), because the slew voice writes its 44 ms release over the sound's own.

Programs more than 1 dB further in at least one span: slew 41, release time 34, shaped 3, release time and shaped 37.

| Variant | Largest (worst span, dB) |
|---|---|
| Release time | `24 Frames J3` 3.7 to 13.2, `Chamber Upright` 3.9 to 10.9, `Felt Soft Str` 4.1 to 8.9, `Unstable CP` 5.2 to 9.7, `Velvet Strings` 15.9 to 20.3, `Piano Room` 5.6 to 9.8, `Live CP Grand` 3.5 to 7.6 |
| Shaped release | `Shiny Synth Keys` 11.2 to 15.3, `Simple Tune` 3.5 to 4.7, `Dark Matter Mk I` 13.3 to 14.3 |

Per program gaps (derived numbers only): [data/piano-release-slew-lle.json](data/piano-release-slew-lle.json). Every count, median and program list of this note comes from it: `python tools/lle_piano_release_gaps.py docs/research/data/piano-release-slew-lle.json` (the per span figures, the paired comparisons of s3 and the programs further in at least one span).

## 3. The key-up rate word

The default plays every key-up sample with `F17 = 0x3F7FF38E`, the word of one Velvet Grand capture (D226). The ARM writes the word of the **key-up stroke's own table**, indexed by the sounding key, as at note-on.

| Item | Result | Tag |
|---|---|---|
| Words | `d = (1 - F17) * 2^24` equals twice `2^23 - word` of the key-up stroke's table: 9 sounds at notes 36, 60, 67, 84, two of them also at velocities 20 and 127 | VERIFIED (ARM runs; `piano::key_up_rate::tests::factory_key_up_rates_equal_the_arm_words`) |
| Range at note 60 | `d` 1594 (EP1, EP8 1600) to 6460 (EP5); legacy 3186 (Velvet Grand, Wurlitzer 1) | VERIFIED (same runs) |
| LLE | Writes the same word at note off (`EP1`, `Ital Harpsich 1B`, `Felt Upright`, `Royal Grand 3D`, read from `--dump-msgs`, `smp.msgs`, DM `0x9252C`) | VERIFIED (run) |

Port: `--firmware-piano-keyup-rate` (`piano/key_up_rate.rs`), opt-in. It also feeds the key-up of a `--piano-slew-fw` voice.

| Span | Comparison | Median | Mean | Closer | Further |
|---|---|---|---|---:|---:|
| 0 to 180 ms | Default, rate word added | 4.22 to 4.68 | 8.82 to 8.83 | 0 | 0 |
| 0 to 180 ms | With release time | 3.67 to 3.58 | 8.20 to 8.09 | 5 | 3 |
| 0 to 180 ms | With shaped release | 3.51 to 3.45 | 4.35 to 4.32 | 2 | 1 |
| 100 to 300 ms | Default, rate word added | 7.96 to 7.92 | 13.97 to 13.99 | 0 | 2 |
| 100 to 300 ms | With release time | 5.35 to 4.65 | 12.30 to 11.84 | 25 | 4 |
| 100 to 300 ms | With shaped release | 4.32 to 4.23 | 6.00 to 5.97 | 3 | 3 |
| 300 to 600 ms | Default, rate word added | 6.97 to 6.51 | 7.16 to 7.13 | 13 | 9 |
| 300 to 600 ms | With release time | 4.44 to 3.68 | 6.22 to 5.66 | 31 | 6 |
| 300 to 600 ms | With shaped release | 2.84 to 2.63 | 4.44 to 4.41 | 13 | 9 |

It is **not** the default: these programs move more than 1 dB further in some span, and there is no fix (D2026 condition 5).

| Program | Worst span | Gap |
|---|---|---|
| `Continuo` | 300 to 600 ms | 13.7 to 17.5 |
| `Felt Soft Str` | 300 to 600 ms | 4.1 to 5.8 |
| `Stage Pianos 1` | 300 to 600 ms | 5.0 to 6.7 |
| `Waits Upright` | 300 to 600 ms | 3.5 to 5.1 |
| `Forlorn Whl` | 300 to 600 ms | 22.4 to 23.9 |
| `Ice Grand` | 300 to 600 ms | 1.2 to 2.6 |
| `Royal Grand 3D` | 300 to 600 ms | 1.2 to 2.6 |
| `CP Chorus Grand` | 300 to 600 ms | 3.2 to 4.5 |
| `Concert Grand` | 300 to 600 ms | 1.4 to 2.6 |
| `DistantGrand` | 100 to 300 ms | 3.8 to 4.8 |

The cause is not found. The word equals the LLE's, so the difference is elsewhere in the release. Candidates, none tested: the engine's 80 ms fall of the main voice, the key-up level from the engine meter (EMPIRICAL), the key-up start position.

## 4. The shaped release and the key-up

The 2026-12-30 attempt ([piano-shaped-release-flip](piano-shaped-release-flip.md)) pointed at the key-up sample. The rate word explains little of it: on `Shiny Synth Keys` (EP1, rate twice as slow as the default's) the 0 to 180 ms gap with the shaped release goes from 15.3 to 14.6 dB, still above the 11.2 dB of the default. `Dark Matter Mk I` and `Simple Tune` do not move.

## 5. Guards

| Guard | Result |
|---|---|
| Default renders | Unchanged (sweep below). The release curves of the default, release time, shaped and slew runs of the final code equal those of the run before the change, 155 of 155 |
| `render_hash` | Unchanged, `4fc15593...` with the OS file, equal to `golden_render` |
| 384 programs (`optin_sweep`, each switch against the default) | Default: 384 of 384 hashes equal to the code before the change. Each switch against the default, programs changed and RMS: slew 150, -0.059 to +0.030 dB; release time 98, -0.053 to +0.002; shaped 55, -0.080 to 0.000; release time and shaped 143, -0.082 to +0.002; key-up rate 140, -0.011 to +0.002. No new NaN, Inf, clipping or silence |
| 17 clip guard | Not run (the clips are on the owner's computer) |
| Held level with the slew | No change ([piano-held-level-lle](piano-held-level-lle.md)) |

## Reproduce

```bash
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run --bin lle_census_native --bin optin_sweep
# piano.txt: every `Program/<bank>/<name>.ns4p` whose engines include `piano` in the census index
uv run python tools/lle_piano_release.py --bin target/release --lle-dir DIR --backup BK.ns4b \
    --entries piano.txt --work W --json release.json --jobs 3 --mixed --ablate pianosolo
python tools/lle_piano_release_gaps.py release.json --write docs/research/data/piano-release-slew-lle.json
uv run --with unicorn --with capstone python tools/arm_piano_keyup.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno" --scenario plain
```

Each variant directory of `W` holds a copy of the sounds: allow about 30 GB.

## Implications

- Row 1 (`piano.level_slew`) has nothing to flip while the owner's preference stands, and its release needs the per-sound codes first.
- Row 2 (`piano.release`) is closer to the LLE with both ports (median gap 4.2 to 2.9 dB at 0 to 180 ms, 8.0 to 2.7 at 100 to 300 ms), but not for every program.

## Follow-ups

1. Trace the key-up voice of `Shiny Synth Keys`, `Ital Harpsich 1B` and `Felt Upright` in the LLE against the engine's (level, start position).
2. Give the slew voice the sound's release write.
3. Verify the record-code classes of the release time on the ARM for every factory sound.
