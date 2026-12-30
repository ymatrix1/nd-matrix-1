# The ARM starts its own FX stage pump; the empty slot pools are what stop the install (`ns4-xic0`)

- **Checked:** 2026-12-24, `main` at `1d3f2a6f`
- **Sources (local, never committed):** OS v1.66 (container at `0x79CB30`, fnv1a64 `5fd75f195e3671be`) unpacked with `ns4 inspect --unpack`; DSP images (`ns4_dsp_images.py`, `ns4_dsp_ldr.py`, `ns4_dsp_raw.py`); boot log (`arm_bulk_tables.py capture`); "B3 Old Forest" and "Vintage Vox J3" from the v1.66 factory bank, each stored with `make_program_eeprom.py`.
- **Question:** which ARM event starts the install pump `0xC021EEA0`, so the harness can send it?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Answer

No event is missing. The pump is started by the ARM's own timer callback `0xC022D96C`, armed by the command setter `0xC021EB80` on an enable edit ([fx-enable-gating](fx-enable-gating.md) s1, VERIFIED listing). It runs in `Arm0` with no host call. With empty stage pools it finds no free slot and writes nothing. With the pool counts served from the DSP images (`NS4_LLE_BOOT_POOLS=1`, D312) it writes the stages itself. There is nothing for the harness to send.

This replaces the reading of [lle-fx-stage-install](lle-fx-stage-install.md) s1 and rounds 3, 4 and 12, made before the pool counts were served.

## 2. Pump entries and stage writes without any host pump call (VERIFIED, one image)

Cumulative counts, 1,500 ARM ticks per step. "Pump" is `0xC021EEA0`, "writes" the sum of `0xC021D928`, `0xC021DA80`, `0xC021DC14`, "setter" `0xC021EB80` (same with empty and served pools). The edits are `fx_unit_edit::apply` on the FX units.

| Old Forest, after | Setter | Pump, empty | Writes | Pump, served | Writes |
|---|---:|---:|---:|---:|---:|
| boot recall | 41 | 56 | 0 | 56 | 10 |
| key 60 | 41 | 56 | 0 | 56 | 10 |
| MIDI program change to 1 | 66 | 82 | 0 | 101 | 26 |
| `kRvbType` 3 | 66 | 110 | 0 | 129 | 26 |
| `kRvbEnable` 0 | 68 | 138 | 0 | 157 | 26 |
| `kRvbEnable` 1 | 80 | 166 | 0 | 185 | 38 |
| `kAmpEnable` 0 | 94 | 194 | 0 | 243 | 68 |
| `kAmpEnable` 1 | 108 | 222 | 0 | 301 | 110 |

A program change starts the pump; a key does not. `kRvbType` starts it without a call to the setter (the other path is not traced). With served pools the FX stage window (comm 0) and the PNO one (comm 1) receive posts. "Vintage Vox J3" behaves the same (boot 9 writes, last step 107; its full table is `VOX_EMPTY` / `VOX_SERVED` in the test).

Every number above is asserted by `crates/nord-lle/tests/fx_pump_self_start.rs` (s4).

## 3. The silent Vox host is a routing gap, not a missing stage (EMPIRICAL, one run each)

`lle_golden --scenario pno-key --ticks 12000`, host peak in dBFS. "Route" is `NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_FIR_ACCEL=1`; "install" is `NS4_LLE_FX_INSTALL=1000,25`.

| Stages | Old Forest | Old Forest, route | Vox J3 | Vox J3, route |
|---|---:|---:|---:|---:|
| none | -36.4 | -29.3 | silent | -38.8 |
| `NS4_LLE_BOOT_POOLS=1` | -30.6 | -23.8 | silent | -33.3 |
| install | -30.6 | -23.8 | silent | -33.0 |

Vox is silent without the route whatever installs the stages; its lane (`pno1`) is driven in every run. The reason is in [lle-fx-stage-install](lle-fx-stage-install.md) rounds 37 and 38: Vox has a per-program reverb, so the FX core 1 gates that pass the harness's lane are closed. The route is the firmware's wiring ([lle-fx-routing](lle-fx-routing.md)) and stays opt-in.

## 4. Reproduce

Image directory as in [golden-audio](golden-audio.md) s2, plus `boot_log.jsonl` and `arm/eeprom.bin` = `arm/eeprom-organ.bin` = the program: `.reference/img` holds "B3 Old Forest", `.reference/vox` "Vintage Vox J3". Section 2:

```bash
NS4_LLE_DIR=$PWD/.reference/img NS4_LLE_VOX_DIR=$PWD/.reference/vox cargo test --release -p nord-lle --test fx_pump_self_start -- --nocapture
```

Section 3 (the `host` line of each run; `peak=` is the hex of an f32):

```bash
route="NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_FIR_ACCEL=1"
for d in img vox; do
  for r in "NS4_X=0" "$route"; do
    for s in "NS4_X=0" NS4_LLE_BOOT_POOLS=1 NS4_LLE_FX_INSTALL=1000,25; do
      echo "$d $r $s"
      env $r $s cargo run --release -p nord-tools --bin lle_golden -- --dir .reference/$d --scenario pno-key --ticks 12000 --write --pins target/pins.txt | grep ' host '
    done
  done
done
```

## 5. FX core 2 stays silent with served pools (2026-12-28, EMPIRICAL, one run each)

Section 3's probe on the `pno-key` scenario, 12,000 ticks, OS v1.66, "B3 Old Forest", `lle_golden` built from `main` at `48c07c6bc`. The posts are the harness's count of messages each chip accepted.

| Run | fx1 peak | fx2 peak | fx1 posts | fx2 posts |
|---|---|---|---:|---:|
| default | `3c790800` (driven) | `0` (silent) | 3,506 | 2,765 |
| `NS4_LLE_BOOT_POOLS=1` | `3cf21532` (driven) | `0` (silent) | 3,556 | 2,765 |

With the served pool counts FX core 1 receives 50 more posts, and FX core 2 receives the same 2,765 posts as by default: the served pools add nothing to core 2. Equal totals do not show that the core 2 pool is never reached, nor what the 2,765 posts carry. The pool count words of FX core 2 are documented in [lle-boot-slot-counts](lle-boot-slot-counts.md) row 2 (`DM 0xB64A1, 0xB64CB, ...`, `5, 2` repeated).

Reproduce (`$LLEDIR` is a local directory with the v1.66 ARM and DSP images, `boot_log.jsonl` and the "B3 Old Forest" EEPROM, never committed):

```bash
cargo build --release -p nord-tools --bin lle_golden
target/release/lle_golden --dir "$LLEDIR" --scenario pno-key --ticks 12000
NS4_LLE_BOOT_POOLS=1 target/release/lle_golden --dir "$LLEDIR" --scenario pno-key --ticks 12000
```

## Implications

- `NS4_LLE_FX_INSTALL` and the host pump schedule of `--fx-reverb` stand in for something the ARM does itself once the pools are served. Removing the host calls changes output and was not measured.
- A silent organ host without the route cannot be fixed by the stage install alone.
- No default changes.

## Follow-ups

1. Check per slot that a recall installs what the program enables (OQ68).
2. Done 2026-12-26: [lle-parity-census](lle-parity-census.md) rerun with served pools and the route; the organ lanes agree within 0.5 dB.
3. Decide whether `NS4_LLE_BOOT_POOLS` and the firmware route become default (changes sound, owner's call).
