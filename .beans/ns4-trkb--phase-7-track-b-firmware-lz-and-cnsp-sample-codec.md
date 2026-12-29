---
# ns4-trkb
title: 'Phase 7 (Track B): Full Firmware LZ Decompression & CNSP Sample Codec Reverse Engineering'
status: in-progress
type: epic
created_at: 2026-11-11T03:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
Blocked by: none
Decision [D12](../docs/decisions/D012-pursue-track-b-reverse-engineering-for-cnsp-sample-codec-and.md) establishes Track B as a formal reverse-engineering and interoperability track. We already proved that the Nord Stage 4 OS v1.66 `CODE` segments are 100% unencrypted and compressed with Clavia LZO1X. Unpacking `ARM0` and `DSPO`/`DSPS`/`DSPF` plus differential analysis on the 233 factory `CNSP` banks solved both the `.nsmp4` and `.npno` fixed-LPC codecs.

## Higher Goal
Enable native, zero-allocation loading of user-supplied `.npno` (Nord Piano Library) and `.nsmp4` (Nord Sample Library 4) files directly from a user's legally owned `.ns4b` backup archive, and extract exact SHARC DSP lookup tables.

## Acceptance Criteria
- [x] Solve the literal-run / control-bit framing state machine in Clavia's custom LZ stream (`docs/research/clavia-lz-reconstruction.md`)
- [x] Implement the firmware `CODE` decompressor in `crates/nord-core/src/firmware.rs` and verify exact output sizes (`798,912 B` for Image 1; `5,499,504 B` for Image 0)
- [x] Map the `ARM0` MurmurHash2 preset link hash (`0x0a5a44`), SHARC `DSPO`/`DSPS`/`DSPF` partition descriptors (`bank1_CODE.bin`), and OS v1.66 5×128 DSP parameter tables (`docs/research/sharc-dsp-and-preset-hash-teardown.md`, `ns4-dspf`)
- [x] Map the `CNSP` header & stroke tables across `.nsmp4` and `.npno` files (sample rate, bit depth, key-split zones, loop points)
- [x] Reverse-engineer the `CNSP` audio payload decompression algorithm from differential bitstream analysis (`docs/research/nsmp4-and-npno-cnsp-codec.md`)
- [x] Implement a clean-room `CNSP` sample decoder and `.ns4b` PKZIP loader in `crates/nord-core` with deterministic unit tests using synthetic fixtures (`ns4-cnsp`)

## Out of Scope
- Redistributing proprietary Clavia `.npno`, `.nsmp4`, or firmware binaries in git (`.reference/` remains strictly git-ignored)

## Summary of Changes

- LZO1X solved and both `CODE` banks verified at 798,912 B and 5,499,504 B ([clavia-lz-reconstruction](../docs/research/clavia-lz-reconstruction.md); `crates/nord-core/src/firmware/lz.rs`, `firmware/tests_lz.rs`).
- Preset hash `0x0a5a44` and the parameter tables: [sharc-dsp-and-preset-hash-teardown](../docs/research/sharc-dsp-and-preset-hash-teardown.md), `cbin/presets.rs` (`ns4-dspf`, completed).
- `CNSP` mapping and codec: [nsmp4-and-npno-cnsp-codec](../docs/research/nsmp4-and-npno-cnsp-codec.md).
- Decoder and `.ns4b` loader with synthetic tests: `cbin/sample.rs`, `cbin/piano_sample.rs`, `cbin/backup.rs` (`ns4-cnsp`, completed). The Phase 7 boxes in `docs/ROADMAP.md` are all ticked.
- 2026-12-26 sweep: closed on its own criteria. Other beans still name this epic as parent (Phase 7b work) and stay open.

2026-12-26 sweep: left: own criteria are all met, kept open because other open beans name it as parent. Owner: reparent them and close, or keep as the Phase 7b umbrella.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Umbrella: waits on its children.** Own boxes all ticked; kept open as parent of 7 open beans at `d6517707` (owner: reparent and close, or keep).

## Triage 2026-12-29

State at main `48c07c6b`: partial. Epic: 36hw, axzd, rh3z, t5zr, u8o2, ubmo, zf7l open.
