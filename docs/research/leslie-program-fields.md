# Which program bits set the Leslie at a recall

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM` in the unicorn harness, factory bank v1.66, `tools/arm_leslie_fields.py`, `tools/arm_dsp_capture.py`.
- **Question:** the engine loads the rotary speed from organ bits `81..82` and ignores the other stored rotary fields. What does the firmware read?

## 1. Recall by the ARM

`B3 Chords n Solo`, one field changed per case, recalled at boot. The last words on PNO core 1 (`0xB2F25` rotor, `0xB2F26` horn, `0xB2FA1` follower).

| Case (organ bits) | Rotor | Horn | Follower |
|---|---|---|---|
| base: slow, `122` = 0, `123` = 0 | `0x22B00` | `0x26000` | `0x15D00` |
| `81..82` = stop or fast | `0x22B00` | `0x26000` | `0x15D00` |
| `123` = 1 | `0x130500` | `0x14CE00` | `0xBF700` |
| `122` = 1 | `0x0` | `0x0` | `0x0` |
| `122` = 1, `123` = 1 | `0x130500` | `0x14CE00` | `0xBF700` |
| `122` = 1, preset (`115..118`) 5 | - | - | `0xC000` (the boot word) |
| mic bit `119` = 1 | as base | as base | as base; no other word differs |

- VERIFIED (run): bit `123` is the fast speed, bit `122` the stop mode (stopped unless fast), and `81..82` is not read for the speed.
- VERIFIED (run): bits `115..118` are read at a recall: with a position picked, stop mode sends no rotor or horn word at all (values 5 here, 2 and 5 in a second run). This explains the factory stop program with no write in [leslie-program-recall](leslie-program-recall.md) (`Leaky Stabs II`, preset 4). No angle word was seen; the angle of each value is from [organ-rotor-stop](organ-rotor-stop.md).
- A recall writes no word for the mic distance (`0xB2F8A` / `0xB2F8B`, which an edit writes: [leslie-close-mic](leslie-close-mic.md)). The harness dispatcher has no client that holds the Leslie ids, so its offset cannot be read back.

```bash
python -I tools/arm_leslie_fields.py cases "B3 Chords n Solo.ns4p" target/leslie_cases
C=target/fw_unpacked
for f in target/leslie_cases/*.ns4p; do
    uv run --with unicorn --with capstone python tools/arm_dsp_capture.py one $C/bank0_CODE.bin $C/bank0_SRAM.bin \
        --eeprom target/oled/eeprom.bin --out target/leslie_cap "$f"
done
python tools/arm_leslie_fields.py show target/leslie_cap
```

## 2. Factory bank

202 programs have `rotary_enabled` and an organ layer bit set.

| `81..82` | `122` | `123` | Programs |
|---|---|---|---:|
| slow | 0 | 0 | 190 |
| stop | 1 | 0 | 6 |
| fast | 0 | 1 | 5 |
| fast | 0 | 0 | 1 (`Momentum Whl`, the firmware recalls slow) |

| Field | Non-default programs | Offset tag |
|---|---|---|
| Stop preset `115..118` | `Leaky Stabs II` (4), `Rotor Clav` (5), both stop mode | VERIFIED (section 1) |
| Mic distance `119` | `Long EP Ondre J`, `Roto EP Ondre J`, `Wah EP Ondre J` | EMPIRICAL: ARM field order |
| Rotor and horn angle `99..112` | 9 programs, 104 and 104 | ASSUMED; meaning not traced, not used |

The names of preset values 1 to 6 and their angles are VERIFIED ([organ-rotor-stop](organ-rotor-stop.md)).

## Implications

- `--leslie-program-fields on` (default off) starts the rotary from bits `122`, `123`, `119` and `115..118`.
- A program saved by this project with a changed speed wrote only `81..82`, which the instrument does not read. The store now writes `122` and `123` too.
- A default flip needs the D22 guard.

## Follow-ups

1. An edit capture of `0xDF` and `0xE0` from a client that owns the Leslie ids, to verify the mic offset and see the angle words.
2. What the rotor and horn angle fields are.
