---
# ns4-jtx7
title: Verify opening a confirmed OS v1.68 .ns4p or .ns4b save (OQ44)
status: todo
type: task
created_at: 2026-12-29T22:45:31Z
updated_at: 2026-12-29T22:45:31Z
---

## Context

`docs/research/os-1-68-compat.md` verified from the OS v1.66 and v1.68 firmware images that all 422 edit parameters are byte-identical (`Edt_Pno_kEq` stays `0..7`, default `0`), `Soft+Treble` is Clavinet value `3` (fixing the v1.66 4-entry pop-up list bug), and all piano timbre ROM tables are identical. However, no `.ns4p` or `.ns4b` file confirmed saved by OS v1.68 hardware is available locally (the factory restore archive is RevK v1.66, and `.ns4p` CBIN headers do not record the OS version).

## Higher Goal

Close the remaining end-to-end compatibility check in `OQ44` with a real file saved by OS v1.68 hardware.

## Acceptance Criteria

- [ ] Obtain a `.ns4p` or `.ns4b` file confirmed saved by Nord Stage 4 OS v1.68 (stored outside git in `.reference/`).
- [ ] Run `ns4 inspect` / `ns4 preset-check` on it and verify header schema ids, sizes and round-trip parity.
- [ ] Close `OQ44` in `docs/OPEN-QUESTIONS.md` with the result.

## Out of Scope

- Modifying CBIN parsing code unless a real v1.68 save reveals a difference.

## Summary of Changes

Pending (research-only bean).
