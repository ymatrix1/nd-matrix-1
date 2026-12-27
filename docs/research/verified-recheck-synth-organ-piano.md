# Re-check of the VERIFIED tags in synth, organ and piano

Checked date: 2026-12-26 to 2026-12-27.

Sources: OS update files v1.66 and v1.68 (ARM code, SRAM and DSP images, unpacked locally, never executed natively), the factory bank `.ns4b`, ARM emulation and LLE runs, the `sharc-ref` / `sharc-chain` oracles.

Question: does every `VERIFIED` tag under `crates/nord-core/src/{synth,organ,piano}/` hold? A tag had to pass three tests: the cited check runs against the OS files, a mutated value makes it fail, and it compares with firmware or LLE output rather than our own formula or a copy of our constant.

## Verdicts

| Verdict | Meaning |
|---|---|
| HELD | Passed all three as it was |
| CHECK FIXED | The value holds; the check was added or repaired |
| RETAGGED | Now `EMPIRICAL` or `ASSUMED`, or no longer a claim |
| VALUE WRONG | Firmware shows a different value or a wrong comment |
| REPORT ONLY | In a file another open PR was changing; not edited |

Line numbers are those of the commit each table was made at (near `0fefef30` or the `main` of that day). Scratch paths and hand-run scripts mentioned in a row are not committed.

## Where the changes are

| Area | Branch | State |
|---|---|---|
| Organ | `research/verified-recheck-organ` | merged, #1781 |
| Piano | `research/verified-recheck-piano` | merged, #1782 |
| Synth | `research/verified-recheck-synth` | merged, #1786 |
| B3 value fix | `fix/b3-fw-fold-and-perc` | pushed, no PR: it edits files that #1558, #1595 and #1726 change |

Held back from the PRs because a PR up to #1726 changes the file: `docs/specs/organ-engine.md`, `docs/specs/piano-engine.md`, `docs/specs/synth-engine.md`, `crates/nord-core/src/synth/voice_pool.rs`. A row marked CHECK FIXED in one of these files is not in a PR; it is on the `-held` branch of its area. PRs opened after the work was done (for example #1745) also touch some edited files.

## Findings

### Wrong values

| Finding | Default output | State |
|---|---|---|
| B3 percussion is silent on some low and high keys where the ARM writes a weight | changes | fixed on `fix/b3-fw-fold-and-perc` with `--legacy-b3-top-fold` |
| B3 drawbar partials fold at wheel 88, the ARM at 90 (28 key and footage pairs an octave low) | changes | same branch |
| Farfisa stage wrote two key words past the last key the ARM writes (`--farfisa-processor` only) | unchanged | fixed in #1781 |
| Two piano comments named a wrong word (`level_q23` entry 0, felt upright level) | unchanged | fixed in #1782 |

### Not changed

| Finding | Where |
|---|---|
| `WHEEL_GAIN` (`EMPIRICAL` there) differs from the ARM on wheels 86, 87, 89: 0.5926/0.6566, 0.6336/0.6988, 0.6747/0.5463 (ours/ARM). With the fold fix wheel 89 becomes audible | `organ/b3_keys.rs` |
| `SmpKernel::mac_q31` rounds ties up, the oracle to even (1 of 2400 values on a Velvet Grand stroke). The oracle is our implementation, so it is not firmware proof | `piano/q31_kernel.rs` |
| Farfisa key weights drop as more keys are held in the LLE (1/48, 1/56, 1/64, 1/72); the stage keeps 1/48 | organ |
| Changing the value fails no test: RNG multiplier and KB Sync branch; `SMOOTH_COEF`, `CLOCK_MULTIPLIERS`, `LOAD_PHASE_CYCLES`; `ACCENT_KEY_G` (the tail coefficients are caught only by the DC gain test) | `synth/arp_step_law.rs`, `fw_lfo.rs`, `perf.rs`, `mod.rs` |
| "Noise seeds start at 3 and 4" is true of one of three cores probed | `synth/voice_alloc.rs` |
| The Touch recall claim covers 12 rerun programs, not all 384 | `piano.rs` |
| `b3_keys.rs` and `b3_source_tests.rs` still say "VERIFIED negative" for velocity; the same claim elsewhere is now `EMPIRICAL` | organ |
| `tools/arm_b3_wheel_law.py keydown` crashes; `tools/organ_b3_gen.py` scan fails with a bad address | tools |

### Failures seen that are not from this work

- `synth::fw_voice_drive::tests::every_other_type_takes_its_own_words_at_drive_one_to_three` fails in release builds on `main` by one ulp and passes in debug.
- With firmware present, `cargo test --release --workspace` also fails 2 `nord-lle` golden tests, 1 `sy_flash_ffs` test and 1 `lle_bridge` test, and `uv run pytest` fails 10 tests. CI has no images.

## Not checked

- Claims whose run was not repeated were narrowed or retagged; each table section below lists them.
- Many HELD rows rest on a fresh tool run plus a unit test that holds the number as a literal. That test does not read the image.
- LLE and ARM tools ran on one or a few programs per claim.
- ARM runs are mostly OS v1.66.
- Tags added to `main` after the rows were written were not audited, except those listed as new in the tables.

## Table: Synth, part A

| File:line | Item | Check | Mutation result | Verdict |
|---|---|---|---|---|
| arp.rs:260 | step length comment in a test (reference to arp_rate.rs) | arpeggiator_steps_every_thirty_over_bpm_seconds | 15.0 to 16.0: fails | HELD (reference row) |
| arp_gate.rs:14 | E gate = 2/3 | new test reads boot grid CODE@0x2BC1A0; the replay sentence is now tagged EMPIRICAL | 0.7: new image test fails (before only own-constant tests) | CHECK FIXED |
| arp_pool.rs:109 | range law k = min(raw/8,12) | arm_arp_range.py re-run: all 128 raws, CSV identical; the 10 chord cases of the test re-run, played sets equal (doc text said 18, now says 10) | k%4 to k%3: CSV test fails | HELD |
| arp_pool.rs:122 | whole octaves are raw 0,32,64,96 | follows from range_steps (row above) | 8k to 7k: fails | HELD |
| arp_rate.rs:20 | 2 records per step | new test: boot grid step holds 2 free-grid points (CODE); ns4_arp_player.py gates re-run | 2 to 3: new test fails | CHECK FIXED |
| arp_rate.rs:28 | ARP_RATE_TABLE | new test reads CODE@0x2BC3F0; ns4_arp_gate.py clock: 128 values, 0 differences | odd value: parity test only; even change 100 to 104: only the new image test catches it | CHECK FIXED |
| arp_rate.rs:77 | step = 30/D (reference) | rows above | 15 to 16: fails | HELD |
| arp_step_law.rs:4 | selector 0xC01DC280 | arm_arp_select.py check: 50,720 cases, 0 mismatches (compares ARM with the PYTHON rules, not the Rust) | no direct Rust link; see :17 | REPORT ONLY |
| arp_step_law.rs:14 | fold 108 + (n-120)%12 | capstone listing at 0xC01E82A8..CC shows sub #0x78, /12: matches | 120 to 119: only own test high_notes_fold_back fails | REPORT ONLY |
| arp_step_law.rs:17 | RNG multiplier, increment, feedback | Rust values equal those of arm_arp_select.py, which matched the ARM | multiplier +2: NO test fails | REPORT ONLY |
| arp_step_law.rs:137 | Mono takes first slot note | ARM capture NOT re-run | slots=keys: a_mono_poly_arp_plays_the_first_slot fails (literal) | REPORT ONLY |
| arp_step_law.rs:187 | KB Sync on restarts, off continues | arm_arp_select.py fields --again re-run: steps 2,3,4 (on) and 12,13,14 (off) | ignore kb_sync: NO test fails | REPORT ONLY |
| arp_step_law.rs:189 | pattern keeps running, only note positions count | fields --again with gate 0xF0C observed, step counts not compared | drop pattern_rest: rests_and_ties test fails | REPORT ONLY |
| fm_unison.rs:3 | ARM unison ratios, pan, level | synth-p-words.csv regenerated by synth_p_writer.py: identical; new test | voice_gain 0.707 to 0.7: new test (before only own-constant) | CHECK FIXED |
| fw_adr_chain.rs:17 | step reproduces oracle words | synth_adr_oracle.run_slot0 re-run, scenarios A, B, D equal the golden words | FW_ADR_LIMIT 0.99: golden_attack_decay_sustain fails | HELD |
| fw_adr_chain.rs:19 | one step per pass, pass = 2 frames | tests_pass_period (oracle settled coefficients against firmware display strings; strings re-checked by ns4_fw_tables.py) | STRIP_PASS_FRAMES 2.1: fails | HELD |
| fw_adr_law.rs:16 | module: both facts verified | rows below | see below | HELD (reference) |
| fw_adr_law.rs:32 | ATTACK_B | synth_env_law.py grid re-run: 128/128 equal the CSV | one entry changed: fails | HELD |
| fw_adr_law.rs:63 | FW_DECAY_SUSTAIN 0.5 | grid with --hold 9000: 48/48 sustain rows equal the CSV | 0.6: sustain_rows_settle_at_half fails | HELD |
| fw_adr_law.rs:73 | amp attack = floor(wG/128) | grid re-run: 333/333 attack rows, 80/80 key rows equal; synth_env_law.py fit gives 78, 192, 178, 78, 256 of 256 as claimed | add rounding: fails | HELD |
| fw_cutoff_env.rs:18 | module: law against oracle | all 33 rows of synth-cutoff-env-oracle.csv re-read by my own sharc-sys drive, within 0.08 % (no committed generator) | knob0 and semitone mutations fail | HELD |
| fw_cutoff_env.rs:20 | stage rate 2F | as above | 2.0 to 2.01: fails | HELD |
| fw_cutoff_env.rs:23 | level link level = chain x G/128 | level link re-run: 20/20 rows identical (Smooth Lead and Crunch Synth) | G/128 to G/127: level_link_rows_equal_the_oracle_peak fails | HELD |
| fw_cutoff_env.rs:25 | key tracking adds 1:1 (D207) | synth-cutoff-terms-oracle.csv regenerated identical (r_law_key rows); no source constant | stage law mutation fails the test that holds these rows | HELD |
| fw_cutoff_env.rs:38 | FW_STAGE_RATE_HZ | cutoff-env oracle rows re-read | 2.01: fails | HELD |
| fw_cutoff_env.rs:43 | R clip 1.99 | oracle tap re-read 1.99 | 1.9: fails | HELD |
| fw_cutoff_env.rs:48 | 1 semitone per knob | oracle rows re-read | 1.02: fails | HELD |
| fw_cutoff_env.rs:50 | 13.75 Hz | oracle base rows re-read | 13.9: fails | HELD |
| fw_cutoff_env.rs:55 | 127 semitones full | terms CSV regenerated identical | 126: fails | HELD |
| fw_cutoff_env.rs:61 | LFO 512 | terms CSV regenerated identical | 500: fails | HELD |
| fw_cutoff_env.rs:66 | LFO depth 0.5 | synth_lfo_words.py: CSV identical | 0.49: fails | HELD |
| fw_cutoff_env.rs:128 | r_law: exponential, ladder ramp | terms CSV regenerated identical | Hz x1.02: fails | HELD |
| fw_env_rates.rs:61 | rate index = byte 3, clipped | new test: word index<<24 selects the settled oracle coefficient (CSV regenerated identical, 129 rows) | >>23 and no clip: fail | CHECK FIXED |
| fw_env_rates.rs:120 | DEFAULT_TABLES comment (reference D212/D237) | settled CSV regenerated; pass period row | SETTLED as default: fails | HELD |
| fw_env_rates.rs:127 | pass = 2 frames / 10.9 to 1.0e6 passes | pass: tests_pass_period. Numbers are from the stale legacy sweep | 2.1 frames: fails | RETAGGED EMPIRICAL (the numbers only) |
| fw_env_settled.rs:9 | settled tables | synth_env_rates.py sweep: CSV identical; table test | one entry: fails | HELD |
| fw_filter.rs:62 | stage table, kFltType 0..5 | ARM captures: all six types and off (type-link 18/18 layers, ScissorSplit for types 3 and 5); Rust stages vs oracle CSV identical | BandPass to Lp4: fails | HELD |
| fw_filter.rs:88 | clip limit 1.0 | new test reads DM(0xC28DE) (I5-28 with I5=0xC28FA) | 0.99: only the new test fails (before: nothing) | CHECK FIXED |
| fw_filter.rs:115 | position word decoding | golden regenerated identical; stage diff vs oracle | divisor changed: golden test fails | HELD |
| fw_filter.rs:141 | default resonance map 127r | synth_filter_links.py res: firmware position is 128k/127, this function gives 127r | (r*126 fails only a loose within-one-index test) | RETAGGED EMPIRICAL (claim was not what the code does) |
| fw_filter.rs:164 | R = tan(pi fc/fs) | new test against oracle base rows | fc x1.01: new test fails (before only guard tests) | CHECK FIXED |
| fw_filter.rs:200 | prologue = python model | golden regenerated identical; Rust stages vs oracle within 1.4e-4 of peak | damping term 1.001: fails | HELD |
| fw_filter.rs:220 | stage 3 takes R as frame word -30 | new test; synth_filter_t3.py 1840/1840 vs oracle | r*1.01: new test fails (before: nothing) | CHECK FIXED |
| fw_filter.rs:256 | reference to from_strip_r | see fw_ladder.rs:136 | see there | HELD (reference) |
| fw_filter_law.rs:7 | resonance word to position | res-settled.csv and res-step.csv regenerated identical | span 127: fails | HELD |
| fw_filter_law.rs:15 | one nominal cutoff for every type (derived) | derived claim; no test compares it | - | RETAGGED EMPIRICAL |
| fw_filter_law.rs:20 | type id identity table, 18 of 18 | ARM captures: 18/18 layers stage words equal | type map mutation fails | HELD |
| fw_filter_law.rs:29 | 16 calls per pass | synth_filter_links.py calls: 16 for all six stages; no Rust constant beyond stage rate | stage rate mutation fails | HELD |
| fw_filter_law.rs:31 | span 128 | res-settled.csv identical | 127: fails | HELD |
| fw_filter_law.rs:34 | centre 64 | res-settled.csv identical | 63: fails | HELD |
| fw_filter_law.rs:45 | only stage rate is verified (reference) | rows cutoff_env:20 and pass period | - | HELD (reference) |
| fw_filter_law.rs:48 | UNIT_2F_BASE 1.0 | oracle base rows re-read | 1.001: fails | HELD |
| fw_filter_law.rs:103 | test doc: unit 1.0 | same | 1.001: fails | HELD |
| fw_filter_law.rs:137 | test doc: damping 128 knobs | res-settled.csv identical | span mutation fails it | HELD |
| fw_filter_table_d.rs:5 | table D | 129/129 equal DM(0xB0F94); synth_filter_lp12.py 1280/1280 vs oracle | one entry: CSV test fails | HELD |
| fw_filter_tables.rs:8 | tables A, B, C | 129/129 each equal image words; generator output identical | one entry: fails | HELD |
| fw_fm/depth.rs:4 | negative env amount, velocity factor | new test with oracle readings (negative amount, key byte 127 and 63); LLE readings now described as recorded | drop velocity: new test fails | CHECK FIXED |
| fw_fm/generator.rs:4 | generator bit exact on 30 variants | all 30 variants re-captured: python 0 ulp over 10,830 words, Rust 0 ulp (temporary test); committed golden holds 15 | type word changed: golden and 30-variant test fail (6 ulp) | HELD |
| fw_fm/generator.rs:35 | TYPE_WORDS | ARM capture fingerprint 0x377a6a14 reproduced | one word +1: fingerprint tests fail | HELD |
| fw_fm/generator.rs:74 | wave edit strip words | synth_fm_tables.py select: CSV identical | (1,0) word 0x8001: fails | HELD |
| fw_fm/mod.rs:51 | CURVE_BASE | golden from listing interpreter regenerated equal; synth_fm_oracle.py 620/620, 520/520 | +1: golden fails | HELD |
| fw_fm/mod.rs:54 | INC_CEIL | new test reads immediate 0x24864A | changed: new test fails (before: nothing) | CHECK FIXED |
| fw_fm/phases.rs:19 | COMMON offset | synth_fm_phases.py: fingerprint 0x25fd966d reproduced | +1: fails | HELD |
| fw_fm/phases.rs:23 | EIGHTHS | same | changed: fails | HELD |
| fw_fm/phases.rs:42 | rand() draws | same | multiplier changed: fails | HELD |
| fw_fm/phases.rs:122 | offsets and flags | same | via rows above | HELD |
| fw_fm/phases.rs:125 | Unison on: all zero | ARM capture of Dyn FM Keys: flags and offsets zero on PNO 2, ORG 1, ORG 2 | ignore unison (voice_alloc.rs, restored): layer test fails | HELD |
| fw_fm/phases.rs:149 | note-on order, zeroed second set | only a listing read; test compares our own code | removing the zeroing fails only that own test | RETAGGED ASSUMED |
| fw_fm/stream.rs:9 | native rate reproduces the stage | a property of our code, not a firmware claim | - | RETAGGED (word VERIFIED removed) |
| fw_fm/stream.rs:33 | reference: pass = 2 frames | pass period row | 2.1: fails | HELD (reference) |
| fw_fm/table.rs:19 | DEFAULT_WORDS | fingerprint equals my ARM capture | 0x80001: fails | HELD |
| fw_fm/unison.rs:3 | module: unison rewrites ratios, pan, level | new tests: pan, level and ratios against the p-words capture (regenerated identical) | ratio, pan, level changed: fail | CHECK FIXED |
| fw_fm/unison.rs:12 | COS | new test against ARM capture | 0.92: new test fails (before: nothing) | CHECK FIXED |
| fw_fm/unison.rs:15 | PAIR | same | reordered: new test fails | CHECK FIXED |
| fw_fm/unison.rs:18 | ONE_VOICE_LEVEL | same | 0.26: new test fails | CHECK FIXED |
| fw_fm/voice.rs:12 | table row: P words (reference to p_words.rs) | new test stage_inputs_equal_the_words_of_the_arm_capture | weights mapping shifted: fails | CHECK FIXED |
| fw_fm/voice.rs:13 | table row: arm[12] | same test (arm words) | mapping shifted fails; arm0 scale test | CHECK FIXED |
| fw_fm/voice.rs:14 | table row: p0, 0.006028 at note term 0 | new test: pitch table of the image DM(0xB069B), 49 notes | 440 to 440.1: new test fails | CHECK FIXED |
| fw_fm/voice.rs:15 | table row: pos clip and 2^24 | clip: DM(0xC1478); 2^24 marked EMPIRICAL in the row | clip mutation fails new test | CHECK FIXED |
| fw_fm/voice.rs:17 | band table, 30 of 30 | see generator.rs:4 (30/30) | type word changed: fails | HELD |
| fw_fm/voice.rs:23 | F_SY | new test reads ARM literal CODE@0x1BF74C | 43400: new test fails (before: nothing) | CHECK FIXED |
| fw_fm/voice.rs:33 | W_PER_SEMITONE | no literal at the cited listing 0x24C4FC; no repo check against firmware | only own-constant test | RETAGGED EMPIRICAL |
| fw_fm/voice.rs:35 | W_CLIP | new test reads DM(0xC1478) | changed: new test fails | CHECK FIXED |
| fw_fm/voice.rs:160 | strip apply writes Sc to arm[0] | new test (FM-H 8, five types); 430 wave runs: arm[0] within 1 ulp; other changed words are table and phase words only (recorded sentence tagged EMPIRICAL) | x1.001: fails | CHECK FIXED |
| fw_glide.rs:11 | T(0), ratio | new image test (PNO core2 DM 0xB1259/5A); lle_glide_law.py table 4.0e-7 | changed: fails | CHECK FIXED |
| fw_glide.rs:16 | 0.47 + 0.03 D | 0.03 = DM(0xE0034) new test; lle_glide_law.py run: CSV identical (covers 0.47); pc 0x1209e0 not read | 0.47 to 0.5 and 0.03 to 0.0301: fail | CHECK FIXED |
| fw_glide.rs:20 | pass = 2 frames | constant now derived from STRIP_PASS_FRAMES | before: cancelled out in the test, no failure; now 2.1 fails tests_pass_period | CHECK FIXED |
| fw_knob_laws.rs:10 | rate byte = knob-64 | arm_edit_knobs.py: all 10 rate ids 128/128; digest of 8 ids equals the test constant | offset 63: fails | HELD |
| fw_knob_laws.rs:11 | cutoff word | kFltFreq re-run: digest equals the test constant | offset, CUTOFF_TOP changed: fail | HELD |
| fw_knob_laws.rs:12 | res / osc ctrl word | kFltRes, kOscCtrl re-run: digest equals the test constant (ARM rounds k*(1/127)) | /128: fails | HELD |
| fw_knob_laws.rs:21 | tests against capture CSV (reference) | all three capture digests equal the test constants | /128, 51: fail | HELD |
| fw_knob_laws.rs:46 | DECAY_DISPLAY_TAU | display strings re-checked by ns4_fw_tables.py; settled/legacy tables from oracle | 0.23: fails | HELD |
| fw_knob_words.rs:12 | 96 programs: stored knob = sender cell | 96-program recall re-run: CSV identical (225 layers, 0 mismatches), but no test compares our decoder with it | - | RETAGGED EMPIRICAL |
| fw_knob_words.rs:21 | WORD_UNIT | synth_knob_words.py oracle: CSV identical | x1.001: fails | HELD |
| fw_knob_words.rs:24 | knob 52 = word 0 | same | 52.1: fails | HELD |
| fw_knob_words.rs:100 | LLE corner | lle_engine_run, 5 knobs on two programs: org2 and pno2 equal the CSV within 0.1 cent | x1.001: fails | HELD |
| fw_ladder.rs:21 | H1 | DM(0xC28F4) new assert; ladder oracle 1840/1840 | 0.9994: ladder golden fails | HELD |
| fw_ladder.rs:25 | KF_SCALE | DM(0xC28DA) | 0.26: fails | HELD |
| fw_ladder.rs:55 | coefficients = python model | synth_filter_ladder_oracle.py 1840/1840; golden regenerated identical | via H1/KF mutations | HELD |
| fw_ladder.rs:136 | strip value taken as position | ladder-strip cases regenerated identical (14/14) | r*1.001: strip_cases_match_the_stage fails | HELD |
| fw_ladder_law.rs:13 | 13.75*2^(k/12) within 0.6 % (reference) | cutoff_env rows | 13.9: fails | HELD (reference) |
| fw_ladder_law.rs:25 | knob_of_hz | new test against oracle base rows | x1.01: fails | CHECK FIXED |
| fw_ladder_law.rs:36 | ladder position | new test against r_law ladder rows | +0.3: fails | CHECK FIXED |
| fw_ladder_law.rs:54 | pole from row 2 | our own analysis, not a firmware readout | x0.999 fails only our panel-law band test | RETAGGED ASSUMED |
| fw_ladder_makeup.rs:5 | gain table DM(0xB0E11) | image table test; new test with DM(0xC2954) of 10 LLE settings (ORG core 2) | BASE+1 and interpolation x0.5: fail | CHECK FIXED |
| fw_ladder_tables.rs:7 | rows 0,1,2,4 and shaper | new image test | one entry: new test fails (before: nothing) | CHECK FIXED |
| fw_lfo.rs:10 | S&H mult/inc | synth_lfo_law.py dsp: 0 mismatches | mult+2: own-state literal test fails | REPORT ONLY |
| fw_lfo.rs:13 | S&H seeds | dsp tool; DM(0xB0110..14) hold 0x1267,0x1269,0x126B | seed changed: fails | REPORT ONLY |
| fw_lfo.rs:16 | smoothing coefficient | value present in image (DM 0xC13AA etc.) | changed: NO test fails | REPORT ONLY |
| fw_lfo.rs:22 | clock multipliers | synth_lfo_law.py clock: 128 values, 0 mismatches (python, not Rust) | 8 to 9: NO test fails | REPORT ONLY |
| fw_lfo.rs:28 | load phase 0x40000000 | arm_lfo_reset.py re-run: confirmed | 0.26: NO test fails | REPORT ONLY |
| fw_lfo.rs:54 | wave routines | dsp tool waves 0 mismatches | triangle phase changed: own literal test fails | REPORT ONLY |
| fw_lfo.rs:138 | synced phase from Master Clock | clock tool re-run | +0.01: own test fails | REPORT ONLY |
| fw_lfo_output.rs:10 | LFO word law | lle_lfo_output.py re-run (Dual Gates): CSV identical | 0.2501: fails | HELD |
| fw_misc.rs:20 | pink 0.2, lp 0.0005, gain 64 | immediates read by script; golden identical; wave oracle 320/320 | each changed: fails | HELD |
| fw_osc_ctrl.rs:24 | LFO offset +1 | new test on synth-lfo-arm-words.csv (regenerated identical); shape-stage 0 sentence tagged EMPIRICAL | 0.9: fails | CHECK FIXED |
| fw_osc_ctrl.rs:29 | depth A/254 | same test; 20-program sentence tagged EMPIRICAL | 0.6: fails | CHECK FIXED |
| fw_osc_ctrl.rs:39 | env term both signs | new oracle-readings test; ARM write -1.0 to DM(0xE0018) seen in 4 of 4 captures | x0.99: fails | CHECK FIXED |
| fw_pure.rs:18 | PURE pulse words | p-words CSV identical | +1: fails | HELD |
| fw_pure.rs:22 | SYNC pulse words | same | +1: fails | HELD |
| fw_pure.rs:25 | sine poly and fade | golden identical; wave oracle 320/320 | changed: fails | HELD |
| fw_pure.rs:31 | 4/3 word | same | changed: fails | HELD |
| fw_rare.rs:21 | SUB1 0.15 | golden identical; wave oracle 320/320; immediates read | changed: fails | HELD |
| fw_rare.rs:23 | SS6 top | golden identical; wave oracle 320/320; immediates read | changed: fails | HELD |
| fw_rare.rs:25 | SS6 slope | golden identical; wave oracle 320/320; immediates read | 8.1: fails | HELD |
| fw_rare.rs:28 | SS6 damp | golden identical; wave oracle 320/320; immediates read | changed: fails | HELD |
| fw_rare.rs:30 | SYNC 0 offset 1/4 | golden identical; wave oracle 320/320; immediates read | 0.2501: fails | HELD |
| fw_res_smoother.rs:14 | smoother pole | res-step.csv regenerated identical from oracle (0 of 1800 passes differ) | 0.9951: fails | HELD |
| fw_res_smoother.rs:19 | smoother gain | res-step.csv regenerated identical from oracle (0 of 1800 passes differ) | 0.0051: fails | HELD |
| fw_res_smoother.rs:22 | 40-bit registers | res-step.csv regenerated identical from oracle (0 of 1800 passes differ) | 24 bits: fails | HELD |
| fw_res_smoother.rs:26 | W28 FIX | res-step.csv regenerated identical from oracle (0 of 1800 passes differ) | scale changed: fails | HELD |
| fw_shape.rs:17 | 16/9 second call | golden identical; wave oracle 320/320 | 16/9 replaced by 1.3334: golden fails | HELD |
| fw_shape.rs:23 | FOUR_THIRDS | same | 1.3334: fails | HELD |
| fw_shape34.rs:21 | BIAS_K | golden identical; wave oracle 320/320; immediates read | each changed: fails | HELD |
| fw_shape34.rs:23 | K0 | golden identical; wave oracle 320/320; immediates read | each changed: fails | HELD |
| fw_shape34.rs:25 | 2/pi, -pi/4, 2/3 | golden identical; wave oracle 320/320; immediates read | each changed: fails | HELD |
| fw_shape34.rs:29 | cos polynomial | golden identical; wave oracle 320/320; immediates read | each changed: fails | HELD |
| fw_sine3.rs:18 | width 5.5 | golden identical; oracle 320/320 | 5.4: fails | HELD |
| fw_sine3.rs:20 | 2/pi | same | changed: golden fails | HELD |
| fw_sine3.rs:22 | pi | new immediate test | changed: only new test fails (before: nothing) | CHECK FIXED |
| fw_sine3.rs:24 | 2/3 | new immediate test | changed: new test fails (before: nothing) | CHECK FIXED |
| fw_sine_hp.rs:17 | EPS | golden, oracle, new immediate test | changed: fails | HELD |
| fw_sine_hp.rs:19 | 10 s5 | new immediate test | 10.1: only new test fails (before: nothing) | CHECK FIXED |
| fw_sine_hp.rs:21 | polynomial | golden, oracle, immediates | changed: fails | HELD |
| fw_sine_hp.rs:28 | 1/2pi | same | changed: fails | HELD |
| fw_sine_hp.rs:30 | pi, 2/3 | same | changed: fails | HELD |
| fw_sine_hp.rs:33 | HP_COEF | golden; DM(0xC22DA) holds it in the image (new test) | changed: fails | HELD |
| fw_sine_warps.rs:15 | sine polynomial | golden, oracle, DM(0xC1E0E..) | C14 changed: fails | HELD |
| fw_sine_warps.rs:20 | width 5.5 | golden, oracle, immediate | 5.4: fails | HELD |
| fw_sine_warps.rs:22 | fade constants | new immediate test | FADE_A changed: only new test fails (FADE_B, C fail golden) | CHECK FIXED |
| fw_sine_warps.rs:27 | gain 15, 0.1818 | golden, oracle, immediates | changed: fails | HELD |
| fw_sine_warps.rs:30 | resonance 0.987, 0.85 | same | changed: fails | HELD |
| fw_stage3.rs:28 | module: words and equations at 2F | synth_filter_t3.py 1840/1840; golden identical | coefficient x1.001: fails | HELD |
| fw_stage3.rs:37 | K_GAIN | image word (new test), golden | 4.6: fails | HELD |
| fw_stage3.rs:40 | 0.25 | same | 0.26: fails | HELD |
| fw_stage3.rs:42 | CLIP | same | 0.99: fails | HELD |
| fw_stage3.rs:100 | coefficients = model | golden identical; oracle | x1.001: fails | HELD |
| fw_stage3_tables.rs:7 | T0, T1, T2 | new image test | one entry: new test fails (before: nothing) | CHECK FIXED |
| fw_stages/laws.rs:10 | noise multiplier | golden identical; wave oracle 320/320 (noise, square, super stages) | +2: fails | HELD |
| fw_stages/laws.rs:12 | noise increment | golden identical; wave oracle 320/320 (noise, square, super stages) | +2: fails | HELD |
| fw_stages/laws.rs:14 | seed 3 | golden identical; wave oracle 320/320 (noise, square, super stages) | 4: fails | HELD |
| fw_stages/laws.rs:18 | square amp 0.7 | golden identical; wave oracle 320/320 (noise, square, super stages) | 0.71: fails | HELD |
| fw_stages/laws.rs:20 | square fade 5.5 | golden identical; wave oracle 320/320 (noise, square, super stages) | 5.4: fails | HELD |
| fw_stages/laws.rs:22 | spread law | golden identical; wave oracle 320/320 (noise, square, super stages) | 0.36: fails | HELD |
| fw_stages/laws.rs:29 | MULTI octaves | new test reads DM(0xC1596..98) | 0.25: fails | CHECK FIXED |
| fw_stages/laws.rs:84 | Shape saw offset and 0.5 | wave oracle 0x12169D 320/320 | 0.51: fails | HELD |
| fw_stages/laws.rs:102 | square width with s19 | new test against square_offset values (oracle-exact model) | clip order swapped: only new test fails (before: nothing) | CHECK FIXED |
| fw_velocity.rs:15 | (new) V and F equal the oracle series within 1 ulp | synth_velocity_law.py oracle: 768 rows; Rust words within 1 ulp (temporary test); digest test | AMP_A changed: digest test fails (10 ulp in the series test) | HELD |
| fw_vibrato.rs:24 | (new) kVibRate rate words | arm_edit_knobs.py kVibRate: digest of 128 words equals the test constant | (n+4) to (n+5): rate_words_match_the_arm fails | HELD |

#### Not checked

- No row is left NOT CHECKED. Sentences that rest only on recorded runs were retagged EMPIRICAL in the source (arp_gate replay, knob recall, Shape-stage LFO words, 5x86-wave sentence, one-cutoff claim, W_PER_SEMITONE, attack pass counts) or ASSUMED (FM note-on order, ladder pole).
- LLE readings quoted in fw_fm/depth.rs are now described as recorded numbers.
- Excluded files (REPORT ONLY) keep their tags. They fail the run + mutation + firmware rule where no test fails: arp_step_law.rs :17 (RNG), :187 (KB Sync); fw_lfo.rs :16, :22, :28. For :4, :14, :137, :189, :10, :13, :54, :138 the failing Rust test compares our own literals; the firmware side was run by tool only.

#### Findings

0. Line numbers are those at the first branch base 0fefef30 (new 4c90019c rows: current file). Branch rebased on origin/main.
1. No wrong value found. All oracle, ARM and LLE data re-run reproduces the committed data or digests.
2. TablePos::from_resonance maps 127r, not the firmware 128k/127; retagged EMPIRICAL (legacy path).
3. unit_word_for_knob differs from the ARM word by up to 8 ulp at 5 knobs (origin/main documents the rounding in its test).
4. Excluded files without a failing test: listed above.
5. Tests voice_alloc.rs was only mutated temporarily; no excluded file is changed on the branch.
6. `tools/check_verified.py` was not on `origin/main` when this pass ran; it is since #1729.

## Table: Synth, part B

| File:line | Item | Check | Mutation result | Verdict |
|---|---|---|---|---|
| crates/nord-core/src/synth/fw_stages/mod.rs:214 | ShapeSaw word = knob/127 | synth_shape_knob.py, 128 knobs, worst 5.7e-6; new test the_shape_saw_word_is_the_osc_ctrl_value | ctrl*0.9: no test failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_strip_cutoff.rs:9 | 19 oracle (word, R) pairs | ramp table DM(0xB0BA2+i) of the ORG core 2 image: closed form within 1.02e-6, all 19 pairs within 3.3e-6; new test the_ramp_is_the_table_of_the_image | R_STEP 0.0079321: both tests fail | CHECK FIXED |
| crates/nord-core/src/synth/fw_sub.rs:15 | SUB level 1 - 0.3 s5 | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | SUB_MIX: golden fails | HELD |
| crates/nord-core/src/synth/fw_super1.rs:15 | 7 voices | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal; the count test itself is literal | 7->6: fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:23 | spread law 0.75 (t + 2 t^4), t = s5 + 0.06 | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | scale and offset each: word-mix test fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:27 | band clip 0x3F7FF972 | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | 0.9: fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:31 | 4 voices | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | 3 voices in the word loop: word-mix fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:33 | 512 FIR phases | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | 256: fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:163 | int16 sign extension | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (model signed=True) | unsigned: fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:173 | SUPER 2..4 registry ids 8/24/25 | LLE probes of rows 0x9631F and 0xB6F80 for SUPER 2/3/4: rows match records 8/24/25, all 32 copied halfwords are in that record only; registry CSV regenerated | 25->26: name test fails | HELD |
| crates/nord-core/src/synth/fw_super2.rs:195 | stage pitch word = SY increment | new oracle probe of DM(0xC1F79): C3/C4/C5 = note Hz/F within 4e-9; new test ties sample_on to the model-checked path | 0.5*i_sy: no test failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_sync.rs:19 | table index 128 steps per s5 | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | STEPS 127: fails | HELD |
| crates/nord-core/src/synth/fw_sync1.rs:19 | 4/3 word | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | 1.33: fails | HELD |
| crates/nord-core/src/synth/fw_sync3.rs:18 | idle pulse word 0x40000000 | oracle dump DM(0xC15AE) = 0x40000000; p-words type 30 (SYNC square) writes the same | 0x41000000: fails | HELD |
| crates/nord-core/src/synth/fw_sync3.rs:30 | sign register enters the difference | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | d instead of sg: fails | HELD |
| crates/nord-core/src/synth/fw_sync6.rs:29 | same edge (reference to fw_sync3) | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | d instead of sg: sync6/7/8 fail | HELD |
| crates/nord-core/src/synth/fw_sync6.rs:47 | SYNC 8 c2 = 0.5, k = 1 | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | 0.45: fails | HELD |
| crates/nord-core/src/synth/fw_velocity.rs:15 | V and F = 768 oracle rows | oracle CSV regenerated with sharc-org, identical; --check 1 bit | table and effective_g mutated: fails | HELD |
| crates/nord-core/src/synth/fw_velocity.rs:18 | V linear after filter; F scales envelope depth | synth_velocity_apply.py amp/depth/filter re-run; new engine test on a saturating ladder | V moved before the filter: new test fails; F factor mutated: fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_velocity.rs:24 | AMP_A words | regenerated velocity CSV + knob-laws kAmpEnvVel series identical | AMP_A[1]: fails | HELD |
| crates/nord-core/src/synth/fw_velocity.rs:26 | AMP_TOP words | regenerated velocity CSV | AMP_TOP[2]: fails | HELD |
| crates/nord-core/src/synth/fw_velocity.rs:30 | g = 127 acts as 128 | regenerated velocity CSV | 127: fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:11 | 1/128 semitone per depth step | lle_golden pno-key re-run for amounts 5/10/25/50: 9.38/19.54/49.22/99.20 cents; test pins these | 100/127: fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_vibrato.rs:14 | floor(source*amount/50) | arm_vibrato.py depth --mode 4 gives 0/16/32/63 at amt 25 (ON/DLY parameters not observable in that harness) | FULL_SOURCE 126: fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:20 | fade cubic | arm_vibrato.py law (2.7e-5 / 1.1e-4); new pytest ties Rust FADE to the python fit that law checks | coefficient: Rust fade test and new pytest fail | CHECK FIXED |
| crates/nord-core/src/synth/fw_vibrato.rs:24 | rate word formula, 128 rows | knob-laws kVibRate series regenerated identical (arm_edit_knobs.py) | 1546->1547: fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:34 | phase advances once per 2 SY frames | lle_engine_run probe: words 0xBFB00/0x60A00, phases 0x506CC100/0x2AA07E00 = word*12659 mod 2^32 | pass rate /2.2: fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:45 | WHL = wheel value | arm_vibrato.py depth --mode 3: 1/32/64/127/0 | wheel*amount: fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:46 | A.T. scales by amount | arm_vibrato.py depth --mode 4 | FULL_SOURCE / wheel mutations: controllers test fails | HELD |
| crates/nord-core/src/synth/fw_vibrato.rs:66 | delay = 0.1 D | arm_vibrato.py law start word uses 0.1 d | delay*0.9 in delay_gain: fails | HELD |
| crates/nord-core/src/synth/fw_voice_drive.rs:11 | envelope/velocity before stage, level after; level steps | LLE re-run on Scream Lead AT dry: order holds (+3.8 dB small signal, velocity and layer level as claimed); the recorded -4.3/-7.2/-9.2 dB steps do NOT reproduce (+0.05/+1.35/+2.94), text and research doc corrected | envelope moved after the stage: fails | CHECK FIXED (claim text narrowed) |
| crates/nord-core/src/synth/fw_voice_drive.rs:26 | pure square chip level 0.175 | LLE probe pno2:0xC1F89 pure square: 0x3E333332 = +0.175 | saw_anchor*0.9: fails (literal equals re-run) | HELD |
| crates/nord-core/src/synth/fw_voice_drive.rs:46 | Ladder24 gain/level words | new test reads the ARM table 0xC02F72C4 from the image | (1.5,0.28)->0.29: nothing failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_voice_drive.rs:51 | other types gain/level words | new test reads 0xC02F72A0 | (1.8,0.6)->0.65: only a literal copy failed before; new image test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave.rs:11 | P words from the LLE (header) | 90 capture words regenerated by arm_dsp_capture, 90/90 equal | a weight mutated: fails | HELD |
| crates/nord-core/src/synth/fw_wave.rs:24 | pitch clip 0.5 | new test reads R5 = 0x3F000000 at 0x248F70 of the PNO image (sharc-disasm) | 0.25: nothing failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave/rate.rs:11 | 4 stage samples per pass of 2 frames | new pytest: oracle-verified stage model gives 4 samples per pass of 2 frames, compared with the Rust constant | 1.9: new pytest fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave_tables.rs:9 | rebuilt record 0 = ARM boot copy | synth_wave_registry.py --boot-check: equal True; new test compares record 0 with the boot table | GUARD / TAIL_TRIM: new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave_tables.rs:18 | registry at 0xC02FD4B0 | new test: all 46 records valid at the address | +4: nothing failed before (scan hides it); new test fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave_tables.rs:25 | guard 12 | new record-0 test | 13: fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave_tables.rs:27 | ASSUMED line mentioning VERIFIED on record 0 | new record-0 test | TAIL_TRIM 1: fails | CHECK FIXED |
| crates/nord-core/src/synth/fw_wave_tables.rs:35 | panel table ids | wave-category CSV regenerated; LLE --dump-msgs of 4 programs uploads records 0, 16, 18, 39, 43 word for word | swap: fails | HELD |
| crates/nord-core/src/synth/fw_wave_words.rs:37 | words per Unison | arm_dsp_capture: 90/90 capture words equal, unison 1 equals Gravity Whl layer B (ARM emulation, not the LLE the text names) | weight mutated: fails | HELD |
| crates/nord-core/src/synth/gain_dezip.rs:13 | pole 0.979 = b[10] | new test reads DM(0x921B2) of the SY image; slew CSV itself not regenerated | 0.975: fails | CHECK FIXED |
| crates/nord-core/src/synth/gain_dezip.rs:19 | SY frame rate | new test reads ARM literal 0x47298A58 at 0xC01BF74C | *1.001: gain_dezip tests did not fail before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/gain_dezip.rs:26 | ARM timer 24 kHz | arm_tick_probe.py timers: TIM34 prd 1000, 24000 Hz | 20000: fails (literal equals re-run) | HELD |
| crates/nord-core/src/synth/hw_saw.rs:33 | SAW_A | synth_saw_model.py check 5.9e-8 on oracle; golden regenerated equal | golden + constants fail | HELD |
| crates/nord-core/src/synth/hw_saw.rs:36 | SAW_B | synth_saw_model.py check 5.9e-8 on oracle; golden regenerated equal | golden fails | HELD |
| crates/nord-core/src/synth/hw_saw.rs:38 | SAW_C | synth_saw_model.py check 5.9e-8 on oracle; golden regenerated equal | golden fails | HELD |
| crates/nord-core/src/synth/hw_saw.rs:74 | firmware saw = oracle closed form | same | phase*1.001: golden fails | HELD |
| crates/nord-core/src/synth/key_velocity.rs:9 | g(vel) table | arm_zone_capture.py synthvel: CSV regenerated identical; synth_velocity.py --check | one entry: fails | HELD |
| crates/nord-core/src/synth/lane_phases.rs:4 | lane phases belong to the channel, run on | LLE probes: phases zero before the first key, still moving after release; 40 notes give one key-on setup store per site on channel 0 | idle=0: fails | HELD |
| crates/nord-core/src/synth/layer_pan.rs:6 | range +-60 | arm-edit-params.csv regenerated identical; new test compares | 59: fails | CHECK FIXED |
| crates/nord-core/src/synth/layer_pan.rs:12 | raw 4/32/96/124 move LLE output | synth_layer_pan_probe.py raw 0/4/32/96/124: levels match the gain law to 0.02 dB | sign offset -127: 3 tests fail | HELD |
| crates/nord-core/src/synth/layer_pan.rs:32 | gain law = ARM words | knob-laws kLayerPanSynA series regenerated identical | x/4: fails | HELD |
| crates/nord-core/src/synth/mod.rs:453 | resonance position vs oracle 128 knobs | res-settled.csv regenerated identical (synth_res_oracle.py settled) | span 127: fw_filter_law tests fail | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:457 | res smoother vs oracle | synth_filter_links.py res-step: 0 of 1800 passes differ, CSV identical | pole 0.99: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:559 | index = knob - 64 | knob-laws series regenerated identical | offset 63: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:574 | voice stores key, kernel by key | arm_sy_kernel_rule.py and arm_sy_voice.py re-run (6 notes); transpose run | KEY_BOUNDS: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:584 | tail selector and filter | literal pool 0xC01E23B8..C4 equals both pairs; no automated image comparison | only the DC-gain property test fails | REPORT ONLY (value holds, weak check) |
| crates/nord-core/src/synth/mod.rs:594 | ARM writes width per wave type | synth-p-words base rows regenerated identical | pulse word: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:602 | PURE stages flag (reference) | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | default off: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/mod.rs:653 | unison voices "firmware-VERIFIED" | words equal captured P words of 70s CP Strings / Gravity Whl | ratio word: cents test fails (own cents) | REPORT ONLY (holds) |
| crates/nord-core/src/synth/p_lle.rs:21 | ratios = ARM P[16]; LLE dB figures | P words regenerated; 32-wave LLE level census re-run: repeats except noise 0.7 dB and SHAPE square 0.0, text and doc corrected | 0.9x: fails | CHECK FIXED (figures corrected) |
| crates/nord-core/src/synth/p_lle.rs:39 | LLE cutoff match with factor 1.0 | LLE filter census re-run (10 cutoff sets): all within the stated dB | 900: fails; the report renders the Rust table | HELD |
| crates/nord-core/src/synth/p_stage_words.rs:10 | own/cross mix of both lanes | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal, golden11 regenerated equal | swap: fails | HELD |
| crates/nord-core/src/synth/p_stage_words.rs:27 | P[16] words | synth-p-words base rows (3517) regenerated identical | gain: fails | HELD |
| crates/nord-core/src/synth/p_stage_words.rs:96 | s5 = knob/127 chain | synth_osc_ctrl_law.py worst 7.8e-6; synth_shape_knob.py | spread*0.9: fails | HELD |
| crates/nord-core/src/synth/p_stage_words.rs:101 | written word reaches s5 | synth_osc_ctrl_law.py | same | HELD |
| crates/nord-core/src/synth/p_start_phases.rs:5 | per-channel phase table at 0xC2336 | file test on the image; LLE: words equal the image until the first key, then only the stage writes the 16 words | BASE+1: fails | HELD |
| crates/nord-core/src/synth/p_start_phases.rs:48 | lane phases at 0xC1F81+0x36c | image; new test checks the word before the base | LANE_BASE+1: nothing failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/p_table.rs:257 | SHAPE shape 1.0 = knob word | synth_shape_knob.py | shape 0.9: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/p_table.rs:301 | noise P[16] = 0.25 | p-words regenerated identical | gain 0.5: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/p_table.rs:375 | test comment, same claim as 301 | same | same | REPORT ONLY (not a separate claim) |
| crates/nord-core/src/synth/p_type.rs:10 | reference: R = tan(pi fc/F) | pointer to another tag | none | not a claim (reworded, no VERIFIED) |
| crates/nord-core/src/synth/p_words.rs:1 | module header: words by run | synth_p_writer.py base rows identical | see 181 | HELD |
| crates/nord-core/src/synth/p_words.rs:181 | gain from ARM words | synth_p_writer.py base rows identical | *900: fails | HELD |
| crates/nord-core/src/synth/p_words.rs:218 | native x 0.25 = ORG stage within 0.1 dB | synth_osc_gain.py re-run: FM/other repeat (1.001); PWM Pan Pad 1.129 and Allround Lead 0.867 (were 1.006) | no test fails for the level claim | RETAGGED EMPIRICAL |
| crates/nord-core/src/synth/p_words.rs:239 | coupled rows ratios | synth_osc_gain.py SUPER rows 4.591 / 5.057 (was 4.918) | ratios not firmware-checked | RETAGGED EMPIRICAL |
| crates/nord-core/src/synth/p_words.rs:268 | ORACLE_SUPER_ROW 1.9 | re-run median 4.82 -> 1.93 | 2.0: nothing fails | RETAGGED EMPIRICAL |
| crates/nord-core/src/synth/p_words.rs:340 | the string "VERIFIED" in a parser test | none | none | not a claim |
| crates/nord-core/src/synth/pattern.rs:50 | pan lanes unity at centre and hard sides | arm_key_words.py + arp_pan_lanes.py re-run: 0.1947 on selected lanes, 0.0 on the other | linear residue 0.1: fails | HELD |
| crates/nord-core/src/synth/pattern.rs:66 | dial 0 restores custom pattern | ns4_arp_gate.py dial re-run | plays_custom without dial 0: fails | HELD |
| crates/nord-core/src/synth/pattern.rs:141 | gate edit resets dial | ns4_arp_gate.py dial re-run | removed: fails | HELD |
| crates/nord-core/src/synth/pattern_presets.rs:12 | range 0..28 | new test vs regenerated arm-edit-params.csv | MAX-1: fails | CHECK FIXED |
| crates/nord-core/src/synth/pattern_presets.rs:42 | E/q/Q/. lengths | ns4_arp_gate.py gates: all 29 presets equal; Rust eighths equal the tool rule (read, plus preset tests) | E=3: fails (literal tests) | HELD |
| crates/nord-core/src/synth/pattern_presets.rs:95 | presets 1..28 = firmware | new test vs CSV; CSV rows equal a fresh ns4_arp_presets.py table; factory check re-run | a preset string: nothing failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/pattern_presets.rs:99 | gate durations relative to compiler | as 42 | as 42 | HELD |
| crates/nord-core/src/synth/pedal_release.rs:14 | mono priority Off stays silent | arm_voice_mode.py pedal re-run | priority condition: fails | HELD |
| crates/nord-core/src/synth/pedal_release.rs:18 | Poly, arp, KB Hold release note by note | arm_pedal_cases.py poly/arp/kbhold re-run; arm_voice_mode pedal | arp condition removed: fails | HELD |
| crates/nord-core/src/synth/perf.rs:14 | accent 0x38 | arm_arp_accent.py CSV regenerated identical | 0x30: NO test fails | REPORT ONLY (value holds, no check of the constant) |
| crates/nord-core/src/synth/perf.rs:30 | plain E lasts 2/3 step | arm_arp_flag_trace.py on Rudiments: flag 1, no write after boot, gate 50 ms on a 75 ms grid step (1 of the 32 programs) | 5: own tests fail | REPORT ONLY (holds on 1 program) |
| crates/nord-core/src/synth/perf.rs:35 | gate tau | gate_edge_probe.py: c = 0.005, tau 9.193 ms | 0.006: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/perf.rs:39 | pass length 2 frames (reference) | env-rates CSV regenerated identical; pass-period fit OK | see strip_map 42 | REPORT ONLY (holds) |
| crates/nord-core/src/synth/perf.rs:45 | nine grids | arp-grid CSV regenerated identical | 1/16 = 0.26: the_first_nine_divisions fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/perf.rs:167 | dial 0 = saved custom | ns4_arp_gate.py dial | fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/perf.rs:253 | step = 30/D s | ns4_arp_player.py gates re-run | rate*2: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/perf.rs:475 | restart at first step | arm_arp_select.py fields, KB Sync on: step 0, gaps 2,1,3,1,1 | if true: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/press_order.rs:4 | returns to previous key, last velocity | arm_voice_mode.py keys re-run | velocity of first press: fails | HELD |
| crates/nord-core/src/synth/render.rs:7 | P[16] = 0.25 at filter input | P[16] word 0.25 of the PURE saw (p-words regenerated from ARM); new test | 0.3: new test fails | CHECK FIXED |
| crates/nord-core/src/synth/render.rs:101 | LFO pitch depth table (reference) | ns4_fw_tables.py: table equals image | table entry: tool fails | HELD |
| crates/nord-core/src/synth/render.rs:356 | decay is 40 dB time on full machine | lle_engine_run probe 0xC0DEC: a = 0x3F7FF2D0 / 0x3F7FCFC6 = 0.999799 / 0.999264; new test on these words | tau_frac: new test fails | CHECK FIXED |
| crates/nord-core/src/synth/render.rs:370 | no 0.5 stop | same probe: threshold 0x36B70000 (5.45e-6), not 0.5 | stop at 0.5: tests fail | HELD |
| crates/nord-core/src/synth/render.rs:383 | Osc Ctrl envelope times G/128 | synth_velocity_apply.py depth 7/7 | linear velocity: fails | HELD |
| crates/nord-core/src/synth/render.rs:405 | term times G/128 both signs | synth_osc_ctrl_law.py | linear: fails | HELD |
| crates/nord-core/src/synth/render.rs:437 | pitch adds 48*word*level | synth_osc_env_pitch.py law on a Time Warp Saw recall: CSV regenerated identical (46 rows) | 48->47 (synth_osc_env_word): 3 tests fail | HELD |
| crates/nord-core/src/synth/render.rs:438 | pitch velocity G/128 | synth_osc_env_pitch.py velocity on patched Wooden Queen: 0/2.76/5.517/11.034/16.896/22.067; new render test | sqrt(vel): nothing failed before; new test fails | CHECK FIXED |
| crates/nord-core/src/synth/render.rs:905 | voice word carries layer octave | 6 LLE probes of 0xC2925 reproduce every row of synth-fw-cutoff-keytrack-lle.csv | octave removed: fails | HELD |
| crates/nord-core/src/synth/sample_dyn.rs:11 | stored words 1/2 set No Dyn; fields forced | sample_dyn_check.py: 2 cases ok, 1 skipped | mapping of word 3: fails | HELD |
| crates/nord-core/src/synth/sample_dyn.rs:32 | word 3 starts like Fast Atk, No Dyn clear | same run | 3 -> NoDyn: fails | HELD |
| crates/nord-core/src/synth/sample_dyn.rs:89 | word 3 leaves No Dyn clear | same run | NoDynFastAtk fixed: fails | HELD |
| crates/nord-core/src/synth/sample_dyn.rs:115 | firmware start is the stroke's own | sample_loop_check.py 2 programs incl. Fast Atk: 0 of 4 not as predicted | fast_start ignored: fails | HELD |
| crates/nord-core/src/synth/sample_fade_in.rs:3 | 1 - x^2 fade on moved start | sample_fade_check.py on Jazz_Guitar_II (moves start): 0.723540 after 6 | STEP word: fails | HELD |
| crates/nord-core/src/synth/sample_fade_in.rs:9 | step 0x3D3CBACC | same run | same | HELD |
| crates/nord-core/src/synth/sample_follow.rs:4 | legato sends nothing; 4 octave slots | sample_follow_check.py 0 of 33 unexpected | slot_keys: fails | HELD |
| crates/nord-core/src/synth/sample_follow.rs:23 | first keys ladder | same | 36+pc: fails | HELD |
| crates/nord-core/src/synth/sample_follow.rs:39 | +6 stays, +7 moves | same | 5.001: fails | HELD |
| crates/nord-core/src/synth/sample_follow.rs:54 | kernel follows note+octave+transpose | ARM harness with Octave Shift and both transposes: voice key 82/75/75 for note 70, kernel 3; census case octave +1 | ignore key: fails | HELD |
| crates/nord-core/src/synth/sample_loop.rs:3 | ring continuous over loop end; decaying strokes loop | cargo test -p nord-lle --test sy_sample_loop with NS4_LLE_DIR: ran (169 s), ring test ok | clamp instead of wrap: fails | HELD |
| crates/nord-core/src/synth/sample_loop.rs:14 | one decay pass per 2 frames | same run: decay once per control pass, ok | /4: fails | HELD |
| crates/nord-core/src/synth/sample_osc.rs:24 | reference: kernel values VERIFIED in crate::sinc | pointer to other tags | none | not a claim (reworded) |
| crates/nord-core/src/synth/sample_preset.rs:129 | zone word of key + layer octave | sample_pitch_census.py 1 case octave +1: fw law matches zone and kernel | 11 per octave: fails | HELD |
| crates/nord-core/src/synth/sample_preset.rs:144 | coarse into key, fine scales word | sample_tune_check.py 10/10 | fine sign flipped: fails | HELD |
| crates/nord-core/src/synth/sample_unison.rs:4 | module: neighbour zones by width | Acoustic Guitar 33/33; width 0 sample mismatches under held Legato, comment narrowed | see 15, 86 | CHECK FIXED (claim narrowed) |
| crates/nord-core/src/synth/sample_unison.rs:15 | detune 0.573 / 1.525 cents | same run | 0.9: fails | HELD |
| crates/nord-core/src/synth/sample_unison.rs:86 | width 0 not detuned | width 0 factory sample as stand-in: same detune at settings 1, 2, 3 (none added); legato zones differ from the prediction (see Findings) | guard removed: fails | HELD |
| crates/nord-core/src/synth/strip_map.rs:6 | header: mappings are inverses of VERIFIED laws (reference) | pointer to the table | none | not a claim (reworded) |
| crates/nord-core/src/synth/strip_map.rs:11 | attack = displayed time | settled env-rate CSV regenerated identical (synth_env_rates.py sweep); synth_pass_period.py check OK | table entry: tables_equal_the_settled_csv fails; frames 2.3: pass-period test fails | HELD |
| crates/nord-core/src/synth/strip_map.rs:12 | decay by index | settled env-rate CSV regenerated identical (synth_env_rates.py sweep); synth_pass_period.py check OK | table entry: tables_equal_the_settled_csv fails; frames 2.3: pass-period test fails | HELD |
| crates/nord-core/src/synth/strip_map.rs:14 | pass = 2 frames | settled env-rate CSV regenerated identical (synth_env_rates.py sweep); synth_pass_period.py check OK | table entry: tables_equal_the_settled_csv fails; frames 2.3: pass-period test fails | HELD |
| crates/nord-core/src/synth/strip_map.rs:35 | tau = display / ln 100 | settled env-rate CSV regenerated identical (synth_env_rates.py sweep); synth_pass_period.py check OK | table entry: tables_equal_the_settled_csv fails; frames 2.3: pass-period test fails | HELD |
| crates/nord-core/src/synth/strip_map.rs:42 | 2.000 frames per pass | as above | 2.3: fails | HELD |
| crates/nord-core/src/synth/strip_path.rs:7 | reference: stages verified in own modules | pointer to other modules | none | not a claim (reworded) |
| crates/nord-core/src/synth/strip_path.rs:100 | index knob-64; decay 127 Hold | knob-laws regenerated; new Hold test vs display table (ns4_fw_tables.py ok) | offset 63 fails; Hold at 126: nothing failed before, new test fails | CHECK FIXED |
| crates/nord-core/src/synth/tests_envelope.rs:204 | oracle pitch series G/128 | series re-run identical; old test compared with our own formula; new render test | sqrt(vel): new test fails | CHECK FIXED |
| crates/nord-core/src/synth/tests_fw_ladder_strip.rs:102 | 74 Hz .. 7.8 kHz pole values | new test: R from the image ramp words, coefficient law checked on oracle words (49/49 regenerated) | literal 772.1->900: both tests fail | CHECK FIXED |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:6 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:43 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:80 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:117 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:154 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12.rs:191 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_pulse.rs:6 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_pulse.rs:107 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_pulse.rs:208 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_pulse.rs:309 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_sync.rs:6 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_sync.rs:20 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_sync.rs:34 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_sync.rs:48 | golden table | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal (test_synth_stage_golden12.py) | one word flipped: pytest fails | HELD |
| crates/nord-core/src/synth/tests_fw_stage_golden12_sync.rs:62 | SYNC_DT scalar | sharc-org oracle 320/320 (synth_wave_oracle.py, all 35 stages) + golden regenerated equal | changed: the cited pytest still passed; extended to scalars, now fails | CHECK FIXED |
| crates/nord-core/src/synth/tests_osc_lfo.rs:173 | clip rates are firmware table entries | ns4_fw_tables.py: LFO table = display strings 128/128 | 8.2 -> 8.4: tool fails | HELD |
| crates/nord-core/src/synth/tests_pass_period.rs:18 | 2 frame pass reproduces displayed times | env-rates CSV regenerated identical | STRIP_PASS_FRAMES 2.3: fails | HELD |
| crates/nord-core/src/synth/voice_alloc.rs:41 | octave limit +-2 words | arm_dsp_capture of octave -6,-3,-2,2,3,6: key bytes -24 and +24 | limit 3: fails | REPORT ONLY (holds) |
| crates/nord-core/src/synth/voice_alloc.rs:239 | noise lanes start 3 and 4 | LLE: pno2 starts 5/6, org2 3/4, org1 1/2; "3 and 4" is true of org2 only | +2: NO test fails | REPORT ONLY (claim wrong for pno2 and org1) |
| crates/nord-core/src/synth/voice_pool.rs:7 | 48 voices, 16 per DSP, unison adds none | arm_voice_pool.py re-run, also with Unison 3: 48 voices, one per key; tool compares with the constant | 47: tool exits 1 | CHECK FIXED |
| crates/nord-core/src/synth/voice_pool.rs:15 | victim order | arm_voice_pool.py default/--pedals/--kb-hold re-run, logs read | rank changed: fails | HELD |
| crates/nord-core/src/synth/voice_pool.rs:58 | sample layer 56 voices on sample DSP | lle_engine_run, 64 held keys on a sample layer: exactly records 0..55 hold SY code state words | pooled sample layer: fails | HELD |

#### Not checked

No row is NOT CHECKED. Limits of what was run:

- LLE and ARM tools ran on one or a few programs per claim, not on every factory program (perf.rs:30: 1 of the 32 arp programs).
- Many HELD rows rest on a tool re-run plus a unit test that holds the number as a literal; the unit test itself does not read the image there. The Check column says which tool gave the number.
- p_lle.rs:39: the unit test pins our factor; the LLE comparison is the report of synth_osc_level_lle.py, which has no pass/fail threshold.
- fw_voice_drive.rs:11: the unit test checks the order in our engine; the LLE run is by hand.
- mod.rs:584 and perf.rs:14 (excluded files): the values hold, but no automated check reads them from the firmware.

#### Findings

1. p_words.rs:218/239/268: oracle levels repeat, but two SHAPE square programs need row gain 1.129 and 0.867 (recorded 1.006) and the SUPER median gives 1.93 (constant 1.9). Retagged EMPIRICAL, figures in docs/research/synth-osc-gain-oracle.md, no value changed.
2. perf.rs:14 ACCENT_KEY_G: changing it fails no test (value holds, arp-accent.csv regenerated identical).
3. voice_alloc.rs:239 (excluded): "lane x starts at 3, lane y at 4" is true of org2 only; pno2 starts 5/6 and org1 1/2 (LLE probe). No test fails on a change. Noted in synth-stage-unison.md; the engine value is unchanged.
4. fw_voice_drive.rs:11: the Drive level steps -4.3/-7.2/-9.2 dB on Scream Lead AT no longer reproduce (+0.05/+1.35/+2.94); the LLE no longer saturates the stage there. Text and doc corrected.
5. sample_unison.rs:4: with the width 0 factory sample as a stand-in, several zones under held Legato differ from the \0map prediction (30 of 30 notes flagged, part of them by a constant -5.859 cent offset). Comment and doc narrowed; not traced.
6. p_lle.rs:21: PURE noise is 0.7 dB (not within 0.2) and SHAPE square 0.0 (was 1.3). Text corrected.
7. mod.rs:584: only a DC-gain property test catches a changed tail word; the ARM literal pool at 0xC01E23B8..C4 matches.
8. synth-stage-unison.md gives the SY increment at C4 as 0.0060203; the oracle reads 0.00602791.
9. Vibrato LLE peaks re-run: 9.38/19.54/49.22/99.20 cents (recorded 9.39/19.55/49.23/99.24).
10. The full `nord-core` library run passed here (3947 passed, 0 failed).
11. origin/main moved during the work. `git merge-tree` reports no conflict, but main now drops the knob-law and velocity-law CSVs (D128) in favour of digests in fw_vibrato.rs, layer_pan.rs and others, and changes sample zone velocity. The merged tree was not built or tested; rows that cite those CSVs describe this branch.

## Table: Organ, B3 files

| File:line | Item | Check | Mutation result | Verdict |
|---|---|---|---|---|
| organ/b3_bass_alloc.rs:15 | Bass key writes equal ARM word and voice | ARM golden in b3_bass_alloc_tests (hash regenerated with arm_bass_alloc_oracle.py); random seeds modes 0,1,2 equal in the tool | amplitude shift 4->5 fails | HELD |
| organ/b3_bass_alloc.rs:94 | drawbar change rewrites held sums | new a_drawbar_change_writes_what_the_arm_writes (ARM hash from --drawbars); old test was synthetic | drop the gain rewrite: fails | CHECK FIXED |
| organ/b3_bass_alloc_tests.rs:169 | golden script 1,843 writes | regenerated: 1843, 0xba5ffefc290906fc | contact delay row +1 fails | HELD |
| organ/b3_bass_alloc_tests.rs:238 | leak goldens modes 1,2 (mode 0 added) | regenerated 2522/0x3913.., 2754/0xa84e..; mode 0 1960/0x97c9.. | shifts, reach and Clean branch mutations fail | HELD |
| organ/b3_bass_fw/exact.rs:12 | f64 ops equal integer routines and interpreter comparisons | operations_equal_the_integer_routines, native tests, bass chord golden (regenerated with sharc-chain from a fresh ARM script: equal) | add result ^0x100 fails operations test and golden | HELD |
| organ/b3_bass_fw/exec.rs:4 | executor rules equal sharc-chain | bass and B3 chord goldens (regenerated, equal); the 4696-call figure is the Python VM, not re-run | processor preset, flags, f40 mutations fail goldens | HELD |
| organ/b3_bass_fw/exec.rs:52 | pass sets AN/AZ (Farfisa if ne jump) | existing Farfisa goldens ran the native equations, not this code; new the_row_executor_reproduces_both_oracle_goldens. The '300 calls' is not re-run | sets_flags without PASS: new test fails (old goldens passed) | CHECK FIXED |
| organ/b3_bass_fw/exec.rs:84 | lt and gt conditions | lt: decoded_chain golden. gt: committed goldens did not execute it; new loud hash (sharc-chain) | lt inverted fails chain golden; gt inverted passed old goldens, fails the loud hash | CHECK FIXED |
| organ/b3_bass_fw/f40.rs:3 | 40 bit rules match sharc trace (via Python VM) | f40 vector tests plus sharc-chain goldens (regenerated) | mul result ^0x100 fails vectors and goldens; the Python VM trace itself not re-run | HELD |
| organ/b3_bass_fw/fast.rs:6 | fast add/mul equal general routines | fast tests; general routines anchored by goldens | fast add ^0x100 fails | HELD |
| organ/b3_bass_fw/fast.rs:11 | zero operands equal general | zero_operands_equal_the_general_routines | sticky bit on zero product fails | HELD |
| organ/b3_bass_fw/image.rs:17 | image equals former tracked files | former files are not in history, equality not re-checkable; fingerprints and sharc goldens checked; wording narrowed | DELTA line removed, ROWS 554, FNV mutation fail | CHECK FIXED |
| organ/b3_bass_fw/image.rs:38 | GEN and PROC bounds | real update test (555/898 rows, fingerprints) | GEN.1-0x40 fails (-1/-8 change no row) | HELD |
| organ/b3_bass_fw/image.rs:47 | B3 bounds | real update test; b3 golden | B3.1-0x40 fails | HELD |
| organ/b3_bass_fw/image.rs:53 | KEEP clusters | real update test; tools ranges() over the deleted oracle image not re-run | 0x95172 cluster 0x7F->0x8 fails. Shortening cluster tails over zero words passes (superset) | HELD |
| organ/b3_bass_fw/image.rs:86 | install delta (2,834 A words, 1,898 inline) | real update test + goldens; the two counts and the oracle dump diff were NOT re-counted | a removed M line fails | HELD |
| organ/b3_bass_fw/image.rs:94 | 555+898 rows, 6,881 words | real update test | ROWS and WORDS mutations fail | HELD |
| organ/b3_bass_fw/image.rs:101 | IMAGE_FNV | built from update file (v1.66 and v1.68) | FNV ^1 fails | HELD |
| organ/b3_bass_fw/image.rs:360 | test doc: same as :17 | same test | same | HELD |
| organ/b3_bass_fw/mod.rs:45 | DM window covers the routines | goldens | DM_LEN 0x20000 fails 4 goldens | HELD |
| organ/b3_bass_fw/mod.rs:55 | call presets | goldens | PROC_PRESET +2 fails; GEN_PRESET +2/+4 changes nothing | RETAGGED EMPIRICAL (generator half only) |
| organ/b3_bass_fw/mod.rs:64 | B3 delta gives the B3 golden; silent without it | b3 golden (regenerated from boot log + ARM script); new assert 0xB44C0==0 in the Bass image (b3_weights) | without delta golden fails | HELD |
| organ/b3_bass_fw/mod.rs:386 | bass chord golden words | regenerated with sharc-chain: equal | preset/exact mutations fail | HELD |
| organ/b3_bass_fw/mod.rs:422 | B3 chord golden words | regenerated with sharc-chain: equal | preset, delta mutations fail | HELD |
| organ/b3_bass_fw/native/b3_head.rs:12 | RING, PAIRS | native::tests_b3 vs interpreter (interpreter anchored by goldens) | RING+1, PAIRS 39 fail | HELD |
| organ/b3_bass_fw/native/b3_head.rs:15 | PAIRS reference to RING | same | same | HELD |
| organ/b3_bass_fw/native/b3_mid.rs:13 | ONE, drive, state offsets | native::tests_b3 | ONE, 0x3F333333, offset -20->-19 fail | HELD |
| organ/b3_bass_fw/native/b3_proc.rs:26 | B3_DELAY | native::tests_b3 | len 0x3C fails | HELD |
| organ/b3_bass_fw/native/mod.rs:62 | GEN_FP, PROC_FP | the_fingerprints_match_the_v166_image | each +1 fails | HELD |
| organ/b3_bass_fw/native/mod.rs:66 | B3_FP | same | +1 fails | HELD |
| organ/b3_bass_fw/native/proc_lat.rs:25 | BASS_DELAY | native::tests | len 0x20 fails | HELD |
| organ/b3_bass_fw/native/scanner_only.rs:7 | scanner section alone equals full processor | the_section_alone_equals_the_processor | input bit flip fails | HELD |
| organ/b3_bass_fw/native/tests.rs:135 | native equals chord golden | golden (regenerated) | exact add ^0x100 fails | HELD |
| organ/b3_bass_fw/native/tests.rs:236 | generator section op ranges | generator_sections_equal_the_interpreter_one_by_one | 243->230 and 157->100 fail; changing only one upper bound inside a loop passes | HELD |
| organ/b3_bass_fw/native/tests_pin.rs:6 | pins recorded before host FPU move | pin test; history point 2ee2f4a0c not re-run | exact add ^0x100 fails | HELD |
| organ/b3_bass_fw/perc_oracle.rs:165 | uncharged envelope: blocks do not reach output | bit exact processor on the image (firmware rows) | envelope word forced 0.5 fails | HELD |
| organ/b3_bass_fw/perc_oracle.rs:180 | muting weight/carrier changes nothing uncharged | bit exact processor on the image (firmware rows) | same mutation fails | HELD |
| organ/b3_bass_fw/perc_oracle.rs:193 | rms ratio 0.700000 | bit exact processor on the image (firmware rows) | dry word 0.75 fails | HELD |
| organ/b3_bass_fw/perc_oracle.rs:207 | 2nd and 3rd differ equally | bit exact processor on the image (firmware rows) | third case swapped fails | HELD |
| organ/b3_bass_fw/probe.rs:118 | no identity pass in long loops | census on the image | empty image fails | HELD |
| organ/b3_bass_fw/swell_oracle.rs:60 | out = bleed + w*keyed | processor renders | bleed scaled 0.9 fails | HELD |
| organ/b3_bass_gen.rs:15 | words below note 36 zero in the image | image is zero there AND above; FIRST_NOTE only offsets a table, no check can pin it; my ARM run of all 85 keys writes none below (model 0) | not mutable into a failure | RETAGGED EMPIRICAL |
| organ/b3_bass_leak.rs:23 | leak words equal ARM in modes 0,1,2 | leak golden (mode 0 entry added) | Clean branch leaking fails | CHECK FIXED |
| organ/b3_bass_leak.rs:32 | PERIOD 240 | ARM run ticks regenerated (gap divisor 240) now pinned in a new test; old tests compared literals | PERIOD 120 fails | CHECK FIXED |
| organ/b3_bass_leak.rs:38 | FIRST_DEST 24 | leak golden; the ARM global 0xC05415E4 itself not read | 23 fails | HELD |
| organ/b3_bass_partials.rs:25 | LEVEL_FACTORS, 648 levels | regenerated all 81 pairs on the ARM: 0xe4ae6930fb2f6cf2 equals the pinned hash | factor +0.01 fails | HELD |
| organ/b3_bass_stage.rs:18 | routines bit exact | stage line goldens, chord goldens | GEN_ADDR+1 and exact mutations fail | HELD |
| organ/b3_bass_stage.rs:19 | Bass key writes equal ARM | b3_bass_alloc goldens | see b3_bass_alloc.rs | HELD |
| organ/b3_bass_stage.rs:20 | B3 drawbar and percussion tables equal ARM | fw_keys tests; windows of all 85 keys compared with a fresh ARM run (models 0 and 5): 0 difference, G within 2.4e-7 | see b3_fw_keys.rs; note added: 3rd harmonic up to key 95 | HELD |
| organ/b3_bass_stage.rs:38 | window/gen/G addresses | now aliases of b3_voice_pool constants that the ARM goldens hash | GEN_ADDR+1 fails stage goldens; voice_pool mutations fail ARM goldens | CHECK FIXED |
| organ/b3_bass_stage.rs:46 | gate words | now shared with b3_key_alloc (ARM golden) | GATE_RELEASED mutation fails | CHECK FIXED |
| organ/b3_bass_stage.rs:50 | envelope clamps at 1 | perc_env_oracle on the image | charge 300 calls fails | HELD |
| organ/b3_bass_state.rs:41 | G_SLOPE 0.84 | old test compared the constant with itself; new output_scale_is_what_the_processor_does_to_the_chord | 0.80 fails | CHECK FIXED |
| organ/b3_bass_state.rs:178 | key-up returns windows to remaining keys | one ARM run, no committed check; not re-run (a comparison against the ARM Bass port is not the same path and differs) | none possible | RETAGGED EMPIRICAL |
| organ/b3_bass_state.rs:193 | G = phi(S), 6 sequences | literals equal fresh ARM runs (60, 64, 67, chord, reverse, all) | PHI slope x1.01 fails | HELD |
| organ/b3_bass_state.rs:250 | windows add coherently | chord goldens (CSV not regenerated by its tool; the bit exact processor reproduces the lines within 0.004 dB in the stage test) | power sum fails | HELD |
| organ/b3_bass_tables.rs:21 | leak rows/columns | leak goldens | columns 78 and rows 102 fail | HELD |
| organ/b3_bass_tables.rs:32 | table offsets are literal pools of four routines | offsets verified by goldens + new hinted offset test; several literals are NOT in those four routines (curve and soft are base+offset, contact/attack elsewhere): wording changed | hint +4 fails | CHECK FIXED |
| organ/b3_bass_voice.rs:13 | records depend on key (ARM capture) | bass-voice-slots and b3-voice-slots regenerated with organ_bass_voice.py: identical; new hash pin | CSV bytes mutation fails | CHECK FIXED |
| organ/b3_bass_voice.rs:116 | 3rd harmonic changes words 15, 17 | perc3 delta regenerated: 169 rows identical | same hash pin | CHECK FIXED |
| organ/b3_fw_chord_words.rs:5 | 13 words equal former capture | CHORD_FNV reproduced from a fresh ARM script | taper x1.001 fails | HELD |
| organ/b3_fw_key_tables.rs:6 | taper and percussion words, bit exact | all 85 keys, 888888888, 2nd harmonic: windows equal ARM exactly | unit, step, chord mutations fail | HELD |
| organ/b3_fw_key_tables.rs:18 | step 0.25 | G of ARM run | 0.26 fails | HELD |
| organ/b3_fw_key_tables.rs:76 | bass window law (467 words) | WINDOW_FNV; full registration sums equal fresh ARM run | x1.001 fails | HELD |
| organ/b3_fw_key_tables.rs:85 | bass percussion law (132 words) | same | x1.001 fails | HELD |
| organ/b3_fw_keys.rs:17 | Bass linear law on mixed settings; window 2 follows harmonic | bass-mix-golden reproduced by fresh ARM run (13 words, exact); 3rd harmonic index 43 from fresh ARM run | drawbar gain mutation fails | HELD |
| organ/b3_fw_keys.rs:32 | 40 pairs; ARM writes up to word 78 | ARM run max word 78; PAIRS against interpreter | PAIRS 39, W1_WORDS 78 fail | HELD |
| organ/b3_fw_keys.rs:45 | 3rd harmonic +7 up to word 78, keys up to 95 | ARM run; keys 96+ DO get a folded word on the ARM | THIRD_SHIFT 6 and LAST 77 fail | RETAGGED ASSUMED (the keys 96+ part, see finding 1) |
| organ/b3_fw_keys.rs:52 | PHI knots, all 85 words | test checks 8 keys; all 85 compared once by me (max 1.2e-7) | slope x1.01 fails | HELD |
| organ/b3_fw_keys.rs:331 | ARM ascending run G | 8 literals equal fresh ARM run | same | HELD |
| organ/b3_fw_keys_bass_tests.rs:28 | mixed registration equals ARM | bass-mix-golden reproduced | drawbar gain mutation fails | HELD |
| organ/b3_fw_keys_bass_tests.rs:70 | 3rd harmonic moves row 7 words | fresh ARM capture: index 36 -> 43 | CSV row 43->44 fails | HELD |
| organ/b3_key_alloc.rs:10 | key writes equal ARM off/2nd/3rd | arm_b3_alloc_oracle golden + seeds + my sweep of all 85 keys | many | HELD |
| organ/b3_key_alloc.rs:24 | keys 24..=108 | new all-keys golden | 25 fails | HELD |
| organ/b3_key_alloc.rs:29 | window writes equal ARM | golden | clamp mutation fails | HELD |
| organ/b3_key_alloc.rs:31 | percussion fold range (FIRST_WHEEL) | golden | 23 and 36 fail | HELD |
| organ/b3_key_alloc.rs:33 | TOP_WHEEL 102 | old golden passed 101; new all-keys golden | 101 fails | CHECK FIXED |
| organ/b3_key_alloc.rs:37 | 3rd = +7, all 128 keys | keys 24..=108 only are checkable through key events; wording narrowed | 8 fails | CHECK FIXED |
| organ/b3_key_alloc.rs:41 | percussion level 127 | golden | 126 fails | HELD |
| organ/b3_key_alloc.rs:43 | percussion delay +100 | old golden passed 101; 101 is indistinguishable by design (delay is halved); new voice record hash | 102 fails | CHECK FIXED |
| organ/b3_key_alloc.rs:45 | clip 0x7FC000 / 0x75FE00 | old golden never clipped; new all-keys golden reaches the drawbar clip; percussion clip not reachable, so new test reads both literals at 0xC00BAC08 | both fail | CHECK FIXED |
| organ/b3_key_alloc.rs:49 | gate writes | golden | GATE+1 fails | HELD |
| organ/b3_key_alloc.rs:51 | released word | golden | 0x35000000 fails | HELD |
| organ/b3_key_alloc.rs:56 | 2nd/3rd fold all 128 keys | keys 24..=108 verified; wording narrowed | fold bound mutations fail | CHECK FIXED |
| organ/b3_key_alloc.rs:195 | drawbar change equals ARM | old check compared the Python model only; new ARM state golden (--golden-change) | add 4096 fails | CHECK FIXED |
| organ/b3_key_alloc_tables.rs:12 | 15 shifts and bases | goldens | base index +1 fails | HELD |
| organ/b3_key_alloc_tables.rs:18 | order and gain table offsets | goldens with v1.66 and v1.68 files; new hint test | order +1 and hint +4 fail | HELD |
| organ/b3_key_alloc_tests.rs:184 | golden script from ARM, same with v1.68 | regenerated 1537/1794/1794 equal; ran with v1.68 file | delay, gate etc. fail | HELD |
| organ/b3_key_taper.rs:27 | UNIT 127*2^-19 | image table vs captured weights; my ARM sweep uses all nine footages. The LLE s8 part not re-run | x1.001 fails | HELD |
| organ/b3_key_taper.rs:34 | offsets; pointer at 0xC00227A8 | from_code; new pointer test | offset +4 fails; pointer +4 fails | CHECK FIXED |
| organ/b3_keys.rs:8 | no velocity (negative) | arm_b3_alloc_oracle seeds use velocities 1..127 | velocity-dependent model rejected by the tool | HELD |
| organ/b3_keys.rs:14 | 44 captured gains | old test compared a committed capture CSV; new: first-write weights computed from the image tables | index +1 and one gain +2e-4 fail | CHECK FIXED |
| organ/b3_keys.rs:30 | A_CAPTURED_WHEELS (reference to :14) | same test iterates it | same | CHECK FIXED |
| organ/b3_keys.rs:38 | fold_wheel 12..88 | holds for the 24 captured keys (organ_b3_keys check on a fresh capture: 24 keys match); ARM folds up to 90 for 28 upper key/footage pairs; new test; doc narrowed | top 76 fails | RETAGGED ASSUMED (other keys) |
| organ/b3_keys.rs:51 | KEY_NOTES | derived CSV; organ_b3_keys check | 57->58 fails | HELD |
| organ/b3_keys.rs:62 | KEY_W entries are captured writes | fresh arm_zone_capture + organ_b3_keys check: ok; image taper test | one value +0.001 fails | HELD |
| organ/b3_keys.rs:132 | key_footage_weights: VERIFIED at captured keys | reference to KEY_W | see :62 | HELD |
| organ/b3_keys.rs:141 | ALL_KEYS_W derived from KEY_W | reference, not a claim of its own | see :62 | HELD |
| organ/b3_perc_fw.rs:19 | ring index vs DM 0x95501 | fresh ARM capture of keys 21..108, both harmonics: 0 mismatches | FIRST_KEY 23 fails | HELD |
| organ/b3_perc_fw.rs:33 | coefficient block | old tests checked ratios only; new hash of ARM edit words | level word, boost word mutations fail | CHECK FIXED |
| organ/b3_perc_fw.rs:35 | 0xB44C0 = 0.7 Normal only, Soft 1.0 | ARM capture confirms; processor ratio test | 0.75 fails | HELD |
| organ/b3_perc_fw.rs:39 | roles verified on processor | perc_env_oracle | be poke and charge mutations fail | HELD |
| organ/b3_perc_response.rs:19 | response table | perc_response_oracle; full table regenerated (equal to 1e-5) | row 36 +2% fails | HELD |
| organ/b3_perc_response.rs:75 | partial skips dry dip | b44c0 oracle test + the_partial_skips_the_dry_dip | x0.7 fails | HELD |
| organ/b3_perc_weights.rs:27 | UNIT | image table vs captured weights | x1.001 fails | HELD |
| organ/b3_perc_weights.rs:34 | only keys 24..102 / 21..95 write a word | FIRMWARE CONTRADICTS: every key 21..108 writes a folded word | n/a | VALUE WRONG (retagged ASSUMED; behaviour unchanged) |
| organ/b3_perc_weights.rs:41 | offsets | from_code with v1.66/v1.68 | offset +4 fails | HELD |
| organ/b3_scanner.rs:20 | literals and +0x368 | new hinted-offset test; arm mode of organ_b3_scanner: 30/30 words each type | hint +4 fails | CHECK FIXED |
| organ/b3_scanner.rs:25 | BLOCK, 30 words | tool arm run; scanner golden regenerated equal | BLOCK mutation fails | HELD |
| organ/b3_scanner.rs:31 | switch*mute smoothed (listing) | golden did not depend on the mute; new product test | mute address +1 fails | CHECK FIXED |
| organ/b3_scanner.rs:34 | ENABLE_ON 0x3F7FFFFE | cited doc section did not exist; now reads the ARM handler literals (cited disassembly) | 0x3F7FFFFF fails | CHECK FIXED |
| organ/b3_scanner.rs:38 | chorus dry 0x599999 | scanner golden | 0x400000 fails | HELD |
| organ/b3_scanner.rs:44 | words of 0xC00CA950 | golden + arm tool | tap address +1 fails | HELD |
| organ/b3_scanner.rs:107 | words() vs routine | golden | BLOCK/taps mutations fail | HELD |
| organ/b3_scanner.rs:131 | type order V1..C3 | old test compared our enum with itself; new check of dry gain/taps per mode from the file. Label of each depth is the manual/decoder's | V1<->C1 swap fails | CHECK FIXED |
| organ/b3_scanner_tests.rs:5 | oracle hashes | regenerated with sharc-chain: identical | BLOCK/enable mutations fail | HELD |
| organ/b3_source_tests.rs:203 | VERIFIED negative on an engine render | only compares our engine: comment reworded | n/a | CHECK FIXED (claim moved to b3_keys.rs:8) |
| organ/b3_voice_pool.rs:12 | DM addresses | ARM goldens | GEN_BASE, OUT_BUS, WINDOW mutations fail (G_WORD not mutated on its own) | HELD |
| organ/b3_voice_pool.rs:26 | trigger bus and level | ARM golden with percussion | both fail | HELD |
| organ/b3_weights.rs:24 | DRY_GAIN 1.0 | boot log regenerated with arm_bulk_tables (3 writes of 1.0); new image test | 0.7 fails | CHECK FIXED |
| organ/b3_weights.rs:342 | comment 'VERIFIED rows' | reference, word removed | n/a | not a claim |
| organ/b3_wheel_law.rs:34 | 79 slots | arm_b3_wheel_law verify (count 79) + law test | SLOTS 78 (old test silently skipped on load error; fixed) fails | CHECK FIXED |
| organ/b3_wheel_law.rs:39 | slot 0 = wheel 12 | new C4 slot test (ARM positions); the 'keydown' tool command crashes | FIRST_WHEEL 13 fails | CHECK FIXED |
| organ/b3_wheel_law.rs:44 | Vintage1 reach 12 | arm_b3_wheel_law verify: 0 differing words; Rust constants via leak goldens | 11 fails | HELD |
| organ/b3_wheel_law.rs:47 | shift 14 | arm_b3_wheel_law verify: 0 differing words; Rust constants via leak goldens | 15 fails | HELD |
| organ/b3_wheel_law.rs:49 | shift 12 | arm_b3_wheel_law verify: 0 differing words; Rust constants via leak goldens | 13 fails | HELD |
| organ/b3_wheel_law.rs:55 | offsets in both versions | arm_b3_wheel_law locate: v1.66 and v1.68; law test (fixed to fail on load error) | offset +4 fails after the fix (passed before) | CHECK FIXED |
| organ/b3_wheels.rs:21 | PHASE_INC = image words | new image test | +1 fails | CHECK FIXED |
| organ/b3_wheels.rs:21 | 81 fitted ring frequencies to 2.5e-11 | organ_b3_gen.py scan fails in sharc-chain (bad address) | not run | RETAGGED EMPIRICAL |
| organ/b3_wheels.rs:31 | FINE_WORD image value | new image test | +1 fails | CHECK FIXED |
| organ/b3_wheels.rs:40 | ARM_FINE_WORD | organ_bank_ref defaults: 0x3fa02a00; new read of the ARM table | +256 fails | CHECK FIXED |
| organ/b3_wheels.rs:48 | 2 frames per call | new processor period test | 1.0 fails | CHECK FIXED |
| organ/b3_wheels.rs:61 | AMP_T1 and reconstruction 4.2e-3 | new comparison with image tables (T1..T3) | harmonic x1.5 fails | CHECK FIXED |
| organ/b3_wheels.rs:107 | firmware note pitch | inputs pinned (image, ARM table); frame rate literal belongs to another file, not re-checked | fine word and inc mutations fail | HELD |
| organ/b3_wheels.rs:123 | anchor / frame rate and fine word | same | same | HELD |
| organ/b3_wheels.rs:124 | ladder ratios | image PHASE_INC test | +1 fails | HELD |
| organ/b3_wheels.rs:370 | test comment amplitudes | reference to :61 | see :61 | not a claim |

#### Not checked
- Equality with the deleted tracked files (image.rs:17/360) and the 2,834 / 1,898 delta counts (image.rs:86).
- KEEP ranges() over the old oracle image (image.rs:53).
- The 4696-call (exec.rs:4) and 300-call (exec.rs:52) figures; Python VM vs sharc trace (f40.rs:3).
- tests_pin values against commit 2ee2f4a0c.
- One ARM key-up run of research s12 (state.rs:178, retagged).
- 81-frequency fit (wheels.rs:21, tool broken). Keys outside 24..=108 for the fold claims. ARM global 0xC05415E4 value.
- LLE weights at keys 60/72/84 (key_taper.rs:27, research s8). FIRMWARE_FRAME_RATE_HZ itself (other file).
- bass-chord-goldens.csv, bass-gen-weights.csv not regenerated by their tools.

#### Findings
1. Percussion window: the ARM (v1.66, arm_organ_perc.py --settle 300, keys 21..108) writes a word for every key and both harmonics, at key-24[+7] folded by octaves into 0..78, value = table byte * 127/2^19 (key 96, 3rd: 0x95284, byte 66). b3_perc_weights::weight() returns 0 and b3_perc_response returns gain 0 outside 0..78 (keys <24, >102 2nd, >95 3rd; after octave shift); B3Keys (B3 stage) drops 3rd for keys >=96. Default on with an OS file, so fixing it changes default sound: not changed. organ-percussion-path.md says "no window word" (research doc not edited).
2. fold_wheel folds at 88, the ARM B3 key-down keeps window slots to 78 (wheel 90): 28 (key, footage) pairs in b3-fw-keys.csv (5 1/3' and 2 2/3' upward) sound an octave below the ARM word on the default native weight path (b3_weights.rs). Audible default: not changed.
3. tools/arm_b3_wheel_law.py keydown crashes (min() of empty list: High and Normal no longer differ); tools/organ_b3_gen.py scan fails in sharc-chain with "bad address".
4. b3_wheel_law real-file test skipped silently on a load error (fixed). Several goldens never reached the claimed branch (B3 gt, clip, top wheel, mute word, Farfisa row executor); fixed.
5. tools/arm_bass_alloc_oracle.py --drawbars: the ARM also rewrites on an edit that moves nothing; the Rust port skips it (same words).

#### Follow-up on branch fix/b3-fw-fold-and-perc
- organ/b3_perc_weights.rs:34 (VALUE WRONG) is fixed: VERIFIED on ring_word, checked by every_key_writes_the_word_the_arm_writes and every_key_sends_the_weight_the_arm_sends; both fail without the fix.
- organ/b3_keys.rs:38 (fold_wheel) is fixed: VERIFIED TOP_WHEEL = 90, checked by fold_matches_the_arm_positions_of_every_key_and_footage (765 pairs); fails at 88.

## Table: Organ, other files

| File:line | Item | Check | Mutation result | Verdict |
|---|---|---|---|---|
| organ/drawbar.rs:7 | DRAWBAR_OFFSETS | CSV rows; regenerated byte-identical with arm_organ_weights keymap; verify all 128 notes | 36->35: wheel-map tests fail | HELD |
| organ/drawbar.rs:26 | FIRMWARE_DRAWBAR_CURVE | image table test; arm_bank run prints same | 13->14: fails | HELD |
| organ/drawbar.rs:26 | Pipe wheel words linear in the curve | arm_organ_weights verify, 128 notes all match (run) | curve mutation above; tool compares its own model | HELD |
| organ/drawbar.rs:55 | foldback to wheel 0..90 | regenerated key-wheel map | threshold -1: fails | HELD |
| organ/farfisa_fw/image.rs:1 | image/rows equal former files | update-file fingerprint test | KEEP, END, ROWS, WORDS, delta each mutated: fails | HELD |
| organ/farfisa_fw/image.rs:28 | ENTRY/END bounds | 957 rows fingerprint | END 2EF5->2EE0 fails (a 1-word change is not seen: trailing word) | HELD |
| organ/farfisa_fw/image.rs:35 | KEEP DM ranges | 802 words fingerprint | base 27E0->27F0 fails (shrinking the zero tail is not seen) | HELD |
| organ/farfisa_fw/image.rs:46 | install delta CSV | regenerated 0 differing lines from ARM capture + sharc-chain (48 words incl. 2 clears, 10 registers) | one CSV digit changed: fails | HELD |
| organ/farfisa_fw/image.rs:53 | ROWS 957 / WORDS 802, same in 1.66 and 1.68 | test run with both update files; v1.60-1.67 identity not repeated, now worded EMPIRICAL | 956 / 801: fail | HELD |
| organ/farfisa_fw/image.rs:223 | test doc: fingerprints | update-file fingerprint test | KEEP, END, ROWS, WORDS, delta each mutated: fails | HELD |
| organ/farfisa_fw/mod.rs:25 | PRESET I0/I1 | golden regenerated identical; native vs interpreter | I1 changed: 4 native tests fail | HELD |
| organ/farfisa_fw/mod.rs:27 | RING addresses, 98 words | same | frame 1 address +2: native tests fail; RING_LEN 96: does not compile | HELD |
| organ/farfisa_fw/mod.rs:30 | WEIGHT_OFFSETS first three | was own literal; now captured positions (model 2 capture regenerated, 75 rows identical) | 0xD0->0xD2: new test fails | CHECK FIXED |
| organ/farfisa_fw/mod.rs:30 | fourth offset 0x135 | LLE probe, keys 24/60/89 | 0x135->0x136: synthetic test fails (own); firmware side is the LLE run | HELD |
| organ/farfisa_fw/mod.rs:37 | NINTH_TAB_LAST_KEY = 90 | LLE probe: key 90 is not written, 89 is; 0xD0 stops at 96 | new tests; 89->90 and 96->97 fail | VALUE WRONG, fixed (opt-in path only) |
| organ/farfisa_fw/mod.rs:43 | KEY_WEIGHT 1/48 and BIAS | oracle goldens; model 2 capture gives 3CAAAA80 / BC1D5580 | each mutated: golden fails | HELD |
| organ/farfisa_fw/mod.rs:43 | "the words the ARM writes" for chords | LLE: 1/56, 1/64, 1/72 for 2-4 keys | n/a | claim narrowed to one key (comment fixed; engine not changed) |
| organ/farfisa_fw/mod.rs:46 | LATTICE_FLAG | flag1 golden regenerated identical | +2: golden fails | HELD |
| organ/farfisa_fw/mod.rs:192 | test comment: flag 0 golden | golden regenerated with sharc-chain, identical | weight/bias mutations fail it | HELD |
| organ/farfisa_fw/mod.rs:208 | test comment: flag 1 golden | same, identical | LATTICE_FLAG mutation fails it | HELD |
| organ/farfisa_fw/native/chains.rs:40 | two lattice tables, 4/5 sections | native vs interpreter + oracle fingerprints | 5->4: fails | HELD |
| organ/farfisa_fw/native/chains.rs:51 | chain outputs reload as 32 bit | same | store address changed: fails (the 40-bit loss itself not mutated separately) | HELD |
| organ/farfisa_fw/native/lane.rs:1 | exact 40 bit lane ops | same | add->sub: fails | HELD |
| organ/farfisa_fw/native/lane.rs:15 | window BASE/LEN | same | BASE -2: fails | HELD |
| organ/farfisa_fw/native/mix.rs:1 | mix structure and addresses | same | DC and BASE mutations fail | HELD |
| organ/farfisa_fw/native/mix.rs:17 | DC 0x3F7F6944 | same | +1: fails | HELD |
| organ/farfisa_fw/native/mod.rs:1 | equations bit identical | native vs interpreter, regenerated goldens | mutations above fail | HELD |
| organ/farfisa_fw/native/mod.rs:37 | WEIGHT_BASE | same | +2: fails | HELD |
| organ/farfisa_fw/native/mod.rs:40 | FLAG_WORD | same | +1: fails | HELD |
| organ/farfisa_fw/native/mod.rs:44 | LAYOUT | same | one value +1: fails | HELD |
| organ/farfisa_fw/native/sums.rs:1 | skipping zero weights is exact | dense-chain test + oracle | skip condition broken: fails (sum-3 order alone is not detected by any test) | HELD |
| organ/farfisa_fw/native/sums.rs:22 | PAIRS | native vs interpreter | 47->46: fails | HELD |
| organ/farfisa_fw/native/sums.rs:29 | RBASE | same | 4->2: fails | HELD |
| organ/farfisa_keys.rs:1 | routine and weights bit exact | goldens (above) | KEY_WEIGHT mutation fails | HELD (wording narrowed to one key) |
| organ/farfisa_keys.rs:28 | MIN_KEY/MAX_KEY 24..108 | only s7 formula; LLE probed 24, 97, 98, 108 | 108->100: no test fails | RETAGGED ASSUMED |
| organ/farfisa_keys.rs:31 | SWELL word 1.5 = open | was no test; new image test; boot log 3F6E0980; LLE CC4=127 on B3 word | 1.5->1.4: fails | CHECK FIXED |
| organ/farfisa_lfo.rs:1 | rate/depth words and LFO law | arm_farfisa_vibrato arm 8/8 ok; golden regenerated equals Rust WANT; organ_farfisa_oracle verify bit exact | rate and depth mutated: fails | HELD |
| organ/farfisa_tabs.rs:31 | TAB_ON 4 | ARM sender run: fingerprint 685a587ac42ea2b0 regenerated | 4->3: fails | HELD |
| organ/farfisa_tabs.rs:34 | TAB_WEIGHT | same | +1: fails | HELD |
| organ/farfisa_tabs.rs:36 | Q23 scale | same | 8388600: fails | HELD |
| organ/farfisa_tabs.rs:39 | BLOCK_AT / INIT_AT in both images | law test run on 1.66 and 1.68 | BLOCK_AT +4 and INIT_AT +4: law test fails | HELD |
| organ/farfisa_tabs.rs:289 | law = ARM words, 14 cases | regenerated by calling 0xC022C6A8 in the emulator | TAB_* and Q23 mutations fail | HELD |
| organ/farfisa_wheels.rs:31 | INC0 | was only python-constant golden / tables tool; new image-word test | mutated +1: fails | CHECK FIXED |
| organ/farfisa_wheels.rs:36 | PHASE_OFFSET | was only python-constant golden / tables tool; new image-word test | mutated +1: fails | CHECK FIXED |
| organ/farfisa_wheels.rs:40 | EDGE_OFFSET | was only python-constant golden / tables tool; new image-word test | mutated -0.66666675: fails | CHECK FIXED |
| organ/farfisa_wheels.rs:45 | SLOPE0 | was only python-constant golden / tables tool; new image-word test | mutated -1327.1676: fails | CHECK FIXED |
| organ/farfisa_wheels.rs:228 | test comment: oracle stream words | new image test covers inc words | INC0 +6: steps_follow fails | HELD |
| organ/firmware_bank.rs:17 | TABLE_LEN 4096 | sharc-bank compare 29440 words 0 mismatches; image x table guard | 2048: golden and pipe2 tests fail | HELD |
| organ/firmware_bank.rs:23 | INDEX_SHIFT | golden regenerated identical; oracle compare | 21: fails | HELD |
| organ/firmware_bank.rs:28 | X_HARMONIC_DB and phase origin | image table (pipe2 load guard 1e-6); table tool fit 7.8e-8 | -19.001: fails | HELD |
| organ/firmware_bank.rs:61 | fracmul SSFR | oracle compare; golden | rounding removed: fails | HELD |
| organ/firmware_bank.rs:70 | phase_step relation f = fs*step/2^32 | oracle index = phase>>20 over 4096 entries | 2^31: only own-formula test fails; relation rests on INDEX_SHIFT row | HELD |
| organ/firmware_bank.rs:77 | DEFAULT_TUNE_WORD | was own literal; new image test DM C27C5 | +1: fails | CHECK FIXED |
| organ/firmware_bank.rs:83 | cycles_per_frame | fracmul oracle compare | divisor changed: fails | HELD |
| organ/firmware_bank.rs:93 | ARM_DEFAULT_TUNE_WORD | new ARM table test; organ_bank_ref defaults | +0x100: fails | CHECK FIXED |
| organ/firmware_bank.rs:113 | implied frame rate within 1 cent | inputs verified by image tests | element word 635300->645300: fails | HELD |
| organ/firmware_bank.rs:247 | set_increment uses fracmul | fracmul verified by oracle | +1: fails | HELD |
| organ/firmware_bank.rs:253 | accumulate before read | oracle-checked golden | read-before-add: fails | HELD |
| organ/globals.rs:10 | rotor_choices speeds | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/globals.rs:28 | rotor_choices speeds | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/lane_mix.rs:10 | FIRMWARE_FRAME_RATE_HZ | was derived checks; new ARM literal test (fs, fs/2, 2fs) | 43402.4: fails | CHECK FIXED |
| organ/lane_mix.rs:36 | gains_for level 1 vs others | arm_bank levels 0,1,2,3 run | branch swapped: fails | HELD |
| organ/lane_mix.rs:94 | post-update values used (sentinel-word run) | organ_oracle_audio verify now checks the first 64 frames: post-update 1.6e-6, pre-update 4.7e-2; pytest for the tool | tool model made pre-update: verify exits 1; Rust pre-update: step test fails | CHECK FIXED |
| organ/level_velocity_tests.rs:1 | no velocity in organ weights | ARM runs only; no check compares them with firmware | engine level scaled by velocity: test fails | RETAGGED EMPIRICAL |
| organ/mod.rs:262 | detuned table selection, default off | arm_bank levels 0..3; detune table image test; bl image test | default true: 4 tests fail | HELD |
| organ/output_level.rs:1 | table rows swell / layer level | boot words, LLE, oracle | covered by rows 38-61 mutations | HELD |
| organ/output_level.rs:38 | SWELL_DEFAULT 100 -> 3F1EB100 | boot log and LLE 0x95FD1 regenerated | 99: fails | HELD |
| organ/output_level.rs:45 | swell_word law and 127 branch | LLE CC4=127 word now asserted exactly (3F7FFFFE); boot word | 127 branch 7FFFFE: fails | CHECK FIXED |
| organ/output_level.rs:61 | layer level squared | LLE B3 Chords writes 3F81874A = 1.6*(101/127)^2 | cubed: fails | HELD |
| organ/output_level.rs:92 | lane VERIFIED within 0.05 dB (tag is EMPIRICAL K) | lle_golden re-run: -29.34 dBFS, -33.49 with swell word | VOX_BUS_GAIN and LLE figure mutated: own tests fail | HELD |
| organ/output_level.rs:109 | ORGAN_CHAIN_GAIN_WORD 1.6 | arm_master_level layer run; LLE msgs | 1.5: fails | HELD |
| organ/output_level.rs:120 | ORGAN_SECOND_GAIN_WORD 1.3 | LLE msgs B2FF0=3FA66666 on 4 programs; the other 2 programs, piano programs and sharc-sys RMS retagged EMPIRICAL | 1.2: fails | HELD |
| organ/output_level.rs:133 | chain bus gain product | new image test: FX DM B651A equals FX_MASTER_GAIN_WORD; other two words from the LLE | FX word +1 and factor dropped: fail | CHECK FIXED |
| organ/output_level.rs:145 | swell 0.6199 boot / 1.0 at CC4=127 | LLE probe 0xB44CD re-run | chain swell replaced by 1.0: 3 tests fail | HELD |
| organ/output_level.rs:145 | lane rise 3.94 dB, native within 0.02 dB | no command in tree; not re-run | none | RETAGGED EMPIRICAL |
| organ/output_level.rs:351 | test comment: boot word | boot log/LLE | SWELL_DEFAULT mutation fails it | HELD |
| organ/output_level.rs:514 | test comment: capture words | LLE re-run shows both words | 1.6/1.3 mutations fail it | HELD |
| organ/percussion_fw_env.rs:13 | CHARGE and roles | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:17 | DECAY_SLOW | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:19 | DECAY_FAST | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:21 | LEVEL_NORMAL | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:23 | LEVEL_FAST | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:25 | LEVEL_SOFT | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:27 | LEVEL_FAST_SOFT | words equal arm_organ_perc run; new test pins constants to perc_block (the level words had none) | 1 LSB: new test fails | CHECK FIXED |
| organ/percussion_fw_env.rs:29 | SOFT_WORD_GAIN 1.4473 | oracle test b44eb (tolerance 0.015) | 1.47: fails | HELD |
| organ/percussion_fw_env.rs:172 | test comment: squared law, times | only own constants before; new oracle test: e=0.5 gives 0.25 | e*e*e in gain_of (used by the engine): oracle test fails; e*e->e: law test fails | CHECK FIXED |
| organ/percussion_fw_gain.rs:14 | 0.7 = 0x3F333332 | was own literal (0.7f32 is ..333); new test vs ARM word | 0.71: fails | CHECK FIXED |
| organ/percussion_fw_gain.rs:30 | percussion B3 only | arm_perc_models run: 0 words differ on Vox/Farfisa/Pipe/Bass | B3 Bass allowed: fails | HELD |
| organ/percussion_fw_gain.rs:43 | Soft ends with 1.0 | arm_organ_perc run (edits); program recall retagged EMPIRICAL | logic inverted: fails | HELD |
| organ/pipe2_wave.rs:19 | WAVE_DM | image load on 1.66 and 1.68 | +2: fails | HELD |
| organ/pipe2_wave.rs:23 | X_GUARD covers 7.8e-8 | same | 5e-8: fails | HELD |
| organ/pipe_lines.rs:161 | weights unit (test comment) | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/pipe_steps.rs:22 | TUNE_CENTRE | arm_fine_tune 0 mismatches; new assert vs ARM word | +1: fails | CHECK FIXED |
| organ/pipe_steps.rs:27 | OFFSETS; same content both images; equals CSV | 1.66 and 1.68 runs; CSV compared to image: equal | offset +4: fails | HELD |
| organ/rotary.rs:1 | crossover 800 Hz literal and balance names | new image test in types.rs (bank0_CODE, not ARM0); that the literal is the crossover is ASSUMED | 801 Hz / 65:35: fails | CHECK FIXED |
| organ/rotary.rs:104 | rotor_arm / rotor_choices | no own check; points at another tag | not mutated here (see the referenced row) | reference (holds) |
| organ/rotor_arm.rs:1 | speeds 0.80/7.0/0.73/6.4 | arm_leslie_speeds run; choices CSV regenerated from the ARM code | horn slow mutated: fails | HELD |
| organ/rotor_arm.rs:1 | ramp steps, 104 / 567 updates | lle_engine_run speed words after CC108: 105 horn / 568 rotor values, endpoints equal the literals | HORN up 0.0595 and ROTOR down mutated: fail | HELD |
| organ/rotor_arm.rs:1 | period 240, 4-tick walk, 21 entries, 10.5 ms | new image test (adds #240); tick-wheel run; LLE spacing 227.9 passes = 10.5 ms; peek 21 entries | each constant mutated: fails | CHECK FIXED |
| organ/rotor_arm.rs:23 | TICK_HZ and PERIOD_TICKS | new image test: literal 24000 passed to timer set-up 0xC005019C; PRD34=1000 run; 24 MHz clock tagged ASSUMED | 24001: fails | CHECK FIXED |
| organ/rotor_arm.rs:25 | PERIOD_TICKS | new image test decodes adds #240 | 241: fails | CHECK FIXED |
| organ/rotor_arm.rs:27 | WALK_TICKS 4 | arm_tick_probe wheel: 128/512 slots, gap 4; LLE 252 tick spacing | 5: update test fails (252 confirmed by LLE) | HELD |
| organ/rotor_arm.rs:29 | LIST_ENTRIES 21 | LLE peek 21 (B3 program); tag now states 20 with Farfisa II | 20: update test fails | HELD |
| organ/rotor_arm.rs:71 | FOLLOW_HALF | new image test: double at 0x118320 | last digit mutated: fails | CHECK FIXED |
| organ/rotor_arm.rs:78 | speed_words | arm_leslie_speeds and LLE words equal the test literals | divisor mutated: fails | HELD |
| organ/rotor_choices.rs:17 | HORN_SLOW | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:20 | HORN_FAST | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:22 | ROTOR_SLOW | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:24 | ROTOR_FAST | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:26 | HORN_STEP | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:29 | ROTOR_UP | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_choices.rs:32 | ROTOR_DOWN | CSV regenerated with arm_leslie_settings (same values) | one value mutated: fails | HELD |
| organ/rotor_stop.rs:13 | labels | tool run; new image test | label changed: fails | CHECK FIXED |
| organ/rotor_stop.rs:28 | angle units | tool run; new image test | -1 unit: fails | CHECK FIXED |
| organ/rotor_stop.rs:35 | STOP_ANGLE_UNITS | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/scanner.rs:70 | apply passes vibrato enable to the bank | new image test: bl 0xC022D9F0 at both sites (in vibrato_link) | pipe_bank_vibrato forced false: scanner tests fail | CHECK FIXED |
| organ/tonewheel.rs:1 | firmware_bank / organ-model-paths | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/tonewheel.rs:129 | steady state equals oracle mix | organ_oracle_audio verify 1.6e-5 / 1.8e-5; mix golden regenerated identical | lane matrix mutated: fails | HELD |
| organ/types.rs:82 | model values 0..5 | was nothing; new test vs organ-model-paths.csv (regenerated identical) | Vox=2: fails | CHECK FIXED |
| organ/types.rs:97 | default tone source per model | same test | Pipe2->Vox: fails | CHECK FIXED |
| organ/types.rs:97 | generator 0x121BBE VERIFIED | organ_b3_gen.py scan on sharc-chain (136 fits); new test PHASE_INC = DM 0x95172 | ladder word +1: fails | HELD |
| organ/types.rs:117 | organ-model-paths (same test as :97) | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/types.rs:130 | firmware bank algorithm (firmware_bank rows) | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/types.rs:143 | B3 ladder verified to 2.5e-11 | scan re-run: max rel err 2.5e-11 (floor 5.9e-7); PHASE_INC equals the image (new test) | ladder word +1: fails | HELD |
| organ/vibrato_bank.rs:14 | WHEEL0_MIDI 24 | arm_organ_weights verify 128 notes | 25: A4 ladder test fails | HELD |
| organ/vibrato_bank.rs:21 | A4 within 0.35 cent | frame rate and tune word image tests | 440.3: fails | HELD |
| organ/vibrato_bank.rs:28 | Fine Tune range | new image test of table ends | 383: fails | CHECK FIXED |
| organ/vibrato_bank.rs:28 | menu index law | arm_fine_tune run 0 mismatches | TUNE_CENTRE row | HELD |
| organ/vibrato_bank.rs:38 | GAINS_EXACT | arm_bank run | one gain mutated: fails | HELD |
| organ/vibrato_bank.rs:44 | GAINS_DETUNED | arm_bank run | mutated: fails | HELD |
| organ/vibrato_bank.rs:49 | DETUNE_CENTS | CSV equals image; new image test | one element: fails | HELD |
| organ/vibrato_bank.rs:49 | vibrato-enable switches it | bl image test | see scanner | CHECK FIXED |
| organ/vibrato_bank.rs:86 | exact table 12-TET within 0.055 cent | was no firmware assert; new image assert at 0.056 | 100.01 cent step in the assert: fails | CHECK FIXED |
| organ/vibrato_bank.rs:105 | BANK_WHEELS 92 | oracle verify and mix golden | 93: tests fail; 91 does not compile | HELD |
| organ/vibrato_bank.rs:113 | gain_value /2^23 | captured 3F7FFFFE in boot log | divisor mutated: fails | HELD |
| organ/vibrato_bank.rs:123 | lane matrix | oracle verify; golden regenerated | g7/g8 swap: fails | HELD |
| organ/vibrato_bank.rs:137 | copy weights arithmetic | follows lane matrix | matrix row duplicated: fails | HELD |
| organ/vibrato_bank.rs:149 | SMOOTH_KEEP | was none; new image test (image word is 1 ulp under 0.99f32, comment fixed) | 0.98: fails | CHECK FIXED |
| organ/vibrato_link.rs:9 | level 1 detuned, 0/2/3 exact | arm_bank levels 0..3 run | >=1: fails | HELD |
| organ/vibrato_link.rs:27 | ARM passes (value==1) byte | bl image test plus new image test of the (value==1) store | DETUNED=2: fails | CHECK FIXED |
| organ/vibrato_link.rs:46 | SMOOTH_KEEP | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/vox_bank.rs:1 | structure bit exact | organ_post_oracle verify 0 differences; golden regenerated | asym range mutated: golden fails | HELD |
| organ/vox_bank.rs:28 | RATE_BASE | new image test | +1: fails | CHECK FIXED |
| organ/vox_bank.rs:28 | LFO_STEP | new literal-in-routine test | +1: fails | CHECK FIXED |
| organ/vox_bank.rs:32 | LFO_STEP | new literal-in-routine test | +1: fails | CHECK FIXED |
| organ/vox_bank.rs:35 | COEF_BASE | new image test (max err 1.8e-6 recorded) | 128.801: fails | CHECK FIXED |
| organ/vox_bank.rs:37 | ASYM_NOTES | oracle-verified golden | 13..48: fails | HELD |
| organ/vox_bank.rs:94 | frame rate | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/vox_data.rs:1 | 169 words equal former file | fingerprint test on update file | address mutated: fails | HELD |
| organ/vox_data.rs:23 | DM addresses | same; organ_vox_image check run | LFO and NOTE_PHASES moved: fail | HELD |
| organ/vox_data.rs:43 | BUCKET_COUNT 12 | same | 11: fails (13 would not be seen) | HELD |
| organ/vox_data.rs:220 | test comment: FNV | same | address mutations fail it | HELD |
| organ/vox_keys.rs:1 | no velocity | ARM run only | gain applied in vox_layer: fails | RETAGGED EMPIRICAL |
| organ/vox_keys.rs:9 | SLOT_OFFSETS | flags CSV regenerated identical | one offset: fails | HELD |
| organ/vox_keys.rs:17 | DEFAULT_SLOTS | was unused by any assert; new assert lit == DEFAULT_SLOTS | 10->11: fails | CHECK FIXED |
| organ/vox_keys.rs:25 | SLOT_LEVEL | capture value 3E7D70A0 regenerated | mutated: fails | HELD |
| organ/vox_keys.rs:36 | DRAWBAR_LEVEL_FIXED | new ARM table test; tool run | one entry +1: fails | CHECK FIXED |
| organ/vox_keys.rs:46 | DRAWBAR_SLOTS | new ARM jump-table test; tool run | slot dropped: fails | CHECK FIXED |
| organ/vox_layer.rs:16 | VOX_DEPTHS | new ARM literal test | one depth +1: fails | CHECK FIXED |
| organ/vox_layer.rs:25 | V1..V3 = types 0..2 | literal order verified by image test; new V1 assert | V1->depth 1: fails | CHECK FIXED |
| organ/vox_layer.rs:55 | no velocity (reference) | ARM run only | velocity gain applied: our tests fail | RETAGGED EMPIRICAL |
| organ/vox_layer.rs:257 | LLE lane level | constant now -29.34 as lle_golden gives it (swell word 1.0); test removes the baked swell word | -29.45: fails | CHECK FIXED |
| organ/vox_layer.rs:300 | test comment: no velocity | ARM run only | velocity gain applied: fails | RETAGGED EMPIRICAL |
| organ/vox_output.rs:24 | OUTPUT_SCALE | was no firmware check; new literal-in-routine test | mutated: fails | CHECK FIXED |
| organ/vox_output.rs:26 | GAIN_STEP | same | mutated: fails | CHECK FIXED |
| organ/vox_output.rs:28 | GAIN_TARGETS install state | model 1 ARM install re-run: DM 95FC6=1.0, 95FC7=0 | 0.1: fails | HELD |
| organ/vox_output.rs:32 | TONE_TARGETS | was copy of itself; new literal-pool decode test | one entry +1: fails | CHECK FIXED |
| organ/vox_output.rs:54 | SECTIONS | existing image test, ran on 1.66 and 1.68 | 1 LSB: fails | HELD |
| organ/vox_queue.rs:1 | queue order and ticks | arm_vox_queue verify 127/127; new test hashes predict() for all combos x 128 notes | lead count changed: fails | CHECK FIXED |
| organ/vox_sines.rs:140 | bucket closed form | organ_vox_image check; image bucket test | mapping shifted: fails | HELD |
| organ/vox_source.rs:1 | vox_keys (weights against capture) | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/vox_source.rs:18 | OUTPUT_LEVEL 0.61989 | boot log 3F1EB100; bisection history retagged EMPIRICAL | 0.621: fails | HELD |
| organ/vox_source.rs:27 | weights act instantly | organ_post_oracle verify (no smoothing) | one-call delay: fails | HELD |
| organ/vox_timeline.rs:14 | 24 kHz tick, delays | arm_tick_probe keydelay json regenerated identical; arm_vox_timing sweep run | 1/23000: fails | HELD |
| organ/vox_timeline.rs:35 | on_delay slots 0,2,5,10 | no test reached on_delay; new test vs captured ticks | 17->18: fails | CHECK FIXED |
| organ/vox_timeline.rs:50 | off_delay | same | 7->8: fails | CHECK FIXED |
| organ/vox_timeline.rs:72 | vox_queue | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/weight_state.rs:10 | MIDI path ignores velocity | ARM runs only (keydown-zones s4) | none possible against firmware in the tree | RETAGGED EMPIRICAL |
| organ/weight_tests.rs:11 | frame rate | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/weights.rs:23 | WEIGHT_SCALE | verify 128 notes; curve CSV regenerated | divisor mutated: fails | HELD |
| organ/weights.rs:29 | UNIT_WEIGHT | curve CSV regenerated identical | 1009: fails | HELD |
| organ/weights.rs:34 | velocity gain 2032/1008 | LLE re-run at velocity 30 and 100: 127*2032 and 22*2032; other drawbar words retagged EMPIRICAL | 2030: own-formula test fails | HELD |
| organ/weights.rs:47 | A_KEY_DOWN_BITS | was none; ARM script run shows it; new pin | +1: fails | CHECK FIXED |
| organ/weights.rs:51 | A_UPDATE_BITS | same | +1: fails | CHECK FIXED |
| organ/weights.rs:70 | frame rate | no own check; points at another tag | not mutated here (see the referenced row) | reference, not a claim |
| organ/types.rs:38 (added here) | 800 Hz literal | new image test | 801: fails | CHECK FIXED |
| organ/types.rs:41 (added here) | balance names | new image test | 65/35: fails | CHECK FIXED |
| organ/b3_bass_gen.rs:14 | computed words equal 935 captured T words | organ_bass_gen.py capture re-run on v1.66: 935 words, hash equals the test; test run with 1.66 and 1.68 files. A v1.68 capture is not possible with this tool: wording changed | WHEEL_BELOW_NOTE 11 and FIRST_NOTE 35: fail | CHECK FIXED |
| organ/b3_bass_gen.rs:24 | words below the table are zero | new image test | address shifted: fails | CHECK FIXED |
| organ/b3_bass_gen.rs:29 | wheel = note - 12 | captured-words test | 11: fails | HELD |
| organ/rotor_arm.rs:14(new in PR 1616) | list walker, LLE run | covered by rotor_arm.rs:1 and :27/:29 rows | see those rows | reference (holds) |

#### Not checked
No row is left VERIFIED without a run, a mutation and a firmware comparison. Claims whose run was not repeated are tagged EMPIRICAL in the source: B3 swell lane figures; 1.3 word on three programs and the sharc-sys RMS; program recall with Soft percussion; velocity gain for drawbar words 3, 13, 62; Vox gain-word bisection; PNO image identity v1.60-1.67; the velocity-negative claims. MIN_KEY/MAX_KEY are ASSUMED. TICK_HZ: the 24 MHz clock is ASSUMED. B3 bass generator words: no separate v1.68 capture.

#### Findings
1. Farfisa (opt-in): ARM writes +0xD0 up to key 96 and +0x135 up to key 89; the stage wrote further. Fixed.
2. Farfisa: the LLE lowers key weights with more keys (1/48, 1/56, 1/64, 1/72); stage keeps 1/48. Not fixed.
3. lle_golden no longer keeps the boot swell word: Vox lane -29.34 dBFS where -33.45 was recorded; test now pins -29.34.
4. Rotor timer list length is program dependent (21 B3 Chords, 20 Farfisa II); the engine uses 21.
5. types.rs named ARM0 for the 800 Hz literal; it is bank0_CODE (fixed in comment and spec).
6. SMOOTH_KEEP and PERC_ON_DRY_GAIN are one ulp above the firmware words (not changed).

## Table: Piano

| File:line | Item | Check | Mutation result | Verdict |
|---|---|---|---|---|
| piano.rs:201 | main voice float = level_q23/2^23 (DM 0x9252A) | arm_piano_load, 4 sounds x vel 30/90: words equal voice_gains test | divisor 2^23 -> 2^22: firmware_velocity_level_is_the_default, harpsichord_touch fail | HELD (excluded file) |
| piano.rs:861 | Touch curve ids 10/11/13 | arm_touch_curves arm-check 27/27; curves_equal_the_image (new) | CURVE_ID, T_HEAVY, default false: curves_equal / touch_layer fail | HELD |
| piano.rs:864 | file Touch bits VERIFIED by recall of every program | 12 of 384 recalls rerun; the full claim was not repeated; piano.rs is do-not-edit, wording unchanged | Light decode -> Medium: recall test fails | REPORT ONLY (narrow to 12 recalls, all 384 EMPIRICAL) |
| piano.rs:928 | pedal-down: same voices and gains as pedal up | arm_piano_pedal Velvet, Bright, Clavinet: level calls identical up/down | flag off in pedal_voices.rs / default false: pedal_voices tests fail | HELD (excluded file) |
| piano.rs:946 | re-strike under pedal: hold word, 44 ms to both pairs, one key-up | arm_piano_keyup --scenario d --skip-spin reproduced | default false: pedal_restrike the_flag_is_on_by_default fails | HELD (excluded file; Rust side is engine logic) |
| piano.rs:950 | kEq gain tables, ARM run | arm_piano_timbre capture: 108/108 cases equal committed JSON; image test on tables | timbre formula x11, table words, default true: matches_the_arm_oracle_cases / image / opt-in tests fail | HELD (excluded file) |
| piano.rs:962 | String Res stroke choice | ARM run with [core+0x2C7] toggled: all 10 level pairs equal string_res_off test (run by scratch script) | default true: gating test fails; level mutations fail string_res_off | HELD (excluded file) |
| piano.rs:980 | SMP ring scale 2.0 per y/8192 (derivation) | sharc-ref post stage scenario (ring = bus*2^-29); shift on oracle pages | ring word /2, OUT_SHIFT 16, default true: ring tests fail | HELD (excluded file) |
| piano/category.rs:9 | type at header offset 12, location runs 0..N-1 | npno_types.py: 38 files, 0 mismatches; new factory_headers test (file data, not firmware) | offset 12 -> 14: fails | CHECK FIXED |
| piano/deemphasis.rs:17 | section 0 words | arm_piano_deemphasis all 38 files; rows_equal_the_image | 1 ulp on row 1: rows_equal fails | CHECK FIXED |
| piano/deemphasis.rs:159 | factory census of rows | census test on the factory bank (our decoder over file data) | DEEMPHASIS_ROW offset 0xB4: census fails | HELD (file census, not a firmware claim) |
| piano/downstream.rs:4 | SMP bus = (y<<17)*gain>>31, bit exact | smp_voice_ref vs sharc-ref, synthetic + Velvet + Bright | OUT_SHIFT 16: bus tests fail | HELD |
| piano/downstream.rs:12 | ASSUMED row citing VERIFIED bus words | - | - | REFERENCE (not a claim of its own) |
| piano/downstream.rs:27 | ASSUMED row citing VERIFIED shift | - | - | REFERENCE (not a claim of its own) |
| piano/downstream.rs:39 | layer law (v/127)^2 and words | arm_layer_level, arm_piano_layer_chain 40/40 | law made linear: layer_chain, lle ratio tests fail | HELD |
| piano/downstream.rs:88 | ring = bus*2^-29 | smp_post_stage.scn on sharc-ref: 0.0968/0.751/0.938 at ISR 10/149/299; new ring_word test | constant /2: ring_word_matches_the_oracle_post_stage fails | CHECK FIXED |
| piano/downstream.rs:94 | ring 2 per y/8192 (derived) | as 88 + oracle pages | ring word, OUT_SHIFT: ring tests fail | HELD |
| piano/downstream.rs:105 | master gain word DM(0xB651A), level 1.0 | fx_input_path smp/pno 5000 passes (-0.18689 / -0.18659); new image test reads DM from FX image | 1 ulp: the_master_gain_word_equals_the_fx_image fails | CHECK FIXED |
| piano/downstream.rs:115 | master level words | arm_master_level run: 127/100/64/0 words equal test | x*x -> x: master_level_word test fails | HELD |
| piano/downstream.rs:128 | DAC words and clip | fx_input_path dac 0.25/0.5/0.6 rerun; new dac_words test | clip word changed: dac_words test fails | CHECK FIXED |
| piano/downstream.rs:283 | layer ratios 0.27832 / 0.03876 "LLE measured" | LLE not rerun; ARM handler run with v=25,67 stores 0.03875/0.27832; comment rewritten to cite that | law linear: fails | CHECK FIXED (cites ARM run; LLE numbers not rerun) |
| piano/ext40.rs:7 | slew = oracle: 58 record cases + 60 updates | all regenerated on sharc-ref: 58/58 and trajectory equal | round-even -> truncate: ext40 + oracle tests fail | HELD |
| piano/ext40.rs:172 | FIX ties and saturation | same regeneration (saturated cases 23, 45) | saturate to MAX: ext40 + multiplier_set fail | HELD |
| piano/ext40.rs:175 | ALL_ONES on out of range | same | same | HELD |
| piano/extra_voice.rs:6 | gain = level_q23/2^23 | arm_piano_load words | gain x1.01: extra_voice tests fail | HELD (excluded file) |
| piano/extra_voice.rs:541 | 2^-29 ring word (reference) | post stage run | ring word /2 fails ring tests | REFERENCE (not a claim of its own) (excluded file) |
| piano/gating.rs:37 | half pedal strike: extra voice = second normal stroke, F15 0.517632 | arm_piano_keyup half: F15 0.517632 | half-pedal condition disabled: a_strike_under_a_half_pedal fails | HELD |
| piano/half_pedal.rs:4 | F16 = table[code+offset]; 15 / 0 / hold | arm_piano_half_pedal 3 sounds; new the_decay_table_follows_the_release_law reads the image table, max 2.214 % at codes 13..83 | REF_CODE 45: fails; MAIN_OFFSET 14: fails | CHECK FIXED |
| piano/half_pedal.rs:17 | main offset 15 | same run | 14: fails | HELD |
| piano/half_pedal.rs:20 | last code 100 (cmp r3,#0x64) | new the_last_code_equals_the_image | 99: fails | CHECK FIXED |
| piano/half_pedal.rs:22 | class 4 writes F16=1.0 | Clavinet run 3/3 | 7: the_clavinet_holds fails | HELD |
| piano/keyup_unit_tests.rs:9 | same hold gain on note and key-up | arm_smp_slew_init capture: DM 0x9252D = 0.25 on and off, F19 = 0.875 on records 81 and 106 | key-up amp x1.1: the test fails | HELD |
| piano/label.rs:10 | 30 of 38 carry size token, equals file name | npno_types.py; new factory_header_sizes test (file data) | XL token changed: fails | CHECK FIXED |
| piano/layer_chain.rs:10 | layer words table | arm_piano_layer_chain: all 40 ok, values equal | layer law linear: the_native_fader test fails | HELD |
| piano/level_q23.rs:8 | 17/17 velocity runs equal level_q23(n) | all Clavinet velocities rerun (80/80 amplitudes, includes the 17); listing 0xC00A1D5C | table floor: many golden tests fail | HELD |
| piano/level_q23.rs:23 | table n=0..60 equals ARM table, 61/61 | new map_equals_the_image_table_and_reduction | floor: fails | CHECK FIXED + claim corrected: image entry 0 is 0x7FFFFF, not 0x800000 (behaviour identical) |
| piano/level_q23.rs:37 | map and octave reduction | same new test simulates the ARM loop over 0..2000 | floor: fails | CHECK FIXED |
| piano/npno_level.rs:20 | two-voice classes; single on 4,7,14,15,16 | arm_piano_load voice counts: 1,2,3,5,6 two; 4,7,14,15,16 one | TWO_VOICE_CLASSES 6->7: voice_gains etc fail | HELD (the "96 of 96" random notes not rerun) |
| piano/npno_level.rs:64 | extra voice classes | same | same | HELD |
| piano/npno_level.rs:114 | rate word F17 (D1383) | arm_smp_slew_init rates: 318,336,294 / 190,178,202 equal test | TABLE 0x3A: rate_table tests fail | HELD |
| piano/npno_level.rs:279 | String Res start levels | ARM level calls: 85482, 205674, 518266, 1012857, 1367712 all equal (scratch hook script) | HELD_POSITION 201: velvet_grand_levels fails | HELD |
| piano/npno_level.rs:328 | String Res off takes second normal stroke | ARM run toggling 0x2C7, 10/10 pairs equal | default/level mutations fail string_res tests | HELD |
| piano/npno_level/fw_facts.rs:32 | job runs only when sound flag non-zero (listing) | ARM probe (flag-0 sounds start no voice); new image test of ldrb/cmp/beq at both addresses | STRING_RES_SOUND_OFFSET +1: the_job_is_skipped fails; flag offset: bytes test fails | CHECK FIXED |
| piano/npno_level/fw_facts.rs:37 | 0x439 = ARM upper key + 1 on ten files | ARM probe held first-1 / first on 13 flag-1 grands and uprights: voice / none; factory test | 0x43A: fails | CHECK FIXED |
| piano/npno_level/fw_facts.rs:41 | 0x5CD signed dB | same 13 runs match the law with the file byte; factory test | 0x5CC: factory bytes test fails | CHECK FIXED |
| piano/npno_level/fw_facts.rs:44 | 0xB5 = ARM row, 38 files | arm_piano_deemphasis all 38 files, plus --patch 2 on two: 0 differ | 0xB4: census fails | HELD |
| piano/npno_level/fw_facts.rs:92 | MAX_TAU 21.475 s at code 100 | arm_piano_release_time --code 100: 21475.03 ms; added to new law test | 20.0: fails | CHECK FIXED |
| piano/npno_level/fw_facts.rs:103 | Dyn Comp words on five classes | arm_piano_dyn_comp_levels: all five sounds equal test | version gate changed: dyn_comp_needs_version_six fails; level mutations fail dyn_comp_levels | HELD |
| piano/npno_level/fw_facts.rs:169 | release law within 2.2 %, field read | release_time codes 13..83 rerun; new test with ARM ms | REF_TAU .046, record field swapped: fail | CHECK FIXED |
| piano/npno_level/fw_facts.rs:218 | shaped code is the per-key table for every class | arm_piano_shaped_release EP1, Wurlitzer, Clavinet ok | code+1: shaped_release tests fail (synthetic) | HELD |
| piano/npno_level/key_up.rs:4 | 70 of 70 F15 words | 31 words (5 sounds x v100..127, BU v1) rerun with arm_piano_keyup, new test; wording narrowed from "70 of 70" | KEY_UP_X 6: key_up_words_by_velocity fails | CHECK FIXED (narrowed) |
| piano/npno_level/key_up.rs:24 | X = 5 in every run | same runs | 6: key-up tests fail | HELD |
| piano/npno_level/key_up.rs:27 | retry step 5 | new retry_step_and_limit_equal_the_image | 6: fails | CHECK FIXED |
| piano/npno_level/key_up.rs:50 | Dyn Comp key-up word law | ARM words for vel 1,40,64,100,127 (both sounds) equal | /3 instead of /2: key_up_under_dyn_comp fails | HELD |
| piano/npno_level/key_up.rs:89 | key-up start position | arm_piano_keyup_select 5 sounds equal test | floor+40: the_first_voice... and factory records fail | HELD |
| piano/npno_level/key_up.rs:202 | Dyn Comp key-up words, 8 velocities | 8 velocities x 4 Dyn Comp x 2 sounds reproduced (20/90/115 by scratch loop; Velvet v115 Dyn Comp off confirmed by arm_piano_keyup, the loop read a different record there) | as above | HELD |
| piano/npno_level/key_up.rs:456 | half pedal key-up F15, 5 points | all 5 rerun: 0.517632, .455861, .410845, .567752, .450625 | mutations of key-up level: half_pedal_key_ups fails | HELD |
| piano/npno_level/rate_table.rs:3 | table words, F17 law | rates run + factory word-law test | TABLE 0x3A: fails | HELD (14,461-stroke count not asserted by number) |
| piano/npno_level/rate_table.rs:19 | loader copies from 0x36 | new table_offset_and_length_equal_the_image | 0x3A: fails | CHECK FIXED |
| piano/npno_level/rate_table.rs:22 | 14 entries, clamp 13 | same new image test | ENTRIES 15: table_offset_and_length fails | CHECK FIXED |
| piano/npno_level/x_law.rs:32 | harpsichord X>>2 | all 8 harpsichord goldens regenerated | >>1: x_law tests fail | HELD |
| piano/npno_level/x_law.rs:130 | Dyn Comp level words, 5 sounds | regenerated, all equal | T table / Dyn mutations: dyn_comp_levels fails | HELD |
| piano/pedal_restrike.rs:12 | pedal lift writes | keyup scenario d reproduced | restrike default: flag test fails | HELD (excluded file) |
| piano/q31_kernel.rs:33 | Hamming fit, 1536 words | ns4_smp_kernel_fit: 0 mismatches | 0.55: golden words fail | HELD |
| piano/q31_kernel.rs:37 | reference | - | - | REFERENCE (not a claim of its own) |
| piano/q31_kernel.rs:48 | 1200/1200 frames against oracle | reran Bright (exact) and Velvet (1 tie differs) | mac rounding changed: q31 + oracle page tests fail | VALUE WRONG on exact ties (claim reworded; default rounding NOT changed) |
| piano/q31_kernel.rs:205 | equals oracle R2 1200/1200 | same | same | VALUE WRONG on exact ties (claim reworded) |
| piano/q31_kernel.rs:302 | golden words of SMP image | ns4_smp_kernel_fit on the image | HAMMING: fails | HELD |
| piano/ramp_release.rs:18 | 101 table words | tool 101/101 (3 sounds); new times_equal_the_image_table | 1001.0: fails | CHECK FIXED |
| piano/ramp_release.rs:27 | n law, F11 runs | arm_piano_ramp_release on DX RubbaTines, DX7, DigiGrand 2: all equal | 2200: fails | HELD |
| piano/resonance_voices/level.rs:4 | level word and gain law | arm_piano_string_res_level: 10 words, 600/600 sums | >>3: gain_words fails | HELD |
| piano/resonance_voices/level.rs:14 | Soft offset -3 dB | new the_soft_offset_equals_the_image | -2: fails | CHECK FIXED |
| piano/resonance_voices/level.rs:18 | 15 entry 1/sqrt table | tool extended to read the table: 15 entries; new test | 16: fails | CHECK FIXED |
| piano/resonance_voices/mod.rs:13 | keys, positions, gains | arm_piano_resonance_voices 16/16 | HELD_GAIN, by_key: tests fail | HELD |
| piano/resonance_voices/mod.rs:30 | held position 210 | runs show 210 | 201: velvet_grand_levels fails | HELD |
| piano/resonance_voices/mod.rs:32 | held gain 0x200000 | runs | 0.26: gains_rise fails | HELD |
| piano/resonance_voices/mod.rs:36 | held voice below struck or 64 | 16 scenarios | 61: a_held_key_above... fails | HELD |
| piano/resonance_voices/mod.rs:219 | 0.25 dB per key | runs via tool law | /70: fails | HELD |
| piano/resonance_voices/tables.rs:20 | block offsets v1.66/v1.68, once | new both_os_images test (the old test returned early on error) | offset +4: fails | CHECK FIXED |
| piano/resonance_voices/tests.rs:235 | start levels | regenerated, equal | HELD_POSITION: fails | HELD |
| piano/sample_loop.rs:3 | wrap by F-7 at F-8 | smp_slew_scn edges on sharc-ref rerun: 130->90 | wrap round(): fails | HELD |
| piano/sample_loop.rs:18 | one update per 2nd interrupt | sharc-ref: F0 changes once per two interrupts, equals the trajectory | /1: loop slope tests fail | HELD |
| piano/sample_loop.rs:33 | loop region counter > F-8-F-7 | edges with counter 59..62: 60 takes F+7, 61 takes F+6 | >=: fails | HELD |
| piano/sample_loop.rs:80 | oracle edge case | rerun | wrap: fails | HELD |
| piano/shaped_release.rs:8 | F14/F12 = table entries | tool ok; new table_entries_equal_the_arm_words | b+4: fails | CHECK FIXED |
| piano/shaped_release.rs:23 | offsets and fingerprint | new both_os_images test | offset +4: fails | CHECK FIXED |
| piano/slew_voice.rs:11 | voice start fields | capture words and replay: NOTE_ON gains equal | RAMP, RAMP_CEIL, GAIN_MUL: note_on_gains fails | HELD |
| piano/slew_voice.rs:19 | release F16 0x3F7FBB6E | capture at 4 velocities | 1 ulp: release_gains fails | HELD |
| piano/slew_voice.rs:25 | HOLD_GAIN 0.21875 | oracle replay regenerated | 0.2: fails | HELD |
| piano/slew_voice.rs:32 | rate word / 2^23 | rates and capture | divisor 2^23+1: felt oracle and rate_word tests fail | HELD |
| piano/slew_voice.rs:44 | key-up F17 0x3F7FF38E | capture | 1 ulp: trajectory fails | HELD |
| piano/slew_voice.rs:48 | key-up F15 1.0 / 0.922 | capture 20,64,100,127; assert added | 1 ulp on 0.922 word: fails | CHECK FIXED (old test was self-comparison) |
| piano/slew_voice.rs:66 | F17 and trajectory = oracle | poked oracle run regenerated all 6 rows | rate 1 ulp: fails | HELD (rerun from poked record, not the SMP0.script replay) |
| piano/slew_voice.rs:159 | F+6/F+7 both branches | edges runs | in_loop >=: fails | HELD |
| piano/smp_page.rs:5 | LSB-first units, bit exact | synthetic + Velvet page vs oracle | byte order swapped: page tests fail | HELD |
| piano/smp_slew.rs:76 | update bit for bit | 58 cases + trajectory regenerated | rounding/saturate: fail | HELD |
| piano/smp_unit.rs:4 | hold 0.21875 x level | oracle replay | 0.2: fails | HELD (excluded file) |
| piano/smp_unpack.rs:7 | loop instruction forms | oracle bit exact (Model column); instruction column marked as transcribed, not regenerated | LPC row changed: binomial test fails | CHECK FIXED (narrowed to the Model column) |
| piano/smp_unpack.rs:26 | binomial coefficient rows | oracle runs | row changed: fails | HELD |
| piano/smp_voice.rs:7 | record field map, 0 differences | smp_voice_ref vs sharc-ref: all exact except one tie on Velvet | fetch word order: smp_voice tests fail | HELD except the tie (comment reworded) |
| piano/soft_pedal.rs:12 | velocity - 15 | arm_pedal_probe plain/soft 30..120: rate words equal at all 6 | 14: fails | HELD |
| piano/soft_pedal.rs:18 | residual steps | same run: mean levels equal MEASURED | -7: fails | HELD |
| piano/soft_pedal.rs:33 | 60 steps per octave | level table/reduction image test | 48: soft pedal tests fail | HELD |
| piano/soft_stroke.rs:14 | word 40 at mode 0x19, others 0 | tool + new word_and_cap_equal_the_image | 41: fails | CHECK FIXED |
| piano/soft_stroke.rs:19 | cap 200 | same image test | 199: fails | CHECK FIXED |
| piano/soft_stroke.rs:115 | level calls mode 0 / 0x19 | tool rerun, 4 velocities equal | word mutation: fails | HELD |
| piano/step_q32.rs:22 | 1201 words | new table_equals_the_image_table | floor: fails | CHECK FIXED |
| piano/step_q32.rs:37 | Q32 step word for cents | 7 ARM step words of the unison run equal step_frac_q32; new step_words_of_the_unison_run | shift <<7: fails | CHECK FIXED |
| piano/stream_edge.rs:5 | reads y(c-6..c-1) | oracle page runs | LEAD 3: stream_edge tests fail | HELD |
| piano/stream_edge.rs:13 | shared history ring | taps test vs voice model (model = oracle) | fetch/LEAD: fails | HELD |
| piano/stream_edge.rs:17 | loop wrap F-8/F-7 | edges run | wrap test / LEAD: fails | HELD |
| piano/stream_edge.rs:20 | 23,675/23,675 looped channels | piano_stream_census rerun: 0 mismatches; new Velvet test (978) | loop start field 0x20: new test fails | CHECK FIXED |
| piano/stream_edge.rs:30 | history at +0x14/+0x1C | ARM capture history ring equals two records; new record_history test | parse 0x16: fails | CHECK FIXED |
| piano/stream_edge.rs:35 | first call reads -4 | arm_smp_start.py on sharc-live rerun: no ARM counter writes, SMP clears 3 voices, 200/200 frames within 3.6e-8 (176 exact) at counter 0, 0/200 at counter 4 | LEAD 3: fails | HELD |
| piano/timbre_filter/mod.rs:14 | sent words equal ROM row | arm_piano_timbre filter: 0 of 110 differ, all modes, 4 layers | FNV/offset: tests fail | HELD |
| piano/timbre_filter/mod.rs:36 | Clav class byte 4 | new factory clavinet test (file byte) | 7: fails | CHECK FIXED |
| piano/timbre_filter/mod.rs:40 | CLAV_MODES from disassembly | no run or test compares; harness hides class; values not found as a table | mutation only hits tests of our CSV | RETAGGED ASSUMED |
| piano/timbre_filter/mod.rs:45 | kEq bit = rocker | arm_clav_rockers rerun: JSON identical | CLAV_SOFT 8: every_keq fails | HELD |
| piano/timbre_filter/table.rs:12 | 0x1A highest mode | filter run covers rows; "highest" not tested | - | RETAGGED ASSUMED (for "highest"; rows stay VERIFIED) |
| piano/timbre_filter/table.rs:14 | sections 1..11 from row | filter run | 10: os_table + both_os fail | HELD |
| piano/timbre_filter/table.rs:17 | 5 words per section | filter run | WORDS 4 or 6: crate does not compile (type bound); filter run compares 5 words per section | HELD (mutation not run) |
| piano/timbre_filter/table.rs:19 | 55 words per mode | filter run | via SECTIONS 10 | HELD |
| piano/timbre_filter/table.rs:21 | BYTES derived | both_os test | via SECTIONS 10 | HELD |
| piano/timbre_filter/table.rs:25 | offsets in both images | new both_os test | +4 earlier: tests fail | CHECK FIXED |
| piano/timbre_filter/table.rs:29 | same FNV v1.66/v1.68 | new both_os test (old one v1.66 only) | FNV 1 bit: fails | CHECK FIXED |
| piano/timbre_gain.rs:20 | 99 of 99 gain words | 108/108 regenerated equal | x11: fails | HELD |
| piano/timbre_gain.rs:41 | curve 6 r8 | image test | R8[0] 18: fails | CHECK FIXED |
| piano/timbre_gain.rs:99 | handler mapping | new "modes" command: generic kEq 0..7 reproduced; class branches not runnable | 0x19 -> 0x18: mode_map fails (literal) | RETAGGED ASSUMED for class branches; generic VERIFIED via new tool command |
| piano/timbre_gain.rs:103 | [sound+0x64B8] = major version | family tool 11 files + the image version test | version test mutation fails | HELD |
| piano/timbre_gain.rs:280 | Electric files above 599 | new factory_electric_files_pass_the_image_version_test (cmp r3,#5 at 0xC00B2898); VERIFIED word moved to that test | version/200: fails | CHECK FIXED |
| piano/timbre_gain_tables.rs:4 | S table | new tables_equal_the_image | S element changed alone: tables_equal_the_image fails | CHECK FIXED |
| piano/timbre_gain_tables.rs:71 | T1 table | new tables_equal_the_image | T1 element changed alone: tables_equal_the_image fails | CHECK FIXED |
| piano/timbre_gain_tables.rs:145 | T2 table | new tables_equal_the_image | T2 element changed alone: tables_equal_the_image fails | CHECK FIXED |
| piano/timbre_gain_tables.rs:235 | R8 table | new tables_equal_the_image | R8 element changed alone: tables_equal_the_image fails | CHECK FIXED |
| piano/touch_curve.rs:17 | T tables = ARM bytes 27/27 | arm-check 27/27; new curves_equal_the_image (all 381) | T_HEAVY element: fails | CHECK FIXED |
| piano/touch_curve.rs:22 | file bits 0/1/2 reach handler | 12 factory recalls: decoded value and curveId 10/11/13; census CSV regenerated identical (156/208/20); wording narrowed | Light decode changed: recall test fails | CHECK FIXED (narrowed to the 12 recalls) |
| piano/touch_curve.rs:27 | 384/384 programs recall | 12 recalls rerun; line retagged | Light decode changed: fails | RETAGGED EMPIRICAL (all 384: one batch, D165, only 12 repeated) |
| piano/touch_curve.rs:63 | curve ids | image test | 12: curves_equal fails | CHECK FIXED |
| piano/touch_layer.rs:5 | Medium is factory default | recall sample + touch runs | default false: touch_layer test fails | HELD |
| piano/unison.rs:3 | detune, added voice, pans | arm_piano_unison Velvet 60/62/96, Clavinet 60: matches | pan 0x5B, detune x2, uroot: unison tests fail | HELD (excluded file) |
| piano/unison.rs:13 | pan targets and SMP ratio | run shows F19/F20 targets; oracle slew | pan word: fails | HELD (excluded file) |
| piano/velocity_curve.rs:19 | rec[0x5E] at +0x34, 38/38 | npno_level now uses this constant, so ARM level goldens check it; 38-record memory compare not rerun | 0x32: factory golden tests fail | CHECK FIXED (LEVEL_FIELD = RECORD_LEVEL_OFFSET) |
| piano/velocity_curve.rs:22 | T composed from tables | curves_equal_the_image (curve 11) | T element: fails | CHECK FIXED |
| piano/velocity_curve.rs:76 | select_stroke vs 65 runs | 80 Clavinet ARM runs (all X_SWEEP velocities): stroke offset equals the step table 80/80 (includes the 65) | < instead of <=: synthetic test fails | HELD |
| piano/velocity_level.rs:20 | swept values | 146 ARM runs (Clavinet 80, Bright 33, Amber 33): X, stroke offset and amplitude all equal | X_SWEEP (1,169): fails | HELD |

Counts: HELD 86, REPORT 1, CHECK FIXED 48, REFERENCE 4, VALUE WRONG 2, RETAGGED 4; total 145

#### Not checked
- No row is left NOT CHECKED. Narrowed instead: Touch recall (12 of 384), key-up words (the 31 held by tests, not the doc's 70), SMP unpacker instruction column.
- CLAV_MODES, the class branches of mode_for_class and "0x1A is the highest mode" are ASSUMED (no runnable check).
- Some ARM reruns used scratch scripts (resonance start levels, upper key, String Res off, velocity sweeps); the Rust tests or goldens hold the values.
- ARM runs are OS v1.66 only; only the block tests also cover v1.68.

#### Findings
0. Line numbers are those at origin/main; q31_kernel.rs rows moved with the rebase (205, 302). The Bright Grand oracle compare was rerun on the rebased tree: 3600/3600 and 1788/1788 exact.
1. SMP kernel rounding: the sharc-ref oracle rounds exact ties to even, SmpKernel::mac_q31 rounds up. Velvet Grand stroke 1, step 0.5, 1200 frames: 1 of 2400 R2 values differs by one y unit; with ties-to-even 2400/2400 and 1188/1188 equal. mac_q31 is used by the default path (SmpQ31Hw), so the fix changes default output by 1/8192 on ties: not made.
2. level_q23 entry 0 is 0x7FFFFF in the image, not 0x800000 (no behaviour change; comment fixed).
3. resonance_voices/tables.rs old image test returned early when the block was not found, so a wrong offset passed.
4. slew_voice release_sample_level test compared the constants with themselves.
5. felt upright test: 0x3EF74664 is F15 after update 0, the ARM level word is 0x3EF74798 (comment fixed).
6. STRING_RES_FLAG (0x54B, tagged EMPIRICAL): Bright Grand and EGrand read 0 and the ARM starts no resonance voice for them; supports the position.
8. piano.rs:864 says the Touch bits are VERIFIED by recall of every factory program; narrow it when the file is free.
7. Excluded files (piano.rs, extra_voice, sample_loop, run_switches, pedal_restrike, pedal_voices, smp_unit, unison) need no change from this check.

## Implications

- Most tags held, but many cited checks could not fail. A tag needs a mutation run when it is written, not only a named test.
- CI has no firmware images, so image-gated checks guard nothing there. PR #1729 (checks that a named test exists) does not cover this.

## Follow-ups

- Decide on the B3 fix branch, then on `WHEEL_GAIN` wheels 86, 87, 89.
- After the other PRs land: apply the held spec wording, fix the rows in REPORT ONLY files.
- Settle the `mac_q31` tie rounding against firmware.
- Model the Farfisa weight drop.
