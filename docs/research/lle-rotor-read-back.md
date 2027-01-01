# LLE: the Leslie input level read, on a rotary speed change

- **Checked:** 2027-01-01 (bean `ns4-t6qa`)
- **Sources (local, never committed):** OS v1.66 ARM and SHARC images (container fnv1a64 `5fd75f195e3671be`), factory bank v1.66 programs `Bank A/B3 Chords n Solo` (rotary on) and `Bank A/B3 Old Forest`; `lle_engine_run`, a local listing of `bank0_CODE.bin`.
- **Question:** the unicorn harness answered the ARM's read in the routine at `0xC020D410` with 0 ([arm-part-activation](arm-part-activation.md) s1). Does the LLE answer it on a speed change, and does the answer change what the ARM sends?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. What is read

`DM 0xB2F1C` and `0xB2F1D` on PNO core 1 are the two lanes of the Leslie processor's **input peak follower**, `max(|x0|, |x1|, previous * k)` ([leslie-cab-tables](leslie-cab-tables.md) s4; `input_mix` in `crates/nord-core/src/fx/fw_leslie_eq_main.rs`). They are a signal level, not a rotor phase.

| Finding | Tag |
|---|---|
| The routine compares each word it read with `0.003` (the `f32` at `0xC020D688`), less than, and returns 1 when the input is below it (both lanes, or one lane on the path that reads one) | VERIFIED (listing) |
| The speed target setter `0xC020DA80` ([fx-leslie](fx-leslie.md) s11) calls it (`0xC020DB00`). Three other call sites exist (`0xC002A4BC`, `0xC0112410`, `0xC01127D0`), not traced | VERIFIED (listing) |
| No read without a CC 108 event; reads with one. Program recall alone reads nothing in these runs | VERIFIED (run) |

So the routine asks whether the Leslie input is silent. [arm-part-activation](arm-part-activation.md) calls the value a rotor phase at `DM 0xB2F23`; that reading or address may be wrong (ASSUMED: an inference from the above, not checked on that note's runs). These runs never read `0xB2F23`.

## 2. Runs

`lle_engine_run --runs 1 --ticks 24000 --keep-boot-ports --volume 127 --cc 1200:4:127 --fx-reverb off --fx-routing firmware --master-clock --return-log 400000 --dump-msgs DIR`, `NS4_LLE_FIR_ACCEL=1`, on `B3 Chords n Solo`. CC 108 is rotary speed. Each case once with `NS4_LLE_LIVE_RETURN=1` (the default) and once with `0`.

The first read of a word the LLE has not fetched yet answers 0. So case A sends a first CC at tick 2,000 to get past that, and its changes at 3,000 and 12,000 are answered from the core.

| Case | Events | Messages to every chip and host buffer, answered against stubbed | Tag |
|---|---|---|---|
| A, key held | note 60 on 1,500, off 22,000; CC 108 = 0 at 2,000, 127 at 3,000, 0 at 12,000 | identical | VERIFIED (run) |
| B, no key | CC 108 = 127 at 3,000, 0 at 12,000 | identical | VERIFIED (run) |

Case A, read word (`--probe pno1:0xB2F1C:2`, runs cut at the tick): 0.176 at tick 3,000 and 0.094 at tick 12,000 with the key held, second lane 0. Both are above 0.003, so there the answered routine returns "not silent" and the stubbed one "silent". The 3,000 tick probe used a run with CC 108 = 127 at 2,900.

Control: case A without the events at 3,000 and 12,000 gives another host buffer, so those changes do reach the sound.

`B3 Old Forest` with CC 108 = 127 at 3,000 and 0 at 12,000 reads the same two words.

## Implications

- In these slow and fast changes the stubbed read gives the same messages and audio, although the routine's answer differs while a key is held.
- Not covered: a Stop (brake) mode. It is a menu setting these runs do not set, and a stop is where "is the input silent" could matter. In case B the live level is silent like the stub, so B says nothing about that difference.

## Follow-ups

- Run a stored Stop mode, with and without signal, answered against stubbed.
- Trace the three other callers.
