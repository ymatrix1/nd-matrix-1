# Piano Soft Release under the sustain pedal

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, Velvet Grand Med 6.1 (exponential release) and EP1 Deep Timbre Lrg 6.1 (shaped), note 60, velocity 90. Nothing was checked on hardware.
- **Question:** what does Soft Release do at a pedal lift and at half pedal ([piano-dyncomp-soft-release](piano-dyncomp-soft-release.md) follow-up)?

## Result

| Event | Soft Release off | on | Tag |
|---|---|---|---|
| Plain key release, Velvet: `F16` of the note's records | `0.998954` | `0.999475` | VERIFIED (run) |
| Pedal lift after key-up, or key-up after the lift | as the plain release | as the plain release | VERIFIED (run, scenarios `a`, `c`) |
| Half pedal (CC64 = 64) at key-up, Velvet | `0.999958`, `0.999814` | the same | VERIFIED (run, scenario `half`) |
| Half pedal at key-up, EP1 | `0.999411`, `0.997374` | the same | VERIFIED (run) |
| Shaped release (EP1): note records | hold and the shaped words | the same | VERIFIED (run) |
| Level of the key-up sample, Velvet, plain release | `1.0` | `0.4559` | VERIFIED (run) |
| Level of the key-up sample, Velvet, half pedal then lift | `1.0` | `0.5176`, not the plain 0.4559 | EMPIRICAL, not modelled |

## Implications

- The engine already does this: a pedal lift takes the release of the switch, and under a half pedal it does not use the sound's codes (`piano/soft_release_pedal_tests.rs`). No behaviour change.
- The half pedal's own damping words are not what the engine uses (it has a fixed 180 ms, ASSUMED); that is the half pedal law, not Soft Release.

## Reproduce

```bash
uv run --with unicorn python tools/arm_piano_keyup.py target/fw_unpacked/bank0_CODE.bin \
    target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap --ns4b "<backup>.ns4b" \
    --npno "Piano/Grand/Velvet Grand Med 6.1.npno" --skip-spin --scenario plain --scenario a \
    --scenario c --scenario half [--soft-release]
```

For EP1 use `--npno "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno"`. The columns `f14`, `f12`, `f11` hold the shaped words (records 80 and 81 at key-up: `1.00712419`, `-0.00716352463`, `0`). With and without `--soft-release` the two EP1 reports differ only in the level of the key-up sample.

## Follow-ups

- The half pedal damping words per sound: answered and ported opt-in ([piano-half-pedal](piano-half-pedal.md)).
- The key-up level after a half pedal with Soft Release on (measured there, law not traced).
- The normal envelope of shaped and timed-ramp releases (the ARM law of the words is not traced).
