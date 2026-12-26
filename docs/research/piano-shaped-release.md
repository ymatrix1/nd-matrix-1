# The shaped piano release from the ARM

- **Checked date:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, factory bank v1.66, and the v1.68 update file for the table location. Nothing was checked on hardware.
- **Question:** what are the two words of a shaped release, which [piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s6 left as an untraced law?

## Result

| Item | Result | Tag |
|---|---|---|
| Source of the words | Two tables of 50 words in the ARM image, `CODE + 0x2AE154` and `+ 0x2AE21C` (v1.68: `0x2AE4BC`, one block): `F14 = A[code] / 2^23`, `F12 = -B[code] / 2^23`, `F16 = 1` | VERIFIED (listing `0xC00B602C..0xC00B6110` and runs) |
| Code | The per-key release code at file byte `0x238 + note`, also for classes whose exponential release reads the stroke record (EP1 is class 2) | VERIFIED (run: patching the two fields apart) |
| Runs | EP1, Wurlitzer 1 and Clavinet D6 at notes 36, 60 and 84: both words equal the table entry, 9 of 9 | VERIFIED (run, `tools/arm_piano_shaped_release.py`) |
| Codes from 50 on | The ARM writes a negative `F16` whose size is the exponential time of the code ([piano-release-time](piano-release-time.md)) | EMPIRICAL (one-off runs at codes 50 and 52) |
| Factory files | The 12 shaped sounds use per-key codes up to 34 | VERIFIED (file bytes) |
| Envelope | Per SMP update `u = max(F12 + F14 u, 0)` from 1 and the gain is multiplied by `u` (`piano/smp_slew.rs`); one update per two DSP frames | recursion VERIFIED on the SMP oracle ([smp-slew](smp-slew.md)); the update rate is ASSUMED |

## Port

`--firmware-piano-shaped-release` (`PianoLayer::firmware_shaped_release`, default off), with the tables read at setup from the OS update file named by `NS4_WAVE_TABLES` (D128). A released voice of a shaped sound falls by the recursion, with Soft Release off or on (the ARM sends the same words). A half pedal release keeps the engine's time while the pedal stays half down. Codes from 50 on, sounds without a level model and the `--piano-slew-fw` envelope keep the engine's release.

On `Classic Wurly`, note 60, the first 100 ms to 200 ms after the key release is 14 dB quieter than the engine's 80 ms fall (one render).

## Reproduce

```bash
uv run --with unicorn --with capstone python tools/arm_piano_shaped_release.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno"
```

## Implications

- 73 factory piano layers in 69 programs use a shaped sound ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s6).

## Follow-ups

- A hardware recording of one key release of an electric piano.
- What ends a timed ramp (the other unported release type).
- The damping the ARM gives a re-struck voice.
