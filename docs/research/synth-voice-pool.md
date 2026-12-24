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

| | Default | `--synth-fw-voice-pool` |
|---|---|---|
| Voices | 16 per layer | 48 shared (`synth/voice_pool.rs`, `engine/voice_pool.rs`) |
| Same key again (polyphonic layer) | reuses its voice | new voice |
| Cut voice | released before held, then oldest note-on (`--legacy-synth-steal`: quietest amp envelope) | released before held, then oldest note-on |

ASSUMED in the port: a voice whose envelope has ended is free; a cut voice stops without a fade; notes held by a pedal count as held; direct (multitimbral) notes beyond the limit are cut at the next block, engine notes at once, and the voices an arpeggio step starts (one, up to 16 per layer in Poly) one frame after it (the range renders frame by frame while an arpeggio could pass the pool, so the output does not depend on the block length). Ages are audio frames: host notes of one frame in call order, then arpeggiator notes, ties by layer, so renders do not depend on the worker threads.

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

The default cuts earlier than the hardware as soon as one layer needs more than 16 voices (the hardware shares 48), and never later. Both cut in the same order, unless `--legacy-synth-steal` is set.

## Follow-ups

- Default flip: the owner's decision (D22).
- The DSP's handling of `0x0c`, and any voice-finished report back to the ARM.
- Stealing with notes held by sustain or sostenuto, KB Hold and the arpeggiator was not run.
