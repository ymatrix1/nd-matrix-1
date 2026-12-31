# LLE: the rotor update's DSP read, on a rotary speed change

- **Checked:** 2026-12-31 (bean `ns4-t6qa`)
- **Sources (local, never committed):** OS v1.66 images, factory bank v1.66 programs `Bank A/B3 Chords n Solo` (rotary on) and `Bank A/B3 Old Forest`; `lle_engine_run`.
- **Question:** the unicorn harness answered the ARM's rotor read with 0 ([arm-part-activation](arm-part-activation.md) s1). Does the LLE answer it on a speed change, and does the answer change what the ARM does?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Runs

`lle_engine_run --runs 1 --ticks 24000 --keep-boot-ports --volume 127 --cc 1200:4:127 --fx-reverb off --fx-routing firmware --master-clock --return-log 400000 --note-on 1500:60:100 --cc 3000:108:127 --cc 12000:108:0 --note-off 22000:60 --dump-msgs DIR`, `NS4_LLE_FIR_ACCEL=1`; CC 108 is rotary speed (slow to fast and back). Once with the default `NS4_LLE_LIVE_RETURN=1`, once with `0`.

| Measure (`B3 Chords n Solo`) | Result | Tag |
|---|---|---|
| Reads of PNO core 1 `DM 0xB2F1C` (`lr 0xC020D484`) and `0xB2F1D` (`0xC020D654`) | 3 each; the first of each before the word was fetched | VERIFIED (run) |
| Messages to every chip, read answered against read stubbed | identical | VERIFIED (run) |
| Host buffer, answered against stubbed | identical | VERIFIED (run) |
| Same run without the two CC 108 events | PNO core 1 messages and the audio differ, so the speed change did happen | VERIFIED (run) |

`0xC020D484` is in the routine that starts at `0xC020D410`, the rotor update the older note names at `0xC020D41C`. That note gives the address as `DM 0xB2F23`; this run reads `0xB2F1C` and `0xB2F1D` and never `0xB2F23`. What reads `0xB2F23` was not traced.

`B3 Old Forest` reads the same two words the same number of times.

## Implications

- The harness's stubbed rotor read does not change a slow or fast change in these runs.
- Not covered: the Stop (brake) mode, where the older note expects the ARM to compare the phase with a stop angle. It is a menu setting that these runs do not set.

## Follow-ups

- Run a rotor stop with a stored Stop mode.
