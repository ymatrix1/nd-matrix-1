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
| Envelope | Per SMP update `u = max(F12 + F14 u, 0)` from 1 and the gain is multiplied by `u` (`piano/smp_slew.rs`); one update per two DSP frames | recursion and the update rate VERIFIED on the SMP oracle ([smp-slew](smp-slew.md), [smp-interrupt-rate](smp-interrupt-rate.md)) |

## Port

`PianoLayer::firmware_shaped_release` (on by default since [D2162](../decisions/D2162-the-shaped-piano-release-is-the-default.md), `--legacy-piano-shaped-release` turns it off; Clavinet sounds follow `firmware_clav_release`, D1862), with the tables read at setup from the OS update file named by `NS4_WAVE_TABLES` (D128). A released voice of a shaped sound falls by the recursion, with Soft Release off or on (the ARM sends the same words). A half pedal release keeps the engine's time while the pedal stays half down. Codes from 50 on, sounds without a level model and the `--piano-slew-fw` envelope keep the engine's release.

On `Classic Wurly`, note 60, the first 100 ms to 200 ms after the key release is 14 dB quieter than the engine's 80 ms fall (one render).

## Against the LLE (2026-12-27)

83 piano only factory programs, `tools/lle_full_census.py` (bus tap, note 60, key up after 0.33 s), effects off. EMPIRICAL.

| Native | Tail over 10 dB | Mean absolute tail gap, dB |
|---|---:|---:|
| default before | 66 of 81 | 15.8 |
| default with the Clavinet release | 60 | 10.6 (6 programs closer, none further) |
| `--piano-keyup-fw` | 6, all Clavinet | 6.3 |
| `--piano-keyup-fw` and shaped release, all sounds | 0 | 1.0 |

With the key-up level matched (`--piano-keyup-fw`), the release curve of the 39 programs the shaped release changes (10 ms windows over 180 ms) is a median 0.63 dB from the LLE against 12.9 dB without it. A released Clavinet is silent within about 10 ms in the LLE.

**Why only Clavinet is the default.** Under the default engine key-up (D1760) the shaped release moves 32 electric piano programs further from the LLE in the tail (6 closer), because the engine lacks the firmware's key-up energy there, and earlier EP demo recordings agree with the slower engine tail within 1 to 7 dB ([ep-classics-demos](ep-classics-demos.md)). The Clavinet does not involve the key-up level. Revisit the other shaped sounds when the key-up level is settled (issue 1721).

**2026-12-29:** with the key-up reading the note's level (D1912) the electric pianos move closer, not further: 28 programs closer, none further ([piano-release-lle-2026-12](piano-release-lle-2026-12.md)). The default flip of D2026 was tried on 2026-12-30 and is not made: [piano-shaped-release-flip](piano-shaped-release-flip.md).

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
