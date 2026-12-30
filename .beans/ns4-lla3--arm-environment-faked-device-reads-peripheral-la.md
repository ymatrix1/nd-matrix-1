---
# ns4-lla3
title: 'ARM environment: faked device reads, peripheral layouts, stubs'
status: in-progress
type: task
priority: high
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Audit rows A03, A18, A19 of [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md).

The ARM harness answers peripheral reads by rotation: a word in `0x01C00000..0x01F00000`, `0x60000000..0x6A000000` or `0xB0000000..0xB0010000` read more than 40 times by one pc is cycled through `0xFFFFFFFF, 0, 3, 1, 0x3F, 0x10001, 0x80000000, 0x0F0F0F0F` (`crates/nord-arm/src/machine/sysbus.rs:26,32,43`, `tools/arm_emu.py:59,61`). The boot makes 557,652 such reads (`docs/research/arm-bulk-tables.md:36`); a fed SPI status once made the firmware allocate 4.1 M objects (`arm-organ-messages.md:185`), so a value can steer control flow. Around it sit stubs with no `ASSUMED` tag (flow control returns 1, SPI transfer answers 0, logger, board-config query, event insert, text measure, 25 null calls at boot, `DspAck`) and register layouts taken from the AM1808 TRM for the AM1705 (`sysbus.rs:13,16`, `i2c.rs:5,11,32`, `cpu/arm.rs:5`, `cpu/mod.rs:59`, `mem.rs:8`).

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [x] Census `(pc, register, value)` of every device read during boot, program load and 10 s of play (`SysBus::poll_sites`, `device_reads`), kept as addresses and counts only (D20, D128): `arm-poll-census`, [arm-poll-census](../docs/research/arm-poll-census.md) (boot, the 800-tick program-memory read-back, idle, key1, key8; 1,900 ticks = 1.9 s of play, not 10 s; a `.ns4p` load is not in the Rust phases)
- [ ] Each register is named from the TI TRM (the blocks and the registers the code names are checked against the AM1705 data sheet and AM17x TRM since D460); those whose value is used as data get a model; the message stream digest is compared before and after and every difference explained: the 19 forced words were first named from the AM1808 map from memory; the value tags stay `ASSUMED` (OQ51), 5 get a model (`machine/regs.rs`), 5 stay boot-only breaker words, 9 are dropped; 192 of 15,311 FX words differ (D270). The rest of the device reads of the run (`device_reads` words the breaker never forced) are not named yet
- [x] Every stub is listed with its real behaviour and whether any run reached the path it replaces
- [x] Peripheral layout tags (`cpu/arm.rs:5`, `cpu/mod.rs:59`, `mem.rs:8`, the `tools/` models) are retagged from a firmware access census against the TRM (2026-12-23: GPIO in `sysbus.rs` and `i2c.rs` are VERIFIED, D460; `arm_flash_model.py` is deliberately not retagged)
- [ ] Boot and layout constants (`boot.rs:13-34`, `layout.rs:12`) are retagged EMPIRICAL with the `arm-lle-bench` boot command as the check (2026-12-23: D461 retagged `boot.rs` as load addresses VERIFIED and harness sizes ASSUMED with a sensitivity each, [audit](../docs/research/lle-assumption-audit.md) s5.3; EMPIRICAL would be wrong for unfitted values, so the owner can accept that and tick)
- [x] No firmware bytes enter the repository
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Out of Scope
New device models the census does not call for. The keybed link (`ns4-lla2`). Time budget per tick (`ns4-lla1`).

## Summary of Changes (A03 part, 2026-11-28)

`PollMode::PerAddress` default with a boot-only allow-list and per-entry counters (`machine/poll.rs`), five stateless register models (`machine/regs.rs`), `NS4_POLL_BREAKER=legacy` for the old rule, `arm-poll-census` (exit 1 on a forced read after the boot), [arm-poll-census](../docs/research/arm-poll-census.md), D270 (proposed), OQ51, spec section in `arm0-runtime.md`. Rows A18 (layout tags) and A19 (boot constants), the stub list and the remaining boxes are open.

## Summary of Changes (rest of the row, 2026-12-21, D460, D461)

- Registers named from the public AM1705 data sheet and AM17x TRM (`tools/check_am17x.py`, 64/64); McASP1 and PRUSS identified. Device words read are listed by block ([audit](../docs/research/lle-assumption-audit.md) s5.5).
- Stubs listed with real function, hit count and sensitivity (s5.4); `Machine::stub_report`.
- Boot constants: the bean asked for `EMPIRICAL`. Load addresses and vector page are `VERIFIED`; harness sizes are not fitted against anything, so they stay `ASSUMED` with a sensitivity each (s5.3).
- `tools/arm_flash_model.py` is not retagged (flash is not attached in the lane, no public source for the parts).
- Left open: OQ51, OQ84, OQ85.

## Summary of Changes (2026-12-23, stub tags)

- Each boot stub now carries its `ASSUMED` tag next to its installation, with the hit count and sensitivity of audit s5.4. Comments and docs only: no value or behaviour changed, nothing promoted, nothing re-measured.
- `TICK_ADDRESS` stays `ASSUMED`; the comment names the D130 reading and the check that would settle it.


## Summary of Changes (2026-12-23, checked on the images)

- `TICK_ADDRESS` and `PAD` retagged `VERIFIED` with tests on OS v1.66 and v1.68; OQ85 narrowed to what `r5` counts (untraced).
- OQ84 narrowed: the 5,000 step adds 56 boot messages against a timer driven boot; the default is unchanged and its flip is the owner's decision.
- [audit](../docs/research/lle-assumption-audit.md) s5.7.

## Summary of Changes (2026-12-23, boot time base after the boot)

- After the boot (what the engine keeps), the default 5,000 step sends the same message set as a timer driven boot (another order); 1,000 sends 28 more. The default stays; OQ84 and the audit note s5.7 corrected.

2026-12-26 sweep: left: name and model the remaining device reads (D270 still `proposed`, OQ51), retag the peripheral layout tags from an access census, and the owner's acceptance of the D461 boot-constant tags in place of `EMPIRICAL`.

2026-12-26 (package W12): every device word of the census is now named (90 words, same on v1.66 and v1.68; `machine/regnames.rs`, 90/90 in `tools/check_am17x.py`) and each hardware driven word has a two value sensitivity run ([arm-poll-census](../docs/research/arm-poll-census.md) s7). Criterion 2 stays open: the digest is unchanged (no model was added), but the boot waits on PRU `+0x10` / `+0xA8`, McASP1 `PDIN` / `XSTAT` and GPIO `IN_DATA23` are still answered by the poll breaker rather than a model, and GPIO `IN_DATA45` reads plain 0. All need the PRU program or the board schematic (OQ51). Criterion 4 stays open: `CP15_ID`, the cache type and the page permissions are not device registers and the census does not settle them. Criterion 5 waits for the owner.

2026-12-27: criterion 4 ticked. `cpu/arm.rs`, `cpu/mod.rs` and `mem.rs` are retagged from a census of the firmware's CP15 use and translation table ([arm-mmu-map](../docs/research/arm-mmu-map.md), `crates/nord-lle/tests/arm_mmu_map.rs`); the `tools/` models were settled by D460 except the deliberately untagged flash model. Criteria 2 and 5 stay open.

2026-12-27: McASP1 `XSTAT` answered by a model (`regs.rs`) in place of the breaker, message digests unchanged on v1.66 and v1.68 ([arm-poll-census](../docs/research/arm-poll-census.md) s8). Criterion 2 stays open for McASP1 `PDIN` (an external clock), GPIO `IN_DATA23` / `IN_DATA45` (board signals) and the PRU1 words `+0x10` (the PRU1 program answers it with the keybed attached, `ns4-lla2`) and `+0xA8` (needs the ADC). Criterion 5 still waits for the owner.

## Triage 2026-12-29

State at main `48c07c6b`: partial. McASP1 PDIN, GPIO and PRU1 words (OQ51); owner accepts or not the boot tags (D461).
