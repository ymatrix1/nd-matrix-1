# The piano oracle carries To Rotary; the program FX are already in the census host (`ns4-xic0`)

- **Checked:** 2026-12-25, `main` at `3bc2582c`
- **Sources (local, never committed):** OS v1.66 images and EEPROM built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6, `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, `tools/lle_full_census.py`, `tools/lle_census_metrics.py`, `lle_engine_run --probe`, `sharc-disasm` of PNO core 1. Numbers and addresses only.
- **Question:** why are piano "To Rotary" programs silent in the oracle, and what still keeps the program FX from an LLE host?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. To Rotary: the bus from the FX cores to PNO core 1 was not connected

| # | Finding | Tag |
|---|---|---|
| 1 | With effects on, a piano layer on amp type 7 leaves FX core 1 on `DM(0xC01A8)` (Rotor EP peak 0.833) while the host stays at zero | EMPIRICAL (run, `--probe`) |
| 2 | The FX image has one transmit ring of 20 word units, FX core 1 then core 2 (`DM(0xC01A8)`, pong `0xB0028`). PNO core 1 receives 40 word units at `DM(0xB0078)` / `0xC0078` | VERIFIED (descriptors, `tests/rotary_loop.rs`) |
| 3 | The PNO core 1 routine at pc `0x12593A` reads the pass-input pointer `DM(0xB00E5)` and adds word `k` to word `k + 20`, so the two FX blocks are one bus | VERIFIED (listing) |
| 4 | The harness had no route for that ring, and the piano configuration loaded no PNO chip, so there was no Leslie either | VERIFIED (code) |
| 5 | That this transmitter is wired to this receiver | ASSUMED (the board is not in the images; unit counts and sizes match) |

`lle_engine_run --fx-to-rotary` (`nord_lle::rotary_loop`, default off) copies the FX blocks into PNO core 1, delivers PNO core 1's window writes to PNO core 2 and takes PNO core 2's organ words into the FX strip, the path the organ already uses under the firmware routing. It drops the assumed routes of the PNO cores' own outputs. It needs `--fx-reverb` (the served pools install the Leslie) and the assumed routing.

The ARM's program recall decides what the Leslie does with the bus: the send gain `DM(0xB2FFA)` is 1 on Rotor Clav (rotary on) and 0 on Rotor EP (rotary off, the dry record `DM(0xB2FF6)` stays 1).

## 2. Census (To Rotary loop; on by default since D1751, `NS4_LLE_TO_ROTARY=0` opts out)

| Program | Before | With the switch: score / wet level dB / wet colour dB | Effects-off level / colour dB |
|---|---|---|---|
| Rotor Clav (D) | oracle silent | 1.48 / 1.8 / 5.9 | 2.2 / 0.7 |
| Rotor EP (D) | oracle silent | 1.37 / 6.0 / 4.9 | 1.9 / 0.1 |

Each is one deterministic run, native against the LLE, no hardware recording (EMPIRICAL), measured after merging `main` at `5a650d32` (with #1575). Velvet Grand, White Grand and Astoria Grand (A) rendered byte-identical with and without the switch at `3bc2582c` (Velvet Grand again after the merge), and so did the dry renders of the two rotor programs.

With `NS4_LLE_FIR_ACCEL=0` the Rotor Clav host falls from -26.6 to -41.7 dB RMS, so the signal passes the Leslie's cabinet FIR (EMPIRICAL).

## 3. The program FX in the LLE hosts (`ns4-xic0`)

No ARM event is missing ([lle-fx-pump-start](lle-fx-pump-start.md)). The state per host:

| Host | Stages installed by | Organ reaches the host by | Vintage Vox J3 |
|---|---|---|---|
| `lle_engine_run` as the census runs it (`--fx-reverb`, `--fx-routing firmware`) | served pools, automatic with `--fx-reverb` | the firmware routing | audible, peak -34.1 dBFS |
| `lle_golden`, default routing | `NS4_LLE_BOOT_POOLS=1` | nothing | silent |
| `lle_golden` (#1529) | `NS4_LLE_BOOT_POOLS=1` | `NS4_LLE_FW_ROUTING=1` | audible, peak -39.6 dBFS (-38.9 without the pools) |

`lle_golden` run: `--scenario pno-key --ticks 12000`, one run each (EMPIRICAL). So the golden host needs no new switch beyond the one of #1529; whether either switch becomes default is a separate decision.

## 4. Reproduce

Image directory `DIR` as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6; `LIST` holds `Program/Bank D/Rotor Clav.ns4p` and `Program/Bank D/Rotor EP.ns4p`.

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
NS4_LLE_TO_ROTARY=1 uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file LIST
uv run python tools/lle_census_metrics.py measure --work W --out W.csv
NS4_LLE_DIR=DIR cargo test --release -p nord-lle --test rotary_loop -- --nocapture
```

## 5. Reverb on the two To Rotary programs (`ns4-69p5`, 2026-12-26)

`main` @ `be066b4c`, OS v1.66, factory bank. Both are factory programs with the piano on amp type 7, so they are the capture that D148 asked for. `--ablate reverb` (new) switches the reverb of every block off on both sides and keeps the amp, so the Leslie stays. Held is note on to note off; "after" starts at note off and runs to the end of the 0.58 s render. "Reverb part" is the wet render minus the render without reverb, in dB under the wet render. The native file is shifted by 37 frames first (below). All **EMPIRICAL**, one deterministic run.

| Program (reverb amount A / B) | Side | Reverb part, held | Reverb part, after | Wet level after release, dBFS |
|---|---|---:|---:|---:|
| Rotor Clav (19 / 39 of 127) | LLE | -23.3 | -7.3 | -46.4 |
| | native | -27.4 | -21.8 | -36.3 |
| Rotor EP (45 / 37) | LLE | -17.8 | -11.7 | -27.4 |
| | native | -17.9 | -13.7 | -21.4 |

| Census gap, native minus LLE | Rotor Clav: reverb on / off | Rotor EP: reverb on / off |
|---|---:|---:|
| Level (dB, not anchored) | 1.8 / 1.9 | 3.1 / 3.2 |
| Colour (dB) | 6.0 / 6.9 | 4.9 / 5.0 |
| Tail (dB) | 11.7 / 43.6 | 2.6 / 2.2 |

- **The reverb behind the Leslie agrees:** on Rotor EP the reverb part matches within 0.1 dB held and 2 dB after the release; on Rotor Clav native is 4 dB lower held.
- **The Rotor Clav tail gap is not the reverb.** With reverb off on both sides the native release is 44 dB above the LLE. The piano release is the open part there; the reverb tail hides it in the census row.
- **Native delays the whole render by 37 frames when the reverb is on** (43,402 Hz render; correlation of on against off 0.999 and 0.986 at lag 37). The LLE has lag 0. The cause was not traced.
- The FX to PNO bus stays ASSUMED (section 1, finding 5). No hardware recording.

```bash
for k in on off; do   # off: add --ablate reverb to lle_census_native
  target/release/lle_census_native BK.ns4b W/$k --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file LIST
  NS4_LLE_TO_ROTARY=1 uv run python tools/lle_full_census.py run --work W/$k --lle-dir DIR --backup BK.ns4b
done
```

## Implications

- The two piano To Rotary programs can be compared. Their rows keep the `piano_to_rotary` flag, which `lle_census_native` writes for the configuration without the switch.
- D1751 (2026-12-26) made the loop the census default. `NS4_LLE_TO_ROTARY=0` gives the configuration without it; the `=1` in the commands above is now the default.
- Synth and sample layers on To Rotary (no factory program) still lack the bus under the firmware routing.

## Follow-ups

1. Add the FX to PNO bus to the firmware routing, together with the piano and synth in one run (`ns4-87q2`).
2. A hardware recording of a To Rotary piano program.
