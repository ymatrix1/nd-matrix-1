# PUMP clock word with the ARM-installed chain, and the Master Clock restart on a key (OQ36)

- **Checked date:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 ARM and DSP images; ARM boot captures of the factory programs `Sidechain Whl II` and `Calling Whl` (`tools/arm_bulk_tables.py capture --eeprom`, `arm_program_load.build_image`); `lle_golden` scenario `pno-key` through `tools/lle_pump_clock.py`; the factory backup for the census. Builds on [pump-clock-writer](pump-clock-writer.md) (D316), [oq36-pno-fx-transfer](oq36-pno-fx-transfer.md) (D353), [lle-boot-slot-counts](lle-boot-slot-counts.md) (D312). Numbers and addresses only.
- **Question:** does an LLE run with `NS4_LLE_BOOT_POOLS=1` agree with the PUMP clock word of D316, and is `--pump-clock-law` validated well enough to be a default?

## 1. Boot pools: the word does not change

`lle_pump_clock.py run`, 1,500 ticks, one note. The trace holds the four position words, `DM(0xB016E)`, the pointer `DM(0xB0162)` and FX core 1 `DM(0xC0230)` / `DM(0xC0C70)` after every tick.

| Run | Result | Tag |
|---|---|---|
| Pools off and on (`Sidechain Whl II`, also with `--bpm 90`; `Calling Whl`) | Traces identical. The live word steps 0 or `R1 >> 8` per tick (12,988 at 126 BPM, 9,277 at 90) | VERIFIED (LLE) |
| FX copy, same runs | `DM(0xC0230)` 0 or 1 pass behind the live word, `DM(0xC0C70)` 1 or 2 | VERIFIED with the stand-ins `NS4_LLE_CORE_ALIAS` and `NS4_LLE_STRIP_TX` |
| `Sidechain Whl II` with `--no-standins` | Both FX words stay 0 | VERIFIED (LLE) |
| Chain | Pools on: the ARM links 21 or 22 FX stages on core 1; pools off: none | VERIFIED (LLE) |

The runs are silent, so the PUMP routine's audio was not compared here. Its rate against the word is [pump-clock-oracle](pump-clock-oracle.md) (D366).

## 2. The ARM does restart the word: `MasterClockKbdSync` = 2

D316 said no ARM write ever resets the word. That was measured on programs with the setting at 0 and without keys.

At a restart the ARM posts 0 to the idle position word and its low word, then points `DM(0xB0162)` at it: `DM(0xB0167) = 0`, `DM(0xB0166) = 0`, `DM(0xB0162) = 0xB0166`, and the next one the same with `0xB0165` / `0xB0164`. The PNO routine accumulates and sends through that pointer, and the FX copy drops with it: `DM(0xC0230)` in the same tick, `DM(0xC0C70)` one or two ticks later.

Keys: on at ticks 200, 500, 600, 1,000; off at 400, 900, 800, 1,200 (`--keys 60:100:200:400,62:100:500:900,64:100:600:800,65:100:1000:1200`). `Edt_Com_kMasterClockKbdSync` patched to 0, 1 and 2 (`lle_pump_clock.py patch`) in both programs, pools off and on.

| Setting | Restarts at tick | Tag |
|---|---|---|
| 0 | none | VERIFIED (LLE, 2 programs) |
| 1 | none | VERIFIED for this script only |
| 2 | 201, 502, 1001 (the first key after all keys were released; not the key at 600) | VERIFIED (LLE, 2 programs) |

`Calling Whl` stores 2, so its one-note run restarts once, at tick 189. Keys enter as MIDI on UART2, not through the keybed scanner. The panel names of values 1 and 2 were not checked. The sustain pedal is s4.

## 3. Factory programs

`lle_pump_clock.py census`, 384 programs. A Mod 1 counts when it is on, synced and on a layer that sounds in Scene I.

| `MasterClockKbdSync` | All | Synced PUMP (types 10, 11) | Any synced Mod 1 |
|---|---|---|---|
| 0 | 376 | 6 | 8 |
| 1 | 4 | 0 | 0 |
| 2 | 4 | 2 | 3 |

## 4. The pedals (2026-12-26, D1591)

`Calling Whl`, boot pools on, keys 60, 62, 64 on at ticks 200, 600, 1000 and off at 400, 700, 1200. CC injected with `NS4_LLE_CC` through a wrapper binary (`lle_pump_clock.py` drops the caller's `NS4_LLE_*`, so setting the variable outside the tool does nothing).

| Controller | Restarts at tick | Reading |
|---|---|---|
| none | 201, 601, 1001 | baseline |
| CC64 127 at 300, 0 at 850 | 201, 1001 | note 60 sustained at 600: no restart |
| CC64 127 at 500, 0 at 850 | 201, 601, 1001 | pedal down, nothing sustained: restarts |
| CC64 127 at 100 | 201 | every released note stays sustained |
| CC64 127 at 300, 0 at 500 (two keys) | 201, 601 | lifted before the next key |
| CC64 64 at 300, 0 at 850 | 201, 1001 | the half position holds |
| CC64 63 at 300, 0 at 850 | 201, 601, 1001 | 63 does nothing |
| CC64 30 at 300, 0 at 850 | 201, 601, 1001 | 30 does nothing |
| CC64 127 at 300, 64 at 500, 0 at 850 | 201, 1001 | still held at half |
| CC64 127 at 300, 30 at 500 | 201 | 30 does not let go |
| CC64 64 at 300, 1 at 500 | 201 | 1 does not let go |
| CC66 127 at 300 (note 60 held), 0 at 850 | 201, 1001 | a captured note counts as held |
| CC66 127 at 500 (nothing held), 0 at 850 | 201, 601, 1001 | nothing captured: restarts |

VERIFIED (LLE, one program). Not run: a layer with SUSTPED off, and a key that no layer receives.

## Implications

- OQ36, boot pools: agrees.
- `--pump-clock-law` (opt-in; #1314 proposes it as default, not merged): matches the firmware for setting 0 (slope, span, no restart at the sync switch). It does not restart on a key for setting 2, so 2 of the 8 factory programs with a synced PUMP duck out of phase. The legacy model (restart at the sync switch) does not restart on a key either, so the law is not worse than it there. No flip is made here.
- The arpeggiator reads the same position words ([pump-clock-writer](pump-clock-writer.md)), so the restart applies to its Master Clock phase as well. Not measured here.

## Follow-ups

1. ~~Port the restart.~~ Done, opt-in `--pump-clock-kbd-restart` (D1591, `engine/clock_sync.rs`). The arpeggiator uses it since 2026-12-27 ([master-clock-fw](master-clock-fw.md)).
2. Value 1: what restarts it, if anything (clock start, program change).

## Reproduce

```bash
cargo build --release -p nord-tools --bin lle_golden
cargo build --release -p nord-core --bin ns4
# one note, pools off and on; add --bpm 90 or --no-standins for those rows
python tools/lle_pump_clock.py run --dir DIR --eeprom P.eeprom --boot-log BULK/boot_log.jsonl \
    --bin target/release/lle_golden --out WORK
# the stored setting patched to 0, 1 or 2, then four keys
uv run --with unicorn --with capstone python tools/lle_pump_clock.py patch --eeprom P.eeprom \
    --program P.ns4p --value 2 --out Q.eeprom
python tools/lle_pump_clock.py run --dir DIR --eeprom Q.eeprom --boot-log BULK/boot_log.jsonl \
    --bin target/release/lle_golden --out WORK2 --keys 60:100:200:400,62:100:500:900,64:100:600:800,65:100:1000:1200
python tools/lle_pump_clock.py census "<factory backup>.ns4b"
```

`DIR` holds `arm/bank0_*.bin`, `FX/`, `PNO/`. `P.eeprom` and `BULK` come from `tools/arm_bulk_tables.py capture --eeprom` for the program.
