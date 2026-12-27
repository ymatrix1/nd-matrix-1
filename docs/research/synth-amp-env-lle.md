# The amp envelope of the default render matches the full machine

- **Checked:** 2026-12-27, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 update images and factory programs; `lle_engine_run` (firmware routing, effects off, note 60 at tick 1500, 1 tick = 1/24000 s). Committed numbers: [synth-amp-env-lle.csv](data/synth-amp-env-lle.csv).
- **Question:** census row `synth.envelope.attack` (289 programs) calls the default amp envelope assumed: "no velocity on the attack, 0.5 s decay floor". Is that what the firmware does?

## Method

`tools/synth_amp_env_lle.py` reads the amp chain word of voice 0 (PNO core 2 `DM(0xC1174)`, the value the output stage multiplies by, [synth-voice-output-stage](synth-voice-output-stage.md)) and the velocity gain word (`DM(0xC10B4)`).

```bash
python tools/synth_amp_env_lle.py --runner target/release/lle_engine_run \
    --lle-dir LLE_DIR --programs FACTORY/Program --work target/amp_env \
    --out docs/research/data/synth-amp-env-lle.csv
cargo test -p nord-core --lib default_amp_chain_equals_the_full_machine_reading
```

## Results

| Part | Runs | Full machine against the settled rate table (the engine default) | Tag |
|---|---|---|---|
| Attack, 18 rate indexes from -45 to -11 | 18 programs x velocity 127 and 20 | linear; `y = 70 * b(index)` at tick 1580; native within 2e-6 | VERIFIED |
| Attack velocity scaling | the same pairs | none: the two velocities read the same word, while the velocity gain word differs (up to 1.58 against 0.27) | VERIFIED |
| Decay, 4 indexes | one velocity, two ticks | one pole; rate within 0.5 % | VERIFIED |
| Release, 3 indexes | one velocity, two ticks | one pole; rate within 0.5 % | VERIFIED |

- The older table (`--legacy-synth-settled-rates`) misses more than half of the attack rows by over 5 %.
- The decay floor of the ORG core 2 oracle is already absent from both the machine ([synth-amp-env-no-stop](synth-amp-env-no-stop.md)) and the default render (D1153).
- The velocity scaling of [D210](../decisions/D210-the-oracle-scales-the-amp-attack-index-by-floorw-g-128-and.md) was measured with a key word injected into ORG core 2. It does not happen on a played note. `--synth-fw-adr-law` adds it, so that switch moves away from the machine on the attack.

## Limits

- Voice 0 of PNO core 2, key 60, OS v1.66. Other voices and cores were not read.
- The 70 passes at tick 1580 are read from the data (the same count for all 18 indexes), not derived from the note-on path, so the 2 pass latency after the key is not modelled or checked.
- Programs whose synth layer is a sample layer, or does not sound at key 60, read 0 on this word and are not covered.
- Not compared with hardware.

## Implications

- The default render needs no change for the amp envelope. The census row should be dropped or reduced to the sample and FM paths once #1595 and #1769 (which edit `tools/program_gap_synth.py`) are merged.
- `--synth-fw-adr-law` should not be flipped.

## Follow-ups

- The filter envelope chain has the same records; its depth is the separate row `synth.filter.env_amount`.
