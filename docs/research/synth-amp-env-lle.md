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

## FM and SAMPLES layers (2026-12-30)

- **FM layers (VERIFIED):** the same chain word follows the same settled tables: 4 attack, 2 decay and 3 release indexes from FM layers A (`Coral Whl`, `FM Cloud Whl`, `Rich FM Pad Whl`, `Synth Clarinet`, `Dyn FM Keys`, `Sub Surface`), rows in [synth-amp-env-lle.csv](data/synth-amp-env-lle.csv), test `settled_amp_chain_equals_the_full_machine_reading`. `Digi Heaven` (attack index -54) has already finished its attack at tick 1580, so it is not an attack reading; it matches with its stored decay index 21.
- **SAMPLES layers (EMPIRICAL, audio):** the word reads 0 for a sample layer, so the envelopes of the audio were compared. The 23 factory programs that are one SAMPLES layer and nothing else, key 60, velocity 100, 2 s, effects off, key up at tick 30000, 20 ms RMS windows, native minus LLE after removing the median offset of the held part. Data: [synth-amp-env-sample-lle.csv](data/synth-amp-env-sample-lle.csv).

| Measure, settled tables | Result |
|---|---|
| Held part, largest difference | 1.0 dB or less on 22 programs |
| First 150 ms, largest difference | 3.2 dB or less on 22 programs |
| Time to fall 20 dB after key up | within 0.02 s on 23 programs |
| `Stereo AnaStr II` (the other one) | 16.7 / 8.3 dB; with `--sample-unison-fw` 1.2 / 0.8 dB, so it is the Unison, not the envelope |

With the settled tables off (the default proposed by [D1949](../decisions/D1949-settled-envelope-rates-are-opt-in-again.md)) the release of `String Quintet` is 0.24 s and of `Fast Quintet` 0.26 s against 0.38 and 0.34 s on the machine.

Nothing is left to port for the amp envelope on FM or SAMPLES layers. Census row `synth.envelope.attack` still reads as not compared; its text lives in `tools/program_gap_synth.py`, which #1984 and #1982 also edit, so it is not changed here.

## Limits

- Voice 0 of PNO core 2, key 60, OS v1.66. Other voices and cores were not read.
- The 70 passes at tick 1580 are read from the data (the same count for all 18 indexes), not derived from the note-on path, so the 2 pass latency after the key is not modelled or checked.
- SAMPLES layers, and layers that do not sound at key 60, read 0 on this word (SAMPLES: see the audio comparison above).
- Not compared with hardware.

## Implications

- The default render needs no change for the amp envelope. The census row should be dropped or reduced to the sample and FM paths once #1595 and #1769 (which edit `tools/program_gap_synth.py`) are merged.
- `--synth-fw-adr-law` should not be flipped.

## Follow-ups

- The filter envelope chain has the same records; its depth is the separate row `synth.filter.env_amount`.
