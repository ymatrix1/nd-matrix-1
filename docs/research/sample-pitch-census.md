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

The LLE cannot check them. The SY audio ring is filled by a harness model (`PcmFeed`, `ring_pcm`): it decodes one stroke once, pads with zeros and never loops, so no loop point of the firmware is exercised. The native loop points come from the stroke header and stay EMPIRICAL ([nsmp4-and-npno-cnsp-codec](nsmp4-and-npno-cnsp-codec.md)). At the time the feed also always took the stroke of note 60 (fixed, section 10); the pitch words and steps compared here come from the ARM and the SY and do not depend on the ring.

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

## 10. The ring takes the zone the ARM picked (2026-12-24, bean `ns4-fsm1`)

Two faults of `lle_engine_run --sample`, both in the harness:

| Fault | Measured (OS v1.66) |
|---|---|
| The ring held the stroke of note 60, whatever the key and the layer octave | `Upright Bass` (octave -1, note 60): the ARM sends the word of the zone rooted at 48 and the run sounded 263 Hz; with that zone's stroke 131.1 Hz, the native pitch |
| Only voice 0 was fed; each voice has its own ring (`DM(0xC0000 + 0x100 v)`), and a layer B or C sounds above voice 0 | `Fast Octaves`, voice 1: ring peak 0.0313 unfed, 0.0042 fed (voice 0: 0.0042). The unfed ring was not silent |

Every voice is now fed, and each ring takes the velocity 100 stroke of the zone whose word the ARM wrote for the voice (`PcmFeed::with_zones`; nearest word on the log scale, ASSUMED for a tune of exactly +-50 cents between zones a semitone apart). Tests: `the_ring_takes_the_stroke_of_the_zone_word_the_arm_wrote`, `every_voice_is_fed_and_only_voice_zero_has_a_fallback`, and with the local images `a_layer_an_octave_down_sounds_an_octave_below_the_key` (needs `arm/eeprom-octave.bin` and `arm/sample-octave.nsmp4`; it failed before the fix).

To make the image directory and the two files of that test (OS v1.66, factory backup in `.reference/`, the OS update unpacked into `target/fw_unpacked` as in `AGENTS.md`; everything stays under git-ignored `target/`). The factory program `Bank D Finger Bass` qualifies: one SAMPLE layer A an octave down, key 60 on a zone rooted at 49.

```bash
C=target/fw_unpacked; L=target/lledir
python3 tools/ns4_dsp_images.py $C/bank0_CODE.bin --out target/dsp
mkdir -p $L/arm $L/FX $L/PNO $L/ORG $L/SY
cp $C/bank0_CODE.bin $C/bank0_SRAM.bin $L/arm/
python3 tools/ns4_dsp_ldr.py target/dsp/dsp_image_0_FX.bin --sram $L/FX
python3 tools/ns4_dsp_ldr.py target/dsp/dsp_image_1_PNO.bin --sram $L/PNO
python3 tools/ns4_dsp_ldr.py target/dsp/dsp_image_2_ORG.bin --sram $L/ORG
python3 tools/ns4_dsp_raw.py target/dsp/dsp_image_3_SY1SY2.bin --sram $L/SY/core1_sram.bin
```

```bash
uv run --with unicorn python tools/arm_screens.py boot $C/bank0_CODE.bin $C/bank0_SRAM.bin --out target/oled/state.bin
uv run --with unicorn python tools/arm_store.py store $C/bank0_CODE.bin $C/bank0_SRAM.bin --state target/oled/state.bin --name "Studio Grand" --out $L/arm/eeprom.bin
```

```bash
cargo run --release -p nord-tools --bin sample_pitch_native -- ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" target/sample_pitch
python3 tools/make_program_eeprom.py $L/arm/eeprom.bin target/sample_pitch/progs/Bank_D__Finger_Bass.ns4p $L/arm/eeprom-octave.bin
cp "$(grep '"slug":"Bank_D__Finger_Bass"' target/sample_pitch/cases.jsonl | python3 -c 'import json,sys; print(json.loads(sys.stdin.readline())["sample"])')" $L/arm/sample-octave.nsmp4
NS4_LLE_DIR=$PWD/$L cargo test --release -p nord-tools --bin lle_engine_run a_layer_an_octave -- --nocapture
```

The 39 programs of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) with a shifted sample layer, both sides of this change on the same tree (note 60; data for these and the 73 below [lle-sample-zone-ring.csv](data/lle-sample-zone-ring.csv); EMPIRICAL):

| Median of 39 | Before | After |
|---|---:|---:|
| Colour gap, effects off | 14.2 dB | 7.4 dB |
| Colour gap below 9 kHz, effects off | 13.5 dB | 7.3 dB |
| Colour gap, effects on | 13.6 dB | 7.5 dB |
| Distance of the dry level gap from +10.55 dB (that census' median) | 4.05 dB | 3.15 dB |

Feeding every voice also changes SAMPLE programs without an octave shift (layers B and C had no recording). The other 73 programs with a sample, same tree, effects off (same data file):

| Set | Programs compared | Colour gap, before to after | Dry level distance, before to after |
|---|---:|---|---|
| All (2 of the 73 are silent on both sides) | 71 | 5.7 to 4.6 dB | 2.65 to 2.25 dB |
| Render changed (43 are byte identical) | 30 | 12.8 to 6.0 dB | 4.25 to 3.1 dB |

Over the 71, 28 programs improve by more than 1 dB and 1 is worse by more (`24 Frames J3`, 11.0 to 12.9 dB, not attributed).

Not right then: the harness bound **one** sample per program (32 of the 39; fixed, section 11), the ring does not loop, and the largest gaps left (`Cute Orchestra` 18.9, `Soul Bass Split` 18.2, `Vista Layer` 17.7 dB) are not attributed.

## 11. Each layer plays its own sample (2026-12-25)

62 of the 113 SAMPLE programs need more than one multisample. `lle_engine_run --sample-layer a|b|c=FILE` now binds one per synth layer, and `lle_census_native` / `lle_full_census.py` pass them.

| Fact (OS v1.66) | Status |
|---|---|
| The ARM's per-layer synth object table `0xC05B028C` holds synth layers A, B, C at entries 0, 2, 4 (a file bound at 1 changes no voice) | EMPIRICAL (`Soul Bass Split`) |
| Each distinct file is its own library entry (ids 1 on); the firmware's own loader and slot binder put it in the layer | EMPIRICAL |
| A voice's stream address, `DM(rec + 0x0A) x 0x4000 + DM(rec + 0x0B)`, lies in the data of the stroke it plays: `\0stk` header word `+0x12`, plus `0x4000` per library entry before the file | EMPIRICAL (table below) |

The ring feed (`PcmFeed`) takes the stroke the address lies in. Two files can cover one address, so a stroke of the voice's zone word (within 50 cents) comes first, then one the address is less than `0x1000` words into. When no stroke covers the address, the last choice stands while the zone word holds; else it takes the nearest zone word. That fallback can name another file than the layer's own (none of the 635 voices below needed it).

| Check: notes 36, 60, 84 of the 113 programs, each voice's choice | Voices |
|---|---:|
| Found by address | 635 of 635 |
| Zone word within 3 cents of the voice's | 619 |
| Start under `0x1000` words into the stroke | 532 |

The other 16: 5 the 15.6 cent rows of section 5, 10 Unison or tune detunes of 10 to 16 cents, and one that an earlier ordering (window before zone word) put an octave off (`Soul Str Layer`, key 36; fixed, test `the_stream_address_picks_the_sample_and_stroke_over_the_zone_word`). That ordering changes no other choice in this set.

**Against the native core**, effects off, note 60, both harnesses on one tree (data [lle-layer-samples.csv](data/lle-layer-samples.csv), EMPIRICAL):

| Programs | Compared | Colour gap, median, before to after | Better / worse by over 1 dB |
|---|---:|---|---|
| Several samples | 61 | 6.35 to 3.39 dB | 37 / 1 |
| One sample | 49 | 2.38 to 2.38 dB | 0 / 0 |

The worse one is `Breath Pad` (6.6 to 7.6 dB), not attributed.

**The attack of one-sample programs changes too.** Before the zone word arrives the old feed wrote the note 60 stroke into voice 0's ring, up to 96 frames ahead, so another key started with the wrong recording. The address is there from the first write. On `Acoustic Guitar` key 36 the renders differ over the first 2,000 frames and by -77 dB after.

Not right yet: the ring does not loop; Scene II layers and Fast Atk's start offset are not covered.

## 11. Can `--sample-pitch fw` and `--sample-loop-fw` become the default? (2026-12-26)

Not yet. The census of section 1 was run again on `main` after #1556, #1572 and #1467: 603 runs, 0 errors, every count of section 2 unchanged (`fw`, no Unison: 904 of 917 within 0.02 cents, 916 on the same zone, 13 over 1 cent; Unison: 105 and 93 of 128; 36 native voices with no LLE voice, 84 facing a word of no zone). The default stays wrong on the zone for 240 of 917 plain voices (26 %). The rule used here is that a flip needs no `ASSUMED` or `EMPIRICAL` part.

| Switch | Still missing |
|---|---|
| `--sample-pitch fw` | 13 plain voices over 1 cent and the 15.6 cent zone words not explained; 36 voices of 9 programs not measured (section 5); Unison: the output side, slot fade and a Unison change on a held note `ASSUMED` ([synth-sample-unison](synth-sample-unison.md)); the zone crossfade and where the new zone continues `ASSUMED` (section 8); the hardware segments of D1158 not measured again |
| `--sample-loop-fw` | the level moves per output sample and a head stops below -120 dB, `ASSUMED`; the loop state of a new zone, `ASSUMED`; the rendered audio not compared sample by sample with the LLE; no 384 program sweep |

A zone switch with both switches on used to keep the old zone's wrapped flag, so a new zone still before its loop start read loop content through the interpolation taps. It now takes the new zone's loop state (`LoopHead::enter`, test `a_zone_switch_starts_the_loop_state_of_the_new_zone`), and the fading zone keeps the state it had.

## 12. Kernel by the shifted key, and the sample's fine tune (2026-12-26, bean `ns4-xndm`)

The census of section 1 now also reads each voice's kernel word `DM(0x9243B + 0x38 v)` (kernel `k` at `0xE3400 + 0xC00 k`).

**Kernel.** The native engine picked the kernel by the struck note. The ARM picks it by the voice key, which carries Octave Shift and transpose ([synth-sample-kernel-rule](synth-sample-kernel-rule.md) section 13). With `sample_pitch_fw` the engine now takes the key with the layer octave, fixed at note on, so a Legato note keeps it (section 8: nothing new goes to the SY). VERIFIED (run).

**Fine tune.** The 15.6 cent words of section 5 are the sample's own fine tune: `\0map` bytes `3..6`, signed, in units of 1/3072 octave (1/256 semitone), positive = sharper. The ARM adds it to the zone tune of every zone.

| Check (OS v1.66) | Result | Tag |
|---|---|---|
| Patched values -200, -40, -25, 0, 7, 40, 200 in one sample, keys 36, 60, 84 | the zone word moves by that many units, within 0.05 | VERIFIED (run) |
| Factory samples that set it | 4 of 195: Eminent 310 strings +40 (+15.6 cents), VP-330 strings -40, J-celeste +7, Glockenspiel -25 | VERIFIED (data) |
| Width of the field | bytes above 3 were not patched | ASSUMED |

**Census, same 603 LLE runs, native side rebuilt:**

| `--sample-pitch fw` | Compared | Within 0.02 cents | Same zone | Over 1 cent | Same kernel |
|---|---:|---:|---:|---:|---:|
| no Unison, before | 917 | 904 | 916 | 13 | 681 (struck key) |
| no Unison, now | 922 | **909** | **921** | 13 | **921** |
| Unison, before | 128 | 105 | 93 | 8 | 91 (struck key) |
| Unison, now | 135 | 110 | 98 | 10 | 125 |

No word without Unison is left that belongs to no zone (was 5). The 13 voices over 1 cent are the mod wheel patch (12) and the Mono solo patch (1) of section 5; the one kernel miss is that solo voice. The 10 Unison kernel misses pair a neighbour voice with a layer an octave away (the two carry no shared id), EMPIRICAL. 36 native voices still have no LLE voice.

## 13. 384 program sweep of the two switches (2026-12-26)

`optin_sweep` over the factory backup, notes 48, 55, 64, 72, velocity 100.

```bash
printf 'pitch_fw: --sample-pitch fw\nloop_fw: --sample-loop-fw\nboth: --sample-pitch fw --sample-loop-fw\n' > target/variants.txt
cargo run --release -p nord-tools --bin optin_sweep -- ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" target/variants.txt
```

| Against the default | Render | Programs that change | Largest RMS change | Over 1 / 3 dB | NaN, Inf, new clip, new silence |
|---|---|---:|---:|---|---|
| `--sample-pitch fw` | 2 s | 110 | 5.18 dB | 20 / 5 | 0 |
| `--sample-loop-fw` | 2 s | 39 | 0.03 dB | 0 / 0 | 0 |
| `--sample-loop-fw` | 10 s (`--frames 480000`) | 108 | 0.19 dB | 0 / 0 | 0 |
| both | 2 s | 110 | 5.18 dB | 20 / 5 | 0 |

`--sample-loop-fw` leaves a residual above -20 dB in 8 programs at 10 s (largest -13.5 dB). It is not compared with the LLE sample by sample, so this says the switch is safe to render, not that the audio is right.

The two changes of section 12, `--sample-pitch fw` on `main` against this tree, 2 s: 37 of 384 renders change, largest RMS change 0.52 dB (1 over 0.1 dB), no new NaN, Inf, clip or silence.

The default render of this tree equals that of `main` on 384 of 384 programs (audio hash, 2 s).

## Implications

- `--sample-pitch fw` matches the firmware's pitch and zone on the plain (no Unison) sample voices of the factory programs, up to the cases of section 5. It can be a default candidate; this note moves no default. Section 9: the LLE side holds, the hardware comparison is still due.
- Sample layers at the bottom of an affected sample change sound by default after the parser fix.
- With `--sample-pitch fw` vibrato, glide and Legato now act on sample layers (section 8). In the factory programs: vibrato 14 programs, glide and Legato 1 each ([feature-gap-census](feature-gap-census.md)).

## Follow-ups

- A sample ring that loops (section 11).
- The sample by sample comparison of `--sample-loop-fw` renders with the LLE, and the 36 voices of section 5 that the LLE does not sound.
- Scene II sample layers and other velocities.
- The oscillator envelope to pitch on a sample layer.

## 14. The default flip (2026-12-27, D1769)

[D1769](../decisions/D1769-firmware-sample-pitch-and-loop-default.md) splits `sample_pitch_fw`. The verified parts and the loop are the default; Unison on neighbouring zones (`--sample-unison-fw`) and the Mono / Legato octave slots (`--sample-octave-slots-fw`) stay opt-in. Sections 9, 11 and 13 describe the switches before this split, when `--sample-pitch fw` carried all of them.

| Part | Rests on | Default |
|---|---|---|
| Zone by the key with the layer octave; table step; coarse and fine tune; kernel key | LLE census and patched programs, VERIFIED; the split of exactly +-50 cents ASSUMED, no factory program has it | yes |
| Sample fine tune | patched values on the LLE, VERIFIED; field width ASSUMED, the 4 factory values fit | yes |
| Fast Atk start and fade-in; No Dyn velocity | run, VERIFIED | yes |
| Vibrato, glide, Legato move the step | LLE, one program, VERIFIED | yes |
| Loop words, seam, decay law and rate | LLE, VERIFIED; level stepped per output sample and the -120 dB stop ASSUMED, both inaudible | yes |
| Unison neighbours, width, detune | LLE VERIFIED; output side, slot fade and read position ASSUMED (OQ80) | no |
| Mono / Legato octave slots | slot rule VERIFIED; crossfade shape and position after a change ASSUMED | no |

The census of section 1, same LLE runs, old default against new default: without Unison 890 voices closer, 32 unchanged, 0 further; with Unison 103 closer, 14 unchanged, 18 further (all on LLE neighbour zones the default does not play; the list is in the decision).

**Loop against the SY ring** (new, `cargo test --release -p nord-lle --test sy_sample_loop` with the images of section 10, `arm/sample.nsmp4` and `arm/eeprom-sample.bin` of the factory program "Acoustic Guitar"): the filtered stroke the engine reads, looped `[loop start, loop end)`, equals the SY ring times 64 within 1.2e-7 before the loop end and 1.7e-8 over the three turns after it (110,738 frames). VERIFIED for one stroke. The 1/64 scale is EMPIRICAL.

