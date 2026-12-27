# String Res in the firmware: the stroke of the extra voice

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 `bank0_CODE.bin` (listed with capstone), the factory backup `.npno` files, the ARM harness (`arm_keydown.build_rig`, `arm_piano_load`). The probe scripts were scratch files, so harness rows are EMPIRICAL unless a committed test checks them.
- **Question:** what does `String Res` do to the piano voices, and where does `Piano String Res Level` act?

## 1. The switch

`Edt_Pno_kAcoustic` (id `0x157`) is handled at `0xC011A9B4`: bit 0 of the value goes to `[core + 0x2C7]` (also `+0x2C8`, `+0x352`), values 2 and 3 set `[core + 0x360]` (VERIFIED, listing). Reading the two bits as String Res and Soft Release is ASSUMED from the order of the panel button.

## 2. What changes

The note-on routine `0xC00AD77C` builds the extra voice of [piano-extra-voices](piano-extra-voices.md) on the path `0xC00AD8D4` when `[core + 0x2C7]` and `[core + 0x2C6]` bit 0 are set and the key has an entry in `[sound + 0x5F13]`; else on `0xC00AD7BC`. `[core + 0x2C6]` read 1 for Velvet Grand and Amber Upright and 0 for Ballad EP1, Wurlitzer 1 and Clavinet D6.

Level calls at velocity 90, extra voice first, Q23:

| Sound, note | `[core + 0x2C7]` = 1 | = 0 |
|---|---|---|
| Velvet 36 | 3567956, 3609414 | 4004896, 3609414 |
| Velvet 60 | 3178688, 3215622 | 3106086, 3215622 |
| Velvet 84 | 2864794, 2864794 | 3252986, 2864794 |
| Amber 60 | 2353973, 2353973 | 2931755, 2353973 |
| Amber 84 | 3290784, 3215622 | 3651353, 3215622 |

- The main voice never changes. The extra voice takes the damper-down stroke with the bit set and a second normal stroke (position `T + 20`) with it clear. VERIFIED: the engine's `NpnoLevel::voices_string_res` reproduces both columns (test `string_res_off_matches_the_firmware_levels`).
- Velvet 100 and Amber 100, Ballad EP1, Wurlitzer 1 and Clavinet D6 (four notes each): the same levels either way. EMPIRICAL (one run).
- `CC64` does not change the choice (EMPIRICAL, Velvet 60; [piano-extra-voices](piano-extra-voices.md) s2 for the pedal).

So the factory default of the engine (damper-down stroke wherever the root has one) is String Res **on**. The engine used the program's String Res only to run 12 invented resonators.

## 3. The level menu

`Piano String Res Level` stores `10^(dB/20) * 2^23` at `0xC0539584` ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md) s2).

| Finding | Tag |
|---|---|
| No read of `0xC0539584` during a note-on | EMPIRICAL (memory hook, Velvet 60) |
| `0xC00C06D4` sums the positive entries of a list, counts them and scales the result by the layer's word of `0xC0539584` | VERIFIED (listing `0xC00C06D4..0xC00C07B4`) |
| Its callers are `0xC00AE144`, `0xC00AEB0C`, `0xC00AED38` | VERIFIED (branch scan) |
| None of held keys, pedal down, or a silent key struck before a loud one reaches it in the harness | EMPIRICAL |

It looks like the level of a resonance that depends on the held notes (ASSUMED). It is not ported.

**Update 2026-12-26:** it is the level of the partial resonance voices, ported in full ([piano-resonance-voices](piano-resonance-voices.md) s6).

## 4. Port

`--firmware-piano-string-res` (`PianoLayer::firmware_string_res`, default off): String Res off removes the damper-down stroke from the extra voice; the 12 modal resonators are silent in both states. `Piano String Res Level` has no effect under the switch. `--firmware-all` does not set it.

## 5. The resonance job is reachable: it needs the voice levels from the DSP (2026-12-24)

The job `0xC00AE174` (the only caller of `0xC00C06D4` besides two sites of another routine) reads the level of all 114 sample voices back from the sample DSP (`0xC00B6BB0`, DM `0x92772..`, two voices per word) before it builds anything. The emulator does not answer that read, so the job always stopped early: that is why no scenario of s3 reached the level sum. `tools/arm_piano_string_res_voices.py` answers it with one chosen word.

| Run (Velvet Grand, keys 48 52 55 held, then 72 or 79 struck) | String Res on | off | Tag |
|---|---|---|---|
| Job calls / level reads / voice builds / level sums | 1 / 114 / 3 / 1 | 0 | VERIFIED (run) under the stand-in |
| Voices started by the strike | 6 | 2 | VERIFIED (run) under the stand-in |

So the firmware's String Res resonance is **extra sample voices** started at a strike, chosen from the held keys and the levels of the sounding voices, not an effect on a DSP. The engine's 12 modal resonators stand in for it (ASSUMED) on 223 factory programs.

The stand-in word (`0x009C009C`, a quiet voice; `0x00EC00EC` stops the walk at the first voice) is not a measured DSP value, so neither which voices are picked nor their levels can be taken from these runs.

```bash
uv run --with unicorn python tools/arm_piano_string_res_voices.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"
```

## 6. No DSP-side resonance (2026-12-26)

`tools/arm_piano_string_res_dsp.py` holds three keys, strikes and releases a fourth and presses and lifts the pedal, with String Res on and off, and lists every ARM to DSP message (the level read answered as in s5).

| Sound | Chips that differ | Differing words outside the per voice arrays | Tag |
|---|---|---|---|
| Velvet Grand | sample DSP (SMP) only; the PNO DSP gets the same 15 messages | none | VERIFIED (run) |
| Astoria Grand | the same | none | VERIFIED (run) |
| Amber Upright | the same | none | VERIFIED (run) |

FX, ORG and SY get no message either way. The menu handlers of both settings only write ARM memory (`0xC011A9B4`, `0xC011C890`, VERIFIED listing). So String Res is sample voices alone: there is no DSP resonance to port.

## Implications

- With the switch, an A/B of String Res on and off compares the firmware's two stroke choices.

## Follow-ups

1. The resonance voices are ported opt-in: [piano-resonance-voices](piano-resonance-voices.md). The DSP levels only steer the reuse of quiet voices.
2. ~~Whether a DSP adds a sympathetic resonance~~ None that String Res switches or feeds (s6).
