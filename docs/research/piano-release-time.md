# Piano release time from the sound

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, five factory sounds. Nothing was checked on hardware.
- **Question:** what time constant does a released note have, against the engine's fixed 80 ms (180 ms with Soft Release)?

## Result

The ARM writes the decay factor `F16` of the release from a code of the sound: `tau = 44 ms * 2^((code - 46) / 6)`, with `tau = -2 / (43,402.34 * ln F16)` (the update rate of one per two frames is ASSUMED, as in [smp-slew](smp-slew.md)).

| Item | Result | Tag |
|---|---|---|
| Law | With the codes patched in memory, codes 13 to 83 give the law within 2.2 % (under 0.5 % at 41 to 58; the ARM is shorter at the top: 1.4 % at 77). From code 100 on a record code stops at 21.475 s | VERIFIED (run, `tools/arm_piano_release_time.py`) |
| Normal code | Classes 1, 2, 3, 5, 6: stroke record byte `+0x72`. Others: per-key table at file byte `0x238` | VERIFIED for the field read on Velvet Grand, Felt Upright, White Grand (record) and Ballad EP1 (per key); 1, 2, 3 as [piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s3 |
| Soft Release code | Stroke record byte `+0x73`, only with file byte `0x43C` = 1 | VERIFIED (field read, same runs); EMPIRICAL for the factory codes (Velvet Grand, White Grand, Ballad EP1; Bright Grand Sml has no data and keeps its time) |

Sounds run: Velvet Grand, Felt Upright, Bright Grand Sml, Ballad EP1, White Grand; notes 36, 60, 84; velocity 90; Soft Release off and on.

## Port

`--firmware-piano-release-time` (`PianoLayer::firmware_release_time`, default off): an exponential release takes its sound's time, with Soft Release off or on; a timed ramp takes it with Soft Release on and falls linearly without it ([piano-ramp-release](piano-ramp-release.md)). A note released under a half pedal takes the engine time while the pedal stays half down and the code of the sound after the lift. Times above 21.475 s are clamped, as the ARM does for record codes. A per-key code of 106 gave no release write at all (factory per-key codes end at 57). Shaped releases, the `--piano-slew-fw` envelope and sounds without a level model keep the engine's time. 21 of the 38 factory sounds are exponential; 253 piano layers in 232 factory programs use one (one-off count, not committed).

`--firmware-piano-soft-release` alone is unchanged: it scales the engine's 80 ms by the ratio of the two codes.

## Reproduce

```bash
uv run --with unicorn --with capstone python tools/arm_piano_release_time.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Digital/Ballad EP1 Med 6.0.npno"
```

The factory codes of the 38 sounds: stroke records 13 to 77, Soft Release field up to 64, per-key table up to 57 (one-off scan).

## Follow-ups

- Hardware clip of one key release.
- The normal envelope of shaped releases (timed ramp: [piano-ramp-release](piano-ramp-release.md)).
