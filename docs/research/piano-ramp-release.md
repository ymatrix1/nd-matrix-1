# The timed-ramp piano release from the ARM

- **Checked date:** 2026-12-24.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, three factory sounds. Nothing was checked on hardware.
- **Question:** what ends a release of type 1 (timed ramp) with Soft Release off? The harness saw a hold word and nothing after it ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s6).

## Result

| Item | Result | Tag |
|---|---|---|
| Why the harness saw no end | The release routine `0xC00B61AC` reads the voice gain `L` (slew field `F15`) back from the sample DSP (`0xC00B6318`) before it writes; the emulator does not answer that read | VERIFIED (listing; the write appears once the read is answered) |
| What it writes | `F14 = 1.0`, `F12 = 0`, `F16 = 1.0` and `F11 = -(L // n)` in Q23: a linear fall from `L` to zero in `n` updates | VERIFIED (run) |
| Time | `t = 1000 * 10^(code / 20)` us rounded to 100 us, the 101 words of the table at `0xC0283C48`; `n = (t / 100 * 2205) / 1000` | VERIFIED (table equal at 101 of 101; `n` equal on 9 runs of 3 sounds, 12 voices) |
| Code | The per-key release code, file byte `0x238 + note` | VERIFIED (same runs) |
| Sounds | DX RubbaTines, DX7 FullTines, DigiGrand 2, EGrand 3, Ital Harpsich 1B Long. Factory per-key codes 19 to 57 | VERIFIED (file bytes) |
| Soft Release | With file byte `0x43C` = 1 the release is exponential instead ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s3); Ital Harpsich has no such data and ramps | EMPIRICAL (the second half: from the file byte) |

Example: DX RubbaTines, note 60, code 23: 14.3 ms.

## Port

Part of `--firmware-piano-release-time` (`piano/ramp_release.rs`, default off). A released voice of a type 1 sound loses `env / (t * sample_rate)` per host sample from the gain it had when the ramp began.

ASSUMED: one SMP update per two DSP frames (21,701 Hz; the ARM counts 22,050 per second, so the hardware time is 1.6 % longer than the ARM's intent); the slew rate word, which keeps decaying a held note, is left out of the ramp. A half pedal release keeps the engine's time while the pedal stays half down. `--piano-slew-fw` voices and sounds without a level model keep theirs.

## Reproduce

```bash
uv run --with unicorn python tools/arm_piano_ramp_release.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Digital/DX RubbaTines Lrg 6.0.npno"
```

## Implications

- 9 factory piano layers in 9 programs use a ramp sound ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) s6).

## Follow-ups

- A hardware recording of one key release of DX7 FullTines.
- Whether other release paths that the harness shows as silent also wait for a DSP read (`0xC0066E64`).
- The LLE answered this read with 0 until 2026-12-29, so it never ramped ([lle-ramp-release-read](lle-ramp-release-read.md)).
