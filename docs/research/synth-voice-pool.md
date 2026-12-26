# The synth voice pool of the ARM

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** the ARM images, the EEPROM and factory programs "Smooth Lead" (layer A forced to Poly), "12dB Sweep" and "Aeon Pad Whl" (layers A, B and C); `tools/arm_voice_pool.py`.
- **Question:** how many voices does a synth layer get, how do layers A, B and C share them, and which note is cut when none is free (audit G21)?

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

Default since [D1599](../decisions/D1599-synth-voice-pool-on-by-default.md) for Analog, Wave and FM layers; sample layers, and every layer under `--legacy-synth-voice-pool`, take the last column.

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

## 2.2 Sample layers have 56 voices

Full machine, `lle_golden --scenario sy-key` with "Grand Strings" (layer A forced to Poly) as `eeprom-sample.bin` and a stand-in sample bound (`arm/sample.nsmp4`). A voice start is the write of `0x001C07CD` to the state word `0x92414 + 0x38 k` of the `sy` chip.

| Run (`NS4_LLE_KEYS`) | Voices started | Status |
|---|---|---|
| 64 keys 30..93 held, 24,000 ticks | records 0..55, then note 57 onwards reuses 1, 11, 12, 13, 16, 17, 18, 19 | VERIFIED (run) |
| Key 60 struck three times with releases | records 0, 1, 2 | VERIFIED (run) |

So a sample layer has 56 voices, matching Nord's update history for OS v1.30 (48 to 56). Open: the steal order (not oldest first here; the harness serves no release mask), whether it depends on the sample, and how sample voices count in a program that also has other layers. The engine leaves sample layers on 16 voices a layer.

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

## Implications

The legacy path cuts earlier than the hardware as soon as one layer needs more than 16 voices, and drops the release tail a second strike of a key should leave sounding.

## Follow-ups

- The DSP's handling of `0x0c`, and any voice-finished report back to the ARM.
- Stealing under the arpeggiator was not run.
- The rule that picks the second voice under KB Hold is open (s2.3).
