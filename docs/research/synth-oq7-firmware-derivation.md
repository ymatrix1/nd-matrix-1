# OQ7 without a keyboard: what the firmware answers

- **Checked:** 2026-12-23 (`main` at `1224ee09`), OS v1.66.
- **Sources (local, never committed):** ARM image v1.66 on the harness, `lle_engine_run`, factory program A:18 group (`Smooth Lead`). Data (numbers and field names only): [synth-file-fields-recall.csv](data/synth-file-fields-recall.csv).
- **Question:** [synth-hardware-sweep-plan](synth-hardware-sweep-plan.md) planned keyboard captures for the Synth scales still `ASSUMED` under OQ7. Which of them does the firmware give?

## 1. Status per item

| OQ7 item | Answer | Where | In the engine |
|---|---|---|---|
| Absolute `0x32` / `0x2F` offsets | **VERIFIED**, section 2 | this note | already the decoder's |
| Glide law | firmware | [synth-glide-law](synth-glide-law.md) | opt-in `--synth-glide-law`; sample voices are PR 1347 |
| Vibrato depth and delay | firmware | [synth-vibrato-law](synth-vibrato-law.md) | opt-in `--synth-vibrato-law` |
| Vibrato rate | **VERIFIED**, [synth-vibrato-law](synth-vibrato-law.md) s5 | this change | same switch |
| Oscillator envelope amount | firmware | [synth-osc-env-pitch](synth-osc-env-pitch.md), [synth-osc-ctrl-law](synth-osc-ctrl-law.md) | pitch default; Osc Ctrl opt-in `--synth-fw-osc-ctrl` |
| Unison cents | firmware ratio table `0x2f9ee8` | `synth_tables.rs` `UNISON_VOICES` | default |
| Amp velocity | firmware | [synth-velocity](synth-velocity.md) | default (D142) |
| Filter envelope depth | firmware | [synth-env-law-census](synth-env-law-census.md) | Ladder24 default, else opt-in |
| WAVE bank waveforms | firmware tables | PRs 1259 and 1313 | not changed here |

## 2. File fields against the firmware's recall (VERIFIED)

`tools/arm_program_synth_fields.py` writes a chosen value into each field of `tools/ns4_synth_fields.py` on all three layers, puts the program in the EEPROM Store record, lets the firmware recall it, and reads each edit value back. Three variants; the values come from a hash of field, layer and variant, so every field changes and no two fields share a value pattern over the nine cases (a swapped pair of offsets would fail; test `test_no_two_fields_share_a_value_pattern`). The tool exits non zero on any difference.

| Result | Count |
|---|---|
| Rows (34 fields x 3 layers x 3 variants) equal to the written value | 306 of 306 |
| Fields covered | octave, vibrato mode / delay / rate / amount, voice mode, priority, glide, unison, samples or analog, oscillator type / category / wave, tune fine / coarse, osc envelope (ADR, amount, destination, velocity), LFO target / shape / clock, amp envelope (ADR, velocity), filter type / on / velocity / envelope ADR |

One encoding rule: the file stores the vibrato delay list position less one (`D = raw + 1`, so `0.1 (raw + 1)` s, as the decoder reads it). Legato is `+77` and mono `+78`, the two bits of the one enum `kVoiceMode`.

**Not covered:** morph depths, arpeggiator, pitch stick, sustain and the fields the decoder does not name. The written values are not all musically reachable combinations; the recall stores them as written.

```bash
python tools/arm_program_synth_fields.py $C/bank0_CODE.bin $C/bank0_SRAM.bin \
    --eeprom target/oled/eeprom.bin --program A.ns4p --variant 0 --out f0.csv   # variants 0, 1, 2
```

## Implications

- No keyboard capture is needed to set any scale in section 1. A recording would only confirm the port against the instrument.
- The offsets leave OQ7.

## Follow-ups

- Clip or D22 scores before any default flip (owner).
- The vibrato depth a public video reads 5 to 7 % under the firmware ([synth-vibrato-law](synth-vibrato-law.md)); the cause is not known.
