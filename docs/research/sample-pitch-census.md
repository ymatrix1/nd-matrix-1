# SAMPLES pitch against the LLE over the factory programs

- **Checked:** 2026-12-23
- **Sources (local, never committed):** factory backup RevK v1.66 (`.reference/`), OS v1.66 images in an LLE directory (`ARM0` + SHARC), `lle_engine_run --sample`, `--probe`, `--dump-msgs`
- **Question:** over the factory programs with a SAMPLE layer, does `--sample-pitch fw` give the pitch and the zone the firmware gives, and can the LLE check sample loops?

Tags follow `.agents/rules/provenance-in-code.md`. Derived numbers only.

## 1. Method

```bash
cargo build --release -p nord-tools --bin sample_pitch_native --bin lle_engine_run
```

```bash
./target/release/sample_pitch_native ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" target/sample_pitch
```

```bash
python3 tools/sample_pitch_census.py target/sample_pitch/cases.jsonl target/lledir target/sample_pitch/out.jsonl
```

| Item | Value |
|---|---|
| Programs | 113, those with a sounding SAMPLE layer in scene I (6 more of the 119 have them in scene II only and are not covered) |
| Cases | 201: program x each distinct sample of its layers, that sample bound to all of them (the harness serves one sample per run) |
| Notes | 36, 60, 84, velocity 100, note-on only |
| LLE side | zone pitch word `DM(0x9219E + 22 (v // 2) + 8 + v % 2)` from the ARM messages; table entry `DM(0x9354A + v)`; step word `DM(0x9242D + 0x38 v)` |
| Native side | the engine's voices after the same note (`SynthLayer::sample_voice_steps`) |
| Compared | the sounding pitch: zone root plus `12 log2(step_43k * 43402.34375 / zone rate)`, LLE and native voices paired one to one, on the same zone word first, then the closest pitch; an LLE voice left alone is counted |

## 2. Result

603 runs, 0 errors. No LLE voice is left without a native voice; 120 native voices are left without an LLE voice: 84 whose LLE voice carries a word of no zone, 36 with no LLE voice at all (section 5). The LLE voices are compared with the native engine after the fixes of sections 3 and 4 (rerun 2026-12-23 with one-to-one pairing).

| Voices | Law | Compared | Within 0.02 cents | Same zone | Over 1 cent |
|---|---|---:|---:|---:|---:|
| no Unison | `--sample-pitch fw` | 917 | **904** | **916** | 13 |
| no Unison | default | 917 | 37 | 677 | 32 |
| Unison (17 programs) | `--sample-pitch fw` | 128 | 105 | 93 | 8 |
| Unison (17 programs) | default | 128 | 8 | 62 | 8 |

LLE words that are no zone's word, not compared: 5 without Unison, 79 with it.

The default law is off by two things: the equal-tempered step (about 0.05 cents, up to 4.4 cents on low keys, where the firmware table is coarser) and the zone, which it picks by the struck key.

## 3. Found: the `\0map` records were read two bytes early

`0x524` holds the record count (`u16 BE`) and the 16-byte records start at `0x526`. The parser read them from `0x524`, so:

| Effect | Extent |
|---|---|
| The record of stroke id `0`, the lowest zone, was dropped, and its keys played the zone above transposed down | 35 of the 103 samples of the census, 1 to 35 keys of the 88-key range each (median 4) |
| Each `vel_max` came from the record before; the first zone got the record count | all; no factory sample has velocity layers, so the key match hid it |

VERIFIED on all 195 `.nsmp4` of the factory bank: the count equals the number of `\0stk` chunks, the record ids are exactly theirs, bytes `3..8` are `00 00 00 00 01`, `vel_min <= vel_max` and `key_low <= key_high`; every record reaches velocity 127 from 0 or 1 and no two share a key, so the factory bank has no velocity layers (earlier notes said all of it had). On the census samples the zone words the ARM sends are those of these records. The harness uses the same parser to bind a sample, and failed on one program before the fix. Fixed in `cbin/sample.rs` (test `test_map_records_follow_the_count_and_stroke_zero_is_a_zone`). This changes the default sound of the affected keys.

## 4. Found: the layer octave picks the zone

The ARM picks the zone, and the table entry, by the key with the layer octave. The native engine picked the zone by the struck key and doubled the step per octave. With `sample_pitch_fw`, `SynthLayer::sample_key` now applies the octave before both (tests `the_layer_octave_picks_the_zone_only_with_the_firmware_law`, `firmware_law_takes_the_entry_of_the_key_with_the_octave`). The default is unchanged.

### The PITCH tune: coarse into the entry, fine into the zone word

The first pairing let one native voice answer for two LLE voices. That hid one program with two layers that cancel (octave `-1` with `+12` semitones of PITCH, and the reverse): the LLE gives both voices the entry of the struck key, while the engine took the entry of the key an octave away and doubled it, `-7.0` cents off at key 28 and `+4.4` at key 36.

The only factory programs with a tune on a sample layer tune by whole octaves, so the rule was asked of the LLE with a patched program (one SAMPLE layer, its coarse and fine fields rewritten):

```bash
python3 tools/sample_tune_check.py target/sample_pitch/cases.jsonl target/lledir --slug SLUG
```

| Field | Table entry | Zone word | Checked values |
|---|---|---|---|
| coarse (semitones) | that of the key plus coarse | that of the struck key and octave | `+7`, `+6`, `-5` |
| fine (cents) | unchanged | scaled by `2^(-cents / 1200)` | `+50`, `+30`, `-30`, `-50` |

10 of 10 variants, alone and together. VERIFIED for those values. With `sample_pitch_fw` the coarse semitones now go into the key of the table entry, not into the zone choice, and the fine part stays a ratio on the step (`SynthLayer::sample_tune`, test `whole_semitones_of_the_tune_go_into_the_table_key_with_the_firmware_law`). The layer holds only the sum `100 coarse + fine`, so the engine takes the nearest semitone as coarse; ASSUMED at exactly `+-50` cents, where two splits give the same sum (no factory program has that on a sample layer). A fine field beyond `+-50` (`+-60` tried) left the LLE voice untuned; the panel range ends at `+-50`, and the engine does not copy this.

## 5. What does not match, and is left

| Case | What the LLE does | State |
|---|---|---|
| Unison on a SAMPLE layer | the ARM sends more voices, each with its own zone word: detuned by about `+-0.6` or `+-1.5` cents, some on a neighbouring zone (root 2 semitones off, pitched to the same note). The native engine detunes copies of one zone by the manual's cents. In 2 programs (8 voices) the pair of a detuned LLE voice is a native voice of another layer, an octave off | decoded and ported under `--sample-pitch fw` since: [synth-sample-unison](synth-sample-unison.md) |
| 2 programs, 5 rows, no Unison | the zone word is 15.6 cents below the zone's | not explained |
| 1 program (mod-wheel patch), 12 voices | 1.1 to 2.2 cents on the same zone | not explained; a pitch modulation at the probe tick is ASSUMED |
| 1 program (mono solo patch) | entries with the FPACK sign bit and a step of exactly 1.0; one voice at 827 cents | not explained; the sign-bit entries are skipped |
| 8 programs | no SY voice with a step at the probe tick | not measured |
| 9 programs, 36 native voices (6 of the 8 above, and 3 where the LLE sounds one of two layers) | no LLE voice for a layer the native engine sounds | not measured: the pitch of these voices is not validated |

## 6. Loops

The LLE cannot check them. The SY audio ring is filled by a harness model (`PcmFeed`, `ring_pcm`): it decodes one stroke once, pads with zeros and never loops, so no loop point of the firmware is exercised. The native loop points come from the stroke header and stay EMPIRICAL ([nsmp4-and-npno-cnsp-codec](nsmp4-and-npno-cnsp-codec.md)). The same feed always takes the stroke of note 60, so LLE sample **audio** is not an oracle for other zones either (bean `ns4-fsm1`); the pitch words and steps compared here come from the ARM and the SY and do not depend on the ring.

## 7. What the parser fix changes in the default render

`program_sweep` over the 384 factory programs (2 s, velocity 100), `main` at `7af96f019` against the same tree with this change. A hash of each render was added to its output for this comparison only.

| Notes | Programs that change | Largest RMS change | Over 3 dB | NaN / inf | Clipped samples, clamped frames |
|---|---:|---|---:|---|---|
| 48, 55, 64, 72 | 7 | 1.7 dB (`Flute Mellotron`) | 0 | none | 195, 379 before and after |
| 28, 36, 43 | 14 | 6.5 dB (`Forlorn Whl`) | 3 | none | 41, 50 before and after |

15 programs change in all, each with a sample whose stroke-0 zone was missing. LLE evidence for them: the census rerun on those 15 at notes 28, 36, 43 gives 141 of 141 `--sample-pitch fw` voices without Unison on the same zone and within 0.02 cents; 35 LLE voices in 11 programs sit on the word of the restored zone. It checks the zone and the pitch, not the audio (section 6).

The D22 clip set does not see the change: none of its 11 Part A programs has a SAMPLE layer, and its 6 other clips are `ag_synth` panel patches without samples.

## 8. Vibrato, glide, Legato and Mono on a sample layer

Before this the native engine kept the step of note on: vibrato, glide and a Legato note did nothing to a sample voice. One factory program (one SAMPLE layer, zones differing per octave) with its voice mode, glide and vibrato fields rewritten:

```bash
python3 tools/sample_follow_check.py target/sample_pitch/cases.jsonl target/lledir --slug SLUG
```

33 of 33 lines as expected (crossfade snapshots included). VERIFIED for one program and OS v1.66.

| Item | What the LLE does |
|---|---|
| Vibrato, glide | move the voice's table entry; the step follows |
| Legato note | the ARM sends the SY nothing new: only the entry moves |
| Zones in Mono / Legato | four per voice, loaded at note on, an octave apart: the pitch class at MIDI 48, 60, 72, 84; a first key below 48 takes `key, key+12, key+24, 84+pc`, one from 96 up `key-36 .. key` |
| Which of the four plays | the octave nearest the sounding pitch (entry, so layer octave and coarse in, fine out), from the first of the four; exactly 6 semitones stays in the lower one; the same up and down |
| At a change | both slots run for a short crossfade (8 to 12 ms) |
| Poly | one zone, that of the key, as before |

With `sample_pitch_fw` the engine does the same (`synth/sample_follow.rs`, tests `synth/tests_sample_follow.rs`): the step is that of note on times the present pitch over the note's and the vibrato ratio. The default does not change.

| ASSUMED | Why |
|---|---|
| The new zone continues as far into its recording as if it had played from note on | the harness ring cannot say where a slot reads (section 6) |
| The crossfade is linear over 10 ms; the zone left plays once, centred, under Unison | only the two running slots were seen |
| Velocity switches and the start offset of `SmpDynamic` stay those of note on | no factory sample has velocity layers |

Not copied: the LLE starts a single Mono / Legato note with a coarse tune on the key's slot and crossfades at once to the pitch's; the engine starts on the pitch's. Not measured: the oscillator envelope to pitch on a sample layer, which the engine still ignores.

## 9. Run again before a default flip (2026-12-24)

The census of section 1, on `main` with #1422: 603 runs, 0 errors, and the counts of section 2 unchanged (`fw`, no Unison: 904 of 917 within 0.02 cents, 916 on the same zone, 13 over 1 cent; default: 37, 677, 32).

**Root and rate.** The ARM reads the `.nsmp4` with its own loader (`crates/nord-lle/src/sample_bind.rs`), so a matching zone word checks the parser's root key and rate: 123 distinct (root, rate) pairs matched, roots 24 to 108. VERIFIED (run).

**384 programs, default against `--sample-pitch fw`** (notes 48, 55, 64, 72, 2 s, velocity 100):

```bash
printf 'sample_fw: --sample-pitch fw\n' > target/variants.txt
cargo run --release -p nord-tools --bin optin_sweep -- ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" target/variants.txt
```

| Measure | [D1158](../decisions/D1158-b3-key-taper-default-with-the-os-file.md), first measurement | 2026-12-24 |
|---|---|---|
| Programs that change | 110 | 110 |
| Largest RMS change | 0.23 dB | 5.2 dB (18 over 1 dB, 5 over 3 dB) |
| New clip, NaN, Inf or silence | 0 | 0 |

The 16 changed programs with Unison on a sample layer reach 5.2 dB, the other 94 reach 4.3 dB (10 over 1 dB). The switch has gained the firmware's Unison, the zone by the layer octave and Legato since the first measurement; which of them makes which change was not separated.

**Not measured again:** the hardware segments of D1158 (9 programs, mean score 4.052 to 4.103). They need the Part A video, which was not available. The old figure predates the changes above, so it says little about the switch as it is now, either way. Unison is outside this census (one native voice per key); its check is in [synth-sample-unison](synth-sample-unison.md) and was not run again.

## Implications

- `--sample-pitch fw` matches the firmware's pitch and zone on the plain (no Unison) sample voices of the factory programs, up to the cases of section 5. It can be a default candidate; this note moves no default. Section 9: the LLE side holds, the hardware comparison is still due.
- Sample layers at the bottom of an affected sample change sound by default after the parser fix.
- With `--sample-pitch fw` vibrato, glide and Legato now act on sample layers (section 8). In the factory programs: vibrato 14 programs, glide and Legato 1 each ([feature-gap-census](feature-gap-census.md)).

## Follow-ups

- A sample ring that follows the zone and loops, to turn the LLE into an audio oracle (`ns4-fsm1`).
- Scene II sample layers and other velocities.
- The oscillator envelope to pitch on a sample layer.
