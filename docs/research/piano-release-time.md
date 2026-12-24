# Piano release time from the sound

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, five factory sounds. Nothing was checked on hardware.
- **Question:** what time constant does a released note have, against the engine's fixed 80 ms (180 ms with Soft Release)?

## Result

The ARM writes the decay factor `F16` of the release from a code of the sound: `tau = 44 ms * 2^((code - 46) / 6)`, with `tau = -2 / (43,402.34 * ln F16)` (the update rate of one per two frames is ASSUMED, as in [smp-slew](smp-slew.md)).

| Item | Result | Tag |
|---|---|---|
| Law | Codes 41, 42, 43, 45, 46, 47, 48, 49, 51, 52, 55 give 24.8, 27.8, 31.2, 39.2, 44.0, 49.4, 55.4, 62.2, 78.3, 87.8, 124.1 ms (within 0.43 %) | EMPIRICAL (run; the comparison with the codes is a one-off script, `tools/arm_piano_keyup.py` prints the times) |
| Normal code | Classes 1, 2, 3, 5, 6: stroke record byte `+0x72`. Others: per-key table at file byte `0x238` | EMPIRICAL on classes 5, 6 and 15 (same runs); 1, 2, 3 as [piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s3 |
| Soft Release code | Stroke record byte `+0x73`, only with file byte `0x43C` = 1 | EMPIRICAL (Velvet Grand, White Grand, Ballad EP1; Bright Grand Sml has no data and keeps its time) |

Sounds run: Velvet Grand, Felt Upright, Bright Grand Sml, Ballad EP1, White Grand; notes 36, 60, 84; velocity 90; Soft Release off and on.

## Port

`--firmware-piano-release-time` (`PianoLayer::firmware_release_time`, default off): an exponential release takes its sound's time, with Soft Release off or on; a timed ramp takes it with Soft Release on only. A note released under a half pedal takes the engine time while the pedal stays half down and the code of the sound after the lift. Release codes above 100 are clamped (ASSUMED). Shaped releases, the ramp without Soft Release, the `--piano-slew-fw` envelope and sounds without a level model keep the engine's time. 21 of the 38 factory sounds are exponential; 253 piano layers in 232 factory programs use one (one-off count, not committed).

`--firmware-piano-soft-release` alone is unchanged: it scales the engine's 80 ms by the ratio of the two codes.

## Follow-ups

- Hardware clip of one key release.
- The normal envelope of shaped and timed-ramp releases.
