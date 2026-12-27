# The synth voice pool of the ARM

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** the ARM images, the EEPROM and factory programs "Smooth Lead" (layer A forced to Poly), "12dB Sweep" and "Aeon Pad Whl" (layers A, B and C); `tools/arm_voice_pool.py`.
- **Question:** how many voices does a synth layer get, how do layers A, B and C share them, and which note is cut when none is free (audit G21)? Sample layers: s2.4.

## 1. Result

| Item | Finding | Tag |
|---|---|---|
| Pool | 48 voices, 16 on each of three DSP targets (PNO core 2, ORG cores 1 and 2 in the harness naming). One layer alone can use all 48 | VERIFIED (run) |
| Layers | A, B and C draw from the same 48; each sounding layer of a note takes one voice | VERIFIED (run, three-layer programs) |
| Unison | takes no extra voice (programs with Unison 3 still give one voice per layer) | VERIFIED (run) |
| Free voice | a voice never used is taken before any released one; striking a key again takes a new voice | VERIFIED (run, `restrike`) |
| No free voice | the **released** voice with the oldest note-on, whatever the order of the releases | VERIFIED (run, `released-90-40`, `released-40-90`) |
| All held | the oldest note-on, whatever its pitch or layer | VERIFIED (run, `descending`, `oldest`, `layers`) |
| Taking a voice | the ARM sends key status `0x0c` for the old note, then `0x0b` for the new one, to the same voice (`0x2c`, `0x4c` on layers B and C) | VERIFIED (run) |
| Fade of a cut voice | what the DSP does with `0x0c` | not traced |
| Finished voices | the harness has no DSP, so it cannot show whether a voice whose envelope ended is reported free | not settled |

## 2. The engine

Default since [D1599](../decisions/D1599-synth-voice-pool-on-by-default.md), for sample layers too since [D1689](../decisions/D1689-sample-layers-join-the-synth-voice-pool.md); every layer under `--legacy-synth-voice-pool` takes the last column.

| | Default | Legacy |
|---|---|---|
| Voices | 48 shared (`synth/voice_pool.rs`, `engine/voice_pool.rs`) | 16 per layer |
| Same key again (polyphonic layer) | new voice; arpeggiator steps reuse theirs | reuses its voice |
| Cut voice | released before held, then oldest note-on | quietest amp envelope |

ASSUMED in the port: a voice whose envelope has ended is free; a cut voice stops without a fade (the legacy path assumes both too); arpeggiator steps reuse the voice of the same note; direct (multitimbral) notes beyond the limit are cut at the next block, engine notes at once, and the voices an arpeggio step starts (the chord in Poly, else one) one frame after it (the range renders frame by frame while a step could pass the pool, so the output does not depend on the block length). Ages are audio frames: host notes of one frame in call order, then arpeggiator notes, ties by layer, so renders do not depend on the worker threads.

## 2.1 Full machine (2026-12-26)

Full emulated machine (`lle_golden`, `NS4_LLE_SYNTH_TAP=1`, `NS4_LLE_KEYS`), "Smooth Lead" with layer A forced to Poly; the key words are read from the posts of `pno2` and `org2` (`org1` is in no scenario).

| Run | Key words | Status |
|---|---|---|
| Key 60 struck three times with releases (`pno-key`) | voices 0, 1, 2; `0x08` on each at its key-up | VERIFIED (run) |
| 52 keys held, 24 upwards (`pno-key`) | `pno2` voices 0..15 take keys 24..39; keys 72..75 (notes 49 to 52) send `0x0c` for keys 24..27 and `0x0b` to the same voices 0..3 | VERIFIED (run) |
| The same (`org-key`) | `org2` voices 0..15 take keys 56..71, so one layer holds 48 | VERIFIED (run) |

The ARM harness with the sample layer programs "Grand Strings" and "Hot Brass" also gives 48 voices, but that harness has no sample storage, so no sample voice starts there: those runs say nothing about sample playback.

## 2.2 Sample layers start 56 records

Full machine, `lle_golden --scenario sy-key` with "Grand Strings" (layer A forced to Poly) as `eeprom-sample.bin` and a stand-in sample bound (`arm/sample.nsmp4`). A voice start is the write of `0x001C07CD` to the state word `0x92414 + 0x38 k` of the `sy` chip.

| Run (`NS4_LLE_KEYS`) | Voices started | Status |
|---|---|---|
| 64 keys 30..93 held, 24,000 ticks | records 0..55, then note 57 onwards reuses 1, 11, 12, 13, 16, 17, 18, 19 | VERIFIED (run) |
| Key 60 struck three times with releases | records 0, 1, 2 | VERIFIED (run) |

This run counted voice starts only. It was read as 56 voices per sample layer. s2.4 shows that 56 is the number of records and that the 49th key already cuts a voice.

## 2.3 Pedals and KB Hold in a full pool (2026-12-26)

ARM runs, "Smooth Lead" forced to Poly, 48 keys 24..71, then key 30 comes up and new keys are played (`tools/arm_voice_pool.py --pedals` and `--kb-hold`).

| Case | Taken by the next notes | Status |
|---|---|---|
| Sustain down, key 30 up (no `0x08` is sent) | key 30, then the oldest held (24) | VERIFIED (run) |
| Sostenuto holds the keys, key 30 up | key 30, then 24 | VERIFIED (run) |
| Sustain down, keys 40 then 30 up | 30, then 40: note-on order | VERIFIED (run) |
| Sustain down, 47 keys, key 30 up and struck again | its first voice is still taken first | VERIFIED (run) |
| KB Hold, key 30 up | first the oldest held (24), then 30, ahead of the older 25 | VERIFIED (run); the rule behind the second pick is open |

So a pedal does not protect a note whose key is up. The engine marks such voices (`SynthLayer::mark_key_up`). Under KB Hold it treats a lifted key as held, which differs from the second pick above.

## 2.4 Sample voices: 48 voices and 56 records (2026-12-26)

ARM runs (`tools/arm_sample_pool.py`) with one factory sample bound by the real loader. A record is started by `0x001C07CD` and cut by a lone `0x001C0794` on its state word. The harness has no SY chip, so the report the voice start waits for after a cut (`0xC01E2708..0xC01E27BC`, up to `0x258` ticks) is answered at once (ASSUMED). Without that, only the first key of a sample layer ever starts.

| Run | Result | Status |
|---|---|---|
| "Grand Strings", layer A Poly, 70 keys held | keys 1 to 48 take records 0 to 47; key 49 cuts record 0 and takes 48; keys 57 and 58 take records 0 and 1 again | VERIFIED (ARM) |
| Released keys, sustain, sostenuto, KB Hold, key struck again, velocity and pitch order | the same order as s1 and s2.3, KB Hold's second pick included | VERIFIED (ARM) |
| "Hybrid Str Whl" (A and B sample, C analog) | the 17th key cuts (16 keys x 3 layers = 48); every layer's voice, sample or not, also has a voice word on PNO or ORG | VERIFIED (ARM) |
| "Grand Strings", Unison 1 / 3 | 2 / 3 records a key; the first cut is on key 29 / 19 | VERIFIED (ARM) |
| "Oo Pad Whl", A analog, B sample with Unison 3, C off | key 19 cuts the oldest sample voice and keeps the older analog one; later keys cut both | VERIFIED (ARM) |
| A second sample ("Men+Women Mm", read whole: 5.8 MB) | 1 record a key, first cut on the 49th | VERIFIED (ARM) |

The ARM keeps three free lists of 48, 48 and 56 entries (`[engine + 0xD0 / 0x2DC / 0x4E8]`, read at `0xC01E75F8`). A sample voice takes one entry of each, a sample record from the third per Unison voice.

LLE (`lle_golden --scenario sy-key`, ARM and SY chip, `NS4_LLE_KEYS`, posts of the `sy` chip), with no stand-in for the report:

| Run | Result | Status |
|---|---|---|
| "Grand Strings", 58 keys held | key 49 cuts record 0, key 50 record 1, to key 58 record 9; records 0 to 55 then 0, 1 | VERIFIED (LLE) |
| Unison 3, 32 keys, and "Oo Pad Whl" as above | first cut on key 19 | VERIFIED (LLE) |

Engine: sample layers join the pool (`SAMPLE_POOL_RECORDS = 56`, `synth/voice_pool.rs`, `engine/voice_pool.rs`). Past 48 voices the oldest released, else oldest held, voice of any layer goes; past 56 records only a sample voice goes. A note with no sample or zone takes no voice (D1759). ASSUMED: a cut voice stops without a fade; a change of Unison under held notes changes the records they take; Mono and Legato sample layers keep their voice as other layers do; when both limits are passed at once the 48 are applied first.

Re-run of 2026-12-27 (`main` `a2d52f47`, `tools/arm_sample_pool.py`, "Grand Strings", sets `order` and `release`, then `order` with `--unison 2` and `--unison 3`): the 49th held key cuts record 0 and takes record 48, released notes go first by note-on age, and the first cut is on key 29 at setting 2 and key 19 at setting 3, as above. The port is in `main` by default since D1689; no engine change (VERIFIED (ARM)). The LLE rows were not re-run.

## 2.5 Why one hardware clip scores worse with the pool (2026-12-26)

[Pull request 1704](https://github.com/ymatrix1/nd-matrix-1/pull/1704) found that the `sine_pluck` clip ("Sine-Saw Plk Whl": one Poly layer, sine, low-pass at 185 Hz, long decay) has 6.7 dB less 1.5 to 3 kHz (presence) with the pool than under `--legacy-synth-voice-pool`. One key struck repeatedly, release still sounding, 1.5 to 3 kHz around each onset:

| Render | First strike | Later strikes | Status |
|---|---:|---:|---|
| Engine, pool (`ns4 render-patch`, 10 strikes, total band dB) | -30.1 | -30.1 (median) | EMPIRICAL |
| Engine, `--legacy-synth-voice-pool` | -30.1 | -9.1 (median) | EMPIRICAL |
| LLE voice chip (`lle_golden --scenario pno-key`, `pno2`, synth tap, 6 strikes, dB over the 20 Hz to 1 kHz band) | -33.4 | -34.3 to -45.7 | VERIFIED (LLE) |

With ten different keys the two engine renders measure the same. The legacy path reuses the sounding voice and restarts it (envelope to 0.01, phase to 0), which is a step in the signal: about 21 dB of extra presence on each restrike. The firmware gives the strike a new voice (s1) and the DSP code shows no such step, so the pool port stays. INFERRED: the clip preferred the legacy path because of this click; the clip is not available here to remove the clicks and score it again. The engine is far under the hardware in this band either way (PR 1704), so what the recording has there is still missing and not traced.

## 3. Reproduce

```bash
C=target/fw_unpacked
```

```bash
uv run --with unicorn python tools/arm_voice_pool.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/Smooth Lead.ns4p"
```

```bash
uv run --with unicorn python tools/arm_voice_pool.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "target/programs/Program/Bank A/12dB Sweep.ns4p" --as-is
```

Sample voices (s2.4); the program, sample and backup are local:

```bash
uv run --with unicorn --with numpy python tools/arm_sample_pool.py $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program "factory_programs/Program/Bank D/Grand Strings.ns4p" --ns4b ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --set release
```

## Implications

The legacy path cuts earlier than the hardware as soon as one layer needs more than 16 voices, and drops the release tail a second strike of a key should leave sounding.

## Follow-ups

- The DSP's handling of `0x0c`, and any voice-finished report back to the ARM.
- Stealing under the arpeggiator was not run.
- Arpeggiator steps and Mono still restart a sounding voice as the legacy path does (s2.5); whether they click against the DSP code is not measured.
- Whether a cut sample voice fades (the SY report that frees it) is not measured.
- The rule that picks the second voice under KB Hold is open (s2.3).
