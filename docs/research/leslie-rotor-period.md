# The rotor update runs every 10.5 ms, not every 10 ms

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM`, the full LLE (`lle_engine_run`: ARM0 and the DSP images, organ program, CC 108 speed switches, `--dump-msgs`, `--arm-peek`), [arm-tick-timers](arm-tick-timers.md) s3, and one hardware recording of the internal rotary (youtube `ox_S2vsMY3c`). Numbers only.
- **Question:** the rotor's timer entry has the period 240 ticks (10 ms). How often does the update really run?

Tags follow `.agents/rules/provenance-in-code.md`.

## Findings

| Item | Result | Tag |
|---|---|---|
| Walker | `0x8000030C` looks at one list entry per call and re-arms an entry it runs with `due = now + period`; the periodic list is walked every 4th tick | VERIFIED (code, [arm-tick-timers](arm-tick-timers.md) s3) |
| List length in the booted LLE | 21 entries (`--arm-peek '0xC0583110>0:232'`), the rotor update `0xC02090F4` (period 240) one of them; an entry is seen every 84 ticks | VERIFIED (run) |
| Period | first look at or after `due` = ceil(240 / 84) x 84 = **252 ticks = 10.5 ms** | VERIFIED |
| Speed words over time in the LLE | consecutive updates of `DM 0xB2F25 / 0xB2F26` are 227 or 228 DSP passes apart, mean 10.500 ms over every ramp | VERIFIED (run) |
| Ramps | slow to fast: horn 104 updates = 1.09 s, rotor 567 = 5.95 s; fast to slow: rotor 261 = 2.74 s; fast to stop: rotor 315 = 3.31 s, horn 124 = 1.30 s | VERIFIED (run) |
| State dependence | the period follows the list length: the panel-model boot holds 20 entries when the boot returns (exactly 240 ticks) and 21 a little later (252); a Vox setup held 18 ([arm-tick-timers](arm-tick-timers.md) s3.1), which would give 288 | VERIFIED (runs), the length on a real unit not known |
| Older harness | the Python settled harness listed 17 entries (272 ticks) and measured 84 Hz. It boots fewer tasks than the LLE | VERIFIED (run), D130 |
| Hardware recording | ramps fitted on the clip are 0 to 8 percent longer than the 240 tick law (drum spin-up 5.93 s against 5.67 s), 5 to 17 percent longer than our 240 tick render read by the same estimator, and rule out 272 ticks (spin-up 6.4 s) | EMPIRICAL |

Reproduce:

```bash
lle_engine_run --dir WORLD --runs 1 --ticks 30000 --keep-boot-ports --arm-peek '0xC0583110>0:232'
lle_engine_run --dir WORLD ... --cc 114800:108:64 --cc 306800:108:127 --dump-msgs OUT   # OUT/pno1.msgs: pass:word=value
```

`WORLD` holds the chip images and an EEPROM with an organ program ([a52-end-to-end](a52-end-to-end.md)).

## Implications

- `organ/rotor_arm.rs` uses 252 ticks (`--legacy-leslie-rotor-period` keeps 240, D1616). Every rotor ramp is 5 percent longer, in the engine rotary and in `--leslie firmware`. Steady speeds do not change.

## Follow-ups

- The number of list entries could differ with the state of a real instrument. A recording with a known switch time and no other variable would check it.
- Other timer entries of the same list run late in the same way; their users were not examined here.
