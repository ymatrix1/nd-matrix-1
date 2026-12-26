# The half pedal damping of the piano from the ARM

- **Checked date:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, factory bank v1.66. Nothing was checked on hardware.
- **Question:** the follow-ups of [piano-soft-release-pedal](piano-soft-release-pedal.md): what damping does a half pedal (CC64 = 64) give per sound, and what is the key-up level afterwards?

## Result

| Item | Result | Tag |
|---|---|---|
| Source of the word | `F16 = -T[code] / 2^23`, `T` the 101-entry table at `CODE + 0x52B8C8`; it is the exponential release law ([piano-release-time](piano-release-time.md)) | VERIFIED (listing `0xC00B7244..0xC00B7298`, runs) |
| Code | per-key release code (file byte `0x238 + note`) plus an offset, at most 100 | VERIFIED (runs with the three code fields patched apart) |
| Two-voice classes (1, 2, 3, 5, 6) | main voice (record 81) offset 15, added voice (record 80) offset 28 | VERIFIED (Velvet Grand, EP1: 6 of 6 notes; the voices told apart by their level words) |
| The extra voice | the ARM writes its own offset, but the sample DSP holds it at gain 0 ([smp-slew](smp-slew.md) s6): it is never heard | VERIFIED there |
| Single-voice classes | offset 0 (the ordinary time of the key code) | VERIFIED (Ballad EP1, class 15: 3 of 3); EMPIRICAL on 7, 14, 16 (one note each) |
| Clavinet (class 4) | the note is held (`F16 = 1.0`) | VERIFIED (3 of 3) |
| Pedal pressed half after the note-on | the same words | VERIFIED (Velvet Grand, Clavinet D6, note 60) |
| Key-up sample after a half pedal | another record, from the strike: s2 | VERIFIED (run) |

## 2. The key-up after a half pedal (2026-12-24)

The difference is decided at the note-on, not at the release. With CC64 = 64 down when the key is struck, the extra voice takes the second normal stroke (position `T + 20`) instead of the damper-down stroke, exactly as with String Res off. The key-up starts from that voice ([piano-release-level](piano-release-level.md)), so it picks another record. With Soft Release off both records clamp to the same level; with it on the level differs too.

| Run (note 60, velocity 90, Soft Release on) | Key-up record offset, `F15` | Tag |
|---|---|---|
| Velvet Grand, CC64 = 64 before the note-on, lifted before or after the note-off | -61, `0.517632` | VERIFIED |
| Velvet Grand, CC64 = 64 after the note-on; CC64 = 40, 63, 65, 100 or 127 before it; no pedal | -50, `0.455861` | VERIFIED |
| Felt Upright, CC64 = 64 before the note-on; no pedal | -60, `0.511687`; -50, `0.455861` | VERIFIED |
| EP1 (no damper-down stroke), either | -50, `0.203063` | VERIFIED |

Each row is one boot per case: runs that reused a booted machine gave records that depended on the earlier notes (the slot effect of [piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s5). Test `half_pedal_key_ups_equal_the_arm`.

## Port

`--firmware-piano-half-pedal` (`PianoLayer::firmware_half_pedal`, default off): a note struck under the half pedal takes the second normal stroke as its extra voice and key-up start (s2, `piano/gating.rs`); a voice released under a half pedal takes `44 ms * 2^((key_code + offset - 46) / 6)` while the pedal stays half down, or holds on the Clavinet; after the lift it takes the ordinary release. The time comes from the release law, within 2.2 % of the table, so nothing is read from the image. Without the switch the engine keeps its fixed 180 ms (ASSUMED). The engine starts the muted extra voice by default, so under the switch it falls with the main voice, not at offset 28. The added voice of Unison takes the main voice's offset (ASSUMED: not run). The switch does not act on `--piano-slew-fw` voices: the slew is their whole envelope.

## Reproduce

```bash
uv run --with unicorn --with capstone python tools/arm_piano_half_pedal.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"
```

## Implications

- A half pedal rings longer than the engine's 180 ms: on a grand at code 46, 247 ms.

## Follow-ups

- The half pedal band of the pedal jack (MIDI has the one value 64).
